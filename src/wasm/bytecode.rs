//! Ahead-of-time compilation from verified JVM bytecode.

// Keep reflective declarations and bytecode linkage on the same runtime method table.
macro_rules! runtime_methods {
    (
        $class:ident, $name:ident, $descriptor:ident => $operation:ty;
        $(($classes:pat, $($names:literal)|+, $($descriptors:tt)|+ $(,)?) => $body:expr),* $(,)?
    ) => {
        runtime_methods! {
            [fn] $class, $name, $descriptor => $operation;
            $(($classes, $($names)|+, $($descriptors)|+) => $body,)*
        }
    };
    (
        [$visibility:vis fn] $class:ident, $name:ident, $descriptor:ident => $operation:ty;
        $(($classes:pat, $($names:literal)|+, $($descriptors:tt)|+ $(,)?) => $body:expr),* $(,)?
    ) => {
        $visibility fn operation($class: Class, $name: &str, $descriptor: &str) -> Option<$operation> {
            Some(match ($class, $name, $descriptor) {
                $(($classes, $($names)|+, $($descriptors)|+) => $body,)*
                _ => return None,
            })
        }

        pub(super) fn operation_signatures(class: Class) -> impl ::core::iter::Iterator<Item = (&'static str, &'static str)> {
            let entries: &[(bool, &[&str], &[&str])] = &[
                $((matches!(class, $classes), &[$($names),+], &[$($descriptors),+]),)*
            ];
            let mut signatures = Vec::new();
            for &(applies, names, descriptors) in entries {
                if applies {
                    signatures.extend(names.iter().flat_map(|&name| {
                        descriptors.iter().map(move |&descriptor| (name, descriptor))
                    }));
                }
            }
            signatures.into_iter()
        }
    };
}

mod annotation;
mod arrays;
mod base64;
mod prefs;
mod beans;
mod body;
mod boxing;
mod builder;
mod calendar;
mod chrono;
mod class_file;
mod classes;
mod collections;
mod command;
mod command_line;
mod compiler;
mod concat;
mod concurrent;
mod constant_dynamic;
mod crypto;
mod data;
mod date;
pub(super) mod declarations;
mod decode;
mod desktop;
mod documents;
mod enums;
mod exceptions;
mod filesystem;
mod finalization;
mod form_url;
mod formatter;
mod http;
mod identity;
mod instant;
mod joiner;
mod lambda;
mod language;
mod legacy_time_zone;
pub(super) mod link;
mod local_date;
mod local_date_time;
mod local_time;
mod logging;
mod lower;
mod monitor;
mod naming;
mod nio;
mod period;
mod platform;
mod print_stream;
mod process;
mod proxy;
mod record;
mod references;
mod reflection;
mod resource;
mod sam;
mod security_domain;
mod services;
mod servlet;
mod signature_resolution;
mod sql;
mod stack_trace;
mod standard;
mod standard_io;
mod streams;
mod switch;
mod system_properties;
mod temporal;
mod text;
mod threads;
mod writers;
mod zip_reader;
mod zoned_date_time;

use anyhow::{Context, Result, bail, ensure};
use wasm_encoder::{Instruction as W, RefType, ValType};

use crate::java::classfile::Number;

use body::Body;
pub(super) use lower::verify_class;

