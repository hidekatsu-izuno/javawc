//! Stable bottom-up merge sort over a privately buffered reference array.

use super::*;

use crate::wasm::bytecode::{Signature, Value};

const INPUT: u32 = 0;
const COMPARATOR: u32 = 1;
const SOURCE: u32 = 2;
const TARGET: u32 = 3;
const LENGTH: u32 = 4;
const WIDTH: u32 = 5;
const START: u32 = 6;
const MIDDLE: u32 = 7;
const END: u32 = 8;
const LEFT: u32 = 9;
const RIGHT: u32 = 10;
const INDEX: u32 = 11;
const FIRST: u32 = 12;
const SECOND: u32 = 13;

pub(super) fn emit<R: Read + Seek>(linker: &mut Linker<R>) -> Result<(Signature, Body)> {
    let array = references(linker)?;
    let ordering = linker.classes.load("java/util/Comparator")?;
    let comparable = linker.classes.load("java/lang/Comparable")?;
    let compare = call(
        "java/util/Comparator",
        "compare",
        "(Ljava/lang/Object;Ljava/lang/Object;)I",
        linker,
    )?;
    let natural = call(
        "java/lang/Comparable",
        "compareTo",
        "(Ljava/lang/Object;)I",
        linker,
    )?;
    let mut code = vec![
        W::LocalGet(INPUT),
        W::LocalTee(SOURCE),
        cast(array),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::I32Const(2),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(SOURCE),
        W::Return,
        W::End,
        W::LocalGet(LENGTH),
        W::ArrayNewDefault(array),
        W::LocalSet(TARGET),
        W::I32Const(1),
        W::LocalSet(WIDTH),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(WIDTH),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::I32Const(0),
        W::LocalSet(START),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(START),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
    ];
    bounded_end(START, MIDDLE, &mut code);
    bounded_end(MIDDLE, END, &mut code);
    code.extend([
        W::LocalGet(START),
        W::LocalTee(INDEX),
        W::LocalSet(LEFT),
        W::LocalGet(MIDDLE),
        W::LocalSet(RIGHT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(END),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(TARGET),
        cast(array),
        W::LocalGet(INDEX),
        W::LocalGet(LEFT),
        W::LocalGet(MIDDLE),
        W::I32GeU,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    take(array, RIGHT, &mut code);
    code.extend([
        W::Else,
        W::LocalGet(RIGHT),
        W::LocalGet(END),
        W::I32GeU,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    take(array, LEFT, &mut code);
    code.push(W::Else);
    code.extend(element(array, LEFT));
    code.push(W::LocalSet(FIRST));
    code.extend(element(array, RIGHT));
    code.push(W::LocalSet(SECOND));
    code.extend([
        W::LocalGet(COMPARATOR),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(FIRST),
    ]);
    linker.checked_cast(comparable, FIRST, &mut code);
    code.extend([
        W::LocalGet(SECOND),
        W::Call(natural),
        W::Else,
        W::LocalGet(COMPARATOR),
        W::LocalGet(FIRST),
        W::LocalGet(SECOND),
        W::Call(compare),
        W::End,
        W::I32Const(0),
        W::I32LeS,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    take(array, LEFT, &mut code);
    code.push(W::Else);
    take(array, RIGHT, &mut code);
    code.extend([
        W::End,
        W::End,
        W::End,
        W::ArraySet(array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(END),
        W::LocalSet(START),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(SOURCE),
        W::LocalGet(TARGET),
        W::LocalSet(SOURCE),
        W::LocalSet(TARGET),
        W::LocalGet(WIDTH),
        W::I32Const(1),
        W::I32Shl,
        W::LocalSet(WIDTH),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(SOURCE),
        W::End,
    ]);
    let locals = [PAYLOAD, PAYLOAD]
        .into_iter()
        .chain([ValType::I32; 8])
        .chain([PAYLOAD, PAYLOAD]);
    Ok((
        Signature {
            params: vec![Value::Ref(array), Value::Ref(ordering)],
            result: Some(Value::Ref(array)),
        },
        Body::new(locals, code),
    ))
}

fn bounded_end(start: u32, end: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(start),
        W::LocalGet(WIDTH),
        W::I32Add,
        W::LocalTee(end),
        W::LocalGet(LENGTH),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(LENGTH),
        W::LocalSet(end),
        W::End,
    ]);
}

fn element(array: u32, cursor: u32) -> [W<'static>; 4] {
    [
        W::LocalGet(SOURCE),
        cast(array),
        W::LocalGet(cursor),
        W::ArrayGet(array),
    ]
}

fn take(array: u32, cursor: u32, code: &mut Vec<W<'static>>) {
    code.extend(element(array, cursor));
    code.extend([
        W::LocalGet(cursor),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(cursor),
    ]);
}
