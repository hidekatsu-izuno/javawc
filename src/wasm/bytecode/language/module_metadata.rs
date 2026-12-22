//! Metadata for the modules selected when linking an archive.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::wasm::archive_runtime::Import;
use crate::{
    java::{
        classfile::{BRIDGE, FINAL, MethodRef, STATIC, SYNTHETIC},
        module_descriptor::DirectiveKind,
    },
    wasm::bytecode::{
        Body, Signature, Value, collections, concat,
        documents::{field, nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        http,
        link::{Linker, NULL_REF},
    },
};

use super::{
    Class,
    layer::{cached, factory, set_of},
};

const NAME: u32 = 0;
const ID: u32 = 1;
const FLAGS: u32 = 2;
const PACKAGES: u32 = 3;
const USES: u32 = 4;
const PARSED: u32 = 5;
const RAW_VERSION: u32 = 6;
const MAIN_CLASS: u32 = 7;
const FIRST_DIRECTIVE: u32 = 8;
const AUTOMATIC: i32 = 1;
const OPEN: i32 = 2;

pub(in crate::wasm::bytecode) const DESCRIPTOR_FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    ValType::Ref(RefType::EXTERNREF),
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
];

mod builder;
mod directives;
pub(super) mod parsed;
mod version;
pub(in crate::wasm::bytecode) use directives::{
    DIRECTIVE_FIELDS, DirectiveMethod, ModifierClass, directive_class_name,
};
pub(in crate::wasm::bytecode) use version::VersionMethod;

pub(super) fn directive_method(
    class: Class,
    name: &str,
    descriptor: &str,
) -> Option<DirectiveMethod> {
    DirectiveMethod::operation(class, name, descriptor)
        .or_else(|| builder::Op::operation(class, name, descriptor).map(DirectiveMethod::Builder))
}

