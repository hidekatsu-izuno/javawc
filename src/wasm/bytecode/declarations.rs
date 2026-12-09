//! Java declarations supplied by the Rust runtime.

mod literal;
mod servlet_api;

use std::collections::BTreeMap;

use crate::java::classfile::{
    ABSTRACT, ANNOTATION, AnnotationValue, ENUM, FINAL, FieldRef, INTERFACE, Literal, MethodRef,
    PRIVATE, PROTECTED, PUBLIC, RuntimeAnnotation, STATIC,
};

use super::{
    annotation::{instances::platform_default, presence::platform_annotations},
    boxing::Primitive,
    collections, concurrent, enums,
    exceptions::{self, Builtin},
    link::CONSTRUCTOR,
    reflection::{self, Kind as MemberKind},
    resource,
    sam::Sam,
    servlet, stack_trace, standard, threads,
};

pub(crate) struct PlatformClass {
    pub name: &'static str,
    pub module: &'static str,
    pub application: bool,
    pub access: u16,
    pub parent: Option<&'static str>,
    pub interfaces: Vec<&'static str>,
    pub fields: Vec<PlatformField>,
    pub methods: Vec<(u16, MethodRef)>,
    pub annotations: Vec<RuntimeAnnotation>,
    pub annotation_defaults: BTreeMap<String, AnnotationValue>,
}

pub(crate) struct PlatformField {
    pub access: u16,
    pub reference: FieldRef,
    pub constant: Option<Literal>,
}

pub(super) use literal::Field as LiteralField;

