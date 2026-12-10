use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{
    concat,
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
    standard,
};

use super::Primitive;

pub(super) fn narrow<R: Read + Seek>(
    primitive: Primitive,
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<[ValType; 2]> {
    const VALUE: u32 = 1;
    const MESSAGE: u32 = 2;
    let integer = linker
        .classes
        .load_builtin(Builtin::Wrapper(Primitive::Int));
    let decode = linker.call(
        caller,
        &MethodRef {
            class: Primitive::Int.wrapper().into(),
            name: "decode".into(),
            descriptor: "(Ljava/lang/String;)Ljava/lang/Integer;".into(),
        },
        false,
    )?;
    let string = linker.call(
        caller,
        &MethodRef {
            class: Primitive::Int.wrapper().into(),
            name: "toString".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        },
        false,
    )?;
    let (min, max) = if primitive == Primitive::Byte {
        (i32::from(i8::MIN), i32::from(i8::MAX))
    } else {
        (i32::from(i16::MIN), i32::from(i16::MAX))
    };
    code.extend([
        W::LocalGet(0),
        W::Call(decode),
        W::RefCastNonNull(HeapType::Concrete(integer)),
        W::StructGet {
            struct_type_index: integer,
            field_index: 0,
        },
        W::LocalTee(VALUE),
        W::I32Const(min),
        W::I32LtS,
        W::LocalGet(VALUE),
        W::I32Const(max),
        W::I32GtS,
        W::I32Or,
        W::If(BlockType::Empty),
        W::Call(concat::word("Value ", linker)),
        W::LocalGet(VALUE),
        W::Call(string),
        W::Call(concat::word(" out of range from input ", linker)),
        W::LocalGet(0),
        W::Call(linker.concatenate_strings(4)),
        W::LocalSet(MESSAGE),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NumberFormatException),
        W::LocalGet(MESSAGE),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(VALUE),
        W::Call(linker.wrapper_factory(primitive)),
    ]);
    Ok([ValType::I32, PAYLOAD])
}

pub(super) fn emit<R: Read + Seek>(
    primitive: Primitive,
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<[ValType; 6]> {
    let (units, length, cursor, current, negative, radix) = (1, 2, 3, 4, 5, 6);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let release = linker.classes.target_release();
    let null = linker.exception(Builtin::NullPointerException);
    let invalid = linker.exception(Builtin::NumberFormatException);
    code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
    if release >= 17 {
        let message = if release == 17 {
            "Cannot invoke \"String.isEmpty()\" because \"<parameter1>\" is null"
        } else {
            "Cannot invoke \"String.isEmpty()\" because \"nm\" is null"
        };
        let message = W::Call(concat::word(message, linker));
        exceptions::throw_new_with_message(null, message, code);
    } else {
        code.extend(exceptions::throw_new(null));
    }
    code.push(W::End);
    code.extend(standard::text(0, string, chars));
    code.extend([
        W::LocalTee(units),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::ArrayLen,
        W::LocalTee(length),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let empty = W::Call(concat::word("Zero length string", linker));
    exceptions::throw_new_with_message(invalid, empty, code);
    code.push(W::End);

    read_unit(chars, units, W::I32Const(0), code);
    code.extend([
        W::LocalTee(current),
        W::I32Const(i32::from(b'-')),
        W::I32Eq,
        W::LocalTee(negative),
        W::LocalGet(current),
        W::I32Const(i32::from(b'+')),
        W::I32Eq,
        W::I32Or,
        W::LocalSet(cursor),
        W::I32Const(10),
        W::LocalSet(radix),
        W::Block(BlockType::Empty),
        W::LocalGet(cursor),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(0),
    ]);
    read_unit(chars, units, W::LocalGet(cursor), code);
    code.extend([
        W::LocalTee(current),
        W::I32Const(i32::from(b'#')),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::I32Const(16),
        W::LocalSet(radix),
        W::LocalGet(cursor),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(cursor),
        W::Br(1),
        W::End,
        W::LocalGet(current),
        W::I32Const(i32::from(b'0')),
        W::I32Ne,
        W::BrIf(0),
        W::LocalGet(cursor),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(current),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(0),
    ]);
    read_unit(chars, units, W::LocalGet(current), code);
    code.extend([
        W::I32Const(0x20),
        W::I32Or,
        W::I32Const(i32::from(b'x')),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::I32Const(16),
        W::LocalSet(radix),
        W::LocalGet(current),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(cursor),
        W::Else,
        W::I32Const(8),
        W::LocalSet(radix),
        W::LocalGet(current),
        W::LocalSet(cursor),
        W::End,
        W::End,
        W::LocalGet(cursor),
        W::LocalGet(length),
        W::I32LtU,
        W::If(BlockType::Empty),
    ]);
    read_unit(chars, units, W::LocalGet(cursor), code);
    code.extend([
        W::LocalTee(current),
        W::I32Const(i32::from(b'+')),
        W::I32Eq,
        W::LocalGet(current),
        W::I32Const(i32::from(b'-')),
        W::I32Eq,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    let sign = W::Call(concat::word("Sign character in wrong position", linker));
    exceptions::throw_new_with_message(invalid, sign, code);
    code.extend([W::End, W::End]);

    let substring = virtual_call(
        Builtin::String,
        "substring",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let negative_prefix = W::Call(concat::word("-", linker));
    let concatenate = linker.concatenate_strings(2);
    let reference = MethodRef {
        class: primitive.wrapper().into(),
        name: "valueOf".into(),
        descriptor: format!("(Ljava/lang/String;I)L{};", primitive.wrapper()),
    };
    code.extend([
        W::LocalGet(0),
        W::LocalGet(cursor),
        W::Call(substring),
        W::LocalSet(units),
        W::LocalGet(negative),
        W::If(BlockType::Result(PAYLOAD)),
        negative_prefix,
        W::LocalGet(units),
        W::Call(concatenate),
        W::Else,
        W::LocalGet(units),
        W::End,
        W::LocalGet(radix),
        W::Call(linker.call(caller, &reference, false)?),
    ]);
    Ok([
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn read_unit(chars: u32, units: u32, index: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(units),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        index,
        W::ArrayGetU(chars),
    ]);
}
