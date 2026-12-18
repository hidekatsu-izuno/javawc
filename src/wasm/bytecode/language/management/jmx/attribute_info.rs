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
pub(super) const TYPE: u32 = 3;
pub(super) const READABLE: u32 = 4;
pub(super) const WRITABLE: u32 = 5;
pub(super) const IS_GETTER: u32 = 6;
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

pub(super) fn reflect<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> anyhow::Result<Vec<ValType>> {
    use crate::wasm::bytecode::documents::virtual_call;
    const GET: u32 = 3;
    const SET: u32 = 4;
    const KIND: u32 = 5;
    const ARGS: u32 = 6;
    const NAME: u32 = 7;
    const IS: u32 = 8;
    const TEXT: &str = "()Ljava/lang/String;";
    let invalid = l.exception(super::builtin(super::Class::Introspection));
    let args = l.classes.load("[Ljava/lang/Class;")?;
    let params = virtual_call(
        Builtin::Method,
        "getParameterTypes",
        "()[Ljava/lang/Class;",
        l,
    )?;
    let get_name = virtual_call(Builtin::Method, "getName", TEXT, l)?;
    let class_name = virtual_call(Builtin::Class, "getName", TEXT, l)?;
    let reject = |msg, c: &mut Vec<_>| {
        c.push(W::If(BlockType::Empty));
        exceptions::throw_new_with_message(invalid, W::Call(msg), c);
        c.push(W::End);
    };
    c.extend([
        W::LocalGet(GET),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(GET),
        W::Call(params),
        cast(args),
        W::ArrayLen,
    ]);
    reject(word("bad getter arg count", l), c);
    c.extend([
        W::LocalGet(GET),
        W::Call(virtual_call(
            Builtin::Method,
            "getReturnType",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::LocalTee(KIND),
        W::Call(class_name),
        W::LocalTee(NAME),
        W::Call(word("void", l)),
        W::Call(l.string_equals()),
        W::If(BlockType::Empty),
        W::Call(word("getter ", l)),
        W::LocalGet(GET),
        W::Call(get_name),
        W::Call(word(" returns void", l)),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(NAME),
    ]);
    exceptions::throw_new_with_message(invalid, W::LocalGet(NAME), c);
    c.push(W::End);
    for name in ["boolean", "java.lang.Boolean"] {
        c.extend([
            W::LocalGet(NAME),
            W::Call(word(name, l)),
            W::Call(l.string_equals()),
        ]);
    }
    c.extend([
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(GET),
        W::Call(get_name),
        W::Call(word("is", l)),
        W::Call(virtual_call(
            Builtin::String,
            "startsWith",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::LocalSet(IS),
        W::End,
        W::End,
        W::LocalGet(SET),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(SET),
        W::Call(params),
        W::LocalTee(ARGS),
        cast(args),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Ne,
    ]);
    reject(word("bad setter arg count", l), c);
    // A setter may return a value. Only its sole parameter determines the type.
    c.extend([
        W::LocalGet(ARGS),
        cast(args),
        W::I32Const(0),
        W::ArrayGet(args),
        W::LocalSet(ARGS),
        W::LocalGet(KIND),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(ARGS),
        W::Call(class_name),
        W::LocalSet(NAME),
        W::Else,
        W::LocalGet(KIND),
        W::LocalGet(ARGS),
        W::RefEq,
        W::I32Eqz,
    ]);
    reject(word("type mismatch between getter and setter", l), c);
    c.extend([W::End, W::End, W::LocalGet(NAME), W::RefIsNull]);
    reject(word("getter and setter cannot both be null", l), c);
    for (field_index, local) in [
        (0, 1),
        (1, 2),
        (TYPE, NAME),
        (READABLE, GET),
        (WRITABLE, SET),
        (IS_GETTER, IS),
    ] {
        c.extend([W::LocalGet(0), cast(class), W::LocalGet(local)]);
        if matches!(field_index, READABLE | WRITABLE) {
            c.extend([W::RefIsNull, W::I32Eqz]);
        }
        c.push(W::StructSet {
            struct_type_index: class,
            field_index,
        });
    }
    let mut locals = vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32];
    locals.extend(super::descriptor::annotations::collect(
        class,
        Builtin::Method,
        &[GET, SET],
        9,
        l,
        c,
    )?);
    Ok(locals)
}
