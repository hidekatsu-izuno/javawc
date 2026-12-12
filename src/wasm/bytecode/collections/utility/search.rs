//! Binary and contiguous sublist searches on indexed and sequential lists.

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

pub(super) fn sublist<R: Read + Seek>(
    class: u32,
    last: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    const SOURCE: u32 = 0;
    const TARGET: u32 = 1;
    const LENGTH: u32 = 2;
    const WIDTH: u32 = 3;
    const LIMIT: u32 = 4;
    const BASE: u32 = 5;
    const OFFSET: u32 = 6;
    const FROM: u32 = 7;
    const PATTERN: u32 = 8;
    const NEEDLE: u32 = 9;
    const VALUE: u32 = 10;

    let list = Class::List.name();
    let random = linker.classes.load(Class::RandomAccess.name())?;
    let size = interface_call(class, list, "size", "()I", linker)?;
    let get = interface_call(class, list, "get", "(I)Ljava/lang/Object;", linker)?;
    let start = interface_call(class, list, "listIterator", LIST_ITERATOR, linker)?;
    let next = interface_call(class, Class::Iterator.name(), "next", NEXT, linker)?;
    let previous = interface_call(class, Class::ListIterator.name(), "previous", NEXT, linker)?;
    let equals = linker
        .virtual_call(
            class,
            &MethodRef {
                class: "java/lang/Object".into(),
                name: "equals".into(),
                descriptor: OBJECT_TEST.into(),
            },
            false,
        )?
        .0;

    code.extend([
        W::LocalGet(SOURCE),
        W::Call(size),
        W::LocalSet(LENGTH),
        W::LocalGet(TARGET),
        W::Call(size),
        W::LocalSet(WIDTH),
        W::LocalGet(LENGTH),
        W::LocalGet(WIDTH),
        W::I32Sub,
        W::LocalSet(LIMIT),
    ]);
    if last {
        code.extend([W::LocalGet(LIMIT), W::LocalSet(BASE)]);
    }
    // OpenJDK uses indexed access for small lists. Reverse search only
    // checks the source marker, even when the target is sequential.
    code.extend([
        W::LocalGet(LENGTH),
        W::I32Const(35),
        W::I32LtS,
        W::LocalGet(SOURCE),
    ]);
    linker.type_test(random, &mut code);
    if !last {
        code.push(W::LocalGet(TARGET));
        linker.type_test(random, &mut code);
        code.push(W::I32And);
    }
    code.extend([W::I32Or, W::If(BlockType::Empty)]);
    for sequential in [false, true] {
        if sequential {
            code.push(W::Else);
            if last {
                let at = interface_call(class, list, "listIterator", INDEXED_ITERATOR, linker)?;
                code.extend([
                    W::LocalGet(LIMIT),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                    W::I32Const(-1),
                    W::Return,
                    W::End,
                    W::LocalGet(SOURCE),
                    W::LocalGet(BASE),
                    W::Call(at),
                ]);
            } else {
                code.extend([W::LocalGet(SOURCE), W::Call(start)]);
            }
            code.push(W::LocalSet(FROM));
        }
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(BASE),
        ]);
        if last {
            code.extend([W::I32Const(0), W::I32LtS]);
        } else {
            code.extend([W::LocalGet(LIMIT), W::I32GtS]);
        }
        code.push(W::BrIf(1));
        if sequential {
            code.extend([W::LocalGet(TARGET), W::Call(start), W::LocalSet(PATTERN)]);
        }
        code.extend([
            W::I32Const(0),
            W::LocalSet(OFFSET),
            W::Loop(BlockType::Empty),
            W::LocalGet(OFFSET),
            W::LocalGet(WIDTH),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(BASE),
            W::Return,
            W::End,
        ]);
        if sequential {
            code.extend([
                W::LocalGet(PATTERN),
                W::Call(next),
                W::LocalSet(NEEDLE),
                W::LocalGet(FROM),
                W::Call(next),
            ]);
        } else {
            code.extend([
                W::LocalGet(TARGET),
                W::LocalGet(OFFSET),
                W::Call(get),
                W::LocalSet(NEEDLE),
                W::LocalGet(SOURCE),
                W::LocalGet(BASE),
                W::LocalGet(OFFSET),
                W::I32Add,
                W::Call(get),
            ]);
        }
        code.push(W::LocalSet(VALUE));
        nullable_equals(NEEDLE, VALUE, equals, &mut code);
        code.extend([
            W::LocalGet(OFFSET),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(OFFSET),
            W::BrIf(0),
            W::End,
        ]);
        if sequential {
            // OFFSET includes the mismatching pair. Move the source cursor
            // back to the start of the next overlapping candidate.
            if last {
                code.extend([W::LocalGet(BASE), W::I32Eqz, W::BrIf(1)]);
            }
            code.extend([
                W::Loop(BlockType::Empty),
                W::LocalGet(OFFSET),
                W::I32Const(if last { -1 } else { 1 }),
                W::I32GtS,
                W::If(BlockType::Empty),
                W::LocalGet(FROM),
                W::Call(previous),
                W::Drop,
                W::LocalGet(OFFSET),
                W::I32Const(1),
                W::I32Sub,
                W::LocalSet(OFFSET),
                W::Br(1),
                W::End,
                W::End,
            ]);
        }
        code.extend([
            W::LocalGet(BASE),
            W::I32Const(if last { -1 } else { 1 }),
            W::I32Add,
            W::LocalSet(BASE),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    code.extend([W::End, W::I32Const(-1), W::End]);
    Ok(Body::new(
        [ValType::I32; 5].into_iter().chain([PAYLOAD; 4]),
        code,
    ))
}