pub(crate) fn platform_method_signature(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static str> {
    if matches!(
        owner,
        "java/lang/Class"
            | "java/lang/Module"
            | "java/lang/Package"
            | "java/lang/reflect/AnnotatedElement"
            | "java/lang/reflect/AnnotatedType"
            | "java/lang/reflect/AccessibleObject"
            | "java/lang/reflect/Executable"
            | "java/lang/reflect/Method"
            | "java/lang/reflect/Constructor"
            | "java/lang/reflect/Field"
            | "java/lang/reflect/Parameter"
            | "java/lang/reflect/RecordComponent"
    ) {
        match (
            matches!(owner, "java/lang/Class" | "java/lang/Package"),
            name,
            descriptor,
        ) {
            (
                true,
                "getAnnotation" | "getDeclaredAnnotation",
                "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;",
            ) => {
                return Some("<A::Ljava/lang/annotation/Annotation;>(Ljava/lang/Class<TA;>;)TA;");
            }
            (
                true,
                "getAnnotationsByType" | "getDeclaredAnnotationsByType",
                "(Ljava/lang/Class;)[Ljava/lang/annotation/Annotation;",
            ) => {
                return Some("<A::Ljava/lang/annotation/Annotation;>(Ljava/lang/Class<TA;>;)[TA;");
            }
            (
                false,
                "getAnnotation" | "getDeclaredAnnotation",
                "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;",
            ) => {
                return Some("<T::Ljava/lang/annotation/Annotation;>(Ljava/lang/Class<TT;>;)TT;");
            }
            (
                false,
                "getAnnotationsByType" | "getDeclaredAnnotationsByType",
                "(Ljava/lang/Class;)[Ljava/lang/annotation/Annotation;",
            ) => {
                return Some("<T::Ljava/lang/annotation/Annotation;>(Ljava/lang/Class<TT;>;)[TT;");
            }
            _ => {}
        }
    }
    match (owner, name, descriptor) {
        ("java/lang/Enum", "compareTo", "(Ljava/lang/Enum;)I") => return Some("(TE;)I"),
        ("java/lang/Class", "getDeclaringClass" | "getEnclosingClass", "()Ljava/lang/Class;") => {
            return Some("()Ljava/lang/Class<*>;");
        }
        ("java/lang/Class", "getEnclosingConstructor", "()Ljava/lang/reflect/Constructor;") => {
            return Some("()Ljava/lang/reflect/Constructor<*>;");
        }
        (
            "java/lang/reflect/TypeVariable",
            "getGenericDeclaration",
            "()Ljava/lang/reflect/GenericDeclaration;",
        ) => return Some("()TD;"),
        (
            "java/lang/reflect/Method" | "java/lang/reflect/Executable" | "java/lang/reflect/Field",
            "getDeclaringClass" | "getReturnType" | "getType",
            "()Ljava/lang/Class;",
        ) => return Some("()Ljava/lang/Class<*>;"),
        ("java/lang/reflect/Constructor", "getDeclaringClass", "()Ljava/lang/Class;") => {
            return Some("()Ljava/lang/Class<TT;>;");
        }
        (
            "java/lang/reflect/Method"
            | "java/lang/reflect/Constructor"
            | "java/lang/reflect/Executable",
            "getParameterTypes",
            "()[Ljava/lang/Class;",
        ) => return Some("()[Ljava/lang/Class<*>;"),
        (
            "java/lang/Class",
            "getMethod" | "getDeclaredMethod",
            "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
        ) => {
            return Some("(Ljava/lang/String;[Ljava/lang/Class<*>;)Ljava/lang/reflect/Method;");
        }
        ("jakarta/servlet/annotation/HandlesTypes", "value", "()[Ljava/lang/Class;") => {
            return Some("()[Ljava/lang/Class<*>;");
        }
        ("java/lang/annotation/Repeatable", "value", "()Ljava/lang/Class;") => {
            return Some("()Ljava/lang/Class<+Ljava/lang/annotation/Annotation;>;");
        }
        _ => {}
    }
    servlet_api::method(owner, name, descriptor)?.signature
}

pub(crate) fn platform_method_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> &'static [&'static str] {
    const IO: &[&str] = &["java/io/IOException"];
    const INTERRUPTED: &[&str] = &["java/lang/InterruptedException"];
    if let Some(method) = servlet_api::method(owner, name, descriptor) {
        return &method.exceptions;
    }
    match (owner, name, descriptor) {
        (
            "java/lang/Class",
            "getMethod" | "getDeclaredMethod",
            "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
        )
        | (
            "java/lang/Class",
            "getConstructor" | "getDeclaredConstructor",
            "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;",
        ) => &["java/lang/NoSuchMethodException"],
        (
            "java/lang/reflect/Method",
            "invoke",
            "(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
        ) => &[
            "java/lang/IllegalAccessException",
            "java/lang/reflect/InvocationTargetException",
        ],
        (
            "java/lang/reflect/Constructor",
            "newInstance",
            "([Ljava/lang/Object;)Ljava/lang/Object;",
        ) => &[
            "java/lang/InstantiationException",
            "java/lang/IllegalAccessException",
            "java/lang/reflect/InvocationTargetException",
        ],
        (
            "java/lang/Class",
            "getField" | "getDeclaredField",
            "(Ljava/lang/String;)Ljava/lang/reflect/Field;",
        ) => &["java/lang/NoSuchFieldException"],
        ("java/lang/reflect/Field", name, descriptor)
            if descriptor.starts_with("(Ljava/lang/Object;")
                && (name.starts_with("get") || name.starts_with("set")) =>
        {
            &["java/lang/IllegalAccessException"]
        }
        ("java/lang/AutoCloseable", "close", "()V") => &["java/lang/Exception"],
        ("java/io/Closeable", "close", "()V")
        | ("java/io/Flushable", "flush", "()V")
        | ("java/io/ByteArrayInputStream" | "java/io/ByteArrayOutputStream", "close", "()V") => IO,
        (
            "java/io/InputStream" | "java/io/FileInputStream" | "java/io/BufferedInputStream",
            name,
            _,
        ) if matches!(
            name,
            "read"
                | "readAllBytes"
                | "readNBytes"
                | "skip"
                | "skipNBytes"
                | "available"
                | "reset"
                | "transferTo"
                | "close"
        ) =>
        {
            IO
        }
        (
            "java/io/OutputStream" | "java/io/FileOutputStream" | "java/io/BufferedOutputStream",
            "write" | "flush" | "close",
            _,
        ) => IO,
        (
            "java/io/Reader" | "java/io/BufferedReader" | "java/io/InputStreamReader",
            "read" | "readLine" | "skip" | "ready" | "reset" | "mark" | "transferTo" | "close",
            _,
        ) => IO,
        (
            "java/io/Writer" | "java/io/BufferedWriter" | "java/io/OutputStreamWriter",
            "write" | "append" | "newLine" | "flush" | "close",
            _,
        ) => IO,
        ("java/io/FileInputStream" | "java/io/FileOutputStream", "<init>", signature)
            if !signature.starts_with("(Ljava/io/FileDescriptor;") =>
        {
            &["java/io/FileNotFoundException"]
        }
        ("java/net/http/HttpClient", "send", _) => {
            &["java/io/IOException", "java/lang/InterruptedException"]
        }
        (
            "java/net/http/HttpRequest$BodyPublishers",
            "ofFile",
            "(Ljava/nio/file/Path;)Ljava/net/http/HttpRequest$BodyPublisher;",
        ) => &["java/io/FileNotFoundException"],
        ("java/lang/Object", "wait", _) | ("java/lang/Thread", "sleep" | "join", _) => INTERRUPTED,
        _ => &[],
    }
}

