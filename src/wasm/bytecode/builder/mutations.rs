use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::bytecode::{
    concat::{self, Argument},
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
    standard::string_ranges::throw_indices,
};

use super::{LENGTH, Layout, VALUE, checked_add, prepare_append, prepare_growth, sequence};

pub(super) fn delete_char<R: Read + Seek>(
    layout: Layout,
    string: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> [ValType; 4] {
    let (index, length, buffer, after, remaining) = (1, 2, 3, 4, 5);
    require_index(layout, string, index, length, linker, code);
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(after),
    ]);
    erase(layout, [index, after, length, buffer, remaining], code);
    [ValType::I32, PAYLOAD, ValType::I32, ValType::I32]
}

pub(super) fn require_index<R: Read + Seek>(
    layout: Layout,
    string: u32,
    index: u32,
    length: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    layout.receiver(code);
    code.extend([
        layout.get(LENGTH),
        W::LocalSet(length),
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    let legacy = [("String index out of range: ", index)];
    let java11 = [("index ", index), (",length ", length)];
    let java17 = [("index ", index), (", length ", length)];
    let modern = [("Index ", index), (" out of bounds for length ", length)];
    let parts: &[_] = match linker.classes.target_release() {
        8 => &legacy,
        11 => &java11,
        17 => &java17,
        _ => &modern,
    };
    throw_indices([string, layout.chars], parts, linker, code);
    code.push(W::End);
}

pub(super) fn delete_range<R: Read + Seek>(
    layout: Layout,
    string: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> [ValType; 3] {
    let (start, end, length, buffer, remaining) = (1, 2, 3, 4, 5);
    range_bounds(layout, string, length, linker, code);
    erase(layout, [start, end, length, buffer, remaining], code);
    [ValType::I32, PAYLOAD, ValType::I32]
}

fn range_bounds<R: Read + Seek>(
    layout: Layout,
    string: u32,
    length: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let (start, end) = (1, 2);
    layout.receiver(code);
    code.extend([
        layout.get(LENGTH),
        W::LocalSet(length),
        W::LocalGet(length),
        W::LocalGet(end),
        W::LocalGet(end),
        W::LocalGet(length),
        W::I32GtS,
        W::Select,
        W::LocalSet(end),
        W::LocalGet(start),
        W::I32Const(0),
        W::I32LtS,
    ]);
    let release = linker.classes.target_release();
    if release == 8 {
        code.push(W::If(BlockType::Empty));
        throw_indices(
            [string, layout.chars],
            &[("String index out of range: ", start)],
            linker,
            code,
        );
        code.push(W::End);
    }
    code.extend([W::LocalGet(start), W::LocalGet(end), W::I32GtS]);
    if release != 8 {
        code.push(W::I32Or);
    }
    code.push(W::If(BlockType::Empty));
    if release == 8 {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::StringIndexOutOfBoundsException),
        ));
    } else {
        let parts = if release <= 17 {
            [("start ", start), (", end ", end), (", length ", length)]
        } else {
            [
                ("Range [", start),
                (", ", end),
                (") out of bounds for length ", length),
            ]
        };
        throw_indices([string, layout.chars], &parts, linker, code);
    }
    code.push(W::End);
}

fn erase(
    layout: Layout,
    [start, end, length, buffer, remaining]: [u32; 5],
    code: &mut Vec<W<'static>>,
) {
    layout.receiver(code);
    code.extend([
        layout.get(VALUE),
        W::LocalSet(buffer),
        W::LocalGet(length),
        W::LocalGet(end),
        W::I32Sub,
        W::LocalSet(remaining),
    ]);
    layout.copy_range(
        buffer,
        W::LocalGet(start),
        buffer,
        W::LocalGet(end),
        remaining,
        code,
    );
    layout.receiver(code);
    code.extend([
        W::LocalGet(start),
        W::LocalGet(remaining),
        W::I32Add,
        layout.set(LENGTH),
        W::LocalGet(0),
    ]);
}