pub use link::{
    compile_binary_archive, compile_binary_archive_with_namespace, compile_binary_command,
    compile_binary_command_with_namespace, compile_binary_entry, compile_binary_servlet,
    compile_binary_web_archive,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Value {
    Int,
    Long,
    Float,
    Double,
    Ref(u32),
    Null,
    ReturnAddress(usize),
    Uninitialized {
        class: u32,
        allocation: Option<usize>,
    },
}

impl Value {
    fn from_descriptor(byte: u8) -> Result<Self> {
        Ok(match byte {
            b'Z' | b'B' | b'C' | b'S' | b'I' => Self::Int,
            b'J' => Self::Long,
            b'F' => Self::Float,
            b'D' => Self::Double,
            _ => bail!("unsupported primitive descriptor {byte:#x}"),
        })
    }

    fn literal(number: Number) -> (Self, W<'static>) {
        match number {
            Number::Int(value) => (Self::Int, W::I32Const(value)),
            Number::Long(value) => (Self::Long, W::I64Const(value)),
            Number::Float(value) => (Self::Float, W::F32Const(f32::from_bits(value).into())),
            Number::Double(value) => (Self::Double, W::F64Const(f64::from_bits(value).into())),
        }
    }

    fn wasm(self) -> ValType {
        match self {
            Self::Int | Self::ReturnAddress(_) => ValType::I32,
            Self::Long => ValType::I64,
            Self::Float => ValType::F32,
            Self::Double => ValType::F64,
            Self::Ref(_) | Self::Null | Self::Uninitialized { .. } => ValType::Ref(RefType::EQREF),
        }
    }

    fn is_reference(self) -> bool {
        matches!(self, Self::Ref(_) | Self::Null | Self::Uninitialized { .. })
    }

    fn slots(self) -> usize {
        if matches!(self, Self::Long | Self::Double) {
            2
        } else {
            1
        }
    }
}

#[derive(Clone)]
struct Signature {
    params: Vec<Value>,
    result: Option<Value>,
}

impl Signature {
    fn parse(descriptor: &str, mut class: impl FnMut(&str) -> Result<u32>) -> Result<Self> {
        let layout = descriptor
            .strip_prefix('(')
            .and_then(|descriptor| descriptor.split_once(')'));
        let (mut parameters, result) = layout.context("invalid JVM method descriptor")?;
        let mut params = Vec::new();
        while !parameters.is_empty() {
            params.push(read_value(&mut parameters, &mut class)?);
        }
        let result = if result == "V" {
            None
        } else {
            Some(field_type(result, class)?)
        };
        ensure!(
            params.iter().map(|param| param.slots()).sum::<usize>() <= 255,
            "too many JVM method parameter slots"
        );
        Ok(Self { params, result })
    }
}

pub fn descriptor_type_name(descriptor: &str) -> String {
    let component = descriptor.trim_start_matches('[');
    let dimensions = descriptor.len() - component.len();
    let name = if let Some(class) = component
        .strip_prefix('L')
        .and_then(|name| name.strip_suffix(';'))
    {
        class.replace('/', ".")
    } else {
        boxing::Primitive::of(component.as_bytes()[0])
            .unwrap()
            .name()
            .into()
    };
    name + &"[]".repeat(dimensions)
}

fn field_type(descriptor: &str, mut class: impl FnMut(&str) -> Result<u32>) -> Result<Value> {
    let mut remaining = descriptor;
    let value = read_value(&mut remaining, &mut class)?;
    ensure!(
        remaining.is_empty(),
        "trailing JVM descriptor data in {descriptor}"
    );
    Ok(value)
}

fn read_value(descriptor: &mut &str, class: &mut impl FnMut(&str) -> Result<u32>) -> Result<Value> {
    let original = *descriptor;
    let component = original.trim_start_matches('[');
    let rank = original.len() - component.len();
    ensure!(rank <= 255, "array descriptor exceeds 255 dimensions");
    if let Some(reference) = component.strip_prefix('L') {
        let (name, rest) = reference
            .split_once(';')
            .context("unterminated reference descriptor")?;
        ensure!(!name.is_empty(), "empty reference descriptor");
        *descriptor = rest;
        let name = if rank == 0 {
            name
        } else {
            &original[..original.len() - rest.len()]
        };
        return Ok(Value::Ref(class(name)?));
    }
    let byte = *component
        .as_bytes()
        .first()
        .context("missing JVM value descriptor")?;
    let ty = Value::from_descriptor(byte)?;
    *descriptor = &component[1..];
    if rank == 0 {
        Ok(ty)
    } else {
        Ok(Value::Ref(class(&original[..=rank])?))
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write};

    use super::*;
    use crate::java::JavaVersion;

    #[test]
    fn package_queries_use_the_spring_boot_callers_loader() {
        use crate::java::compiler::{
            classpath::ClassPath,
            emit::{SourceFile, compile},
        };

        let target = JavaVersion::Java25;
        let source: Vec<_> = r#"
            package probe;
            import java.lang.reflect.Method;
            public class Probe {
                public static boolean run() throws Exception {
                    ClassLoader own = Probe.class.getClassLoader();
                    ClassLoader system = ClassLoader.getSystemClassLoader();
                    if (own == system || system.getDefinedPackage("probe") != null) return false;
                    if (Probe.class.getPackageName() != "probe" || Probe[][].class.getPackageName() != "probe") return false;
                    if (int[][].class.getPackageName() != "java.lang" || void.class.getPackageName() != "java.lang") return false;
                    Package p = Package.getPackage("probe");
                    if (p == null || p != Probe.class.getPackage()) return false;
                    Method find = Package.class.getDeclaredMethod("getPackage", String.class);
                    if (find.invoke(null, "probe") != p || find.invoke(null, "missing.pkg") != null) return false;
                    Method list = Package.class.getDeclaredMethod("getPackages");
                    for (Package candidate : (Package[]) list.invoke(null)) {
                        if (candidate == p) return true;
                    }
                    return false;
                }
            }
        "#.encode_utf16().collect();
        let classes = compile(
            &[SourceFile {
                file_name: "Probe.java",
                text: &source,
            }],
            target,
            &ClassPath::with_platform(target),
        )
        .unwrap();
        let archive = jar("BOOT-INF/classes/probe/Probe.class", &classes[0].bytes);
        let wasm = compile_binary_archive(archive, target, false, "probe.Probe.run()Z").unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, wasm).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = reflection_test_linker(&module)
            .instantiate(&mut store, &module)
            .unwrap();
        let run = instance
            .get_typed_func::<(), i32>(&mut store, "probe.Probe.run")
            .unwrap();
        assert_eq!(run.call(&mut store, ()).unwrap(), 1);
    }

    #[test]
    fn looks_up_packages_in_their_defining_class_loader() {
        use crate::java::compiler::{
            classpath::ClassPath,
            emit::{SourceFile, compile},
        };

        let target = JavaVersion::Java25;
        let source: Vec<_> = r#"
            package probe;
            public class Probe extends ClassLoader {
                Probe(ClassLoader parent) { super(parent); }
                Package install(String version) {
                    return definePackage("explicit", null, null, null, null, version, null, null);
                }
                public static boolean run() {
                    ClassLoader app = Probe.class.getClassLoader();
                    Package archivePackage = app.getDefinedPackage("probe");
                    if (archivePackage == null || archivePackage != Probe.class.getPackage()) return false;
                    Probe parent = new Probe(app);
                    Probe child = new Probe(parent);
                    Package first = parent.install("parent");
                    if (child.getDefinedPackage("explicit") != null || child.getPackage("explicit") != first) return false;
                    Package second = child.install("child");
                    Package[] own = child.getDefinedPackages();
                    if (first == second || own.length != 1 || own[0] != second) return false;
                    boolean sawParent = false, sawChild = false;
                    for (Package item : child.getPackages()) {
                        sawParent = sawParent || item == first;
                        sawChild = sawChild || item == second;
                    }
                    return sawChild && sawParent && child.getDefinedPackage("explicit") == second
                        && second.getImplementationVersion().equals("child");
                }
            }
        "#.encode_utf16().collect();
        let classes = compile(
            &[SourceFile {
                file_name: "Probe.java",
                text: &source,
            }],
            target,
            &ClassPath::with_platform(target),
        )
        .unwrap();
        let archive = jar("probe/Probe.class", &classes[0].bytes);
        let wasm = compile_binary_archive(archive, target, false, "probe.Probe.run()Z").unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, wasm).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = reflection_test_linker(&module)
            .instantiate(&mut store, &module)
            .unwrap();
        let run = instance
            .get_typed_func::<(), i32>(&mut store, "probe.Probe.run")
            .unwrap();
        assert_eq!(run.call(&mut store, ()).unwrap(), 1);
    }

    #[test]
    fn enforces_package_sealing_at_the_first_archive_class_use() {
        use crate::java::compiler::{
            classpath::ClassPath,
            emit::{SourceFile, compile},
        };

        let target = JavaVersion::Java25;
        let files = [
            (
                "Probe.java",
                r#"package probe;
                import mix.Plain;
                import mix.Locked;
                public class Probe {
                    public static boolean run(boolean plainFirst) {
                        if (plainFirst) {
                            Plain.touch();
                            try { Locked.touch(); } catch (SecurityException expected) {
                                Package p = Plain.class.getPackage();
                                return !p.isSealed() && p.getImplementationVersion().equals("plain");
                            }
                        } else {
                            Locked.touch();
                            try { Plain.touch(); } catch (SecurityException expected) {
                                Package p = Locked.class.getPackage();
                                return p.isSealed() && p.getImplementationVersion().equals("locked");
                            }
                        }
                        return false;
                    }
                }"#,
            ),
            (
                "Plain.java",
                "package mix; public class Plain { public static void touch() {} }",
            ),
            (
                "Locked.java",
                "package mix; public class Locked { public static void touch() {} }",
            ),
        ];
        let texts: Vec<Vec<u16>> = files
            .iter()
            .map(|(_, text)| text.encode_utf16().collect())
            .collect();
        let sources: Vec<_> = files
            .iter()
            .zip(&texts)
            .map(|(&(file_name, _), text)| SourceFile { file_name, text })
            .collect();
        let classes = compile(&sources, target, &ClassPath::with_platform(target)).unwrap();
        let bytes = |name| {
            classes
                .iter()
                .find(|class| class.internal_name == name)
                .unwrap()
                .bytes
                .as_slice()
        };
        let plain = class_archive([
            (
                "META-INF/MANIFEST.MF",
                b"Manifest-Version: 1.0\nImplementation-Version: plain\n\n".as_slice(),
            ),
            ("mix/Plain.class", bytes("mix/Plain")),
        ])
        .into_inner();
        let locked = class_archive([
            (
                "META-INF/MANIFEST.MF",
                b"Manifest-Version: 1.0\nImplementation-Version: locked\nSealed: true\n\n"
                    .as_slice(),
            ),
            ("mix/Locked.class", bytes("mix/Locked")),
        ])
        .into_inner();
        let archive = class_archive([
            ("BOOT-INF/classes/probe/Probe.class", bytes("probe/Probe")),
            ("BOOT-INF/lib/plain.jar", plain.as_slice()),
            ("BOOT-INF/lib/locked.jar", locked.as_slice()),
        ]);
        let wasm = compile_binary_archive(archive, target, false, "probe.Probe.run(Z)Z").unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, wasm).unwrap();
        for plain_first in [0, 1] {
            let mut store = wasmtime::Store::new(&engine, ());
            let instance = wasmtime::Instance::new(&mut store, &module, &[]).unwrap();
            let run = instance
                .get_typed_func::<i32, i32>(&mut store, "probe.Probe.run")
                .unwrap();
            assert_eq!(run.call(&mut store, plain_first).unwrap(), 1);
        }
    }

    #[test]
    fn reflects_annotations_from_package_and_module_descriptors() {
        use crate::java::{
            binary_archive::BinaryArchive,
            compiler::{
                classpath::ClassPath,
                emit::{SourceFile, compile},
            },
        };

        let target = JavaVersion::Java25;
        let sources = [
            (
                "Tag.java",
                "package probe; import java.lang.annotation.*;\n\
             @Retention(RetentionPolicy.RUNTIME) public @interface Tag { int value(); }",
            ),
            ("package-info.java", "@Tag(7) package probe;"),
            (
                "module-info.java",
                "import probe.Tag; @Tag(13) module fixture { exports probe; }",
            ),
            (
                "Probe.java",
                "package probe; import java.lang.reflect.AnnotatedElement;\n\
             public class Probe {\n\
                 public static int run() {\n\
                     Package p = Probe.class.getPackage();\n\
                     if (p != Tag.class.getPackage() || !p.getName().equals(\"probe\")) return -1;\n\
                     return value(p) + value(Probe.class.getModule());\n\
                 }\n\
                 static int value(AnnotatedElement element) {\n\
                     Tag tag = (Tag) element.getAnnotation(Tag.class);\n\
                     return tag == null ? 0 : tag.value();\n\
                 }\n\
             }",
            ),
        ];
        let text: Vec<Vec<u16>> = sources
            .iter()
            .map(|(_, text)| text.encode_utf16().collect())
            .collect();
        let files: Vec<_> = sources
            .iter()
            .zip(&text)
            .map(|(&(file_name, _), text)| SourceFile { file_name, text })
            .collect();
        let classes = compile(&files, target, &ClassPath::with_platform(target)).unwrap();
        let paths: Vec<_> = classes
            .iter()
            .map(|class| format!("{}.class", class.internal_name))
            .collect();
        let jar = class_archive(
            paths
                .iter()
                .zip(&classes)
                .map(|(path, class)| (path.as_str(), class.bytes.as_slice())),
        );
        let engine = wasmtime::Engine::default();
        for (named, expected) in [(false, 7), (true, 20)] {
            let mut archive = BinaryArchive::open(jar.clone(), target, false).unwrap();
            if named {
                archive
                    .resolve_module_path([], target, false, true)
                    .unwrap();
            }
            let wasm =
                compile_binary_entry(archive, target, false, "probe.Probe.run()I", true).unwrap();
            let module = wasmtime::Module::new(&engine, wasm).unwrap();
            let mut store = wasmtime::Store::new(&engine, ());
            let instance = wasmtime::Instance::new(&mut store, &module, &[]).unwrap();
            let run = instance
                .get_typed_func::<(), i32>(&mut store, "probe.Probe.run")
                .unwrap();
            assert_eq!(run.call(&mut store, ()).unwrap(), expected);
        }
    }

    #[test]
    fn instantiates_binary_classpath_providers_through_service_loader() {
        let mut class = class_with_constants(&[
            b"\x01\0\x05Probe",
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x06<init>",
            b"\x01\0\x03()V",
            b"\x0c\0\x05\0\x06",
            b"\x0a\0\x04\0\x07",
            b"\x01\0\x04Code",
            b"\x01\0\x03run",
            b"\x01\0\x03()I",
            b"\x01\0\x17java/util/ServiceLoader",
            b"\x07\0\x0c",
            b"\x01\0\x04load",
            b"\x01\0\x2c(Ljava/lang/Class;)Ljava/util/ServiceLoader;",
            b"\x0c\0\x0e\0\x0f",
            b"\x0a\0\x0d\0\x10",
            b"\x01\0\x08iterator",
            b"\x01\0\x16()Ljava/util/Iterator;",
            b"\x0c\0\x12\0\x13",
            b"\x0a\0\x0d\0\x14",
            b"\x01\0\x12java/util/Iterator",
            b"\x07\0\x16",
            b"\x01\0\x04next",
            b"\x01\0\x14()Ljava/lang/Object;",
            b"\x0c\0\x18\0\x19",
            b"\x0b\0\x17\0\x1a",
        ]);
        words(&mut class, &[0x21, 2, 4, 0, 0, 2]);
        let constructor = [0x2a, 0xb7, 0, 8, 0xb1];
        let run = [
            0x12, 2, 0xb8, 0, 17, // ServiceLoader.load(Probe.class)
            0xb6, 0, 21, // iterator()
            0xb9, 0, 27, 1, 0, // next()
            0xc1, 0, 2, 0xac, // return provider instanceof Probe
        ];
        for (flags, name, descriptor, locals, code) in [
            (1, 5, 6, 1, constructor.as_slice()),
            (9, 10, 11, 0, run.as_slice()),
        ] {
            words(
                &mut class,
                &[
                    flags,
                    name,
                    descriptor,
                    1,
                    9,
                    0,
                    12 + code.len() as u16,
                    1,
                    locals,
                    0,
                    code.len() as u16,
                ],
            );
            class.extend(code);
            words(&mut class, &[0, 0]);
        }
        words(&mut class, &[0]);
        let archive = class_archive([
            (
                "META-INF/services/Probe",
                b"# Test provider\n Probe\n".as_slice(),
            ),
            ("Probe.class", &class),
        ]);
        let wasm =
            compile_binary_archive(archive, JavaVersion::Java8, false, "Probe.run()I").unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, wasm).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = wasmtime::Instance::new(&mut store, &module, &[]).unwrap();
        let run = instance
            .get_typed_func::<(), i32>(&mut store, "Probe.run")
            .unwrap();
        assert_eq!(run.call(&mut store, ()).unwrap(), 1);
    }

    #[test]
    fn discovers_legacy_servlet_annotations_in_binary_web_libraries() {
        use crate::{java::binary_archive::BinaryArchive, wasm::archive_runtime as abi};

        let mut class = class_with_constants(&[
            b"\x01\0\x05Probe",
            b"\x07\0\x01",
            b"\x01\0\x1ejavax/servlet/http/HttpServlet",
            b"\x07\0\x03",
            b"\x01\0\x06<init>",
            b"\x01\0\x03()V",
            b"\x0c\0\x05\0\x06",
            b"\x0a\0\x04\0\x07",
            b"\x01\0\x04Code",
            b"\x01\0\x19RuntimeVisibleAnnotations",
            b"\x01\0\x25Ljavax/servlet/annotation/WebServlet;",
            b"\x01\0\x05value",
            b"\x01\0\x0a/annotated",
        ]);
        words(
            &mut class,
            &[0x21, 2, 4, 0, 0, 1, 1, 5, 6, 1, 9, 0, 17, 1, 1, 0, 5],
        );
        class.extend([0x2a, 0xb7, 0, 8, 0xb1]); // super()
        words(&mut class, &[0, 0, 1, 10, 0, 14, 1, 11, 1, 12]);
        class.extend([b'[', 0, 1, b's', 0, 13]);
        let library = jar("Probe.class", &class).into_inner();

        for (descriptor, path) in [
            (r#"<web-app/>"#, "/annotated"),
            (r#"<web-app metadata-complete="true"/>"#, "/"),
        ] {
            let war = class_archive([
                ("WEB-INF/lib/probe.jar", library.as_slice()),
                ("WEB-INF/web.xml", descriptor.as_bytes()),
            ]);
            let target = JavaVersion::Java8;
            let archive = BinaryArchive::open(war, target, true).unwrap();
            let wasm = compile_binary_servlet(archive, target, false, "Probe", true).unwrap();
            let mappings = wasmparser::Parser::new(0)
                .parse_all(&wasm)
                .find_map(|payload| match payload.unwrap() {
                    wasmparser::Payload::CustomSection(section)
                        if section.name() == abi::SERVLET_SECTION =>
                    {
                        Some(abi::ServletMappings::decode(section.data()).unwrap())
                    }
                    _ => None,
                })
                .unwrap();
            assert_eq!(mappings.routes, [(0, path.into())]);
        }
    }

    #[test]
    fn war_class_resources_are_generated_from_declarations() {
        use crate::{
            java::binary_archive::BinaryArchive,
            wasm::archive_runtime::{resources, web},
        };
        let target = JavaVersion::Java21;
        let class = branch_class(1);
        let stub = crate::java::bound_declaration_stub(&class).unwrap();
        let library = jar("Probe.class", &class).into_inner();
        let war = class_archive([
            ("WEB-INF/classes/Probe.class", &class[..]),
            ("WEB-INF/lib/example.jar", &library[..]),
            ("public.txt", &b"hello"[..]),
        ]);
        let archive = BinaryArchive::open(war, target, true).unwrap();
        let wasm = compile_binary_web_archive(archive, target, false, None, true).unwrap();
        let mut store = resources::Store::default();
        let mut metadata = None;
        for payload in wasmparser::Parser::new(0).parse_all(&wasm) {
            if let wasmparser::Payload::CustomSection(section) = payload.unwrap() {
                match section.name() {
                    resources::SECTION => store.register(section.data()).unwrap(),
                    web::SECTION => metadata = Some(section.data()),
                    "javawc.archive-classes" | "javawc-class-bindings" => {
                        panic!("raw class archive")
                    }
                    _ => {}
                }
            }
        }
        for raw in [&class, &stub, &library] {
            assert!(!wasm.windows(raw.len()).any(|w| w == raw));
        }
        let files = web::Resources::decode_index(metadata.unwrap(), &wasm)
            .unwrap()
            .files;
        let read = |name: &str, store: &mut resources::Store| {
            let file = &files[name];
            assert!(file.bytes.is_empty());
            file.range(store, 0..file.len()).unwrap()
        };
        assert_eq!(read("/WEB-INF/classes/Probe.class", &mut store), stub);
        assert_eq!(&read("/public.txt", &mut store)[..], b"hello");
        let bytes = read("/WEB-INF/lib/example.jar", &mut store);
        let mut nested = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut member = Vec::new();
        std::io::Read::read_to_end(&mut nested.by_name("Probe.class").unwrap(), &mut member)
            .unwrap();
        assert_eq!(member, stub);
    }

    #[test]
    fn embeds_binary_war_resources_in_document_root_order() {
        use crate::{java::binary_archive::BinaryArchive, wasm::archive_runtime::web};

        let library = class_archive([
            ("META-INF/resources/dir/asset.dat", &b"shadowed"[..]),
            ("META-INF/resources/dir/nested.txt", &b"nested"[..]),
            ("META-INF/resources/template.jsp", &b"JSP source"[..]),
        ])
        .into_inner();
        let descriptor = b"<web-app>
            <mime-mapping><extension>dat</extension><mime-type>application/test</mime-type></mime-mapping>
            <jsp-config><jsp-property-group><url-pattern>*.view</url-pattern></jsp-property-group></jsp-config>
        </web-app>";
        let archive = class_archive([
            ("WEB-INF/lib/assets.jar", library.as_slice()),
            ("WEB-INF/web.xml", &descriptor[..]),
            ("dir/asset.dat", &[0, 255, 128][..]),
            ("dir/template.view", &b"configured JSP source"[..]),
        ]);
        let target = JavaVersion::Java21;
        let archive = BinaryArchive::open(archive, target, true).unwrap();
        let wasm = compile_binary_web_archive(archive, target, false, None, true).unwrap();
        let data = wasmparser::Parser::new(0)
            .parse_all(&wasm)
            .find_map(|payload| match payload.unwrap() {
                wasmparser::Payload::CustomSection(section) if section.name() == web::SECTION => {
                    Some(section.data())
                }
                _ => None,
            })
            .unwrap();
        let resources = web::Resources::decode(data, &wasm).unwrap();
        assert_eq!(resources.files["/dir/asset.dat"].bytes, [0, 255, 128]);
        assert_eq!(
            resources.files["/dir/asset.dat"].content_type,
            "application/test"
        );
        assert_eq!(resources.files["/dir/nested.txt"].bytes, b"nested");
        assert!(resources.directories.contains("/dir"));
        assert_eq!(resources.files["/template.jsp"].bytes, b"JSP source");
        assert!(resources.static_file("/template.jsp").is_none());
        assert!(resources.static_file("/dir/template.view").is_none());
        assert!(web::Resources::decode(&data[..data.len() - 1], &wasm).is_err());
    }

    #[test]
    fn shares_a_guest_reference_across_request_and_context_attribute_events() {
        use crate::{java::binary_archive::BinaryArchive, wasm::archive_runtime as abi};

        let mut class = class_with_constants(&[
                b"\x01\0\x0bFilterProbe",
                b"\x07\0\x01",
                b"\x01\0\x1ejakarta/servlet/GenericServlet",
                b"\x07\0\x03",
                b"\x01\0\x16jakarta/servlet/Filter",
                b"\x07\0\x05",
                b"\x01\0\x06<init>",
                b"\x01\0\x03()V",
                b"\x0c\0\x07\0\x08",
                b"\x0a\0\x04\0\x09",
                b"\x01\0\x04Code",
                b"\x01\0\x07service",
                b"\x01\0\x44(Ljakarta/servlet/ServletRequest;Ljakarta/servlet/ServletResponse;)V",
                b"\x01\0\x08doFilter",
                b"\x01\0\x61(Ljakarta/servlet/ServletRequest;Ljakarta/servlet/ServletResponse;Ljakarta/servlet/FilterChain;)V",
                b"\x01\0\x1bjakarta/servlet/FilterChain",
                b"\x07\0\x10",
                b"\x0c\0\x0e\0\x0d",
                b"\x0b\0\x11\0\x12",
                b"\x01\0\x28jakarta/servlet/http/HttpServletResponse",
                b"\x07\0\x14",
                b"\x01\0\x09setStatus",
                b"\x01\0\x04(I)V",
                b"\x0c\0\x16\0\x17",
                b"\x0b\0\x15\0\x18",
                b"\x01\0\x0fprobe.attribute",
                b"\x08\0\x1a",
                b"\x01\0\x1ejakarta/servlet/ServletRequest",
                b"\x07\0\x1c",
                b"\x01\0\x0csetAttribute",
                b"\x01\0\x27(Ljava/lang/String;Ljava/lang/Object;)V",
                b"\x0c\0\x1e\0\x1f",
                b"\x0b\0\x1d\0\x20",
                b"\x01\0\x0cgetAttribute",
                b"\x01\0\x26(Ljava/lang/String;)Ljava/lang/Object;",
                b"\x0c\0\x22\0\x23",
                b"\x0b\0\x1d\0\x24",
                b"\x01\0\x11getAttributeNames",
                b"\x01\0\x19()Ljava/util/Enumeration;",
                b"\x0c\0\x26\0\x27",
                b"\x0b\0\x1d\0\x28",
                b"\x01\0\x15java/util/Enumeration",
                b"\x07\0\x2a",
                b"\x01\0\x0bnextElement",
                b"\x01\0\x14()Ljava/lang/Object;",
                b"\x0c\0\x2c\0\x2d",
                b"\x0b\0\x2b\0\x2e",
                b"\x01\0\x10java/lang/String",
                b"\x07\0\x30",
                b"\x01\0\x2fjakarta/servlet/ServletRequestAttributeListener",
                b"\x07\0\x32",
                b"\x01\0\x0eattributeAdded",
                b"\x01\0\x31(Ljakarta/servlet/ServletRequestAttributeEvent;)V",
                b"\x01\0\x2cjakarta/servlet/ServletRequestAttributeEvent",
                b"\x07\0\x36",
                b"\x01\0\x08getValue",
                b"\x0c\0\x38\0\x2d",
                b"\x0a\0\x37\0\x39",
                b"\x01\0\x26jakarta/servlet/ServletRequestListener",
                b"\x07\0\x3b",
                b"\x01\0\x2fjakarta/servlet/ServletContextAttributeListener",
                b"\x07\0\x3d",
                b"\x01\0\x31(Ljakarta/servlet/ServletContextAttributeEvent;)V",
                b"\x01\0\x2cjakarta/servlet/ServletContextAttributeEvent",
                b"\x07\0\x40",
                b"\x0a\0\x41\0\x39",
                b"\x01\0\x11getServletContext",
                b"\x01\0\x22()Ljakarta/servlet/ServletContext;",
                b"\x0c\0\x43\0\x44",
                b"\x0a\0\x37\0\x45",
                b"\x01\0\x1ejakarta/servlet/ServletContext",
                b"\x07\0\x47",
                b"\x0b\0\x48\0\x20",
                b"\x01\0\x26jakarta/servlet/ServletContextListener",
                b"\x07\0\x4a",
            ]);
        let constructor = [0x2a, 0xb7, 0, 10, 0xb1];
        let service = [
            0x2b, 0x2b, 0xb9, 0, 41, 1, 0, 0xb9, 0, 47, 1,
            0, // request.getAttributeNames().nextElement()
            0xc0, 0, 49, 0xb9, 0, 37, 2, 0, // request.getAttribute((String) name)
            0xc0, 0, 21, 0x11, 0, 201, 0xb9, 0, 25, 2, 0, 0xb1, // update the stored response
        ];
        let filter = [
            0x2b, 0x12, 27, 0x2c, 0xb9, 0, 33, 3,
            0, // request.setAttribute("probe.attribute", response)
            0x2d, 0x2b, 0x2c, 0xb9, 0, 19, 3, 0, // chain.doFilter(request, response)
            0x2c, 0xc0, 0, 21, 0x11, 0, 202, 0xb9, 0, 25, 2, 0, 0xb1,
        ];
        let request_listener = [
            0x2b, 0xb6, 0, 70, 0x12, 27, 0x2b, 0xb6, 0, 58, // context, name and event value
            0xb9, 0, 73, 3, 0, 0xb1, // context.setAttribute(name, value)
        ];
        let context_listener = [
            0x2b, 0xb6, 0, 66, // event.getValue()
            0xc0, 0, 21, 0x11, 0, 200, 0xb9, 0, 25, 2, 0,
            0xb1, // update the response during notification
        ];
        words(&mut class, &[0x21, 2, 4, 5, 6, 51, 60, 62, 75, 0, 5]);
        for (name, descriptor, locals, code) in [
            (7, 8, 1, constructor.as_slice()),
            (12, 13, 3, service.as_slice()),
            (14, 15, 4, filter.as_slice()),
            (52, 53, 2, request_listener.as_slice()),
            (52, 63, 2, context_listener.as_slice()),
        ] {
            words(
                &mut class,
                &[
                    1,
                    name,
                    descriptor,
                    1,
                    11,
                    0,
                    12 + code.len() as u16,
                    3,
                    locals,
                    0,
                    code.len() as u16,
                ],
            );
            class.extend(code);
            words(&mut class, &[0, 0]);
        }
        words(&mut class, &[0]);

        let web = b"<web-app>
                <listener><listener-class>FilterProbe</listener-class></listener>
                <filter><filter-name>probe-filter</filter-name><filter-class>FilterProbe</filter-class></filter>
                <filter-mapping><filter-name>probe-filter</filter-name><url-pattern>/*</url-pattern></filter-mapping>
                <servlet><servlet-name>probe</servlet-name><servlet-class>FilterProbe</servlet-class></servlet>
                <servlet-mapping><servlet-name>probe</servlet-name><url-pattern>/</url-pattern></servlet-mapping>
            </web-app>";
        let archive = class_archive([
            ("WEB-INF/classes/FilterProbe.class", class.as_slice()),
            ("WEB-INF/web.xml", web.as_slice()),
        ]);
        let target = JavaVersion::Java8;
        let archive = BinaryArchive::open(archive, target, false).unwrap();
        let wasm = compile_binary_servlet(archive, target, false, "FilterProbe", true).unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, wasm).unwrap();
        let mut linker = wasmtime::Linker::new(&engine);
        linker
            .func_wrap(
                abi::MODULE,
                abi::Import::ServletText.name(),
                |_: i64,
                 _: i32,
                 _: Option<wasmtime::Rooted<wasmtime::ArrayRef>>,
                 _: wasmtime::Rooted<wasmtime::ArrayRef>| {
                    None::<wasmtime::Rooted<wasmtime::ArrayRef>>
                },
            )
            .unwrap();
        linker
            .func_wrap(
                abi::MODULE,
                abi::Import::ServletFilterAt.name(),
                |token: i64, index: i32| {
                    assert_eq!(token, 42);
                    if index == 0 {
                        0
                    } else {
                        abi::SERVLET_FILTER_END
                    }
                },
            )
            .unwrap();
        linker
            .func_wrap(
                abi::MODULE,
                abi::Import::ServletStatus.name(),
                |mut caller: wasmtime::Caller<'_, Vec<i32>>, token: i64, status: i32| {
                    assert_eq!(token, 42);
                    caller.data_mut().push(status);
                    1_i32
                },
            )
            .unwrap();
        let mut store = wasmtime::Store::new(&engine, Vec::new());
        for import in module.imports() {
            if linker
                .get(&mut store, import.module(), import.name())
                .is_ok()
            {
                continue;
            }
            let wasmtime::ExternType::Func(signature) = import.ty() else {
                panic!("unexpected non-function Servlet import");
            };
            let name = import.name().to_owned();
            linker
                .func_new(import.module(), import.name(), signature, move |_, _, _| {
                    Err(wasmtime::Error::msg(format!(
                        "unexpected Servlet import: {name}"
                    )))
                })
                .unwrap();
        }
        let instance = linker.instantiate(&mut store, &module).unwrap();
        let start = instance
            .get_typed_func::<(), ()>(&mut store, abi::SERVLET_START)
            .unwrap();
        let handle = instance
            .get_typed_func::<(i32, i64), ()>(&mut store, abi::SERVLET_HANDLE)
            .unwrap();
        let stop = instance
            .get_typed_func::<(), ()>(&mut store, abi::SERVLET_STOP)
            .unwrap();
        start.call(&mut store, ()).unwrap();
        handle.call(&mut store, (0, 42)).unwrap();
        assert_eq!(*store.data(), [200, 201, 202]);
        stop.call(&mut store, ()).unwrap();
    }

    #[test]
    fn dispatches_direct_and_reflective_calls_to_the_runtime_duration() {
        let mut class = class_with_constants(&[
            b"\x01\0\x09TimeProbe",
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x03run",
            b"\x01\0\x04(J)J",
            b"\x01\0\x04Code",
            b"\x01\0\x12java/time/Duration",
            b"\x07\0\x08",
            b"\x01\0\x08ofMillis",
            b"\x01\0\x17(J)Ljava/time/Duration;",
            b"\x0c\0\x0a\0\x0b",
            b"\x0a\0\x09\0\x0c",
            b"\x01\0\x0agetSeconds",
            b"\x01\0\x03()J",
            b"\x0c\0\x0e\0\x0f",
            b"\x0a\0\x09\0\x10",
            b"\x01\0\x09reflected",
            b"\x01\0\x0fjava/lang/Class",
            b"\x07\0\x13",
            b"\x01\0\x09getMethod",
            b"\x01\0\x40(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
            b"\x0c\0\x15\0\x16",
            b"\x0a\0\x14\0\x17",
            b"\x01\0\x18java/lang/reflect/Method",
            b"\x07\0\x19",
            b"\x01\0\x06invoke",
            b"\x01\0\x39(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
            b"\x0c\0\x1b\0\x1c",
            b"\x0a\0\x1a\0\x1d",
            b"\x08\0\x0e",
            b"\x01\0\x0ejava/lang/Long",
            b"\x07\0\x20",
            b"\x01\0\x09longValue",
            b"\x0c\0\x22\0\x0f",
            b"\x0a\0\x21\0\x23",
        ]);
        let code = [0x1e, 0xb8, 0, 13, 0xb6, 0, 17, 0xad];
        let reflected = [
            0x12, 9, 0x12, 31, 0x03, 0xbd, 0, 20, 0xb6, 0,
            24, // Duration.class.getMethod("getSeconds")
            0x1e, 0xb8, 0, 13, 0x01, 0xb6, 0,
            30, // method.invoke(Duration.ofMillis(ms), null)
            0xc0, 0, 33, 0xb6, 0, 36, 0xad, // ((Long) result).longValue()
        ];
        words(&mut class, &[0x21, 2, 4, 0, 0, 2]);
        for (name, code) in [(5, code.as_slice()), (18, reflected.as_slice())] {
            words(&mut class, &[0x09, name, 6, 1, 7]);
            words(
                &mut class,
                &[0, 12 + code.len() as u16, 3, 2, 0, code.len() as u16],
            );
            class.extend(code);
            words(&mut class, &[0, 0]);
        }
        words(&mut class, &[0]);

        let engine = wasmtime::Engine::default();
        for entry in ["TimeProbe.run", "TimeProbe.reflected"] {
            let wasm = compile_binary_archive(
                jar("TimeProbe.class", &class),
                JavaVersion::Java11,
                false,
                &format!("{entry}(J)J"),
            )
            .unwrap();
            let module = wasmtime::Module::new(&engine, wasm).unwrap();
            let mut store = wasmtime::Store::new(&engine, ());
            let instance = reflection_test_linker(&module)
                .instantiate(&mut store, &module)
                .unwrap();
            let run = instance
                .get_typed_func::<i64, i64>(&mut store, entry)
                .unwrap();
            for milliseconds in [i64::MIN, -1_001, -1, 0, 1_999, i64::MAX] {
                assert_eq!(
                    run.call(&mut store, milliseconds).unwrap(),
                    milliseconds.div_euclid(1_000)
                );
            }
        }
    }

    #[test]
    fn passes_a_lambda_capture_to_a_private_body_through_invokeinterface() {
        let mut class = class_with_constants(&[
            b"\x01\0\x07Capture",
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x03run",
            b"\x01\0\x04(I)I",
            b"\x01\0\x04Code",
            b"\x01\0\x03add",
            b"\x01\0\x05(II)I",
            b"\x0c\0\x08\0\x09",
            b"\x0a\0\x02\0\x0a",
            b"\x0f\x06\0\x0b",
            b"\x10\0\x06",
            b"\x01\0\x23java/util/function/IntUnaryOperator",
            b"\x07\0\x0e",
            b"\x01\0\x0aapplyAsInt",
            b"\x0c\0\x10\0\x06",
            b"\x0b\0\x0f\0\x11",
            b"\x01\0\x28(I)Ljava/util/function/IntUnaryOperator;",
            b"\x0c\0\x10\0\x13",
            b"\x12\0\0\0\x14",
            b"\x01\0\x10BootstrapMethods",
            b"\x01\0\x22java/lang/invoke/LambdaMetafactory",
            b"\x07\0\x17",
            b"\x01\0\x0bmetafactory",
            b"\x01\0\xcc(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/CallSite;",
            b"\x0c\0\x19\0\x1a",
            b"\x0a\0\x18\0\x1b",
            b"\x0f\x06\0\x1c",
        ]);
        let run = [0x1a, 0xba, 0, 21, 0, 0, 0x05, 0xb9, 0, 18, 2, 0, 0xac];
        let add = [0x1a, 0x1b, 0x60, 0xac];
        words(&mut class, &[0x21, 2, 4, 0, 0, 2]);
        for (access, name, descriptor, locals, code) in [
            (0x09, 5, 6, 1, run.as_slice()),
            (0x0a, 8, 9, 2, add.as_slice()),
        ] {
            words(
                &mut class,
                &[
                    access,
                    name,
                    descriptor,
                    1,
                    7,
                    0,
                    12 + code.len() as u16,
                    2,
                    locals,
                    0,
                    code.len() as u16,
                ],
            );
            class.extend_from_slice(code);
            words(&mut class, &[0, 0]);
        }
        words(&mut class, &[1, 22, 0, 12, 1, 29, 3, 13, 12, 13]);

        let wasm = compile_binary_archive(
            jar("Capture.class", &class),
            JavaVersion::Java8,
            false,
            "Capture.run(I)I",
        )
        .unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, wasm).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = wasmtime::Instance::new(&mut store, &module, &[]).unwrap();
        let run = instance
            .get_typed_func::<i32, i32>(&mut store, "Capture.run")
            .unwrap();
        assert_eq!(run.call(&mut store, 40).unwrap(), 42);
        assert_eq!(run.call(&mut store, -5).unwrap(), -3);
    }

    #[test]
    fn concatenates_an_invokedynamic_recipe_with_numeric_and_static_arguments() {
        let mut class = class_with_constants(&[
            b"\x01\0\x03Dyn",
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x03run",
            b"\x01\0\x04(I)I",
            b"\x01\0\x04Code",
            b"\x01\0\x17makeConcatWithConstants",
            b"\x01\0\x98(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/invoke/CallSite;",
            b"\x0c\0\x08\0\x09",
            b"\x01\0\x24java/lang/invoke/StringConcatFactory",
            b"\x07\0\x0b",
            b"\x0a\0\x0c\0\x0a",
            b"\x0f\x06\0\x0d",
            b"\x01\0\x15(I)Ljava/lang/String;",
            b"\x0c\0\x08\0\x0f",
            b"\x12\0\0\0\x10",
            b"\x01\0\x10BootstrapMethods",
            b"\x01\0\x03\x02\x2d\x01",
            b"\x08\0\x13",
            b"\x01\0\x01!",
            b"\x08\0\x15",
            b"\x01\0\x10java/lang/String",
            b"\x07\0\x17",
            b"\x01\0\x08hashCode",
            b"\x01\0\x03()I",
            b"\x0c\0\x19\0\x1a",
            b"\x0a\0\x18\0\x1b",
        ]);
        // return makeConcatWithConstants(x, "\u0002-\u0001", "!").hashCode()
        let code = [0x1a, 0xba, 0, 17, 0, 0, 0xb6, 0, 28, 0xac];
        words(&mut class, &[0x21, 2, 4, 0, 0, 1, 0x09, 5, 6, 1, 7]);
        words(
            &mut class,
            &[0, 12 + code.len() as u16, 1, 1, 0, code.len() as u16],
        );
        class.extend(code);
        words(&mut class, &[0, 0, 1, 18, 0, 10, 1, 14, 2, 20, 22]);

        let wasm = compile_binary_archive(
            jar("Dyn.class", &class),
            JavaVersion::Java11,
            false,
            "Dyn.run(I)I",
        )
        .unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, wasm).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = wasmtime::Instance::new(&mut store, &module, &[]).unwrap();
        let run = instance
            .get_typed_func::<i32, i32>(&mut store, "Dyn.run")
            .unwrap();
        for input in [i32::MIN, 0, i32::MAX] {
            let expected = format!("!-{input}")
                .encode_utf16()
                .fold(0i32, |hash, unit| {
                    hash.wrapping_mul(31).wrapping_add(i32::from(unit))
                });
            assert_eq!(run.call(&mut store, input).unwrap(), expected);
        }
    }

    #[test]
    fn compiles_primitive_branch_and_rejects_inconsistent_stack_maps() {
        let archive = |merged_type| jar("Probe.class", &branch_class(merged_type));
        let bytes =
            compile_binary_archive(archive(1), JavaVersion::Java8, false, "Probe.run(I)I").unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, bytes).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = wasmtime::Instance::new(&mut store, &module, &[]).unwrap();
        let run = instance
            .get_typed_func::<i32, i32>(&mut store, "Probe.run")
            .unwrap();
        assert_eq!(run.call(&mut store, 42).unwrap(), 1);
        assert_eq!(run.call(&mut store, -1).unwrap(), 2);

        let error = compile_binary_archive(archive(2), JavaVersion::Java8, false, "Probe.run(I)I")
            .unwrap_err();
        assert!(format!("{error:#}").contains("inconsistent operand stack at control-flow merge"));
    }

    #[test]
    fn compiles_classfiles_even_when_a_jar_also_contains_java_sources() {
        use crate::java::binary_archive::BinaryArchive;

        let target = JavaVersion::Java8;
        let class = branch_class(1);
        let source = b"public class Probe { public static int run(int n) { return 9; } }";
        let mixed = class_archive([
            ("Probe.java", source.as_slice()),
            ("Probe.class", class.as_slice()),
        ]);
        let wasm = compile_binary_archive(mixed, target, false, "Probe.run(I)I").unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, wasm).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = wasmtime::Instance::new(&mut store, &module, &[]).unwrap();
        let run = instance
            .get_typed_func::<i32, i32>(&mut store, "Probe.run")
            .unwrap();
        assert_eq!(run.call(&mut store, 42).unwrap(), 1);

        let source_only = jar("Probe.java", source);
        let error =
            compile_binary_archive(source_only, target, false, "Probe.run(I)I").unwrap_err();
        assert_eq!(
            error.to_string(),
            "archive contains no compiled Java classes"
        );

        let source_only = jar("Probe.java", source);
        let archive = BinaryArchive::open(source_only, target, false).unwrap();
        let error = compile_binary_command(archive, target, false).unwrap_err();
        assert_eq!(
            error.to_string(),
            "archive contains no compiled Java classes"
        );

        let source_only = jar("WEB-INF/classes/Probe.java", source);
        let archive = BinaryArchive::open(source_only, target, true).unwrap();
        let error = compile_binary_web_archive(archive, target, false, None, true).unwrap_err();
        assert_eq!(
            error.to_string(),
            "archive contains no compiled Java classes"
        );
    }

    #[test]
    fn missing_method_throws_at_the_call_site_and_can_be_caught() {
        let mut class = class_with_constants(&[
            b"\x01\0\x05Probe",
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x03run",
            b"\x01\0\x04(I)I",
            b"\x01\0\x04Code",
            b"\x01\0\x06absent",
            b"\x01\0\x03()I",
            b"\x0c\0\x08\0\x09",
            b"\x0a\0\x02\0\x0a",
            b"\x01\0\x1bjava/lang/NoSuchMethodError",
            b"\x07\0\x0c",
            b"\x01\0\x0dStackMapTable",
        ]);
        let code = [
            0x1a, 0x9a, 0, 6, // if (argument != 0) jump to call
            0x10, 13, 0xac, // return 13
            0xb8, 0, 11, 0xac, // return Probe.absent()
            0x57, 0x10, 42, 0xac, // catch NoSuchMethodError and return 42
        ];
        let stack_map = [0, 2, 7, 67, 7, 0, 13]; // call target and catch handler
        words(&mut class, &[0x21, 2, 4, 0, 0, 1, 0x09, 5, 6, 1, 7]);
        let length = 12 + code.len() + 8 + 6 + stack_map.len();
        words(&mut class, &[0, length as u16, 1, 1, 0, code.len() as u16]);
        class.extend(code);
        words(
            &mut class,
            &[1, 7, 10, 11, 13, 1, 14, 0, stack_map.len() as u16],
        );
        class.extend(stack_map);
        words(&mut class, &[0]);

        let wasm = compile_binary_archive(
            jar("Probe.class", &class),
            JavaVersion::Java8,
            false,
            "Probe.run(I)I",
        )
        .unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, wasm).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = wasmtime::Instance::new(&mut store, &module, &[]).unwrap();
        let run = instance
            .get_typed_func::<i32, i32>(&mut store, "Probe.run")
            .unwrap();
        assert_eq!(run.call(&mut store, 0).unwrap(), 13);
        assert_eq!(run.call(&mut store, 1).unwrap(), 42);
    }

    #[test]
    fn stack_trace_maps_the_throwable_construction_site() {
        use crate::wasm::archive_runtime::{Import, MODULE, stack_trace};
        use wasmtime::{ArrayRef, Caller, Rooted, StructRef, WasmBacktrace};

        let mut class = class_with_constants(&[
            b"\x01\0\x05Probe",
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x03run",
            b"\x01\0\x03()I",
            b"\x01\0\x04Code",
            b"\x01\0\x13java/lang/Throwable",
            b"\x07\0\x08",
            b"\x01\0\x06<init>",
            b"\x01\0\x03()V",
            b"\x0c\0\x0a\0\x0b",
            b"\x0a\0\x09\0\x0c",
            b"\x01\0\x0dgetStackTrace",
            b"\x01\0\x20()[Ljava/lang/StackTraceElement;",
            b"\x0c\0\x0e\0\x0f",
            b"\x0a\0\x09\0\x10",
            b"\x01\0\x0fLineNumberTable",
            b"\x01\0\x0aSourceFile",
            b"\x01\0\x0aProbe.java",
        ]);
        let code = [
            0xbb, 0, 9, 0x59, 0xb7, 0, 13, // new Throwable() at line 40
            0xb6, 0, 17, 0xbe, 0xac, // return getStackTrace().length at line 90
        ];
        words(&mut class, &[0x21, 2, 4, 0, 0, 1, 0x09, 5, 6, 1, 7]);
        words(
            &mut class,
            &[0, 28 + code.len() as u16, 2, 0, 0, code.len() as u16],
        );
        class.extend(code);
        words(
            &mut class,
            &[0, 1, 18, 0, 10, 2, 0, 40, 7, 90, 1, 19, 0, 2, 20],
        );
        let bytes = compile_binary_archive(
            jar("Probe.class", &class),
            JavaVersion::Java8,
            false,
            "Probe.run()I",
        )
        .unwrap();
        let locations = wasmparser::Parser::new(0)
            .parse_all(&bytes)
            .map(|payload| payload.unwrap())
            .find_map(|payload| match payload {
                wasmparser::Payload::CustomSection(section)
                    if section.name() == stack_trace::SECTION =>
                {
                    Some(stack_trace::decode(section.data()).unwrap())
                }
                _ => None,
            })
            .unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, bytes).unwrap();
        let mut linker = wasmtime::Linker::new(&engine);
        linker
            .func_wrap(
                MODULE,
                Import::CaptureStackTrace.name(),
                move |mut caller: Caller<'_, usize>,
                      output: Rooted<ArrayRef>,
                      _: Rooted<StructRef>,
                      _: Rooted<StructRef>,
                      _: Rooted<ArrayRef>|
                      -> wasmtime::Result<Rooted<ArrayRef>> {
                    let trace = WasmBacktrace::force_capture(&caller);
                    let (wasm, java) = trace
                        .frames()
                        .iter()
                        .find_map(|frame| {
                            locations
                                .frames
                                .get(&frame.func_index())
                                .map(|origin| (frame, origin))
                        })
                        .unwrap();
                    let offset = wasm.func_offset().unwrap();
                    let next = java.lines.partition_point(|&(start, _)| start <= offset);
                    assert_eq!(
                        (&*java.class, &*java.method, java.file.as_deref()),
                        ("Probe", "run", Some("Probe.java"))
                    );
                    assert_eq!(java.lines[next - 1].1, 40);
                    *caller.data_mut() += 1;
                    Ok(output)
                },
            )
            .unwrap();
        let mut store = wasmtime::Store::new(&engine, 0);
        let instance = linker.instantiate(&mut store, &module).unwrap();
        let run = instance
            .get_typed_func::<(), i32>(&mut store, "Probe.run")
            .unwrap();
        assert_eq!(run.call(&mut store, ()).unwrap(), 0);
        assert_eq!(*store.data(), 1);
    }

    #[test]
    fn binds_virtual_class_declarations_to_their_linked_implementation() {
        let implementation = branch_class(1);
        let declaration = crate::java::classfile::declaration_stub(&implementation).unwrap();
        let version = JavaVersion::Java8;
        let metadata =
            crate::java::classfile::ClassFile::read(&declaration, version, false).unwrap();
        assert!(metadata.runtime_binding);
        assert_eq!(metadata.methods[0].name, "run");
        assert_eq!(metadata.methods[0].descriptor, "(I)I");
        assert_eq!(
            metadata.methods[0].code.as_ref().unwrap().bytes,
            [0x01, 0xbf]
        );

        let backing = jar("Probe.class", &implementation).into_inner();
        let deployment = class_archive([
            ("WEB-INF/classes/Probe.class", declaration.as_slice()),
            ("WEB-INF/lib/implementation.jar", backing.as_slice()),
        ]);
        let wasm = compile_binary_archive(deployment, version, false, "Probe.run(I)I").unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, wasm).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = wasmtime::Instance::new(&mut store, &module, &[]).unwrap();
        let run = instance
            .get_typed_func::<i32, i32>(&mut store, "Probe.run")
            .unwrap();
        assert_eq!(run.call(&mut store, 42).unwrap(), 1);
        assert_eq!(run.call(&mut store, -1).unwrap(), 2);

        let error = compile_binary_archive(
            jar("Probe.class", &declaration),
            version,
            false,
            "Probe.run(I)I",
        )
        .unwrap_err();
        assert!(format!("{error:#}").contains("requires its linked JavaWC implementation"));
    }

    #[test]
    fn reflection_calls_the_runtime_string_body_and_boxes_its_result() {
        let class = native_reflection_probe();
        let wasm = compile_binary_archive(
            jar("NativeProbe.class", &class),
            JavaVersion::Java8,
            false,
            "NativeProbe.run()I",
        )
        .unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, wasm).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = reflection_test_linker(&module)
            .instantiate(&mut store, &module)
            .unwrap();
        let run = instance
            .get_typed_func::<(), i32>(&mut store, "NativeProbe.run")
            .unwrap();
        assert_eq!(run.call(&mut store, ()).unwrap(), 7);
    }

    #[test]
    fn reflective_append_mutates_and_returns_the_runtime_builder() {
        let mut class = class_with_constants(&[
            b"\x01\0\x05Probe",
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x03run",
            b"\x01\0\x03()I",
            b"\x01\0\x04Code",
            b"\x01\0\x17java/lang/StringBuilder",
            b"\x07\0\x08",
            b"\x01\0\x06<init>",
            b"\x01\0\x03()V",
            b"\x0c\0\x0a\0\x0b",
            b"\x0a\0\x09\0\x0c",
            b"\x01\0\x06append",
            b"\x08\0\x0e",
            b"\x01\0\x0fjava/lang/Class",
            b"\x07\0\x10",
            b"\x01\0\x09getMethod",
            b"\x01\0\x40(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
            b"\x0c\0\x12\0\x13",
            b"\x0a\0\x11\0\x14",
            b"\x01\0\x11java/lang/Integer",
            b"\x07\0\x16",
            b"\x01\0\x04TYPE",
            b"\x01\0\x11Ljava/lang/Class;",
            b"\x0c\0\x18\0\x19",
            b"\x09\0\x17\0\x1a",
            b"\x01\0\x07valueOf",
            b"\x01\0\x16(I)Ljava/lang/Integer;",
            b"\x0c\0\x1c\0\x1d",
            b"\x0a\0\x17\0\x1e",
            b"\x01\0\x18java/lang/reflect/Method",
            b"\x07\0\x20",
            b"\x01\0\x06invoke",
            b"\x01\0\x39(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
            b"\x0c\0\x22\0\x23",
            b"\x0a\0\x21\0\x24",
            b"\x01\0\x06equals",
            b"\x01\0\x15(Ljava/lang/Object;)Z",
            b"\x0c\0\x26\0\x27",
            b"\x0a\0\x04\0\x28",
            b"\x01\0\x06length",
            b"\x0c\0\x2a\0\x06",
            b"\x0a\0\x09\0\x2b",
        ]);
        let code = [
            0xbb, 0, 9, 0x59, 0xb7, 0, 13, 0x4b, // builder = new StringBuilder()
            0x12, 9, 0x12, 15, 0x04, 0xbd, 0, 17, 0x59, 0x03, 0xb2, 0, 27, 0x53, 0xb6, 0,
            21, // StringBuilder.class.getMethod("append", int.class)
            0x2a, 0x04, 0xbd, 0, 4, 0x59, 0x03, 0x10, 42, 0xb8, 0, 31, 0x53, 0xb6, 0,
            37, // result = method.invoke(builder, Integer.valueOf(42))
            0x2a, 0xb6, 0, 41, 0x2a, 0xb6, 0, 44, 0x68, 0xac,
        ]; // return result.equals(builder) * builder.length()
        words(&mut class, &[0x21, 2, 4, 0, 0, 1, 0x09, 5, 6, 1, 7]);
        words(
            &mut class,
            &[0, 12 + code.len() as u16, 6, 1, 0, code.len() as u16],
        );
        class.extend(code);
        words(&mut class, &[0, 0, 0]);

        let wasm = compile_binary_archive(
            jar("Probe.class", &class),
            JavaVersion::Java8,
            false,
            "Probe.run()I",
        )
        .unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, wasm).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = reflection_test_linker(&module)
            .instantiate(&mut store, &module)
            .unwrap();
        let run = instance
            .get_typed_func::<(), i32>(&mut store, "Probe.run")
            .unwrap();
        assert_eq!(run.call(&mut store, ()).unwrap(), 2);
    }

    fn reflection_test_linker(module: &wasmtime::Module) -> wasmtime::Linker<()> {
        // The probes exercise reflective dispatch without calling host services.
        let mut linker = wasmtime::Linker::new(module.engine());
        linker.define_unknown_imports_as_traps(module).unwrap();
        linker
    }

    fn link_unexpected_exit<T: 'static>(linker: &mut wasmtime::Linker<T>) {
        use crate::wasm::archive_runtime::{Import, MODULE};

        linker
            .func_wrap(
                MODULE,
                Import::Exit.name(),
                |_: i32| -> wasmtime::Result<()> { wasmtime::bail!("unexpected process exit") },
            )
            .unwrap();
    }

    fn link_unexpected_stack_capture<T: 'static>(linker: &mut wasmtime::Linker<T>) {
        use crate::wasm::archive_runtime::{Import, MODULE};
        use wasmtime::{ArrayRef, Rooted, StructRef};

        linker
            .func_wrap(
                MODULE,
                Import::CaptureStackTrace.name(),
                |_: Rooted<ArrayRef>,
                 _: Rooted<StructRef>,
                 _: Rooted<StructRef>,
                 _: Rooted<ArrayRef>|
                 -> wasmtime::Result<Rooted<ArrayRef>> {
                    wasmtime::bail!("unexpected stack trace capture")
                },
            )
            .unwrap();
    }

    #[test]
    fn reflection_uses_the_backing_constructor_and_field_storage_of_a_virtual_class() {
        let implementation = member_reflection_probe();
        let declaration = crate::java::classfile::declaration_stub(&implementation).unwrap();
        let backing = jar("Probe.class", &implementation).into_inner();
        let archive = class_archive([
            ("WEB-INF/classes/Probe.class", declaration.as_slice()),
            ("WEB-INF/lib/implementation.jar", backing.as_slice()),
        ]);
        let wasm =
            compile_binary_archive(archive, JavaVersion::Java8, false, "Probe.run()I").unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, wasm).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = wasmtime::Instance::new(&mut store, &module, &[]).unwrap();
        let run = instance
            .get_typed_func::<(), i32>(&mut store, "Probe.run")
            .unwrap();
        assert_eq!(run.call(&mut store, ()).unwrap(), 43);
    }

    fn member_reflection_probe() -> Vec<u8> {
        let mut bytes = class_with_constants(&[
            b"\x01\0\x05Probe",
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x06<init>",
            b"\x01\0\x03()V",
            b"\x0c\0\x05\0\x06",
            b"\x0a\0\x04\0\x07",
            b"\x01\0\x01v",
            b"\x01\0\x01I",
            b"\x0c\0\x09\0\x0a",
            b"\x09\0\x02\0\x0b",
            b"\x01\0\x04Code",
            b"\x01\0\x03run",
            b"\x01\0\x03()I",
            b"\x01\0\x0fjava/lang/Class",
            b"\x07\0\x10",
            b"\x01\0\x0egetConstructor",
            b"\x01\0\x33([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;",
            b"\x0c\0\x12\0\x13",
            b"\x0a\0\x11\0\x14",
            b"\x01\0\x1djava/lang/reflect/Constructor",
            b"\x07\0\x16",
            b"\x01\0\x0bnewInstance",
            b"\x01\0\x27([Ljava/lang/Object;)Ljava/lang/Object;",
            b"\x0c\0\x18\0\x19",
            b"\x0a\0\x17\0\x1a",
            b"\x01\0\x08getField",
            b"\x01\0\x2d(Ljava/lang/String;)Ljava/lang/reflect/Field;",
            b"\x0c\0\x1c\0\x1d",
            b"\x0a\0\x11\0\x1e",
            b"\x08\0\x09",
            b"\x01\0\x17java/lang/reflect/Field",
            b"\x07\0\x21",
            b"\x01\0\x06getInt",
            b"\x01\0\x15(Ljava/lang/Object;)I",
            b"\x0c\0\x23\0\x24",
            b"\x0a\0\x22\0\x25",
            b"\x01\0\x06setInt",
            b"\x01\0\x16(Ljava/lang/Object;I)V",
            b"\x0c\0\x27\0\x28",
            b"\x0a\0\x22\0\x29",
        ]);
        // Public class with one public int field and two methods.
        words(&mut bytes, &[0x21, 2, 4, 0, 1, 1, 9, 10, 0, 2]);
        let constructor = [0x2a, 0xb7, 0, 8, 0x2a, 0x10, 42, 0xb5, 0, 12, 0xb1];
        let run = [
            0x12, 2, 0x01, 0xb6, 0, 21, // Probe.class.getConstructor(null)
            0x01, 0xb6, 0, 27, 0xc0, 0, 2, 0x4b, // (Probe) ctor.newInstance(null)
            0x12, 2, 0x12, 32, 0xb6, 0, 31, 0x4c, // Probe.class.getField("v")
            0x2b, 0x2a, 0x2b, 0x2a, 0xb6, 0, 38, 0x04, 0x60, 0xb6, 0,
            42, // setInt(obj, getInt(obj) + 1)
            0x2a, 0xb4, 0, 12, 0xac, // return obj.v
        ];
        for (flags, name, descriptor, stack, locals, code) in [
            (1, 5, 6, 2, 1, constructor.as_slice()),
            (9, 14, 15, 4, 2, run.as_slice()),
        ] {
            words(
                &mut bytes,
                &[
                    flags,
                    name,
                    descriptor,
                    1,
                    13,
                    0,
                    12 + code.len() as u16,
                    stack,
                    locals,
                    0,
                    code.len() as u16,
                ],
            );
            bytes.extend_from_slice(code);
            words(&mut bytes, &[0, 0]);
        }
        words(&mut bytes, &[0]);
        bytes
    }

    fn native_reflection_probe() -> Vec<u8> {
        let mut bytes = class_with_constants(&[
            b"\x01\0\x0bNativeProbe",
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x03run",
            b"\x01\0\x03()I",
            b"\x01\0\x04Code",
            b"\x01\0\x10java/lang/String",
            b"\x07\0\x08",
            b"\x01\0\x0fjava/lang/Class",
            b"\x07\0\x0a",
            b"\x01\0\x06length",
            b"\x08\0\x0c",
            b"\x01\0\x09getMethod",
            b"\x01\0\x40(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
            b"\x0c\0\x0e\0\x0f",
            b"\x0a\0\x0b\0\x10",
            b"\x01\0\x07reflect",
            b"\x08\0\x12",
            b"\x01\0\x18java/lang/reflect/Method",
            b"\x07\0\x14",
            b"\x01\0\x06invoke",
            b"\x01\0\x39(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
            b"\x0c\0\x16\0\x17",
            b"\x0a\0\x15\0\x18",
            b"\x01\0\x11java/lang/Integer",
            b"\x07\0\x1a",
            b"\x01\0\x08intValue",
            b"\x0c\0\x1c\0\x06",
            b"\x0a\0\x1b\0\x1d",
        ]);
        let code = [
            0x12, 9, 0x12, 13, 0x03, 0xbd, 0, 11, 0xb6, 0,
            17, // String.class.getMethod("length")
            0x12, 19, 0x03, 0xbd, 0, 4, 0xb6, 0, 25, // method.invoke("reflect")
            0xc0, 0, 27, 0xb6, 0, 30, 0xac, // ((Integer) result).intValue()
        ];
        words(&mut bytes, &[0x21, 2, 4, 0, 0, 1, 0x09, 5, 6, 1, 7]);
        words(
            &mut bytes,
            &[0, 12 + code.len() as u16, 3, 0, 0, code.len() as u16],
        );
        bytes.extend_from_slice(&code);
        words(&mut bytes, &[0, 0, 0]);
        bytes
    }

    #[test]
    fn initializes_static_fields_once_per_instance() {
        let bytes = compile_binary_archive(
            jar("State.class", &state_class()),
            JavaVersion::Java8,
            false,
            "State.increment()I",
        )
        .unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, bytes).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        for _ in 0..2 {
            let instance = wasmtime::Instance::new(&mut store, &module, &[]).unwrap();
            let increment = instance
                .get_typed_func::<(), i32>(&mut store, "State.increment")
                .unwrap();
            assert_eq!(increment.call(&mut store, ()).unwrap(), 41);
            assert_eq!(increment.call(&mut store, ()).unwrap(), 42);
        }
    }

    #[test]
    fn constructs_gc_objects_and_rejects_calls_before_initialization() {
        let archive = |initialize| jar("Box.class", &box_class(initialize));
        let bytes =
            compile_binary_archive(archive(true), JavaVersion::Java8, false, "Box.exercise(I)I")
                .unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, bytes).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = wasmtime::Instance::new(&mut store, &module, &[]).unwrap();
        let exercise = instance
            .get_typed_func::<i32, i32>(&mut store, "Box.exercise")
            .unwrap();
        assert_eq!(exercise.call(&mut store, 41).unwrap(), 42);
        let error = compile_binary_archive(
            archive(false),
            JavaVersion::Java8,
            false,
            "Box.exercise(I)I",
        )
        .unwrap_err();
        assert!(format!("{error:#}").contains("Uninitialized"));
    }

    #[test]
    fn catches_checked_integer_division_with_its_message_and_validates_handler_type() {
        let archive = |class| jar("Divide.class", &division_class(class));
        let bytes =
            compile_binary_archive(archive(10), JavaVersion::Java8, false, "Divide.run(I)I")
                .unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, bytes).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = wasmtime::Instance::new(&mut store, &module, &[]).unwrap();
        let run = instance
            .get_typed_func::<i32, i32>(&mut store, "Divide.run")
            .unwrap();
        assert_eq!(run.call(&mut store, 2).unwrap(), 42);
        assert_eq!(run.call(&mut store, 0).unwrap(), 1);
        let error = compile_binary_archive(archive(4), JavaVersion::Java8, false, "Divide.run(I)I")
            .unwrap_err();
        assert!(format!("{error:#}").contains("java/lang/Object is not a Throwable"));
    }

    #[test]
    fn copies_overlapping_primitive_array_ranges() {
        let bytes = compile_binary_archive(
            jar("Copy.class", &copy_class()),
            JavaVersion::Java8,
            false,
            "Copy.run(I)I",
        )
        .unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, bytes).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = wasmtime::Instance::new(&mut store, &module, &[]).unwrap();
        let run = instance
            .get_typed_func::<i32, i32>(&mut store, "Copy.run")
            .unwrap();
        assert_eq!(run.call(&mut store, 41).unwrap(), 41);
        assert_eq!(run.call(&mut store, -1).unwrap(), -1);
    }

    fn copy_class() -> Vec<u8> {
        let mut bytes = vec![0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 52, 0, 14];
        for constant in [
            &b"\x01\0\x04Copy"[..],
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x03run",
            b"\x01\0\x04(I)I",
            b"\x01\0\x04Code",
            b"\x01\0\x10java/lang/System",
            b"\x07\0\x08",
            b"\x01\0\x09arraycopy",
            b"\x01\0\x2a(Ljava/lang/Object;ILjava/lang/Object;II)V",
            b"\x0c\0\x0a\0\x0b",
            b"\x0a\0\x09\0\x0c",
        ] {
            bytes.extend_from_slice(constant);
        }
        let code = [
            0x06, 0xbc, 10, 0x4c, // int[] a = new int[3];
            0x2b, 0x04, 0x1a, 0x4f, // a[1] = argument;
            0x2b, 0x03, 0x2b, 0x04, 0x05, 0xb8, 0, 13, // System.arraycopy(a, 0, a, 1, 2);
            0x2b, 0x05, 0x2e, 0xac, // return a[2];
        ];
        for word in [
            0x21_u16,
            2,
            4,
            0,
            0,
            1, // Class with one method.
            0x09,
            5,
            6,
            1,
            7,
            0,
            12 + code.len() as u16, // Method and Code attribute.
            5,
            2,
            0,
            code.len() as u16, // max_stack, max_locals, code_length.
        ] {
            bytes.extend_from_slice(&word.to_be_bytes());
        }
        bytes.extend_from_slice(&code);
        bytes.extend([0; 6]);
        bytes
    }

    #[test]
    fn invokes_interface_defaults_and_checks_the_runtime_receiver() {
        let archive = |count| {
            let caller = interface_caller(count);
            let interface = default_interface();
            let implementation = interface_implementation();
            class_archive([
                ("Caller.class", caller.as_slice()),
                ("Default.class", interface.as_slice()),
                ("Impl.class", implementation.as_slice()),
            ])
        };
        let bytes = compile_binary_archive(archive(1), JavaVersion::Java8, false, "Caller.run(I)I")
            .unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, bytes).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = wasmtime::Instance::new(&mut store, &module, &[]).unwrap();
        let run = instance
            .get_typed_func::<i32, i32>(&mut store, "Caller.run")
            .unwrap();
        assert_eq!(run.call(&mut store, 1).unwrap(), 42);
        assert_eq!(run.call(&mut store, 0).unwrap(), -1);
        let error = compile_binary_archive(archive(2), JavaVersion::Java8, false, "Caller.run(I)I")
            .unwrap_err();
        assert!(
            format!("{error:#}").contains("invokeinterface count does not match its descriptor")
        );
    }

    #[test]
    fn launches_manifest_main_with_gc_arguments_and_string_literals() {
        use crate::wasm::archive_runtime::{self, Import};
        use wasmtime::{ArrayRef, Caller, Rooted, Val};

        let app = launch_class();
        let manifest = b"Manifest-Version: 1.0\r\nMain-Class: App\r\n\r\n";
        let input = class_archive([
            ("App.class", app.as_slice()),
            ("META-INF/MANIFEST.MF", manifest.as_slice()),
        ]);
        let version = JavaVersion::Java8;
        let archive =
            crate::java::binary_archive::BinaryArchive::open(input, version, false).unwrap();
        let bytes = compile_binary_command(archive, version, false).unwrap();
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, bytes).unwrap();
        let mut linker = wasmtime::Linker::new(&engine);
        let host = archive_runtime::MODULE;
        linker
            .func_wrap(host, Import::ArgumentCount.name(), || 1_i32)
            .unwrap();
        linker
            .func_wrap(host, Import::ArgumentLength.name(), |argument: i32| {
                assert_eq!(argument, 0);
                2_i32
            })
            .unwrap();
        linker
            .func_wrap(
                host,
                Import::ReadArgument.name(),
                |mut caller: Caller<'_, Vec<Vec<u16>>>,
                 index: i32,
                 chars: Rooted<ArrayRef>|
                 -> wasmtime::Result<()> {
                    assert_eq!(index, 0);
                    chars.set(&mut caller, 0, Val::I32(0xd83c))?;
                    chars.set(&mut caller, 1, Val::I32(0xdf38))?;
                    Ok(())
                },
            )
            .unwrap();
        linker
            .func_wrap(
                host,
                Import::PrintText.name(),
                |mut caller: Caller<'_, Vec<Vec<u16>>>,
                 fd: i32,
                 chars: Option<Rooted<ArrayRef>>,
                 mode: i32|
                 -> wasmtime::Result<()> {
                    assert_eq!(fd, 1);
                    assert_eq!(mode, archive_runtime::TEXT_LINE);
                    let units = chars
                        .unwrap()
                        .elems(&mut caller)?
                        .map(|unit| unit.unwrap_i32() as u16)
                        .collect();
                    caller.data_mut().push(units);
                    Ok(())
                },
            )
            .unwrap();
        link_unexpected_exit(&mut linker);
        link_unexpected_stack_capture(&mut linker);
        // The console case should never enter the guest OutputStream path.
        linker.define_unknown_imports_as_traps(&module).unwrap();
        let mut store = wasmtime::Store::new(&engine, Vec::new());
        let instance = linker.instantiate(&mut store, &module).unwrap();
        let start = instance
            .get_typed_func::<(), ()>(&mut store, "_start")
            .unwrap();
        start.call(&mut store, ()).unwrap();
        assert_eq!(
            store.data(),
            &[vec![0xd83c, 0xdf38], vec![b'A' as u16, 0, b'B' as u16]]
        );
    }

    fn launch_class() -> Vec<u8> {
        let mut bytes = class_with_constants(&[
            b"\x01\0\x03App",
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x04main",
            b"\x01\0\x16([Ljava/lang/String;)V",
            b"\x01\0\x04Code",
            b"\x01\0\x10java/lang/System",
            b"\x07\0\x08",
            b"\x01\0\x03out",
            b"\x01\0\x15Ljava/io/PrintStream;",
            b"\x0c\0\x0a\0\x0b",
            b"\x09\0\x09\0\x0c",
            b"\x01\0\x13java/io/PrintStream",
            b"\x07\0\x0e",
            b"\x01\0\x07println",
            b"\x01\0\x15(Ljava/lang/String;)V",
            b"\x0c\0\x10\0\x11",
            b"\x0a\0\x0f\0\x12",
            b"\x01\0\x04A\xc0\x80B",
            b"\x08\0\x14",
        ]);
        let code = [
            0xb2, 0, 13, 0x2a, 0x03, 0x32, 0xb6, 0, 19, // System.out.println(args[0]);
            0xb2, 0, 13, 0x12, 21, 0xb6, 0, 19, // System.out.println("A\0B");
            0xb1,
        ];
        words(&mut bytes, &[0x21, 2, 4, 0, 0, 1, 0x09, 5, 6, 1, 7]);
        words(
            &mut bytes,
            &[0, 12 + code.len() as u16, 3, 1, 0, code.len() as u16],
        );
        bytes.extend_from_slice(&code);
        words(&mut bytes, &[0, 0, 0]);
        bytes
    }

    fn interface_caller(count: u8) -> Vec<u8> {
        let constants: &[&[u8]] = &[
            b"\x01\0\x06Caller",
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x04Impl",
            b"\x07\0\x05",
            b"\x01\0\x06<init>",
            b"\x01\0\x03()V",
            b"\x0c\0\x07\0\x08",
            b"\x0a\0\x06\0\x09", // Impl.<init>
            b"\x0a\0\x04\0\x09", // Object.<init>
            b"\x01\0\x07Default",
            b"\x07\0\x0c",
            b"\x01\0\x04call",
            b"\x01\0\x03()I",
            b"\x0c\0\x0e\0\x0f",
            b"\x0b\0\x0d\0\x10", // Default.call
            b"\x01\0\x03run",
            b"\x01\0\x04(I)I",
            b"\x01\0\x04Code",
            b"\x01\0\x0dStackMapTable",
            b"\x01\0\x26java/lang/IncompatibleClassChangeError",
            b"\x07\0\x16",
        ];
        let mut bytes = class_with_constants(constants);
        let code = [
            0x1a, 0x99, 0, 13, // if (mode == 0) go to 14
            0xbb, 0, 6, 0x59, 0xb7, 0, 10, // new Impl()
            0xa7, 0, 10, // go to 21
            0xbb, 0, 4, 0x59, 0xb7, 0, 11, // new Object()
            0xb9, 0, 17, count, 0, 0xac, // Default.call()
            0x4c, 0x02, 0xac, // catch IncompatibleClassChangeError and return -1
        ];
        words(&mut bytes, &[0x21, 2, 4, 0, 0, 1, 0x09, 18, 19, 1, 20]);
        words(
            &mut bytes,
            &[0, 37 + code.len() as u16, 2, 2, 0, code.len() as u16],
        );
        bytes.extend_from_slice(&code);
        words(&mut bytes, &[1, 21, 26, 27, 23, 1, 21, 0, 11]);
        bytes.extend_from_slice(&[0, 3, 14, 70, 7, 0, 4, 69, 7, 0, 23]);
        words(&mut bytes, &[0]);
        bytes
    }

    fn default_interface() -> Vec<u8> {
        let mut bytes = class_with_constants(&[
            b"\x01\0\x07Default",
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x04call",
            b"\x01\0\x03()I",
            b"\x01\0\x04Code",
        ]);
        words(
            &mut bytes,
            &[0x0601, 2, 4, 0, 0, 1, 1, 5, 6, 1, 7, 0, 15, 1, 1, 0, 3],
        );
        bytes.extend_from_slice(&[0x10, 42, 0xac]);
        words(&mut bytes, &[0, 0, 0]);
        bytes
    }

    fn interface_implementation() -> Vec<u8> {
        let mut bytes = class_with_constants(&[
            b"\x01\0\x04Impl",
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x07Default",
            b"\x07\0\x05",
            b"\x01\0\x06<init>",
            b"\x01\0\x03()V",
            b"\x0c\0\x07\0\x08",
            b"\x0a\0\x04\0\x09",
            b"\x01\0\x04Code",
        ]);
        words(
            &mut bytes,
            &[0x21, 2, 4, 1, 6, 0, 1, 1, 7, 8, 1, 11, 0, 17, 1, 1, 0, 5],
        );
        bytes.extend_from_slice(&[0x2a, 0xb7, 0, 10, 0xb1]);
        words(&mut bytes, &[0, 0, 0]);
        bytes
    }

    fn class_with_constants(constants: &[&[u8]]) -> Vec<u8> {
        let mut bytes = vec![0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 52];
        words(&mut bytes, &[1 + constants.len() as u16]);
        for constant in constants {
            bytes.extend_from_slice(constant);
        }
        bytes
    }

    fn words(bytes: &mut Vec<u8>, words: &[u16]) {
        bytes.extend(words.iter().flat_map(|word| word.to_be_bytes()));
    }

    fn jar(name: &str, class: &[u8]) -> Cursor<Vec<u8>> {
        class_archive([(name, class)])
    }

    fn class_archive<'a>(
        classes: impl IntoIterator<Item = (&'a str, &'a [u8])>,
    ) -> Cursor<Vec<u8>> {
        let mut jar = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, class) in classes {
            jar.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            jar.write_all(class).unwrap();
        }
        jar.finish().unwrap()
    }

    fn division_class(catch_type: u16) -> Vec<u8> {
        let mut bytes = class_with_constants(&[
            b"\x01\0\x06Divide",
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x03run",
            b"\x01\0\x04(I)I",
            b"\x01\0\x04Code",
            b"\x01\0\x0dStackMapTable",
            b"\x01\0\x1djava/lang/ArithmeticException",
            b"\x07\0\x09",
            b"\x01\0\x0agetMessage",
            b"\x01\0\x14()Ljava/lang/String;",
            b"\x0c\0\x0b\0\x0c",
            b"\x0a\0\x0a\0\x0d",
            b"\x01\0\x10java/lang/String",
            b"\x07\0\x0f",
            b"\x01\0\x09/ by zero",
            b"\x08\0\x11",
            b"\x01\0\x06equals",
            b"\x01\0\x15(Ljava/lang/Object;)Z",
            b"\x0c\0\x13\0\x14",
            b"\x0a\0\x10\0\x15",
        ]);
        let code = [
            0x10, 84, 0x1a, 0x6c, 0xac, // return 84 / argument
            0xb6, 0, 14, 0x12, 18, 0xb6, 0, 22,
            0xac, // return caught.getMessage().equals("/ by zero")
        ];
        words(&mut bytes, &[0x21, 2, 4, 0, 0, 1, 0x09, 5, 6, 1, 7]);
        words(
            &mut bytes,
            &[0, 32 + code.len() as u16, 2, 1, 0, code.len() as u16],
        );
        bytes.extend_from_slice(&code);
        for number in [
            1_u16,
            0,
            4,
            5,
            catch_type, // One handler.
            1,
            8,
            0,
            6, // StackMapTable attribute.
            1,
            u16::from_be_bytes([69, 7]),
            10, // Frame at offset five with the caught exception.
            0,  // No class attributes.
        ] {
            bytes.extend_from_slice(&number.to_be_bytes());
        }
        bytes
    }

    fn box_class(initialize: bool) -> Vec<u8> {
        let mut bytes = vec![0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 52, 0, 23];
        for constant in [
            &b"\x01\0\x03Box"[..],
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x06<init>",
            b"\x01\0\x03()V",
            b"\x01\0\x04(I)V",
            b"\x01\0\x03get",
            b"\x01\0\x03()I",
            b"\x01\0\x08exercise",
            b"\x01\0\x04(I)I",
            b"\x01\0\x04Code",
            b"\x01\0\x05value",
            b"\x01\0\x01I",
            b"\x0c\0\x05\0\x06",
            b"\x0a\0\x04\0\x0f", // Object constructor.
            b"\x0c\0\x0d\0\x0e",
            b"\x09\0\x02\0\x11", // Box.value.
            b"\x0c\0\x05\0\x07",
            b"\x0a\0\x02\0\x13", // Box constructor.
            b"\x0c\0\x08\0\x09",
            b"\x0a\0\x02\0\x15", // Box.get.
        ] {
            bytes.extend_from_slice(constant);
        }
        let words = |bytes: &mut Vec<u8>, words: &[u16]| {
            for word in words {
                bytes.extend_from_slice(&word.to_be_bytes());
            }
        };
        words(&mut bytes, &[0x21, 2, 4, 0, 1, 0, 13, 14, 0, 3]);
        let mut entry = vec![0xbb, 0, 2];
        entry.extend(if initialize {
            [0x59, 0x1a, 0xb7, 0, 20]
        } else {
            [0; 5]
        });
        entry.extend([0xb6, 0, 22, 0x04, 0x60, 0xac]);
        for (flags, name, descriptor, stack, locals, code) in [
            (
                0,
                5,
                7,
                2,
                2,
                &[0x2a, 0xb7, 0, 16, 0x2a, 0x1b, 0xb5, 0, 18, 0xb1][..],
            ),
            (0, 8, 9, 1, 1, &[0x2a, 0xb4, 0, 18, 0xac]),
            (0x09, 10, 11, 3, 1, &entry),
        ] {
            words(
                &mut bytes,
                &[
                    flags,
                    name,
                    descriptor,
                    1,
                    12,
                    0,
                    12 + code.len() as u16,
                    stack,
                    locals,
                    0,
                    code.len() as u16,
                ],
            );
            bytes.extend_from_slice(code);
            words(&mut bytes, &[0, 0]);
        }
        words(&mut bytes, &[0]);
        bytes
    }

    fn state_class() -> Vec<u8> {
        let mut bytes = vec![0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 52, 0, 14];
        for constant in [
            &b"\x01\0\x05State"[..],
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x09increment",
            b"\x01\0\x03()I",
            b"\x01\0\x04Code",
            b"\x01\0\x08<clinit>",
            b"\x01\0\x03()V",
            b"\x01\0\x07counter",
            b"\x01\0\x01I",
            b"\x0c\0\x0a\0\x0b",
            b"\x09\0\x02\0\x0c",
        ] {
            bytes.extend_from_slice(constant);
        }
        for number in [
            0x21_u16, 2, 4, 0, 1, // Public class, no interfaces and one field.
            0x0a, 10, 11, 0, 2, // Private static counter and two methods.
        ] {
            bytes.extend_from_slice(&number.to_be_bytes());
        }
        for (flags, name, descriptor, stack, code) in [
            (0x08_u16, 8, 9, 1, &[0x10, 40, 0xb3, 0, 13, 0xb1][..]),
            (
                0x09,
                5,
                6,
                2,
                &[0xb2, 0, 13, 0x04, 0x60, 0x59, 0xb3, 0, 13, 0xac],
            ),
        ] {
            for number in [
                flags,
                name,
                descriptor,
                1,
                7,
                0,
                12 + code.len() as u16,
                stack,
                0,
                0,
                code.len() as u16,
            ] {
                bytes.extend_from_slice(&number.to_be_bytes());
            }
            bytes.extend_from_slice(code);
            bytes.extend_from_slice(&[0; 4]); // Empty handler and Code attribute tables.
        }
        bytes.extend_from_slice(&[0; 2]); // No class attributes.
        bytes
    }

    fn branch_class(merged_type: u8) -> Vec<u8> {
        let mut bytes = vec![0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 52, 0, 9];
        for constant in [
            &b"\x01\0\x05Probe"[..],
            b"\x07\0\x01",
            b"\x01\0\x10java/lang/Object",
            b"\x07\0\x03",
            b"\x01\0\x03run",
            b"\x01\0\x04(I)I",
            b"\x01\0\x04Code",
            b"\x01\0\x0dStackMapTable",
        ] {
            bytes.extend_from_slice(constant);
        }
        for number in [
            0x21_u16, 2, 4, 0, 0, 1, // Public class, no interfaces or fields, one method.
            0x09, 5, 6, 1, 7, 0, 33, // Public static method, Code attribute.
            1, 1, 0, 10, // Stack, locals and instruction length.
        ] {
            bytes.extend_from_slice(&number.to_be_bytes());
        }
        bytes.extend_from_slice(&[0x1a, 0x9e, 0, 7, 0x04, 0xa7, 0, 4, 0x05, 0xac]);
        bytes.extend_from_slice(&[
            0,
            0,
            0,
            1, // No exception handlers, one Code attribute.
            0,
            8,
            0,
            0,
            0,
            5, // StackMapTable.
            0,
            2,
            8,
            64,
            merged_type, // Frames for offsets eight and nine.
            0,
            0, // No class attributes.
        ]);
        bytes
    }
}
