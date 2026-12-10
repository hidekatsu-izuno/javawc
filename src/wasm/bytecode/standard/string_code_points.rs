use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::bytecode::{
    concat,
    exceptions::{self, Builtin, PAYLOAD},
    language::character::surrogate,
    link::Linker,
};

use super::{
    VALUE,
    string_ranges::{throw_index_message, throw_indices},
};

const SOURCE: u32 = 1;
const OFFSET: u32 = 2;
const COUNT: u32 = 3;
const END: u32 = 4;
const INDEX: u32 = 5;
const POINT: u32 = 6;
const UNITS: u32 = 7;
const OUTPUT: u32 = 8;
const WRITTEN: u32 = 9;

pub(super) fn before<R: Read + Seek>(
    string: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> [ValType; 5] {
    let (array, length, position, low, high) = (2, 3, 4, 5, 6);
    code.extend(super::text(0, string, chars));
    code.extend([
        W::LocalTee(array),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::ArrayLen,
        W::LocalSet(length),
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(position),
        W::LocalGet(length),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    let legacy = [("String index out of range: ", 1)];
    let modern = [("Index ", position), (" out of bounds for length ", length)];
    let parts: &[_] = if linker.classes.target_release() >= 21 {
        &modern
    } else {
        &legacy
    };
    throw_indices([string, chars], parts, linker, code);
    code.push(W::End);
    code.extend(super::unit(array, position, chars));
    code.extend([
        W::LocalTee(low),
        W::I32Const(0xdc00),
        W::I32Sub,
        W::I32Const(0x400),
        W::I32LtU,
        W::LocalGet(position),
        W::I32Eqz,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(position),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(position),
    ]);
    code.extend(super::unit(array, position, chars));
    code.extend([
        W::LocalTee(high),
        W::I32Const(0xd800),
        W::I32Sub,
        W::I32Const(0x400),
        W::I32LtU,
        W::If(BlockType::Empty),
    ]);
    super::super::language::character::combine_surrogates(high, low, code);
    code.extend([W::Return, W::End, W::End, W::LocalGet(low)]);
    [
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ]
}

pub(super) fn count<R: Read + Seek>(
    string: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> [ValType; 3] {
    let [begin, limit, array, end, unit] = [1, 2, 3, 4, 5];
    code.extend(super::text(0, string, chars));
    code.extend([
        W::LocalTee(array),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::ArrayLen,
        W::LocalTee(end),
        W::LocalGet(limit),
        W::I32LtU,
        W::LocalGet(begin),
        W::LocalGet(limit),
        W::I32GtU,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    if linker.classes.target_release() >= 21 {
        throw_index_message(
            Builtin::IndexOutOfBoundsException,
            [string, chars],
            &[
                ("Range [", begin),
                (", ", limit),
                (") out of bounds for length ", end),
            ],
            linker,
            code,
        );
    } else {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IndexOutOfBoundsException),
        ));
    }
    code.extend([
        W::End,
        W::LocalGet(limit),
        W::LocalTee(end),
        W::LocalGet(begin),
        W::I32Sub,
        W::LocalSet(limit),
    ]);
    super::super::language::character::array::count_range(
        chars,
        [array, begin, limit, end, unit],
        code,
    );
    [PAYLOAD, ValType::I32, ValType::I32]
}

pub(super) fn construct<R: Read + Seek>(
    string: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<[ValType; 6]> {
    let ints = linker.classes.load("[I")?;
    validate_range([string, chars, ints], linker, code);

    code.extend([
        W::LocalGet(COUNT),
        W::LocalSet(UNITS),
        W::LocalGet(OFFSET),
        W::LocalGet(COUNT),
        W::I32Add,
        W::LocalSet(END),
    ]);
    read_next_point(ints, code);
    code.extend([
        W::LocalGet(POINT),
        W::I32Const(0xffff),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(POINT),
        W::I32Const(0x10ffff),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    throw_index_message(
        Builtin::IllegalArgumentException,
        [string, chars],
        &[("", POINT)],
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(UNITS),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(UNITS),
        W::End,
    ]);
    advance_index(INDEX, code);
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(UNITS),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::OutOfMemoryError),
    ));
    code.extend([
        W::End,
        W::LocalGet(UNITS),
        W::ArrayNewDefault(chars),
        W::LocalSet(OUTPUT),
    ]);

    read_next_point(ints, code);
    output_slot(chars, code);
    code.extend([
        W::LocalGet(POINT),
        W::I32Const(0xffff),
        W::I32GtU,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    surrogate(POINT, true, code);
    code.extend([W::Else, W::LocalGet(POINT), W::End, W::ArraySet(chars)]);
    advance_index(WRITTEN, code);
    code.extend([
        W::LocalGet(POINT),
        W::I32Const(0xffff),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    output_slot(chars, code);
    surrogate(POINT, false, code);
    code.push(W::ArraySet(chars));
    advance_index(WRITTEN, code);
    code.push(W::End);
    advance_index(INDEX, code);
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(string)),
        W::LocalGet(OUTPUT),
        W::StructSet {
            struct_type_index: string,
            field_index: VALUE,
        },
    ]);
    Ok([
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
    ])
}

fn validate_range<R: Read + Seek>(
    [string, chars, ints]: [u32; 3],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let release = linker.classes.target_release();
    if release == 8 {
        for local in [OFFSET, COUNT] {
            code.extend([
                W::LocalGet(local),
                W::I32Const(0),
                W::I32LtS,
                W::If(BlockType::Empty),
            ]);
            throw_indices(
                [string, chars],
                &[("String index out of range: ", local)],
                linker,
                code,
            );
            code.push(W::End);
        }
    }

    code.extend([W::LocalGet(SOURCE), W::RefIsNull, W::If(BlockType::Empty)]);
    let null = linker.exception(Builtin::NullPointerException);
    if release >= 17 {
        let message = if release == 17 {
            "Cannot read the array length because \"<parameter1>\" is null"
        } else {
            "Cannot read the array length because \"codePoints\" is null"
        };
        let message = W::Call(concat::word(message, linker));
        exceptions::throw_new_with_message(null, message, code);
    } else {
        code.extend(exceptions::throw_new(null));
    }
    code.extend([
        W::End,
        W::LocalGet(SOURCE),
        W::RefCastNonNull(HeapType::Concrete(ints)),
        W::ArrayLen,
        W::LocalSet(END),
        W::LocalGet(OFFSET),
        W::LocalGet(END),
        W::I32GtU,
        W::LocalGet(COUNT),
        W::LocalGet(END),
        W::LocalGet(OFFSET),
        W::I32Sub,
        W::I32GtU,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    if release == 8 {
        code.extend([
            W::LocalGet(OFFSET),
            W::LocalGet(COUNT),
            W::I32Add,
            W::LocalSet(END),
        ]);
        throw_indices(
            [string, chars],
            &[("String index out of range: ", END)],
            linker,
            code,
        );
    } else if release <= 17 {
        throw_indices(
            [string, chars],
            &[("offset ", OFFSET), (", count ", COUNT), (", length ", END)],
            linker,
            code,
        );
    } else {
        throw_indices(
            [string, chars],
            &[
                ("Range [", OFFSET),
                (", ", OFFSET),
                (" + ", COUNT),
                (") out of bounds for length ", END),
            ],
            linker,
            code,
        );
    }
    code.push(W::End);
}

fn read_next_point(ints: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(OFFSET),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(END),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(SOURCE),
        W::RefCastNonNull(HeapType::Concrete(ints)),
        W::LocalGet(INDEX),
        W::ArrayGet(ints),
        W::LocalSet(POINT),
    ]);
}

fn output_slot(chars: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(OUTPUT),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::LocalGet(WRITTEN),
    ]);
}

fn advance_index(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
    ]);
}