pub(super) fn directive_signatures(
    class: Class,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    DirectiveMethod::operation_signatures(class).chain(builder::Op::operation_signatures(class))
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Kind {
    Descriptor,
    Reference,
}

impl Kind {
    pub fn implementation(self) -> Builtin {
        Builtin::Language(match self {
            Self::Descriptor => Class::ModuleDescriptor,
            Self::Reference => Class::ModuleReferenceImpl,
        })
    }

    pub fn fields<R: Read + Seek>(
        self,
        module: &str,
        linker: &mut Linker<R>,
    ) -> Result<Vec<W<'static>>> {
        Ok(match self {
            Self::Descriptor => {
                let descriptor = linker
                    .classes
                    .module_descriptor(module)
                    .expect("resolved module");
                let flags = i32::from(descriptor.automatic) * AUTOMATIC
                    | i32::from(descriptor.open) * OPEN
                    | i32::from(descriptor.file.flags);
                let version = descriptor.file.version.clone();
                let main_class = descriptor
                    .file
                    .main_class
                    .as_ref()
                    .map(|name| name.replace('/', "."));
                vec![
                    W::Call(concat::word(module, linker)),
                    W::I32Const(linker.classes.module_id(module)),
                    W::I32Const(flags),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(HeapType::EXTERN),
                    version.as_deref().map_or(W::RefNull(NULL_REF), |text| {
                        W::Call(concat::word(text, linker))
                    }),
                    main_class.as_deref().map_or(W::RefNull(NULL_REF), |text| {
                        W::Call(concat::word(text, linker))
                    }),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                ]
            }
            Self::Reference => {
                let descriptor = linker.module_metadata_for(Self::Descriptor, module);
                let location = linker.classes.resolved_module_location(module);
                let uri = factory(
                    Builtin::Http(http::Class::Uri),
                    "create",
                    "(Ljava/lang/String;)Ljava/net/URI;",
                    linker,
                )?;
                vec![
                    W::Call(descriptor),
                    W::Call(concat::word(&location, linker)),
                    W::Call(uri),
                    W::I32Const(linker.classes.module_id(module)),
                    W::RefNull(HeapType::EXTERN),
                ]
            }
        })
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    OfModule,
    ModulePackages,
    Descriptor,
    Location,
    Name,
    Automatic,
    Open,
    Packages,
    Uses,
    Directives(DirectiveKind),
    Modifiers,
    AccessFlags,
    RawVersion,
    Version,
    MainClass,
    Read { buffer: bool, supplier: bool },
    Compare,
    CompareBridge,
}

impl Method {
    pub fn flags(self) -> u16 {
        match self {
            Self::Descriptor | Self::Location => FINAL,
            Self::Read { .. } => STATIC,
            Self::CompareBridge => BRIDGE | SYNTHETIC,
            _ => 0,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        nonnull(0, linker, code);
        match self {
            Self::Read { buffer, supplier } => {
                return parsed::read(buffer, supplier, linker, code);
            }
            Self::OfModule => {
                field(class, super::module::RESOLVED, 0, code);
                code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                field(class, super::module::RESOLVED, 0, code);
                // Child configurations retain the finder reference. Its
                // descriptor accessor is final, even for application-defined
                // subclasses that are absent from a runtime-linked image.
                let resolved = linker.classes.load_builtin(Builtin::Language(Class::ResolvedModule));
                let reference = linker.classes.load_builtin(Builtin::Language(Class::ModuleReference));
                code.extend([
                    W::RefCastNonNull(HeapType::Concrete(resolved)),
                    W::StructGet {
                        struct_type_index: resolved,
                        field_index: super::configuration::REFERENCE,
                    },
                    W::RefCastNonNull(HeapType::Concrete(reference)),
                    W::StructGet {
                        struct_type_index: reference,
                        field_index: 0,
                    },
                    W::Return,
                    W::End,
                ]);
                if linker.classes.shared_builtin_state() {
                    let descriptor = linker.builtin_instance(Kind::Descriptor.implementation());
                    let template = linker.module_metadata_for(Kind::Descriptor, "java.base");
                    field(class, super::module::ID, 0, code);
                    code.extend([
                        W::I32Const(0),
                        W::I32LtS,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::RefCastNonNull(HeapType::Concrete(class)),
                        W::Call(template),
                        W::RefCastNonNull(HeapType::Concrete(descriptor)),
                        W::Call(linker.import(Import::ReadProxyModuleDescriptor)),
                        W::Return,
                        W::End,
                    ]);
                    code.extend([
                        W::LocalGet(0),
                        W::RefCastNonNull(HeapType::Concrete(class)),
                        W::Call(linker.import(Import::ReadOriginModuleDescriptor)),
                        W::LocalTee(1),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                        W::Return,
                        W::End,
                    ]);
                }
                field(class, super::module::ID, 0, code);
                code.push(W::Call(linker.module_metadata(Kind::Descriptor)));
                return Ok(vec![
                    PAYLOAD;
                    usize::from(linker.classes.shared_builtin_state())
                ]);
            }
            Self::ModulePackages => {
                packages(class, linker, code)?;
                return Ok(vec![PAYLOAD]);
            }
            Self::Descriptor | Self::Name => field(class, 0, 0, code),
            Self::Location | Self::RawVersion | Self::MainClass => {
                let slot = match self {
                    Self::RawVersion => RAW_VERSION,
                    Self::MainClass => MAIN_CLASS,
                    _ => 1,
                };
                field(class, slot, 0, code);
                code.push(W::Call(factory(
                    Builtin::Http(http::Class::Optional),
                    "ofNullable",
                    "(Ljava/lang/Object;)Ljava/util/Optional;",
                    linker,
                )?));
            }
            Self::Version => return version::optional(class, RAW_VERSION, linker, code),
            Self::Automatic | Self::Open => {
                let mask = if matches!(self, Self::Automatic) {
                    AUTOMATIC
                } else {
                    OPEN
                };
                field(class, FLAGS, 0, code);
                code.extend([W::I32Const(mask), W::I32And, W::I32Const(0), W::I32Ne]);
            }
            Self::Packages | Self::Uses => {
                let slot = if matches!(self, Self::Packages) {
                    PACKAGES
                } else {
                    USES
                };
                return cached(class, slot, code, |code| strings(class, slot, linker, code));
            }
            Self::Directives(kind) => {
                return cached(class, FIRST_DIRECTIVE + kind as u32, code, |code| {
                    directives::read_set(class, kind, linker, code)
                });
            }
            Self::Modifiers => {
                directives::modifiers(class, FLAGS, ModifierClass::Module, linker, code)?;
            }
            Self::AccessFlags => {
                return super::access_flags::from_field(
                    class,
                    FLAGS,
                    crate::java::access_flags::MODULE_LOCATION,
                    Some(OPEN),
                    linker,
                    code,
                );
            }
            Self::Compare | Self::CompareBridge => {
                nonnull(1, linker, code);
                if matches!(self, Self::CompareBridge) {
                    code.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(class)),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::ClassCastException),
                    ));
                    code.push(W::End);
                }
                field(class, NAME, 0, code);
                field(class, NAME, 1, code);
                code.push(W::Call(virtual_call(
                    Builtin::String,
                    "compareTo",
                    "(Ljava/lang/String;)I",
                    linker,
                )?));
            }
        }
        Ok(Vec::new())
    }
}

