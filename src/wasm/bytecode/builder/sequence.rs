use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::{DEFAULT_CAPACITY, LENGTH, Layout, UTF16, VALUE, checked_add, prepare_append};
use crate::wasm::bytecode::{
    concat::word,
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD, TAG},
    language::Class,
    link::{Linker, NULL_REF},
    standard::string_ranges::throw_index_message,
};

pub(super) fn construct<R: Read + Seek>(
    layout: Layout,
    string: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<[ValType; 4]> {
    let (length, capacity, dest, source) = (2, 3, 4, 5);
    let target = linker.classes.builtin(layout.class).expect("builder class");
    let sequence = Builtin::Language(Class::CharSequence);
    let read_length = virtual_call(sequence, "length", "()I", linker)?;
    let release = linker.classes.target_release();
    code.extend([W::LocalGet(1), W::Call(read_length), W::LocalSet(length)]);
    if release >= 17 {
        code.extend([
            W::LocalGet(length),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        throw_index_message(
            Builtin::NegativeArraySizeException,
            [string, layout.chars],
            &[("Negative length: ", length)],
            linker,
            code,
        );
        code.extend([W::End, W::LocalGet(length), W::I32Const(DEFAULT_CAPACITY)]);
        checked_add(capacity, linker.exception(Builtin::OutOfMemoryError), code);
        code.push(W::LocalGet(capacity));
    } else {
        code.extend([
            W::LocalGet(length),
            W::I32Const(DEFAULT_CAPACITY),
            W::I32Add,
            W::LocalTee(capacity),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        if release == 8 {
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::NegativeArraySizeException),
            ));
        } else {
            throw_index_message(
                Builtin::NegativeArraySizeException,
                [string, layout.chars],
                &[("", capacity)],
                linker,
                code,
            );
        }
        code.extend([W::End, W::LocalGet(capacity)]);
    }
    code.extend([W::ArrayNewDefault(layout.chars), W::LocalSet(dest)]);
    layout.store(VALUE, dest, code);

    let parent = linker.classes.load_builtin(Builtin::AbstractStringBuilder);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(parent)),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::RefCastNonNull(HeapType::Concrete(parent)),
        W::StructGet {
            struct_type_index: parent,
            field_index: VALUE,
        },
        W::LocalSet(source),
    ]);
    layout.copy(dest, W::I32Const(0), source, length, code);
    layout.store(LENGTH, length, code);
    if reads_after_inflating(release) {
        layout.receiver(code);
        code.extend([
            W::LocalGet(1),
            W::RefCastNonNull(HeapType::Concrete(parent)),
            W::StructGet {
                struct_type_index: parent,
                field_index: UTF16,
            },
            layout.set(UTF16),
        ]);
    }
    code.extend([W::Return, W::End]);

    let append = virtual_call(
        target,
        "append",
        &format!("(Ljava/lang/CharSequence;)L{};", target.name()),
        linker,
    )?;
    code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(append), W::Drop]);
    Ok([ValType::I32, ValType::I32, PAYLOAD, PAYLOAD])
}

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
    start: W<'static>,
    end: u32,
    cursor: u32,
    code: &mut Vec<W<'static>>,
) {
    layout.receiver(code);
    code.extend([
        layout.get(UTF16),
        W::I32Eqz,
        W::If(BlockType::Empty),
        start,
        W::LocalSet(cursor),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::LocalGet(end),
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

pub(super) fn set_utf16(layout: Layout, code: &mut Vec<W<'static>>) {
    layout.receiver(code);
    code.extend([W::I32Const(1), layout.set(UTF16)]);
}