pub(super) fn application_class(builtin: Builtin) -> bool {
    builtin.name().starts_with("jakarta/servlet/")
}

pub(crate) fn platform_classes(release: u16) -> impl Iterator<Item = PlatformClass> {
    Builtin::all().filter_map(move |builtin| {
        let module = platform_module(builtin, release)?;
        Some(declaration(builtin, module, release))
    })
}

pub(crate) fn platform_class_names(
    release: u16,
    module: &str,
) -> impl Iterator<Item = &'static str> {
    Builtin::all()
        .filter(move |&builtin| platform_module(builtin, release) == Some(module))
        .map(Builtin::name)
}

pub(crate) fn platform_class(release: u16, module: &str, name: &str) -> Option<PlatformClass> {
    let builtin = Builtin::all().find(|builtin| builtin.name() == name)?;
    let owner = platform_module(builtin, release).filter(|&owner| owner == module)?;
    Some(declaration(builtin, owner, release))
}

fn platform_module(builtin: Builtin, release: u16) -> Option<&'static str> {
    if builtin.since() > release {
        return None;
    }
    if application_class(builtin) {
        return Some("");
    }
    let name = builtin.name();
    if release == 8 {
        let standard = [
            "java/",
            "javax/",
            "org/ietf/jgss/",
            "org/w3c/dom/",
            "org/xml/sax/",
        ];
        return standard
            .iter()
            .any(|prefix| name.starts_with(prefix))
            .then_some("");
    }
    super::platform::module_of(release, super::classes::package(name)).map(|module| module.name)
}

fn declaration(builtin: Builtin, module: &'static str, release: u16) -> PlatformClass {
    let name = builtin.name();
    let application = application_class(builtin);
    let access = access(builtin, release);
    let parent = (access & INTERFACE == 0)
        .then(|| builtin.parent().map(Builtin::name))
        .flatten();
    let mut methods = members(builtin, MemberKind::Constructor, release);
    methods.extend(members(builtin, MemberKind::Method, release));
    methods
        .sort_unstable_by(|a, b| (&a.1.name, &a.1.descriptor).cmp(&(&b.1.name, &b.1.descriptor)));
    methods.dedup_by(|a, b| a.1 == b.1);
    let annotations = match builtin {
        Builtin::Annotation(class) => platform_annotations(class, release).unwrap_or_default(),
        _ => Vec::new(),
    };
    let annotation_defaults = if access & ANNOTATION != 0 {
        methods
            .iter()
            .filter_map(|(_, method)| {
                platform_default(builtin, &method.name).map(|value| (method.name.clone(), value))
            })
            .collect()
    } else {
        BTreeMap::new()
    };
    PlatformClass {
        name,
        module,
        application,
        access,
        parent,
        interfaces: interfaces(builtin, release)
            .into_iter()
            .map(Builtin::name)
            .collect(),
        fields: members(builtin, MemberKind::Field, release)
            .into_iter()
            .map(|(access, reference)| {
                let constant = literal::compile_time(name, release)
                    .iter()
                    .find(|field| {
                        reference.name == field.name && reference.descriptor == field.descriptor
                    })
                    .map(|field| field.value.clone());
                PlatformField {
                    access,
                    reference,
                    constant,
                }
            })
            .collect(),
        methods,
        annotations,
        annotation_defaults,
    }
}

