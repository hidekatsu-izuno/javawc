//! Lookup objects supplied by the VM to archive bootstrap methods.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{MethodRef, STATIC};
use crate::wasm::bytecode::{
    Value,
    classes::OBJECT,
    concat,
    documents::{field, nonnull, virtual_call},
    exceptions, resource,
};

use super::{Builtin, Class, Linker, PAYLOAD};
use crate::wasm::bytecode::link::NULL_REF;

pub(in crate::wasm::bytecode) const BUILTIN: Builtin =
    Builtin::Language(Class::MethodHandlesLookup);
pub(super) const FACTORY: Builtin = Builtin::Language(Class::MethodHandles);
pub(in crate::wasm::bytecode) const FIELDS: [ValType; 3] = [PAYLOAD, ValType::I32, PAYLOAD];
const LOOKUP_CLASS: u32 = 0;
const MODES: u32 = 1;
const PREVIOUS: u32 = 2;
const PRIVATE: i32 = 0x02;
const PACKAGE: i32 = 0x08;
const MODULE: i32 = 0x10;
const FULL: i32 = 0x1f;
const LOOKUP: &str = "()Ljava/lang/invoke/MethodHandles$Lookup;";
const CLASS: &str = "()Ljava/lang/Class;";
const MODULE_TYPE: Builtin = Builtin::Language(Class::Module);

pub(in crate::wasm::bytecode) fn is_original(method: &MethodRef) -> bool {
    method.class == FACTORY.name() && method.name == "lookup" && method.descriptor == LOOKUP
}

pub(in crate::wasm::bytecode) fn original<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let lookup = linker.builtin_instance(BUILTIN);
    let mirror = linker.class_mirror(caller).1;
    let modes = match linker.classes.target_release() {
        8 => 0x0f,
        11 => 0x1f,
        _ => 0x5f,
    };
    code.extend([
        W::Call(mirror),
        W::I32Const(modes),
        W::RefNull(NULL_REF),
        W::StructNew(lookup),
    ]);
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory(bool),
    PrivateLookup,
    DefineClass,
    LookupClass,
    FindVarHandle(bool),
    LookupModes,
    PreviousLookupClass,
    HasPrivateAccess,
    HasFullPrivilegeAccess,
    ToString,
}

impl Method {
    pub(super) const FACTORIES: [(&'static str, &'static str, Self); 3] = [
        ("lookup", LOOKUP, Self::Factory(false)),
        ("publicLookup", LOOKUP, Self::Factory(true)),
        (
            "privateLookupIn",
            "(Ljava/lang/Class;Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/invoke/MethodHandles$Lookup;",
            Self::PrivateLookup,
        ),
    ];

    pub(super) const METHODS: [(&'static str, &'static str, Self); 9] = [
        ("lookupClass", CLASS, Self::LookupClass),
        (
            "findVarHandle",
            super::var_handle::fields::FIND,
            Self::FindVarHandle(false),
        ),
        (
            "findStaticVarHandle",
            super::var_handle::fields::FIND,
            Self::FindVarHandle(true),
        ),
        ("lookupModes", "()I", Self::LookupModes),
        ("previousLookupClass", CLASS, Self::PreviousLookupClass),
        ("hasPrivateAccess", "()Z", Self::HasPrivateAccess),
        (
            "hasFullPrivilegeAccess",
            "()Z",
            Self::HasFullPrivilegeAccess,
        ),
        ("toString", "()Ljava/lang/String;", Self::ToString),
        ("defineClass", "([B)Ljava/lang/Class;", Self::DefineClass),
    ];

    pub(super) fn since(self) -> u16 {
        match self {
            Self::HasPrivateAccess
            | Self::PrivateLookup
            | Self::DefineClass
            | Self::FindVarHandle(_) => 9,
            Self::PreviousLookupClass => 14,
            Self::HasFullPrivilegeAccess => 15,
            _ => 8,
        }
    }

