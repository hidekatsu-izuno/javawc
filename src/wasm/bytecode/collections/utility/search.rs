//! Binary search of indexed and sequential lists.

use super::*;
use crate::wasm::bytecode::language::comparator::compare_for_search;

const THRESHOLD: i32 = 5000;

pub(super) fn binary<R: Read + Seek>(
    class: u32,
    comparator: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    const LIST: u32 = 0;
    const KEY: u32 = 1;
    let comp = comparator.then_some(2);
    let low = 2 + u32::from(comparator);
    let (high, mid, order, sequential, position, cursor, value) = (
        low + 1,
        low + 2,
        low + 3,
        low + 4,
        low + 5,
        low + 6,
        low + 7,
    );
    let list = Class::List.name();
    let iterator = Class::ListIterator.name();
    let random = linker.classes.load(Class::RandomAccess.name())?;
    let size = interface_call(class, list, "size", "()I", linker)?;
    let indexed = interface_call(class, list, "get", "(I)Ljava/lang/Object;", linker)?;
    let start = interface_call(class, list, "listIterator", LIST_ITERATOR, linker)?;
    let next_index = interface_call(class, iterator, "nextIndex", "()I", linker)?;
    let next = interface_call(class, Class::Iterator.name(), "next", NEXT, linker)?;
    let previous = interface_call(class, iterator, "previous", NEXT, linker)?;

    code.push(W::LocalGet(LIST));
    linker.type_test(random, &mut code);
    code.extend([
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(LIST),
        W::Call(size),
        W::I32Const(THRESHOLD),
        W::I32GeS,
        W::End,
        W::LocalSet(sequential),
        W::LocalGet(LIST),
        W::Call(size),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(high),
        W::LocalGet(sequential),
        W::If(BlockType::Empty),
        W::LocalGet(LIST),
        W::Call(start),
        W::LocalSet(cursor),
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(low),
        W::LocalGet(high),
        W::I32GtS,
        W::BrIf(1),
        W::LocalGet(low),
        W::LocalGet(high),
        W::I32Add,
        W::I32Const(1),
        W::I32ShrU,
        W::LocalSet(mid),
        W::LocalGet(sequential),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(LIST),
        W::LocalGet(mid),
        W::Call(indexed),
        W::LocalSet(value),
        W::Else,
        W::LocalGet(cursor),
        W::Call(next_index),
        W::LocalTee(position),
        W::LocalGet(mid),
        W::I32LeS,
        W::If(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::Call(next),
        W::LocalSet(value),
        W::LocalGet(position),
        W::LocalGet(position),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(position),
        W::LocalGet(mid),
        W::I32LtS,
        W::BrIf(0),
        W::End,
        W::Else,
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::Call(previous),
        W::LocalSet(value),
        W::LocalGet(position),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(position),
        W::LocalGet(mid),
        W::I32GtS,
        W::BrIf(0),
        W::End,
        W::End,
        W::End,
    ]);
    compare_for_search(value, KEY, comp, linker, &mut code)?;
    code.extend([
        W::LocalTee(order),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(mid),
        W::Return,
        W::End,
        W::LocalGet(order),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(mid),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(low),
        W::Else,
        W::LocalGet(mid),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(high),
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(low),
        W::I32Const(-1),
        W::I32Xor,
        W::End,
    ]);
    Ok(Body::new(
        [ValType::I32; 6].into_iter().chain([PAYLOAD; 2]),
        code,
    ))
}