pub(super) fn access(builtin: Builtin, release: u16) -> u16 {
    if let Builtin::Compiler(class) = builtin {
        return class.access()
            | if class == super::compiler::Class::Modifier && release < 17 {
                FINAL
            } else {
                0
            };
    }
    if let Builtin::Annotation(class) = builtin {
        return class.access();
    }
    if builtin == Builtin::ReflectArray {
        return PUBLIC | FINAL;
    }
    if let Builtin::Reference(class) = builtin {
        return class.access();
    }
    if let Builtin::Calendar(class) = builtin {
        return class.access();
    }
    if let Builtin::Text(class) = builtin {
        return class.access();
    }
    if let Builtin::Formatter(class) = builtin {
        return class.access();
    }
    if let Builtin::Writer(class) = builtin {
        return class.access();
    }
    if let Builtin::Concurrent(class) = builtin {
        return class.access();
    }
    if let Builtin::Collections(class) = builtin {
        return class.access();
    }
    if let Builtin::Streams(class) = builtin {
        return class.access();
    }
    if let Builtin::Services(class) = builtin {
        return class.access();
    }
    if let Builtin::Http(class) = builtin {
        return class.access();
    }
    if let Builtin::Servlet(class) = builtin {
        return class.access();
    }
    if let Builtin::Nio(class) = builtin {
        return class.access();
    }
    if let Builtin::NioPath(class) = builtin {
        return class.access();
    }
    if let Builtin::CommandLine(class) = builtin {
        return class.access();
    }
    if let Builtin::Crypto(class) = builtin {
        return class.access();
    }
    if let Builtin::Document(class) = builtin {
        return class.access();
    }
    if builtin.is_interface() {
        return PUBLIC | ABSTRACT | INTERFACE;
    }
    match builtin {
        Builtin::AbstractStringBuilder => return ABSTRACT,
        Builtin::DecodedInput => return FINAL,
        Builtin::Language(super::language::Class::KeyComparator) => return FINAL,
        Builtin::Language(super::language::Class::ArchiveModuleReader) => return FINAL,
        Builtin::Language(
            super::language::Class::ModuleDirective(_) | super::language::Class::ModuleVersion,
        ) => {
            return PUBLIC | STATIC | FINAL;
        }
        Builtin::Language(super::language::Class::ModuleModifier(_)) => {
            return PUBLIC | STATIC | FINAL | ENUM;
        }
        Builtin::Language(super::language::Class::Access(_)) => return PUBLIC | FINAL | ENUM,
        Builtin::String
        | Builtin::StackTraceElement
        | Builtin::StringBuilder
        | Builtin::StringBuffer
        | Builtin::StringJoiner
        | Builtin::System
        | Builtin::StandardIo
        | Builtin::Class
        | Builtin::Url
        | Builtin::Method
        | Builtin::MatchException
        | Builtin::ReflectConstructor
        | Builtin::ReflectParameter
        | Builtin::Field
        | Builtin::RecordComponent
        | Builtin::Wrapper(_)
        | Builtin::Language(
            super::language::Class::AccessController
            | super::language::Class::Math
            | super::language::Class::StrictMath
            | super::language::Class::Package
            | super::language::Class::Module
            | super::language::Class::ModuleLayer
            | super::language::Class::Configuration
            | super::language::Class::ResolvedModule
            | super::language::Class::ModuleReferenceImpl
            | super::language::Class::ModuleDescriptor
            | super::language::Class::RuntimeVersion,
        )
        | Builtin::ArchiveClassLoader
        | Builtin::ArchiveInputStream => return PUBLIC | FINAL,
        Builtin::OutputStream
        | Builtin::InputStream
        | Builtin::UrlConnection
        | Builtin::ClassLoader
        | Builtin::Number
        | Builtin::Executable
        | Builtin::VirtualMachineError
        | Builtin::Record
        | Builtin::Language(super::language::Class::ModuleReference)
        | Builtin::Enum => {
            return PUBLIC | ABSTRACT;
        }
        _ => {}
    }
    PUBLIC
}