fn packages<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let descriptor = Kind::Descriptor.implementation();
    field(class, super::module::ID, 0, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Language(Class::Module),
            "getDescriptor",
            "()Ljava/lang/module/ModuleDescriptor;",
            linker,
        )?),
        W::Call(virtual_call(
            descriptor,
            "packages",
            "()Ljava/util/Set;",
            linker,
        )?),
        W::Return,
        W::End,
    ]);
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let set = linker.builtin_instance(Builtin::Collections(collections::Class::HashSet));
    let constructor = linker
        .construct(
            super::super::classes::OBJECT,
            &MethodRef {
                class: collections::Class::HashSet.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/util/Collection;)V".into(),
            },
            set,
            set,
        )?
        .expect("HashSet collection constructor");
    let list = factory(
        Builtin::Streams(super::super::streams::Class::Arrays),
        "asList",
        "([Ljava/lang/Object;)Ljava/util/List;",
        linker,
    )?;
    code.extend([W::StructNewDefault(set), W::LocalTee(1)]);
    field(class, super::module::LOADER, 0, code);
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release() >= 17)),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::Call(linker.import(Import::ReadLoaderPackageNames)),
        W::Call(list),
        W::Call(constructor),
        W::LocalGet(1),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn descriptor_with_packages<R: Read + Seek>(
    name: &str,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(Kind::Descriptor.implementation());
    let descriptor = linker.module_metadata_for(Kind::Descriptor, name);
    let names = linker
        .classes
        .module_descriptor(name)
        .expect("resolved module")
        .packages
        .clone();
    let mut code = vec![W::Call(descriptor), W::LocalSet(0)];
    field(class, PACKAGES, 0, &mut code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
    ]);
    let values: Vec<_> = names
        .iter()
        .map(|entry| W::Call(concat::word(entry, linker)))
        .collect();
    set_of(values.into_iter(), linker, &mut code)?;
    code.extend([
        W::StructSet {
            struct_type_index: class,
            field_index: PACKAGES,
        },
        W::End,
        W::LocalGet(0),
        W::End,
    ]);
    Ok((
        Signature {
            params: Vec::new(),
            result: Some(Value::Ref(class)),
        },
        Body::new([PAYLOAD], code),
    ))
}

fn strings<R: Read + Seek>(
    class: u32,
    slot: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let names: Vec<_> = linker.classes.module_names().map(str::to_owned).collect();
    code.push(W::Block(BlockType::Result(PAYLOAD)));
    field(class, PARSED, 0, code);
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    field(class, PARSED, 0, code);
    parsed::names(slot == USES, linker, code)?;
    code.extend([W::Br(1), W::End]);
    for name in names {
        let descriptor = linker
            .classes
            .module_descriptor(&name)
            .expect("resolved module");
        let entries: Vec<_> = if slot == PACKAGES {
            descriptor.packages.iter().cloned().collect()
        } else {
            descriptor
                .uses
                .iter()
                .map(|name| name.replace('/', "."))
                .collect()
        };
        if entries.is_empty() {
            continue;
        }
        field(class, ID, 0, code);
        code.extend([
            W::I32Const(linker.classes.module_id(&name)),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        let elements: Vec<_> = entries
            .iter()
            .map(|entry| W::Call(concat::word(entry, linker)))
            .collect();
        set_of(elements.into_iter(), linker, code)?;
        code.extend([W::Br(1), W::End]);
    }
    set_of(std::iter::empty(), linker, code)?;
    code.push(W::End);
    Ok(())
}

pub(in crate::wasm::bytecode) fn lookup<R: Read + Seek>(
    kind: Kind,
    linker: &mut Linker<R>,
) -> (Signature, Body) {
    let result = linker.classes.load_builtin(kind.implementation());
    let names: Vec<_> = linker
        .classes
        .boot_module_names()
        .map(str::to_owned)
        .collect();
    let mut code = Vec::new();
    for name in names {
        code.extend([
            W::LocalGet(0),
            W::I32Const(linker.classes.module_id(&name)),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Call(linker.module_metadata_for(kind, &name)),
            W::Return,
            W::End,
        ]);
    }
    code.extend([W::RefNull(NULL_REF), W::End]);
    (
        Signature {
            params: vec![Value::Int],
            result: Some(Value::Ref(result)),
        },
        Body::new([], code),
    )
}
