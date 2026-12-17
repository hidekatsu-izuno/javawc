//! Runtime metadata for packages defined by archive and platform loaders.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::java::classfile::MethodRef;
use crate::wasm::archive_runtime::Import;

use super::super::{
    boxing::number_parse_error,
    concat,
    documents::{field, nonnull, virtual_call},
    exceptions::{Builtin, PAYLOAD, throw_new, throw_new_with_message},
    link::{Linker, NULL_REF},
    resource, standard,
};
use super::Class;
use resource::packages::CallerQuery;

pub(in crate::wasm::bytecode) const NAME: u32 = 0;
pub(in crate::wasm::bytecode) const ID: u32 = 1;
const SPECIFICATION_TITLE: u32 = 2;
const SPECIFICATION_VERSION: u32 = 3;
const SPECIFICATION_VENDOR: u32 = 4;
const IMPLEMENTATION_TITLE: u32 = 5;
const IMPLEMENTATION_VERSION: u32 = 6;
const IMPLEMENTATION_VENDOR: u32 = 7;
const SEAL_BASE: u32 = 8;
const DESCRIPTION: u32 = 9;
const ORIGIN: u32 = 10;

pub(in crate::wasm::bytecode) const ATTRIBUTES: [&str; 6] = [
    "Specification-Title",
    "Specification-Version",
    "Specification-Vendor",
    "Implementation-Title",
    "Implementation-Version",
    "Implementation-Vendor",
];

pub(in crate::wasm::bytecode) fn legacy_runtime_attributes() -> [Option<String>; 6] {
    use crate::java::properties::profile_value;
    [
        Some("Java Platform API Specification".into()),
        profile_value("java.specification.version", 8),
        profile_value("java.vm.specification.vendor", 8),
        Some("Java Runtime Environment".into()),
        profile_value("java.version", 8),
        profile_value("java.vm.vendor", 8),
    ]
}

pub(in crate::wasm::bytecode) const FIELDS: [ValType; 11] = [
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
];

pub(in crate::wasm::bytecode) fn fields<R: Read + Seek>(
    name: &str,
    id: u32,
    origin: Option<usize>,
    attributes: &[Option<String>; 6],
    seal_base: Option<&str>,
    linker: &mut Linker<R>,
) -> Vec<W<'static>> {
    let mut code = vec![W::Call(concat::word(name, linker)), W::I32Const(id as i32)];
    for value in attributes {
        code.push(value.as_deref().map_or(W::RefNull(NULL_REF), |value| {
            W::Call(concat::word(value, linker))
        }));
    }
    if let Some(location) = seal_base {
        resource::location_url(location, linker, &mut code);
    } else {
        code.push(W::RefNull(NULL_REF));
    }
    let mut description = format!("package {name}");
    for (prefix, value) in [(", ", &attributes[0]), (", version ", &attributes[1])] {
        if let Some(value) = value.as_deref().filter(|value| !value.is_empty()) {
            description.push_str(prefix);
            description.push_str(value);
        }
    }
    code.push(W::Call(concat::word(&description, linker)));
    code.push(W::I32Const(origin.map_or(-1, |unit| unit as i32)));
    code
}

pub(in crate::wasm::bytecode) fn runtime_fields(
    name: W<'static>,
    properties: impl IntoIterator<Item = W<'static>>,
) -> impl Iterator<Item = W<'static>> {
    [name, W::I32Const(-1)]
        .into_iter()
        .chain(properties)
        .chain([W::RefNull(NULL_REF), W::I32Const(-1)])
}

