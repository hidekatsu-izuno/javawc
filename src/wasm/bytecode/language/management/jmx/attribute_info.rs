//! Metadata for ordinary JMX attributes.

use std::io::{Read, Seek};

use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::bytecode::{
    concat::word,
    documents::cast,
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
};

pub(super) const CONSTRUCTOR: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ZZZ)V";
pub(super) const TYPE: u32 = 2;
pub(super) const READABLE: u32 = 3;
pub(super) const WRITABLE: u32 = 4;
pub(super) const IS_GETTER: u32 = 5;
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, ValType::I32, ValType::I32];

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    const TYPE_ARG: u32 = 2;
    const READABLE_ARG: u32 = 4;
    const IS_ARG: u32 = 6;

    code.extend([
        W::LocalGet(IS_ARG),
        W::If(BlockType::Empty),
        W::LocalGet(READABLE_ARG),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let invalid = linker.exception(Builtin::IllegalArgumentException);
    exceptions::throw_new_with_message(
        invalid,
        W::Call(word(
            "Cannot have an \"is\" getter for a non-readable attribute",
            linker,
        )),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(TYPE_ARG),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    let null = linker.exception(Builtin::NullPointerException);
    let message = match linker.classes.target_release() {
        17 => Some("Cannot invoke \"String.equals(Object)\" because \"<parameter2>\" is null"),
        21.. => Some("Cannot invoke \"String.equals(Object)\" because \"type\" is null"),
        _ => None,
    };
    if let Some(message) = message {
        exceptions::throw_new_with_message(null, W::Call(word(message, linker)), code);
    } else {
        code.extend(exceptions::throw_new(null));
    }
    code.push(W::End);

    let equals = linker.string_equals();
    for name in ["java.lang.Boolean", "boolean"] {
        code.extend([
            W::LocalGet(TYPE_ARG),
            W::Call(word(name, linker)),
            W::Call(equals),
        ]);
    }
    code.extend([W::I32Or, W::I32Eqz, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        invalid,
        W::Call(word(
            "Cannot have an \"is\" getter for a non-boolean attribute",
            linker,
        )),
        code,
    );
    code.extend([W::End, W::End]);

    for (field, local) in [
        (0, 1),
        (1, 3),
        (TYPE, TYPE_ARG),
        (READABLE, READABLE_ARG),
        (WRITABLE, 5),
        (IS_GETTER, IS_ARG),
    ] {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(local),
            W::StructSet {
                struct_type_index: class,
                field_index: field,
            },
        ]);
    }
}
