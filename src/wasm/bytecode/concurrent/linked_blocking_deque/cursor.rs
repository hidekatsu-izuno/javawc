//! Forward and reverse weakly consistent linked-deque iterators.

use super::{
    Class, NOT_FULL,
    storage::{ITEM, Layout, Side, put},
};
use crate::wasm::bytecode::{
    concurrent::array_blocking_queue::signal,
    documents::{field, throw},
    exceptions::{Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

pub(in crate::wasm::bytecode::concurrent) const FIELDS: &[ValType] = &[PAYLOAD; 4];
const OWNER: u32 = 0;
const NEXT_NODE: u32 = 1;
const NEXT_ITEM: u32 = 2;
const LAST: u32 = 3;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    HasNext,
    Next(Side),
    Remove,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        layout: Layout,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::HasNext => {
                field(class, NEXT_NODE, 0, code);
                code.extend([W::RefIsNull, W::I32Eqz]);
                Ok(vec![])
            }
            Self::Next(side) => advance(class, layout, side, linker, code),
            Self::Remove => remove(class, layout, linker, code),
        }
    }
}

pub(super) fn create<R: Read + Seek>(
    layout: Layout,
    side: Side,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let class = linker.builtin_instance(Builtin::Concurrent(match (layout.bounded, side) {
        (true, Side::First) => Class::LinkedDequeIterator,
        (true, Side::Last) => Class::LinkedDequeDescendingIterator,
        (false, Side::First) => Class::ConcurrentDequeIterator,
        (false, Side::Last) => Class::ConcurrentDequeDescendingIterator,
    }));
    code.push(W::LocalGet(0));
    field(layout.deque, side.end(), 0, code);
    code.push(W::LocalTee(1));
    read_item_or_null(layout, 1, code);
    code.extend([W::RefNull(NULL_REF), W::StructNew(class)]);
    vec![PAYLOAD]
}

fn read_item_or_null(layout: Layout, node: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(node),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    field(layout.node, ITEM, node, code);
    code.push(W::End);
}

fn advance<R: Read + Seek>(
    class: u32,
    layout: Layout,
    side: Side,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OWNER_LOCAL: u32 = 1;
    const NODE: u32 = 2;
    const FOLLOWING: u32 = 3;
    const ITEM_VALUE: u32 = 4;
    field(class, NEXT_NODE, 0, code);
    code.extend([W::LocalTee(NODE), W::RefIsNull, W::If(BlockType::Empty)]);
    throw(Builtin::NoSuchElementException, linker, code);
    code.push(W::End);
    put(class, LAST, 0, W::LocalGet(NODE), code);
    field(class, NEXT_ITEM, 0, code);
    code.push(W::LocalSet(ITEM_VALUE));
    field(class, OWNER, 0, code);
    code.extend([
        W::LocalSet(OWNER_LOCAL),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    field(layout.node, side.advance(), NODE, code);
    code.extend([
        W::LocalTee(FOLLOWING),
        W::LocalGet(NODE),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    field(layout.deque, side.end(), OWNER_LOCAL, code);
    code.extend([
        W::LocalSet(FOLLOWING),
        W::End,
        W::LocalGet(FOLLOWING),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(layout.node, ITEM, FOLLOWING, code);
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(FOLLOWING),
        W::LocalSet(NODE),
        W::Br(0),
        W::End,
        W::End,
    ]);
    put(class, NEXT_NODE, 0, W::LocalGet(FOLLOWING), code);
    code.extend([
        W::LocalGet(0),
        crate::wasm::bytecode::documents::cast(class),
    ]);
    read_item_or_null(layout, FOLLOWING, code);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: NEXT_ITEM,
    });
    code.push(W::LocalGet(ITEM_VALUE));
    Ok(vec![PAYLOAD; 4])
}

fn remove<R: Read + Seek>(
    class: u32,
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CELL: u32 = 1;
    const OWNER_LOCAL: u32 = 2;
    field(class, LAST, 0, code);
    code.extend([W::LocalTee(CELL), W::RefIsNull, W::If(BlockType::Empty)]);
    throw(Builtin::IllegalStateException, linker, code);
    code.push(W::End);
    put(class, LAST, 0, W::RefNull(NULL_REF), code);
    field(layout.node, ITEM, CELL, code);
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    field(class, OWNER, 0, code);
    code.push(W::LocalSet(OWNER_LOCAL));
    layout.unlink(OWNER_LOCAL, CELL, [3, 4], None, code);
    if layout.bounded {
        signal(layout.deque, OWNER_LOCAL, NOT_FULL, false, linker, code)?;
    }
    code.push(W::End);
    Ok(vec![PAYLOAD; 4])
}
