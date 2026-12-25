//! Stable bottom-up merge sort over a range of a WasmGC reference array.

use super::*;

use wasm_encoder::RefType;

use crate::wasm::bytecode::{
    Signature, Value, language::comparator::order::NATURAL,
};

const INPUT: u32 = 0;
const FROM: u32 = 1;
const UNTIL: u32 = 2;
const COMPARATOR: u32 = 3;
const SOURCE: u32 = 4;
const TARGET: u32 = 5;
const SOURCE_OFFSET: u32 = 6;
const TARGET_OFFSET: u32 = 7;
const LENGTH: u32 = 8;
const WIDTH: u32 = 9;
const START: u32 = 10;
const MIDDLE: u32 = 11;
const END: u32 = 12;
const LEFT: u32 = 13;
const RIGHT: u32 = 14;
const INDEX: u32 = 15;
const FIRST: u32 = 16;
const SECOND: u32 = 17;
const IS_NATURAL: u32 = 18;

pub(super) fn emit<R: Read + Seek>(linker: &mut Linker<R>) -> Result<(Signature, Body)> {
    let array = references(linker)?;
    let array_ref = ValType::Ref(RefType {
        nullable: true,
        heap_type: HeapType::Concrete(array),
    });
    let string = linker.runtime_string();
    let natural_comparator = linker.classes.load_builtin(NATURAL);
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
    let (string_compare, _) = linker.special_call(
        string,
        &MethodRef {
            class: Builtin::String.name().into(),
            name: "compareTo".into(),
            descriptor: "(Ljava/lang/String;)I".into(),
        },
        false,
    )?;
    let mut code = vec![
        W::LocalGet(UNTIL),
        W::LocalGet(FROM),
        W::I32Sub,
        W::LocalTee(LENGTH),
        W::I32Const(2),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(COMPARATOR),
        W::RefIsNull,
        W::LocalGet(COMPARATOR),
        W::RefTestNonNull(HeapType::Concrete(natural_comparator)),
        W::I32Or,
        W::LocalSet(IS_NATURAL),
        W::LocalGet(INPUT),
        cast(array),
        W::LocalSet(SOURCE),
        W::LocalGet(FROM),
        W::LocalSet(SOURCE_OFFSET),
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
        W::LocalGet(INDEX),
        W::LocalGet(TARGET_OFFSET),
        W::I32Add,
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
        W::LocalGet(IS_NATURAL),
        W::LocalGet(SECOND),
        W::RefTestNonNull(HeapType::Concrete(string)),
        W::I32And,
        W::LocalGet(FIRST),
        W::RefTestNonNull(HeapType::Concrete(string)),
        W::I32And,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(SECOND),
        W::LocalGet(FIRST),
        W::Call(string_compare),
        W::Else,
        W::LocalGet(COMPARATOR),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(SECOND),
    ]);
    linker.checked_cast(comparable, SECOND, &mut code);
    code.extend([
        W::LocalGet(FIRST),
        W::Call(natural),
        W::Else,
        W::LocalGet(COMPARATOR),
        W::LocalGet(SECOND),
        W::LocalGet(FIRST),
        W::Call(compare),
        W::End,
        W::End,
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(FIRST),
        W::LocalGet(LEFT),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(LEFT),
        W::Else,
        W::LocalGet(SECOND),
        W::LocalGet(RIGHT),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(RIGHT),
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
        W::LocalGet(SOURCE_OFFSET),
        W::LocalGet(TARGET_OFFSET),
        W::LocalSet(SOURCE_OFFSET),
        W::LocalSet(TARGET_OFFSET),
        W::LocalGet(WIDTH),
        W::I32Const(1),
        W::I32Shl,
        W::LocalSet(WIDTH),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TARGET),
        W::LocalGet(INPUT),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(INPUT),
        cast(array),
        W::LocalGet(FROM),
        W::LocalGet(SOURCE),
        W::I32Const(0),
        W::LocalGet(LENGTH),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::End,
        W::End,
    ]);
    let locals = [array_ref, array_ref]
        .into_iter()
        .chain([ValType::I32; 10])
        .chain([PAYLOAD, PAYLOAD, ValType::I32]);
    Ok((
        Signature {
            params: vec![
                Value::Ref(array),
                Value::Int,
                Value::Int,
                Value::Ref(ordering),
            ],
            result: None,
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

fn element(array: u32, cursor: u32) -> [W<'static>; 5] {
    [
        W::LocalGet(SOURCE),
        W::LocalGet(cursor),
        W::LocalGet(SOURCE_OFFSET),
        W::I32Add,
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
