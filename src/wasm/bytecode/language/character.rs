use std::io::{Read, Seek};

pub(in crate::wasm::bytecode) mod array;
pub(super) mod traversal;

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::bytecode::{
    boxing::Primitive,
    concat,
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
    standard::string_ranges::throw_index_message,
};

pub(in crate::wasm::bytecode) fn validate_code_point<R: Read + Seek>(
    caller: u32,
    point: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(point),
        W::I32Const(0x10ffff),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    let invalid = linker.exception(Builtin::IllegalArgumentException);
    if linker.classes.target_release() == 8 {
        code.extend(exceptions::throw_new(invalid));
    } else {
        let hex = static_call(
            caller,
            Builtin::Wrapper(Primitive::Int),
            "toHexString",
            "(I)Ljava/lang/String;",
            linker,
        )?;
        let uppercase = virtual_call(
            Builtin::String,
            "toUpperCase",
            "()Ljava/lang/String;",
            linker,
        )?;
        let message = W::Call(linker.concatenate_strings(2));
        let [cause, suppressed, detail, flags, trace, throwable] =
            exceptions::new_throwable(invalid, W::RefNull(NULL_REF), message, true);
        code.extend([
            cause,
            suppressed,
            W::Call(concat::word("Not a valid Unicode code point: 0x", linker)),
            W::LocalGet(point),
            W::Call(hex),
            W::Call(uppercase),
            detail,
            flags,
            trace,
            throwable,
            W::Throw(exceptions::TAG),
        ]);
    }
    code.push(W::End);
    Ok(())
}

pub(in crate::wasm::bytecode) fn surrogate(point: u32, high: bool, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(point));
    if high {
        code.extend([
            W::I32Const(10),
            W::I32ShrU,
            W::I32Const(0xd800 - (0x10000 >> 10)),
            W::I32Add,
            W::I32Const(0xffff),
            W::I32And,
        ]);
    } else {
        code.extend([W::I32Const(0x3ff), W::I32And, W::I32Const(0xdc00), W::I32Or]);
    }
}

pub(in crate::wasm::bytecode) fn combine_surrogates(high: u32, low: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(high),
        W::I32Const(0xd800),
        W::I32Sub,
        W::I32Const(10),
        W::I32Shl,
        W::LocalGet(low),
        W::I32Const(0xdc00),
        W::I32Sub,
        W::I32Add,
        W::I32Const(0x10000),
        W::I32Add,
    ]);
}

pub(super) fn to_chars<R: Read + Seek>(
    caller: u32,
    write_destination: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<&'static [ValType]> {
    let chars = linker.classes.load("[C")?;
    validate_code_point(caller, 0, linker, code)?;
    if !write_destination {
        code.extend([
            W::LocalGet(0),
            W::I32Const(0x10000),
            W::I32LtU,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(0),
            W::ArrayNewFixed {
                array_type_index: chars,
                array_size: 1,
            },
            W::Else,
        ]);
        surrogate(0, true, code);
        surrogate(0, false, code);
        code.extend([
            W::ArrayNewFixed {
                array_type_index: chars,
                array_size: 2,
            },
            W::End,
        ]);
        return Ok(&[]);
    }

    let [destination, index, length, low_index] = [1, 2, 3, 4];
    let string = linker.runtime_string();
    array_length(destination, chars, true, linker, code);
    code.extend([
        W::LocalSet(length),
        W::LocalGet(0),
        W::I32Const(0x10000),
        W::I32LtU,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    indexed_array([destination, index, length], [string, chars], linker, code);
    code.extend([W::LocalGet(0), W::ArraySet(chars), W::I32Const(1), W::Else]);

    // The JDK stores the low surrogate first, so a negative start can update slot zero.
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(low_index),
    ]);
    indexed_array(
        [destination, low_index, length],
        [string, chars],
        linker,
        code,
    );
    surrogate(0, false, code);
    code.push(W::ArraySet(chars));
    indexed_array([destination, index, length], [string, chars], linker, code);
    surrogate(0, true, code);
    code.extend([W::ArraySet(chars), W::I32Const(2), W::End]);
    Ok(&[ValType::I32, ValType::I32])
}

fn array_length<R: Read + Seek>(
    array: u32,
    chars: u32,
    store: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let release = linker.classes.target_release();
    let null = linker.exception(Builtin::NullPointerException);
    code.extend([W::LocalGet(array), W::RefIsNull, W::If(BlockType::Empty)]);
    if release >= 17 {
        let message = match (store, release == 17) {
            (true, true) => "Cannot store to char array because \"<parameter2>\" is null",
            (true, false) => "Cannot store to char array because \"dst\" is null",
            (false, true) => "Cannot read the array length because \"<parameter1>\" is null",
            (false, false) => "Cannot read the array length because \"a\" is null",
        };
        let message = W::Call(concat::word(message, linker));
        exceptions::throw_new_with_message(null, message, code);
    } else {
        code.extend(exceptions::throw_new(null));
    }
    code.extend([
        W::End,
        W::LocalGet(array),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::ArrayLen,
    ]);
}

fn array_index(array: u32, chars: u32, index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(array),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::LocalGet(index),
    ]);
}

fn indexed_array<R: Read + Seek>(
    [array, index, length]: [u32; 3],
    [string, chars]: [u32; 2],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    let legacy = [("", index)];
    let modern = [("Index ", index), (" out of bounds for length ", length)];
    let parts: &[_] = if linker.classes.target_release() == 8 {
        &legacy
    } else {
        &modern
    };
    throw_index_message(
        Builtin::ArrayIndexOutOfBoundsException,
        [string, chars],
        parts,
        linker,
        code,
    );
    code.push(W::End);
    array_index(array, chars, index, code);
}