pub(in crate::wasm::bytecode) fn verify_origin<R: Read + Seek>(
    class: u32,
    global: u32,
    origin: usize,
    name: &str,
    sealed: bool,
    loader: u8,
    linker: &mut Linker<R>,
) -> Vec<W<'static>> {
    let mut code = vec![
        W::GlobalGet(global),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ];
    let load = |field_index| {
        [
            W::GlobalGet(global),
            W::RefCastNonNull(HeapType::Concrete(class)),
            W::StructGet {
                struct_type_index: class,
                field_index,
            },
        ]
    };
    code.extend(load(ORIGIN));
    code.extend([
        W::I32Const(origin as i32),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    code.extend(load(SEAL_BASE));
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    let error = linker.exception(Builtin::SecurityException);
    let message = concat::word(
        &format!("sealing violation: package {name} is sealed"),
        linker,
    );
    throw_new_with_message(error, W::Call(message), &mut code);
    code.push(W::End);
    // Boot's nested loader retains an existing unsealed package. The
    // check above still rejects a different origin for a sealed package.
    if sealed && !linker.classes.boot_nested_package(origin) {
        let suffix = if linker.classes.target_release() < 9 || loader == resource::APPLICATION {
            "already loaded"
        } else {
            "already defined"
        };
        let message = concat::word(
            &format!("sealing violation: can't seal package {name}: {suffix}"),
            linker,
        );
        throw_new_with_message(error, W::Call(message), &mut code);
    }
    code.extend([W::End, W::End]);
    code
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Caller(CallerQuery),
    Field(u32),
    Description,
    Hash,
    Sealed,
    SealedAt,
    Compatible,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Package, "getPackage", "(Ljava/lang/String;)Ljava/lang/Package;") => Self::Caller(CallerQuery::Find),
        (Class::Package, "getPackages", "()[Ljava/lang/Package;") => Self::Caller(CallerQuery::List),
        (Class::Package, "getName", "()Ljava/lang/String;") => Self::Field(NAME),
        (Class::Package, "getSpecificationTitle", "()Ljava/lang/String;") => Self::Field(SPECIFICATION_TITLE),
        (Class::Package, "getSpecificationVersion", "()Ljava/lang/String;") => Self::Field(SPECIFICATION_VERSION),
        (Class::Package, "getSpecificationVendor", "()Ljava/lang/String;") => Self::Field(SPECIFICATION_VENDOR),
        (Class::Package, "getImplementationTitle", "()Ljava/lang/String;") => Self::Field(IMPLEMENTATION_TITLE),
        (Class::Package, "getImplementationVersion", "()Ljava/lang/String;") => Self::Field(IMPLEMENTATION_VERSION),
        (Class::Package, "getImplementationVendor", "()Ljava/lang/String;") => Self::Field(IMPLEMENTATION_VENDOR),
        (Class::Package, "toString", "()Ljava/lang/String;") => Self::Description,
        (Class::Package, "hashCode", "()I") => Self::Hash,
        (Class::Package, "isSealed", "()Z") => Self::Sealed,
        (Class::Package, "isSealed", "(Ljava/net/URL;)Z") => Self::SealedAt,
        (Class::Package, "isCompatibleWith", "(Ljava/lang/String;)Z") => Self::Compatible,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Caller(_) => anyhow::bail!("Package lookup requires the Java caller"),
            Self::Field(index) => field(class, index, 0, code),
            Self::Description => return description(class, linker, code),
            Self::Hash => {
                field(class, NAME, 0, code);
                code.push(W::Call(virtual_call(
                    Builtin::String,
                    "hashCode",
                    "()I",
                    linker,
                )?));
            }
            Self::Sealed => {
                field(class, SEAL_BASE, 0, code);
                code.extend([W::RefIsNull, W::I32Eqz]);
            }
            Self::SealedAt => {
                nonnull(1, linker, code);
                code.push(W::LocalGet(1));
                field(class, SEAL_BASE, 0, code);
                code.push(W::Call(virtual_call(
                    Builtin::Url,
                    "equals",
                    "(Ljava/lang/Object;)Z",
                    linker,
                )?));
            }
            Self::Compatible => return compatible(class, linker, code),
        }
        Ok(Vec::new())
    }
}

pub(in crate::wasm::bytecode) fn caller_query(method: &MethodRef) -> Option<CallerQuery> {
    if method.class != Class::Package.name() {
        return None;
    }
    match Method::operation(Class::Package, &method.name, &method.descriptor) {
        Some(Method::Caller(query)) => Some(query),
        _ => None,
    }
}

fn description<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TEXT: u32 = 1;
    field(class, DESCRIPTION, 0, code);
    code.extend([
        W::LocalTee(TEXT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TEXT),
        W::Return,
        W::End,
        W::Call(concat::word("package ", linker)),
    ]);
    field(class, NAME, 0, code);
    let append = linker.concatenate_strings(2);
    let empty = concat::word("", linker);
    let is_empty = virtual_call(Builtin::String, "isEmpty", "()Z", linker)?;
    for (index, prefix) in [
        (SPECIFICATION_TITLE, ", "),
        (SPECIFICATION_VERSION, ", version "),
    ] {
        field(class, index, 0, code);
        code.extend([
            W::LocalTee(TEXT),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(empty),
            W::Else,
            W::LocalGet(TEXT),
            W::Call(is_empty),
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(empty),
            W::Else,
            W::Call(concat::word(prefix, linker)),
            W::LocalGet(TEXT),
            W::Call(append),
            W::End,
            W::End,
        ]);
    }
    code.push(W::Call(linker.concatenate_strings(4)));
    Ok(vec![PAYLOAD])
}

fn compatible<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const DESIRED: u32 = 1;
    const CURRENT: u32 = 2;
    const MESSAGE: u32 = 3;
    const RESULT: u32 = 4;
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    field(class, SPECIFICATION_VERSION, 0, code);
    code.extend([W::LocalTee(CURRENT), W::RefIsNull, W::If(BlockType::Empty)]);
    let empty = concat::word("Empty version string", linker);
    throw_new_with_message(
        linker.exception(Builtin::NumberFormatException),
        W::Call(empty),
        code,
    );
    code.push(W::End);
    code.extend(standard::text(CURRENT, string, chars));
    code.extend([
        W::LocalGet(DESIRED),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::Ref(RefType::ARRAYREF))),
        W::RefNull(RefType::ARRAYREF.heap_type),
        W::Else,
    ]);
    code.extend(standard::text(DESIRED, string, chars));
    code.push(W::End);
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::PackageVersionCompatible)),
    ]);
    number_parse_error(MESSAGE, chars, string, linker, code);
    code.extend([
        W::LocalTee(RESULT),
        W::I32Const(2),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(throw_new(linker.exception(Builtin::NullPointerException)));
    code.extend([W::End, W::LocalGet(RESULT)]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}
