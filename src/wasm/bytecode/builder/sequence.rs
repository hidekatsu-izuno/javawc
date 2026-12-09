use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::{LENGTH, Layout, UTF16, VALUE, checked_add, prepare_append};
use crate::wasm::bytecode::{
    concat::word,
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD, TAG},
    language::Class,
    link::{Linker, NULL_REF},
};

pub(super) fn append<R: Read + Seek>(
    layout: Layout,
    string: u32,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SOURCE: u32 = 1;
    const START: u32 = 2;
    const END: u32 = 3;
    const LENGTH_SOURCE: u32 = 4;
    const OFFSET: u32 = 5;
    const TOTAL: u32 = 6;
    const BUFFER: u32 = 7;
    const CAPACITY: u32 = 8;
    const GROWN: u32 = 9;
    const MESSAGE: u32 = 10;
    const CHARACTER: u32 = 11;

    let sequence = Builtin::Language(Class::CharSequence);
    let length = virtual_call(sequence, "length", "()I", linker)?;
    let char_at = virtual_call(sequence, "charAt", "(I)C", linker)?;
    code.extend([
        W::LocalGet(SOURCE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(word("null", linker)),
        W::LocalSet(SOURCE),
        W::End,
    ]);
    let mut locals = Vec::new();
    if !range {
        let class = linker.classes.builtin(layout.class).unwrap();
        let append_string = virtual_call(
            class,
            "append",
            &format!("(Ljava/lang/String;)L{};", class.name()),
            linker,
        )?;
        code.extend([
            W::LocalGet(SOURCE),
            W::RefTestNonNull(HeapType::Concrete(string)),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(SOURCE),
            W::Call(append_string),
            W::Return,
            W::End,
            W::LocalGet(SOURCE),
            W::Call(length),
            W::LocalSet(END),
        ]);
        locals.extend([ValType::I32, ValType::I32]);
    }
    code.extend([
        W::LocalGet(SOURCE),
        W::Call(length),
        W::LocalSet(LENGTH_SOURCE),
        W::LocalGet(START),
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(START),
        W::LocalGet(END),
        W::I32GtS,
        W::I32Or,
        W::LocalGet(END),
        W::LocalGet(LENGTH_SOURCE),
        W::I32GtS,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    let [start_text, end_text, length_text] = match linker.classes.target_release() {
        8 => ["start ", ", end ", ", s.length() "],
        11 | 17 => ["start ", ", end ", ", length "],
        _ => ["Range [", ", ", ") out of bounds for length "],
    };
    for (prefix, index) in [
        (start_text, START),
        (end_text, END),
        (length_text, LENGTH_SOURCE),
    ] {
        code.extend([
            W::Call(word(prefix, linker)),
            W::LocalGet(index),
            W::I64ExtendI32S,
            W::Call(linker.integral_chars()),
            layout.cast_chars(),
            W::StructNew(string),
        ]);
    }
    code.extend([W::Call(linker.concatenate_strings(6)), W::LocalSet(MESSAGE)]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IndexOutOfBoundsException),
        W::RefNull(NULL_REF),
        W::LocalGet(MESSAGE),
        true,
    ));
    code.extend([W::Throw(TAG), W::End]);

    layout.receiver(code);
    code.extend([
        layout.get(LENGTH),
        W::LocalTee(OFFSET),
        W::LocalGet(END),
        W::LocalGet(START),
        W::I32Sub,
    ]);
    checked_add(TOTAL, linker.exception(Builtin::OutOfMemoryError), code);
    prepare_append(layout, [BUFFER, OFFSET, TOTAL, CAPACITY, GROWN], code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(START),
        W::LocalGet(END),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(SOURCE),
        W::LocalGet(START),
        W::Call(char_at),
        W::LocalSet(CHARACTER),
    ]);
    // In these releases the compact-string copy restarts at the first unit
    // that forces the builder to switch to UTF-16.
    if reads_after_inflating(linker.classes.target_release()) {
        layout.receiver(code);
        code.extend([
            layout.get(UTF16),
            W::I32Eqz,
            W::LocalGet(CHARACTER),
            W::I32Const(255),
            W::I32GtU,
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        layout.store(VALUE, BUFFER, code);
        layout.store(LENGTH, OFFSET, code);
        set_utf16(layout, code);
        code.extend([
            W::LocalGet(SOURCE),
            W::LocalGet(START),
            W::Call(char_at),
            W::LocalSet(CHARACTER),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(BUFFER),
        layout.cast_chars(),
        W::LocalGet(OFFSET),
        W::LocalGet(CHARACTER),
        W::ArraySet(layout.chars),
        W::LocalGet(OFFSET),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(OFFSET),
        W::LocalGet(START),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(START),
        W::Br(0),
        W::End,
        W::End,
    ]);
    layout.store(VALUE, BUFFER, code);
    layout.store(LENGTH, TOTAL, code);
    code.push(W::LocalGet(0));
    locals.extend([
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ]);
    Ok(locals)
}

pub(super) fn reads_after_inflating(release: u16) -> bool {
    matches!(release, 11 | 17 | 21)
}

pub(super) fn track_encoding(
    layout: Layout,
    array: u32,
    length: u32,
    cursor: u32,
    code: &mut Vec<W<'static>>,
) {
    layout.receiver(code);
    code.extend([
        layout.get(UTF16),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(cursor),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(array),
        layout.cast_chars(),
        W::LocalGet(cursor),
        W::ArrayGetU(layout.chars),
        W::I32Const(255),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    set_utf16(layout, code);
    code.extend([
        W::Br(2),
        W::End,
        W::LocalGet(cursor),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(cursor),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

fn set_utf16(layout: Layout, code: &mut Vec<W<'static>>) {
    layout.receiver(code);
    code.extend([W::I32Const(1), layout.set(UTF16)]);
}
