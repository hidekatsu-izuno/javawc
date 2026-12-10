use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use super::{
    super::code_point_range, Builtin, Linker, array_index, array_length, combine_surrogates,
    exceptions, indexed_array, throw_index_message,
};

pub(in crate::wasm::bytecode::language) fn code_point_at<R: Read + Seek>(
    limited: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<[ValType; 4]> {
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let (array, index) = (0, 1);
    let length = if limited { 3 } else { 2 };
    let limit = if limited { 2 } else { length };
    let (unit, partner, next) = (length + 1, length + 2, length + 3);
    if limited {
        let modern = linker.classes.target_release() >= 21;
        let bounds = linker.exception(Builtin::IndexOutOfBoundsException);
        code.extend([
            W::LocalGet(index),
            W::LocalGet(limit),
            W::I32GeS,
            W::LocalGet(if modern { index } else { limit }),
            W::I32Const(0),
            W::I32LtS,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(bounds));
        code.push(W::End);
        array_length(array, chars, false, linker, code);
        code.extend([
            W::LocalTee(length),
            W::LocalGet(limit),
            W::I32LtU,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(bounds));
        code.push(W::End);
        if modern {
            array_index(array, chars, index, code);
        } else {
            indexed_array([array, index, length], [string, chars], linker, code);
        }
    } else {
        array_length(array, chars, false, linker, code);
        code.push(W::LocalSet(length));
        indexed_array([array, index, length], [string, chars], linker, code);
    }
    code.extend([W::ArrayGetU(chars), W::LocalSet(unit)]);
    code_point_range(unit, 0xd800, 0xdbff, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(next),
        W::LocalGet(limit),
        W::I32LtU,
        W::If(BlockType::Empty),
    ]);
    array_index(array, chars, next, code);
    code.extend([W::ArrayGetU(chars), W::LocalSet(partner)]);
    code_point_range(partner, 0xdc00, 0xdfff, code);
    code.push(W::If(BlockType::Empty));
    combine_surrogates(unit, partner, code);
    code.extend([W::Return, W::End, W::End, W::End, W::LocalGet(unit)]);
    Ok([ValType::I32; 4])
}

pub(in crate::wasm::bytecode::language) fn code_point_count<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<[ValType; 2]> {
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let (array, offset, count, end, unit) = (0, 1, 2, 3, 4);
    array_length(array, chars, false, linker, code);
    code.extend([
        W::LocalSet(end),
        W::LocalGet(offset),
        W::LocalGet(end),
        W::I32GtU,
        W::LocalGet(count),
        W::LocalGet(end),
        W::LocalGet(offset),
        W::I32Sub,
        W::I32GtU,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    if linker.classes.target_release() >= 21 {
        throw_index_message(
            Builtin::IndexOutOfBoundsException,
            [string, chars],
            &[
                ("Range [", offset),
                (", ", offset),
                (" + ", count),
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
        W::LocalGet(offset),
        W::LocalGet(count),
        W::I32Add,
        W::LocalSet(end),
    ]);
    count_range(chars, [array, offset, count, end, unit], code);
    Ok([ValType::I32; 2])
}

pub(in crate::wasm::bytecode) fn count_range(
    chars: u32,
    [array, offset, count, end, unit]: [u32; 5],
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(offset),
        W::LocalGet(end),
        W::I32GeU,
        W::BrIf(1),
    ]);
    array_index(array, chars, offset, code);
    code.extend([
        W::ArrayGetU(chars),
        W::LocalSet(unit),
        W::LocalGet(offset),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(offset),
        W::LocalGet(end),
        W::I32GeU,
        W::BrIf(1),
    ]);
    code_point_range(unit, 0xd800, 0xdbff, code);
    code.extend([W::I32Eqz, W::BrIf(0)]);
    array_index(array, chars, offset, code);
    code.extend([W::ArrayGetU(chars), W::LocalSet(unit)]);
    code_point_range(unit, 0xdc00, 0xdfff, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(offset),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(offset),
        W::LocalGet(count),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(count),
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(count),
    ]);
}
