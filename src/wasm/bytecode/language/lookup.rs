//! Lookup objects supplied by the VM to archive bootstrap methods.

mod class_data;
pub(in crate::wasm::bytecode) use class_data::read_element;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{MethodRef, STATIC, VARARGS};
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
pub(in crate::wasm::bytecode) const CLASS_OPTION: Builtin =
    Builtin::Language(Class::LookupClassOption);
pub(in crate::wasm::bytecode) const FIELDS: [ValType; 3] = [PAYLOAD, ValType::I32, PAYLOAD];
const LOOKUP_CLASS: u32 = 0;
const MODES: u32 = 1;
const PREVIOUS: u32 = 2;
const PRIVATE: i32 = 0x02;
const PACKAGE: i32 = 0x08;
const MODULE: i32 = 0x10;
const ORIGINAL: i32 = 0x40;
const FULL: i32 = 0x1f;
const LOOKUP: &str = "()Ljava/lang/invoke/MethodHandles$Lookup;";
const CLASS: &str = "()Ljava/lang/Class;";
const MODULE_TYPE: Builtin = Builtin::Language(Class::Module);
pub(in crate::wasm::bytecode) const CLASS_DATA: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/Class;)Ljava/lang/Object;";
pub(in crate::wasm::bytecode) const CLASS_DATA_AT: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/Class;I)Ljava/lang/Object;";
pub(in crate::wasm::bytecode) const DEFINE_HIDDEN: &str = "([BZ[Ljava/lang/invoke/MethodHandles$Lookup$ClassOption;)Ljava/lang/invoke/MethodHandles$Lookup;";
pub(in crate::wasm::bytecode) const DEFINE_HIDDEN_WITH_DATA: &str = "([BLjava/lang/Object;Z[Ljava/lang/invoke/MethodHandles$Lookup$ClassOption;)Ljava/lang/invoke/MethodHandles$Lookup;";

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
        _ => FULL | ORIGINAL,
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
    DefineHiddenClass(bool),
    ClassData(bool),
    OptionValues(bool),
    LookupClass,
    FindVarHandle(bool),
    LookupModes,
    PreviousLookupClass,
    HasPrivateAccess,
    HasFullPrivilegeAccess,
    ToString,
}

impl Method {
    pub(super) const FACTORIES: [(&'static str, &'static str, Self); 5] = [
        ("lookup", LOOKUP, Self::Factory(false)),
        ("publicLookup", LOOKUP, Self::Factory(true)),
        (
            "privateLookupIn",
            "(Ljava/lang/Class;Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/invoke/MethodHandles$Lookup;",
            Self::PrivateLookup,
        ),
        ("classData", CLASS_DATA, Self::ClassData(false)),
        ("classDataAt", CLASS_DATA_AT, Self::ClassData(true)),
    ];

    pub(super) const METHODS: [(&'static str, &'static str, Self); 11] = [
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
        (
            "defineHiddenClass",
            DEFINE_HIDDEN,
            Self::DefineHiddenClass(false),
        ),
        (
            "defineHiddenClassWithClassData",
            DEFINE_HIDDEN_WITH_DATA,
            Self::DefineHiddenClass(true),
        ),
    ];

    pub(super) const OPTION_METHODS: [(&'static str, &'static str, Self); 2] = [
        (
            "values",
            "()[Ljava/lang/invoke/MethodHandles$Lookup$ClassOption;",
            Self::OptionValues(false),
        ),
        (
            "valueOf",
            "(Ljava/lang/String;)Ljava/lang/invoke/MethodHandles$Lookup$ClassOption;",
            Self::OptionValues(true),
        ),
    ];

