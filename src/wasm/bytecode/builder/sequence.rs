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

pub(super) fn write<R: Read + Seek>(
    layout: Layout,
    string: u32,
    range: bool,
    insert: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // insert has one extra argument, the destination index.
    let source = 1 + u32::from(insert);
    let [
        start,
        end,
        length_source,
        offset,
        total,
        buffer,
        capacity,
        grown,
        message,
        character,
    ] = std::array::from_fn(|i| source + 1 + i as u32);
    let release = linker.classes.target_release();
    let sequence = Builtin::Language(Class::CharSequence);
    let length = virtual_call(sequence, "length", "()I", linker)?;
    let char_at = virtual_call(sequence, "charAt", "(I)C", linker)?;
    code.extend([
        W::LocalGet(source),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(word("null", linker)),
        W::LocalSet(source),
        W::End,
    ]);
    let mut locals = Vec::new();
    if !range {
        if !insert {
            let class = linker.classes.builtin(layout.class).unwrap();
            let append_string = virtual_call(
                class,
                "append",
                &format!("(Ljava/lang/String;)L{};", class.name()),
                linker,
            )?;
            code.extend([
                W::LocalGet(source),
                W::RefTestNonNull(HeapType::Concrete(string)),
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::LocalGet(source),
                W::Call(append_string),
                W::Return,
                W::End,
            ]);
        }
        code.extend([W::LocalGet(source), W::Call(length), W::LocalSet(end)]);
        locals.extend([ValType::I32, ValType::I32]);
    }
    if insert {
        layout.receiver(code);
        code.extend([layout.get(LENGTH), W::LocalSet(offset)]);
        if release == 8 {
            code.extend([
                W::LocalGet(1),
                W::LocalGet(offset),
                W::I32GtU,
                W::If(BlockType::Empty),
            ]);
            throw_index_message(
                Builtin::IndexOutOfBoundsException,
                [string, layout.chars],
                &[("dstOffset ", 1)],
                linker,
                code,
            );
            code.push(W::End);
        } else {
            super::mutations::insertion_bounds(layout, string, [1, offset], false, linker, code);
        }
    }
    let read_length = [
        W::LocalGet(source),
        W::Call(length),
        W::LocalSet(length_source),
    ];
    if release != 8 {
        code.extend(read_length.clone());
    }
    code.extend([
        W::LocalGet(start),
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(start),
        W::LocalGet(end),
        W::I32GtS,
        W::I32Or,
    ]);
    if release == 8 {
        // Java 8 short-circuits before s.length() and calls it again for the message.
        code.extend([
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
        ]);
        code.extend(read_length.clone());
    }
    code.extend([
        W::LocalGet(end),
        W::LocalGet(length_source),
        W::I32GtS,
        if release == 8 { W::End } else { W::I32Or },
        W::If(BlockType::Empty),
    ]);
    if release == 8 {
        code.extend(read_length);
    }
    let [start_text, end_text, length_text] = match linker.classes.target_release() {
        8 => ["start ", ", end ", ", s.length() "],
        11 | 17 => ["start ", ", end ", ", length "],
        _ => ["Range [", ", ", ") out of bounds for length "],
    };
    for (prefix, index) in [
        (start_text, start),
        (end_text, end),
        (length_text, length_source),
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
    code.extend([W::Call(linker.concatenate_strings(6)), W::LocalSet(message)]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IndexOutOfBoundsException),
        W::RefNull(NULL_REF),
        W::LocalGet(message),
        true,
    ));
    code.extend([W::Throw(TAG), W::End]);

    layout.receiver(code);
    code.extend([
        layout.get(LENGTH),
        W::LocalTee(offset),
        W::LocalGet(end),
        W::LocalGet(start),
        W::I32Sub,
    ]);
    checked_add(total, linker.exception(Builtin::OutOfMemoryError), code);
    if insert {
        // A user-defined length() can shrink the destination after checkOffset.
        // Never pass a negative tail length to Wasm array.copy.
        code.extend([
            W::LocalGet(1),
            W::LocalGet(offset),
            W::I32GtU,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ArrayIndexOutOfBoundsException),
        ));
        code.push(W::End);
    }
    prepare_append(layout, [buffer, offset, total, capacity, grown], code);
    if insert {
        // Shift before invoking charAt so an aliased source sees the live contents.
        code.extend([
            W::LocalGet(offset),
            W::LocalGet(1),
            W::I32Sub,
            W::LocalSet(capacity),
            W::LocalGet(total),
            W::LocalGet(capacity),
            W::I32Sub,
            W::LocalSet(offset),
        ]);
        layout.copy_range(
            buffer,
            W::LocalGet(offset),
            buffer,
            W::LocalGet(1),
            capacity,
            code,
        );
        code.extend([W::LocalGet(1), W::LocalSet(offset)]);
    }
    // Java 25 publishes new storage only after all source reads succeed.
    // Earlier releases expose growth immediately, even if charAt throws.
    let inflated = length_source;
    if release >= 25 {
        code.extend([W::I32Const(0), W::LocalSet(inflated)]);
    } else {
        layout.store(VALUE, buffer, code);
        if insert && release >= 11 {
            layout.store(LENGTH, total, code);
        }
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(start),
        W::LocalGet(end),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(source),
        W::LocalGet(start),
        W::Call(char_at),
        W::LocalSet(character),
    ]);
    // In these releases the compact-string copy restarts at the first unit
    // that forces the builder to switch to UTF-16.
    if reads_after_inflating(linker.classes.target_release()) {
        layout.receiver(code);
        code.extend([
            layout.get(UTF16),
            W::I32Eqz,
            W::LocalGet(character),
            W::I32Const(255),
            W::I32GtU,
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        layout.store(VALUE, buffer, code);
        if !insert {
            layout.store(LENGTH, offset, code);
        }
        set_utf16(layout, code);
        code.extend([
            W::LocalGet(source),
            W::LocalGet(start),
            W::Call(char_at),
            W::LocalSet(character),
            W::End,
        ]);
    } else if release >= 25 && insert {
        // Inflation detaches the rest of the writes from the original array.
        // A capacity increase already detached it before the shift.
        code.extend([
            W::LocalGet(character),
            W::I32Const(255),
            W::I32GtU,
            W::LocalGet(inflated),
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::LocalSet(inflated),
            W::LocalGet(grown),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        // The shifted tail still contains every original unit. Check the
        // existing encoding lazily, only when a wide character is encountered.
        track_encoding(layout, buffer, W::I32Const(0), total, capacity, code);
        layout.receiver(code);
        code.extend([
            layout.get(UTF16),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(buffer),
            layout.cast_chars(),
            W::ArrayLen,
            W::ArrayNewDefault(layout.chars),
            W::LocalSet(grown),
        ]);
        layout.copy(grown, W::I32Const(0), buffer, total, code);
        code.extend([
            W::LocalGet(grown),
            W::LocalSet(buffer),
            W::End,
            W::End,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(buffer),
        layout.cast_chars(),
        W::LocalGet(offset),
        W::LocalGet(character),
        W::ArraySet(layout.chars),
        W::LocalGet(offset),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(offset),
        W::LocalGet(start),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(start),
        W::Br(0),
        W::End,
        W::End,
    ]);
    layout.store(VALUE, buffer, code);
    layout.store(LENGTH, total, code);
    if release >= 25 && insert {
        code.extend([W::LocalGet(inflated), W::If(BlockType::Empty)]);
        set_utf16(layout, code);
        code.push(W::End);
    }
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
