//! JSTL escapes five ASCII characters. Work on the Java UTF-16 backing
//! array directly to preserve isolated surrogates as well as valid pairs.
use super::emit::cast;
use crate::wasm::bytecode::{
    concat::word,
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
    standard,
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

const SOURCE: u32 = 2;
const DEST: u32 = 3;
const LENGTH: u32 = 4;
const INDEX: u32 = 5;
const UNIT: u32 = 6;
const START: u32 = 7;
const OFFSET: u32 = 8;
const SIZE: u32 = 9;

use crate::java::compiler::emit::jsp::XML_ESCAPES;

fn copy_run(chars: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(DEST),
        cast(chars),
        W::LocalGet(OFFSET),
        W::LocalGet(SOURCE),
        cast(chars),
        W::LocalGet(START),
        W::LocalGet(INDEX),
        W::LocalGet(START),
        W::I32Sub,
        W::ArrayCopy {
            array_type_index_dst: chars,
            array_type_index_src: chars,
        },
        W::LocalGet(OFFSET),
        W::LocalGet(INDEX),
        W::LocalGet(START),
        W::I32Sub,
        W::I32Add,
        W::LocalSet(OFFSET),
    ]);
}

pub(super) fn emit<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = l.classes.load("[C")?;
    let string = l.runtime_string();
    c.extend([
        W::LocalGet(1),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    c.extend(standard::text(0, string, chars));
    c.extend([
        W::LocalTee(SOURCE),
        cast(chars),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::I64ExtendI32U,
        W::LocalSet(SIZE),
    ]);
    // Count once, then copy complete runs around escapes into one array.
    for write in [false, true] {
        if write {
            c.extend([
                W::LocalGet(SIZE),
                W::LocalGet(LENGTH),
                W::I64ExtendI32U,
                W::I64Eq,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::Return,
                W::End,
                W::LocalGet(SIZE),
                W::I64Const(i32::MAX as i64),
                W::I64GtU,
                W::If(BlockType::Empty),
            ]);
            c.extend(exceptions::throw_new(
                l.exception(Builtin::OutOfMemoryError),
            ));
            c.extend([
                W::End,
                W::LocalGet(SIZE),
                W::I32WrapI64,
                W::ArrayNewDefault(chars),
                W::LocalSet(DEST),
                W::I32Const(0),
                W::LocalSet(INDEX),
            ]);
        }
        c.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
            W::LocalGet(LENGTH),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(SOURCE),
            cast(chars),
            W::LocalGet(INDEX),
            W::ArrayGetU(chars),
            W::LocalTee(UNIT),
            W::I32Const(b'>' as i32),
            W::I32LeU,
            W::If(BlockType::Empty),
        ]);
        for (unit, entity) in XML_ESCAPES {
            c.extend([
                W::LocalGet(UNIT),
                W::I32Const(unit as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            if write {
                copy_run(chars, c);
                c.extend([
                    W::LocalGet(DEST),
                    cast(chars),
                    W::LocalGet(OFFSET),
                    W::Call(word(entity, l)),
                ]);
                c.extend(standard::backing(string, chars));
                c.extend([
                    W::I32Const(0),
                    W::I32Const(entity.len() as i32),
                    W::ArrayCopy {
                        array_type_index_dst: chars,
                        array_type_index_src: chars,
                    },
                    W::LocalGet(OFFSET),
                    W::I32Const(entity.len() as i32),
                    W::I32Add,
                    W::LocalSet(OFFSET),
                    W::LocalGet(INDEX),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(START),
                ]);
            } else {
                c.extend([
                    W::LocalGet(SIZE),
                    W::I64Const(entity.len() as i64 - 1),
                    W::I64Add,
                    W::LocalSet(SIZE),
                ]);
            }
            c.extend([W::Br(1), W::End]);
        }
        c.extend([
            W::End,
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    copy_run(chars, c);
    c.extend([W::LocalGet(DEST), W::StructNew(string)]);
    let mut locals = vec![PAYLOAD, PAYLOAD];
    locals.extend([ValType::I32; 5]);
    locals.push(ValType::I64);
    Ok(locals)
}
