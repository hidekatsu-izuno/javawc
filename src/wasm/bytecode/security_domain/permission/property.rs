//! java.util.PropertyPermission applies action bits to BasicPermission names.

mod grants;

use super::*;
use crate::{
    java::classfile::MethodRef,
    wasm::{archive_runtime::Import, bytecode::standard},
};

const PROPERTY: Builtin = Builtin::SecurityDomain(Class::PropertyPermission);
const PROPERTY_COLLECTION: Builtin = Builtin::SecurityDomain(Class::PropertyPermissionCollection);
const MASK: u32 = (PERMISSION_FIELDS.len() + BASIC_FIELDS.len()) as u32;

pub(in crate::wasm::bytecode::security_domain) const FIELDS: &[ValType] = &[ValType::I32];
pub(in crate::wasm::bytecode::security_domain) use grants::FIELDS as COLLECTION_STORAGE;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Implies,
    Equals,
    Hash,
    Actions,
    NewCollection,
    Grants(grants::Method),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::PropertyPermission, "<init>", STRINGS) => Self::Init,
        (Class::PropertyPermission, "implies", IMPLIES) => Self::Implies,
        (Class::PropertyPermission, "equals", EQUALS) => Self::Equals,
        (Class::PropertyPermission, "hashCode", "()I") => Self::Hash,
        (Class::PropertyPermission, "getActions", TEXT) => Self::Actions,
        (Class::PropertyPermission, "newPermissionCollection", COLLECTION) => Self::NewCollection,
    }

    pub(in crate::wasm::bytecode::security_domain) fn find(
        class: Class,
        name: &str,
        descriptor: &str,
    ) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| grants::Method::operation(class, name, descriptor).map(Self::Grants))
    }

    pub(in crate::wasm::bytecode::security_domain) fn signatures(
        class: Class,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class).chain(grants::Method::operation_signatures(class))
    }

    pub(in crate::wasm::bytecode::security_domain) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => return initialize(class, linker, code),
            Self::Implies | Self::Equals => {
                reject_other(class, linker, code);
                field(class, MASK, 0, code);
                field(class, MASK, 1, code);
                if matches!(self, Self::Implies) {
                    code.push(W::I32And);
                    field(class, MASK, 1, code);
                }
                code.extend([
                    W::I32Ne,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                if matches!(self, Self::Implies) {
                    imply(class, linker, code)?;
                } else {
                    field(class, NAME, 0, code);
                    field(class, NAME, 1, code);
                    code.push(W::Call(linker.string_equals()));
                }
            }
            Self::Hash => {
                field(class, NAME, 0, code);
                code.push(W::Call(virtual_call(
                    Builtin::String,
                    "hashCode",
                    "()I",
                    linker,
                )?));
            }
            Self::Actions => {
                field(class, MASK, 0, code);
                code.extend([
                    W::I32Const(1),
                    W::I32Eq,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(concat::word("read", linker)),
                    W::Else,
                ]);
                field(class, MASK, 0, code);
                code.extend([
                    W::I32Const(2),
                    W::I32Eq,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(concat::word("write", linker)),
                    W::Else,
                    W::Call(concat::word("read,write", linker)),
                    W::End,
                    W::End,
                ]);
            }
            Self::NewCollection => {
                let collection = linker.builtin_instance(PROPERTY_COLLECTION);
                collection::allocate_map(collection, 1, linker, code)?;
                code.extend([W::I32Const(0), W::LocalGet(1), W::StructNew(collection)]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Grants(method) => return method.emit(class, linker, code),
        }
        Ok(Vec::new())
    }
}

fn reject_other<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(1));
    linker.type_test(class, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
}

fn base_constructor<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    let basic = linker.classes.load_builtin(BASIC);
    Ok(linker
        .construct(
            class,
            &MethodRef {
                class: BASIC.name().into(),
                name: "<init>".into(),
                descriptor: STRINGS.into(),
            },
            basic,
            class,
        )?
        .expect("BasicPermission constructor"))
}

fn initialize<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ACTION_MASK: u32 = 3;
    const ERROR_TEXT: u32 = 4;
    let base = base_constructor(class, linker)?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(base),
        W::LocalGet(2),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
    ]);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend(standard::text(2, string, chars));
    code.extend([
        W::Call(linker.import(Import::PropertyPermissionActions)),
        W::End,
        W::LocalTee(ACTION_MASK),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    error(
        Builtin::IllegalArgumentException,
        "invalid actions mask",
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(ACTION_MASK),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::Call(concat::word("invalid permission: ", linker)),
        W::LocalGet(2),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(ERROR_TEXT),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(ERROR_TEXT),
        code,
    );
    code.push(W::End);
    store(class, MASK, 0, W::LocalGet(ACTION_MASK), code);
    Ok(vec![ValType::I32, PAYLOAD])
}