    pub(super) fn since(self) -> u16 {
        match self {
            Self::HasPrivateAccess
            | Self::PrivateLookup
            | Self::DefineClass
            | Self::FindVarHandle(_) => 9,
            Self::PreviousLookupClass => 14,
            Self::HasFullPrivilegeAccess
            | Self::DefineHiddenClass(false)
            | Self::OptionValues(_) => 15,
            Self::ClassData(_) | Self::DefineHiddenClass(true) => 16,
            _ => 8,
        }
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Factory(_) | Self::PrivateLookup | Self::OptionValues(_) | Self::ClassData(_) => {
                STATIC
            }
            Self::DefineHiddenClass(_) => VARARGS,
            _ => 0,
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
                return resource::defined::lookup(2, None, linker, code);
            }
            Self::DefineHiddenClass(with_data) => {
                return define_hidden(class, with_data, linker, code);
            }
            Self::ClassData(indexed) => return class_data::emit(indexed, linker, code),
            Self::OptionValues(true) => super::super::enums::value_of(CLASS_OPTION, linker, code),
            Self::OptionValues(false) => super::super::enums::values(CLASS_OPTION, linker, code)?,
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

fn define_hidden<R: Read + Seek>(
    lookup: u32,
    with_data: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let data = with_data.then_some(2);
    let initialize = 2 + u32::from(with_data);
    let (options, option, index, flag, flags) = (
        initialize + 1,
        initialize + 2,
        initialize + 3,
        initialize + 4,
        initialize + 5,
    );

    nonnull(1, linker, code);
    if let Some(data) = data {
        nonnull(data, linker, code);
    }
    nonnull(options, linker, code);
    let validate_flags_first = linker.classes.target_release() >= 25;
    if !validate_flags_first {
        require_full_privilege(lookup, linker, code)?;
    }

    let array_type = linker
        .classes
        .load("[Ljava/lang/invoke/MethodHandles$Lookup$ClassOption;")?;
    let ordinal = virtual_call(Builtin::Enum, "ordinal", "()I", linker)?;
    let name = virtual_call(Builtin::Enum, "name", "()Ljava/lang/String;", linker)?;
    let array = W::RefCastNonNull(HeapType::Concrete(array_type));
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(options),
        array.clone(),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(options),
        array,
        W::LocalGet(index),
        W::ArrayGet(array_type),
        W::LocalSet(option),
    ]);
    nonnull(option, linker, code);
    code.extend([
        W::I32Const(1),
        W::LocalGet(option),
        W::Call(ordinal),
        W::I32Shl,
        W::LocalTee(flag),
        W::LocalGet(flags),
        W::I32And,
        W::If(BlockType::Empty),
        W::Call(concat::word(
            if validate_flags_first {
                "Duplicate ClassOption "
            } else {
                "duplicate element: "
            },
            linker,
        )),
        W::LocalGet(option),
        W::Call(name),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(option),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(option),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(flags),
        W::LocalGet(flag),
        W::I32Or,
        W::LocalSet(flags),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if validate_flags_first {
        require_full_privilege(lookup, linker, code)?;
    }
    field(lookup, LOOKUP_CLASS, 0, code);
    let mut locals = vec![PAYLOAD, ValType::I32, ValType::I32, ValType::I32];
    locals.extend(resource::defined::lookup(
        flags + 1,
        Some(resource::defined::HiddenDefinition {
            options: flags,
            initialize,
            data,
        }),
        linker,
        code,
    )?);
    code.extend([
        W::I32Const(FULL | ORIGINAL),
        W::RefNull(NULL_REF),
        W::StructNew(lookup),
    ]);
    Ok(locals)
}

fn require_full_privilege<R: Read + Seek>(
    lookup: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(lookup, MODES, 0, code);
    code.extend([
        W::I32Const(PRIVATE | MODULE),
        W::I32And,
        W::I32Const(PRIVATE | MODULE),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    deny_lookup(" does not have full privilege access", 1, linker, code)?;
    code.push(W::End);
    Ok(())
}

fn deny_lookup<R: Read + Seek>(
    reason: &str,
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let to_string = virtual_call(BUILTIN, "toString", "()Ljava/lang/String;", linker)?;
    code.extend([
        W::LocalGet(0),
        W::Call(to_string),
        W::Call(concat::word(reason, linker)),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(message),
    ]);
    deny_local(message, linker, code);
    Ok(())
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