pub(super) fn interfaces(builtin: Builtin, release: u16) -> Vec<Builtin> {
    use super::language::Class::CharSequence;
    match builtin {
        Builtin::Language(super::language::Class::ModuleReader) => {
            vec![Builtin::Closeable]
        }
        Builtin::Language(super::language::Class::ArchiveModuleReader) => {
            vec![Builtin::Language(super::language::Class::ModuleReader)]
        }
        Builtin::Language(
            super::language::Class::ModuleDescriptor
            | super::language::Class::ModuleDirective(_)
            | super::language::Class::ModuleVersion,
        ) => {
            vec![Builtin::Sam(super::sam::COMPARABLE)]
        }
        Builtin::Annotation(class) => class.interfaces().into_iter().collect(),
        Builtin::Generic(class) => class.interfaces(),
        Builtin::Class => vec![
            Builtin::Serializable,
            Builtin::Annotation(super::annotation::Class::GenericDeclaration),
            Builtin::Generic(super::reflection::generic::types::Class::Type),
        ],
        Builtin::ReflectParameter
        | Builtin::AccessibleObject
        | Builtin::RecordComponent
        | Builtin::Language(super::language::Class::Package | super::language::Class::Module) => {
            vec![Builtin::Annotation(
                super::annotation::Class::AnnotatedElement,
            )]
        }
        Builtin::Executable => vec![Builtin::Annotation(
            super::annotation::Class::GenericDeclaration,
        )],
        Builtin::Collections(class) => class.interfaces(release).to_vec(),
        Builtin::Streams(class) => class.interfaces(),
        Builtin::Nio(super::nio::Class::CharBuffer) => vec![
            Builtin::Language(CharSequence),
            Builtin::Sam(super::sam::COMPARABLE),
            Builtin::Writer(super::writers::Class::Appendable),
            Builtin::Nio(super::nio::Class::Readable),
        ],
        Builtin::PrintStream => {
            vec![Builtin::Writer(super::writers::Class::Appendable)]
        }
        Builtin::Services(class) => vec![class.interface()],
        Builtin::NioPath(class) => class.interfaces().to_vec(),
        Builtin::File => vec![Builtin::Serializable, Builtin::Sam(super::sam::COMPARABLE)],
        Builtin::String => vec![
            Builtin::Serializable,
            Builtin::Language(CharSequence),
            Builtin::Sam(super::sam::COMPARABLE),
        ],
        Builtin::SecurityDomain(super::security_domain::Class::CodeSource) => {
            vec![Builtin::Serializable]
        }
        Builtin::Date | Builtin::Calendar(super::calendar::Class::Calendar) => vec![
            Builtin::Cloneable,
            Builtin::Serializable,
            Builtin::Sam(super::sam::COMPARABLE),
        ],
        Builtin::AbstractStringBuilder => vec![
            Builtin::Language(CharSequence),
            Builtin::Writer(super::writers::Class::Appendable),
        ],
        Builtin::Formatter(super::formatter::Class::Formatter) => {
            vec![Builtin::Closeable, Builtin::Flushable]
        }
        Builtin::Text(super::text::Class::Format) => {
            vec![Builtin::Serializable, Builtin::Cloneable]
        }
        Builtin::Text(super::text::Class::Collator) => {
            let comparator = super::sam::Sam::by_name("java/util/Comparator").unwrap();
            vec![Builtin::Cloneable, Builtin::Sam(comparator)]
        }
        Builtin::Text(super::text::Class::CollationKey) => {
            vec![Builtin::Sam(super::sam::COMPARABLE)]
        }
        Builtin::Text(super::text::Class::CharacterAttribute) => {
            vec![Builtin::Serializable]
        }
        Builtin::Text(
            super::text::Class::BreakIterator | super::text::Class::CharacterIterator,
        ) => {
            vec![Builtin::Cloneable]
        }
        Builtin::Text(super::text::Class::StringCharacterIterator) => {
            vec![Builtin::Text(super::text::Class::CharacterIterator)]
        }
        Builtin::Text(
            super::text::Class::RegexMatcher | super::text::Class::ImmutableMatchResult,
        ) => {
            vec![Builtin::Text(super::text::Class::MatchResult)]
        }
        Builtin::Text(super::text::Class::RegexPattern) => {
            vec![Builtin::Serializable]
        }
        Builtin::Throwable
        | Builtin::LoggingLevel
        | Builtin::StackTraceElement
        | Builtin::StringBuilder
        | Builtin::StringBuffer
        | Builtin::Url
        | Builtin::Number => {
            vec![Builtin::Serializable]
        }
        Builtin::Enum
        | Builtin::Wrapper(super::boxing::Primitive::Boolean | super::boxing::Primitive::Char) => {
            vec![Builtin::Serializable, Builtin::Sam(super::sam::COMPARABLE)]
        }
        Builtin::Wrapper(primitive) if primitive.number() => {
            vec![Builtin::Sam(super::sam::COMPARABLE)]
        }
        Builtin::Thread => vec![Builtin::Sam(super::sam::RUNNABLE)],
        Builtin::Compiler(class) => class.interfaces().to_vec(),
        Builtin::Language(super::language::Class::KeyComparator) => {
            vec![Builtin::Sam(super::sam::COMPARATOR), Builtin::Serializable]
        }
        Builtin::InputStream => vec![Builtin::Closeable],
        Builtin::OutputStream => vec![Builtin::Closeable, Builtin::Flushable],
        Builtin::Closeable => vec![Builtin::AutoCloseable],
        Builtin::Sam(sam) => sam
            .parent
            .and_then(Sam::by_name)
            .map(Builtin::Sam)
            .into_iter()
            .collect(),
        Builtin::Http(class) => class.interfaces(release).to_vec(),
        Builtin::Servlet(class) => class.interfaces().to_vec(),
        Builtin::Crypto(class) => class.interfaces().to_vec(),
        Builtin::Document(class) => class.interfaces().to_vec(),
        Builtin::Writer(class) => class.interfaces().to_vec(),
        Builtin::Concurrent(class) => class.interfaces().to_vec(),
        _ => Vec::new(),
    }
}