    pub(super) fn flags(self) -> u16 {
        if matches!(self, Self::Factory(_) | Self::PrivateLookup) {
            STATIC
        } else {
            0
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Factory(true) => public_lookup(linker, code),
            Self::PrivateLookup => return private_lookup(linker, code),
            Self::FindVarHandle(static_field) => {
                let search = linker.var_handle_field_search(None)?;
                return super::var_handle::fields::create(
                    static_field,
                    class,
                    search,
                    linker,
                    code,
                );
            }
            Self::DefineClass => {
                field(class, MODES, 0, code);
                code.extend([
                    W::I32Const(PACKAGE),
                    W::I32And,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                deny("Lookup does not have PACKAGE access", linker, code);
                code.push(W::End);
                field(class, LOOKUP_CLASS, 0, code);
                return resource::defined::lookup(linker, code);
            }
            Self::Factory(false) => {
                let exception = linker.exception(Builtin::UnsupportedOperationException);
                let message = concat::word("MethodHandles.lookup requires a caller", linker);
                exceptions::throw_new_with_message(exception, W::Call(message), code);
            }
            Self::LookupClass => field(class, LOOKUP_CLASS, 0, code),
            Self::ToString => {
                let method = MethodRef {
                    class: "java/lang/Class".into(),
                    name: "getName".into(),
                    descriptor: "()Ljava/lang/String;".into(),
                };
                let get_name = linker.virtual_call(class, &method, false)?.0;
                field(class, LOOKUP_CLASS, 0, code);
                code.extend([W::Call(get_name), W::LocalSet(1)]);
                field(class, PREVIOUS, 0, code);
                code.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(concat::word("/", linker)),
                    W::LocalGet(2),
                    W::Call(get_name),
                    W::Call(linker.concatenate_strings(3)),
                    W::Return,
                    W::End,
                ]);
                field(class, MODES, 0, code);
                code.extend([
                    W::I32Const(2),
                    W::I32And,
                    W::I32Eqz,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                let suffix = if linker.classes.target_release() == 8 {
                    "/public"
                } else {
                    "/publicLookup"
                };
                code.extend([
                    W::LocalGet(1),
                    W::Call(concat::word(suffix, linker)),
                    W::Call(linker.concatenate_strings(2)),
                    W::Else,
                    W::LocalGet(1),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::LookupModes => field(class, MODES, 0, code),
            Self::PreviousLookupClass => field(class, PREVIOUS, 0, code),
            Self::HasPrivateAccess | Self::HasFullPrivilegeAccess => {
                field(class, MODES, 0, code);
                let required = if linker.classes.target_release() >= 17 {
                    0x12
                } else {
                    2
                };
                code.extend([
                    W::I32Const(required),
                    W::I32And,
                    W::I32Const(required),
                    W::I32Eq,
                ]);
            }
        }
        Ok(Vec::new())
    }
}

fn public_lookup<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let lookup = linker.builtin_instance(BUILTIN);
    let cache = linker.global(Value::Ref(lookup));
    let mirror = linker.class_mirror(OBJECT).1;
    let modes = match linker.classes.target_release() {
        8 => 1,
        11 => 33,
        _ => 32,
    };
    code.extend([
        W::GlobalGet(cache),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(mirror),
        W::I32Const(modes),
        W::RefNull(NULL_REF),
        W::StructNew(lookup),
        W::GlobalSet(cache),
        W::End,
        W::GlobalGet(cache),
    ]);
}

fn private_lookup<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CALLER: u32 = 2;
    const FROM: u32 = 3;
    const TARGET: u32 = 4;
    const PACKAGE_NAME: u32 = 5;
    const MESSAGE: u32 = 6;
    let lookup = linker.builtin_instance(BUILTIN);
    let get_module = virtual_call(Builtin::Class, "getModule", "()Ljava/lang/Module;", linker)?;
    let get_package = virtual_call(
        Builtin::Class,
        "getPackageName",
        "()Ljava/lang/String;",
        linker,
    )?;
    let class_text = virtual_call(Builtin::Class, "toString", "()Ljava/lang/String;", linker)?;
    let module_text = virtual_call(MODULE_TYPE, "toString", "()Ljava/lang/String;", linker)?;
    let can_read = virtual_call(MODULE_TYPE, "canRead", "(Ljava/lang/Module;)Z", linker)?;
    let is_named = virtual_call(MODULE_TYPE, "isNamed", "()Z", linker)?;
    let is_open = virtual_call(
        MODULE_TYPE,
        "isOpen",
        "(Ljava/lang/String;Ljava/lang/Module;)Z",
        linker,
    )?;
    let legacy = linker.classes.target_release() < 14;

    if !legacy {
        nonnull(1, linker, code);
    }
    nonnull(0, linker, code);
    for (method, message) in [
        ("isPrimitive", " is a primitive class"),
        ("isArray", " is an array class"),
    ] {
        let test = virtual_call(Builtin::Class, method, "()Z", linker)?;
        code.extend([
            W::LocalGet(0),
            W::Call(test),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(class_text),
            W::Call(concat::word(message, linker)),
            W::Call(linker.concatenate_strings(2)),
            W::LocalSet(MESSAGE),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::LocalGet(MESSAGE),
            code,
        );
        code.push(W::End);
    }

    if legacy {
        nonnull(1, linker, code);
    } else {
        require_modes(lookup, PRIVATE | MODULE, linker, code);
    }
    field(lookup, LOOKUP_CLASS, 1, code);
    code.extend([
        W::LocalTee(CALLER),
        W::Call(get_module),
        W::LocalSet(FROM),
        W::LocalGet(0),
        W::Call(get_module),
        W::LocalTee(TARGET),
        W::LocalGet(FROM),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    if legacy {
        require_modes(lookup, MODULE, linker, code);
    }
    code.extend([
        W::LocalGet(0),
        W::I32Const(FULL),
        W::RefNull(NULL_REF),
        W::StructNew(lookup),
        W::Return,
        W::End,
        W::LocalGet(FROM),
        W::LocalGet(TARGET),
        W::Call(can_read),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FROM),
        W::Call(module_text),
        W::Call(concat::word(" does not read ", linker)),
        W::LocalGet(TARGET),
        W::Call(module_text),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(MESSAGE),
    ]);
    deny_local(MESSAGE, linker, code);
    code.extend([
        W::End,
        W::LocalGet(TARGET),
        W::Call(is_named),
        W::If(BlockType::Empty),
        W::LocalGet(TARGET),
        W::LocalGet(0),
        W::Call(get_package),
        W::LocalTee(PACKAGE_NAME),
        W::LocalGet(FROM),
        W::Call(is_open),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TARGET),
        W::Call(module_text),
        W::Call(concat::word(" does not open ", linker)),
        W::LocalGet(PACKAGE_NAME),
        W::Call(concat::word(" to ", linker)),
        W::LocalGet(FROM),
        W::Call(module_text),
        W::Call(linker.concatenate_strings(5)),
        W::LocalSet(MESSAGE),
    ]);
    deny_local(MESSAGE, linker, code);
    code.extend([W::End, W::End]);
    if legacy {
        require_modes(lookup, MODULE, linker, code);
    }
    code.extend([
        W::LocalGet(0),
        W::I32Const(if legacy { FULL } else { FULL & !MODULE }),
        if legacy {
            W::RefNull(NULL_REF)
        } else {
            W::LocalGet(CALLER)
        },
        W::StructNew(lookup),
    ]);
    Ok(vec![PAYLOAD; 5])
}

fn require_modes<R: Read + Seek>(
    lookup: u32,
    modes: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(lookup, MODES, 1, code);
    code.extend([
        W::I32Const(modes),
        W::I32And,
        W::I32Const(modes),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    let message = if modes == MODULE {
        "lookup does not have MODULE lookup mode"
    } else {
        "caller does not have PRIVATE and MODULE lookup mode"
    };
    deny(message, linker, code);
    code.push(W::End);
}

fn deny<R: Read + Seek>(message: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let text = concat::word(message, linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalAccessException),
        W::Call(text),
        code,
    );
}

fn deny_local<R: Read + Seek>(message: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalAccessException),
        W::LocalGet(message),
        code,
    );
}