pub(super) fn splice_string<R: Read + Seek>(
    layout: Layout,
    string: u32,
    replace: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<[ValType; 9]> {
    let offset = 1;
    let end = if replace { 2 } else { offset };
    let argument = end + 1;
    let [
        length,
        source,
        added,
        total,
        buffer,
        capacity,
        grown,
        tail,
        after,
    ] = std::array::from_fn(|i| argument + 1 + i as u32);
    if replace {
        range_bounds(layout, string, length, linker, code);
        crate::wasm::bytecode::documents::nonnull(argument, linker, code);
    } else {
        layout.receiver(code);
        code.extend([layout.get(LENGTH), W::LocalSet(length)]);
        insertion_bounds(layout, string, [offset, length], false, linker, code);
    }

    concat::argument_chars(
        Argument::String,
        argument,
        string,
        layout.chars,
        linker,
        code,
    )?;
    code.extend([
        W::LocalTee(source),
        layout.cast_chars(),
        W::ArrayLen,
        W::LocalTee(added),
        W::LocalGet(length),
    ]);
    if replace {
        code.extend([W::LocalGet(end), W::LocalGet(offset), W::I32Sub, W::I32Sub]);
    }
    checked_add(total, linker.exception(Builtin::OutOfMemoryError), code);
    prepare_append(layout, [buffer, length, total, capacity, grown], code);
    shift_tail(
        layout,
        [buffer, length, offset, end, tail, after],
        W::LocalGet(added),
        code,
    );
    layout.copy(buffer, W::LocalGet(offset), source, added, code);
    layout.store(VALUE, buffer, code);
    layout.store(LENGTH, total, code);
    if sequence::reads_after_inflating(linker.classes.target_release()) {
        sequence::track_encoding(layout, source, W::I32Const(0), added, capacity, code);
    }
    code.push(W::LocalGet(0));
    Ok([
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}

pub(super) fn insert_char<R: Read + Seek>(
    layout: Layout,
    string: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> [ValType; 7] {
    let (offset, unit, length, total, buffer, capacity, grown, tail, after) =
        (1, 2, 3, 4, 5, 6, 7, 8, 9);
    let release = linker.classes.target_release();
    layout.receiver(code);
    code.extend([layout.get(LENGTH), W::LocalSet(length)]);
    if release > 8 {
        insertion_bounds(layout, string, [offset, length], true, linker, code);
    }
    code.extend([W::I32Const(1), W::LocalGet(length)]);
    checked_add(total, linker.exception(Builtin::OutOfMemoryError), code);
    if release >= 25 {
        layout.receiver(code);
        code.extend([
            layout.get(VALUE),
            W::LocalTee(buffer),
            layout.cast_chars(),
            W::ArrayLen,
            W::LocalGet(total),
            W::I32LtS,
            W::LocalGet(unit),
            W::I32Const(255),
            W::I32GtU,
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        sequence::track_encoding(layout, buffer, W::I32Const(0), length, tail, code);
        code.push(W::End);
    }
    prepare_growth(
        layout,
        [buffer, length, total, capacity, grown],
        (release >= 25).then_some(unit),
        code,
    );
    if release == 8 {
        layout.store(VALUE, buffer, code);
        insertion_bounds(layout, string, [offset, length], true, linker, code);
    }
    shift_tail(
        layout,
        [buffer, length, offset, offset, tail, after],
        W::I32Const(1),
        code,
    );
    code.extend([
        W::LocalGet(buffer),
        layout.cast_chars(),
        W::LocalGet(offset),
        W::LocalGet(unit),
        W::ArraySet(layout.chars),
    ]);
    layout.store(VALUE, buffer, code);
    layout.store(LENGTH, total, code);
    code.extend([
        W::LocalGet(unit),
        W::I32Const(255),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    sequence::set_utf16(layout, code);
    code.extend([W::End, W::LocalGet(0)]);
    [
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ]
}

pub(super) fn insertion_bounds<R: Read + Seek>(
    layout: Layout,
    string: u32,
    [offset, length]: [u32; 2],
    char_argument: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(offset),
        W::LocalGet(length),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    let legacy = [("String index out of range: ", offset)];
    let java11 = [("offset ", offset), (",length ", length)];
    let java17 = [("offset ", offset), (", length ", length)];
    let modern = [
        ("Range [", offset),
        (", ", length),
        (") out of bounds for length ", length),
    ];
    let parts: &[_] = match linker.classes.target_release() {
        8 if char_argument => {
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::ArrayIndexOutOfBoundsException),
            ));
            code.push(W::End);
            return;
        }
        8 => &legacy,
        11 => &java11,
        17 => &java17,
        _ => &modern,
    };
    throw_indices([string, layout.chars], parts, linker, code);
    code.push(W::End);
}

fn shift_tail(
    layout: Layout,
    [buffer, length, offset, end, tail, after]: [u32; 6],
    added: W<'static>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(length),
        W::LocalGet(end),
        W::I32Sub,
        W::LocalSet(tail),
        W::LocalGet(offset),
        added,
        W::I32Add,
        W::LocalSet(after),
    ]);
    layout.copy_range(
        buffer,
        W::LocalGet(after),
        buffer,
        W::LocalGet(end),
        tail,
        code,
    );
}