pub(super) fn members(builtin: Builtin, kind: MemberKind, release: u16) -> Vec<(u16, MethodRef)> {
    if kind == MemberKind::Field {
        let compiler_fields = match builtin {
            Builtin::Compiler(class) => class.instance_fields(),
            _ => &[],
        };
        let compiler_fields = compiler_fields
            .iter()
            .map(|&(_, access, name, descriptor)| {
                (
                    access,
                    FieldRef {
                        class: builtin.name().into(),
                        name: name.into(),
                        descriptor: descriptor.into(),
                    },
                )
            });
        let enum_flag = if enums::constants(builtin, release).is_some() {
            ENUM
        } else {
            0
        };
        let object_fields = object_constants(builtin, release)
            .into_iter()
            .flatten()
            .map(|&name| {
                (
                    object_constant_access(builtin) | enum_flag,
                    FieldRef {
                        class: builtin.name().into(),
                        name: name.into(),
                        descriptor: enums::descriptor(object_constant_declared_type(builtin, name)),
                    },
                )
            });
        let declared: &[(u16, &str, &str)] = match builtin {
            Builtin::System => &[
                (PUBLIC | STATIC | FINAL, "in", "Ljava/io/InputStream;"),
                (PUBLIC | STATIC | FINAL, "out", "Ljava/io/PrintStream;"),
                (PUBLIC | STATIC | FINAL, "err", "Ljava/io/PrintStream;"),
            ],
            Builtin::Wrapper(_) => &[(PUBLIC | STATIC | FINAL, "TYPE", "Ljava/lang/Class;")],
            Builtin::Collections(collections::Class::AbstractList) => &[(
                PROTECTED | crate::java::classfile::TRANSIENT,
                "modCount",
                "I",
            )],
            Builtin::MissingResourceException => &[
                (PRIVATE, "className", "Ljava/lang/String;"),
                (PRIVATE, "key", "Ljava/lang/String;"),
            ],
            Builtin::FilterOutputStream => &[(PROTECTED, "out", "Ljava/io/OutputStream;")],
            Builtin::FilterInputStream => &[(
                PROTECTED | crate::java::classfile::VOLATILE,
                "in",
                "Ljava/io/InputStream;",
            )],
            Builtin::DigestInputStream => &[(PROTECTED, "digest", "Ljava/security/MessageDigest;")],
            Builtin::Collections(collections::Class::ResourceBundle) => {
                &[(PROTECTED, "parent", "Ljava/util/ResourceBundle;")]
            }
            Builtin::Collections(collections::Class::Vector) => &[
                (PROTECTED, "elementData", "[Ljava/lang/Object;"),
                (PROTECTED, "elementCount", "I"),
                (PROTECTED, "capacityIncrement", "I"),
            ],
            Builtin::Document(super::documents::Class::DomException) => &[(PUBLIC, "code", "S")],
            Builtin::CommandLine(super::command_line::Class::UnmatchedQuote) => {
                &[(PUBLIC | FINAL, "variableName", "Ljava/lang/String;")]
            }
            _ => &[],
        };
        let literals = literal_fields(builtin, release).map(|field| {
            (
                field.access,
                FieldRef {
                    class: builtin.name().into(),
                    name: field.name.into(),
                    descriptor: field.descriptor.into(),
                },
            )
        });
        return declared
            .iter()
            .map(|&(access, name, descriptor)| {
                (
                    access,
                    FieldRef {
                        class: builtin.name().into(),
                        name: name.into(),
                        descriptor: descriptor.into(),
                    },
                )
            })
            .chain(compiler_fields)
            .chain(object_fields)
            .chain(literals)
            .collect();
    }
    if kind == MemberKind::Constructor {
        let throwable: Vec<_> = exceptions::ThrowableMethod::constructors(builtin)
            .map(str::to_owned)
            .collect();
        let descriptors: Vec<String> = match builtin {
            Builtin::Compiler(class) => super::compiler::Method::operation_signatures(class)
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::CommandLine(class) => super::command_line::Method::operation_signatures(class)
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::Formatter(class) if class == super::formatter::Class::Formatter => {
                super::formatter::Method::operation_signatures(class)
                    .filter(|&(name, _)| name == CONSTRUCTOR)
                    .map(|(_, descriptor)| descriptor.into())
                    .collect()
            }
            Builtin::PrintStream => super::print_stream::Method::signatures()
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::StandardIo => super::standard_io::Method::signatures()
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::IoException(class) => exceptions::io::Method::signatures(class)
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            _ if !throwable.is_empty() => throwable,
            Builtin::Object | Builtin::Record => vec!["()V".into()],
            Builtin::Enum => vec!["(Ljava/lang/String;I)V".into()],
            Builtin::File => super::filesystem::Method::signatures()
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::NioPath(class) => super::filesystem::path::Method::signatures(class)
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::ClassLoader => resource::LoaderMethod::signatures(builtin)
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::Writer(class) => super::writers::Method::operation_signatures(class)
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::StackTraceElement => stack_trace::Element::signatures()
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::LoggingLevel => super::logging::Method::signatures()
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::Reference(class) => super::references::Method::signatures(class)
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::SecurityDomain(class) => {
                super::security_domain::Method::operation_signatures(class)
                    .filter(|&(name, _)| name == CONSTRUCTOR)
                    .map(|(_, descriptor)| descriptor.into())
                    .collect()
            }
            Builtin::Text(class) => super::text::Method::signatures(class)
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::Collections(class) => collections::Method::signatures(class)
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::Concurrent(class) => concurrent::Method::operation_signatures(class)
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::String => standard::StringMethod::signatures()
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::StringBuilder => super::builder::Method::signatures()
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::StringBuffer => super::builder::Method::buffer_signatures()
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::StringJoiner => super::joiner::Method::signatures()
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::Calendar(class) => super::calendar::Method::signatures(class)
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::Thread => threads::Method::signatures()
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::Date => super::date::Method::signatures()
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::FilterInputStream | Builtin::DigestInputStream => {
                resource::filter::Method::signatures(builtin)
                    .filter(|&(name, _)| name == CONSTRUCTOR)
                    .map(|(_, descriptor)| descriptor.into())
                    .collect()
            }
            Builtin::ByteArrayInputStream => resource::StreamMethod::BYTE_ARRAY_CONSTRUCTORS
                .iter()
                .map(|&(descriptor, _)| descriptor.into())
                .collect(),
            Builtin::BufferedInputStream => resource::buffered::Method::signatures()
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::Document(class) => super::documents::Method::signatures(class)
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::Crypto(class) => super::crypto::Method::signatures(class)
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::Servlet(class) => servlet::Method::signatures(class)
                .filter(|&(name, _)| name == CONSTRUCTOR)
                .map(|(_, descriptor)| descriptor.into())
                .collect(),
            Builtin::Wrapper(primitive) if primitive.value().is_some() => {
                vec![format!("({})V", primitive.descriptor())]
            }
            _ => return Vec::new(),
        };
        return descriptors
            .into_iter()
            .filter_map(|descriptor| {
                let method = builtin.method(CONSTRUCTOR, &descriptor)?;
                if method.since() > release {
                    return None;
                }
                Some((
                    method.access(release),
                    MethodRef {
                        class: builtin.name().into(),
                        name: CONSTRUCTOR.into(),
                        descriptor,
                    },
                ))
            })
            .collect();
    }
    reflection::builtin_signatures(builtin)
        .into_iter()
        .filter_map(|(name, descriptor)| {
            let method = builtin.method(&name, &descriptor)?;
            (method.since() <= release).then(|| {
                (
                    method.access(release),
                    MethodRef {
                        class: builtin.name().into(),
                        name,
                        descriptor,
                    },
                )
            })
        })
        .collect()
}

pub(super) fn literal_fields(
    builtin: Builtin,
    release: u16,
) -> impl Iterator<Item = &'static LiteralField> {
    literal::compile_time(builtin.name(), release)
        .iter()
        .chain(literal::runtime(builtin))
}

pub(super) fn object_constants(builtin: Builtin, release: u16) -> Option<&'static [&'static str]> {
    match builtin {
        Builtin::Wrapper(Primitive::Boolean) => Some(&["FALSE", "TRUE"]),
        Builtin::LoggingLevel => Some(super::logging::CONSTANTS),
        Builtin::Text(super::text::Class::MessageField) => Some(&["ARGUMENT"]),
        Builtin::Collections(collections::Class::Locale) => Some(collections::locale::CONSTANTS),
        Builtin::Collections(class) => collections::empty::constants(class),
        Builtin::Nio(super::nio::Class::ByteOrder) => Some(super::nio::BYTE_ORDERS),
        Builtin::Document(super::documents::Class::Value) => Some(super::documents::JSON_CONSTANTS),
        Builtin::Document(super::documents::Class::StandardCharsets) => {
            Some(super::documents::streams::CHARSETS)
        }
        Builtin::Crypto(super::crypto::Class::MgfParameterSpec) => {
            let count = if release >= 17 {
                11
            } else if release >= 11 {
                7
            } else {
                5
            };
            Some(&super::crypto::MGF_CONSTANTS[..count])
        }
        Builtin::Crypto(super::crypto::Class::PssParameterSpec) => Some(&["DEFAULT"]),
        Builtin::Crypto(super::crypto::Class::BigInteger) => Some(if release >= 11 {
            &["ZERO", "ONE", "TWO", "TEN"][..]
        } else {
            &["ZERO", "ONE", "TEN"][..]
        }),
        Builtin::Crypto(super::crypto::Class::XmlSelectorPurpose) => {
            Some(&["SIGN", "VERIFY", "ENCRYPT", "DECRYPT"])
        }
        Builtin::Crypto(super::crypto::Class::NamedParameterSpec) if release >= 17 => {
            Some(&["X25519", "X448", "ED25519", "ED448"])
        }
        Builtin::Crypto(super::crypto::Class::NamedParameterSpec) if release >= 11 => {
            Some(&["X25519", "X448"])
        }
        _ => enums::constants(builtin, release),
    }
}

fn object_constant_type(builtin: Builtin, name: &str) -> Builtin {
    match builtin {
        Builtin::Document(super::documents::Class::StandardCharsets) => {
            Builtin::Document(super::documents::Class::Charset)
        }
        Builtin::Document(super::documents::Class::Value) => {
            Builtin::Document(super::documents::json_constant_type(name))
        }
        _ => builtin,
    }
}

pub(super) fn object_constant_declared_type(builtin: Builtin, name: &str) -> Builtin {
    if let Builtin::Collections(class) = builtin
        && let Some((declaration, _)) = collections::empty::constant_types(class, name)
    {
        return Builtin::Collections(declaration);
    }
    object_constant_type(builtin, name)
}

pub(super) fn object_constant_access(builtin: Builtin) -> u16 {
    use collections::Class::{EmptyEnumeration, EmptyIterator, EmptyListIterator};
    STATIC
        | FINAL
        | if matches!(
            builtin,
            Builtin::Collections(EmptyIterator | EmptyListIterator | EmptyEnumeration)
        ) {
            0
        } else {
            PUBLIC
        }
}
