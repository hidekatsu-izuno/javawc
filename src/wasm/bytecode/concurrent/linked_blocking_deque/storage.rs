//! Linked deque nodes retain the traversal direction required by weak iterators.

use super::{Class, FIELDS, FIRST, LAST, SIZE};
use crate::wasm::bytecode::{
    documents::{cast, field},
    exceptions::{Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W};

pub(super) const ITEM: u32 = 0;
pub(super) const PREVIOUS: u32 = 1;
pub(super) const NEXT: u32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Side {
    First,
    Last,
}

impl Side {
    pub(super) fn end(self) -> u32 {
        match self {
            Self::First => FIRST,
            Self::Last => LAST,
        }
    }

    pub(super) fn other(self) -> u32 {
        match self {
            Self::First => LAST,
            Self::Last => FIRST,
        }
    }

    pub(super) fn advance(self) -> u32 {
        match self {
            Self::First => NEXT,
            Self::Last => PREVIOUS,
        }
    }

    pub(super) fn retreat(self) -> u32 {
        match self {
            Self::First => PREVIOUS,
            Self::Last => NEXT,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub(super) deque: u32,
    pub(super) node: u32,
    pub(super) bounded: bool,
}

impl Layout {
    pub(super) fn load<R: Read + Seek>(linker: &mut Linker<R>) -> Self {
        Self {
            deque: linker
                .classes
                .load_builtin(Builtin::Concurrent(Class::LinkedBlockingDeque)),
            node: linker.builtin_instance(Builtin::Concurrent(Class::LinkedDequeNode)),
            bounded: true,
        }
    }

    pub(super) fn unbounded<R: Read + Seek>(linker: &mut Linker<R>) -> Self {
        Self {
            deque: linker
                .classes
                .load_builtin(Builtin::Concurrent(Class::ConcurrentLinkedDeque)),
            node: linker.builtin_instance(Builtin::Concurrent(Class::ConcurrentDequeNode)),
            bounded: false,
        }
    }

    pub(super) fn append(
        self,
        side: Side,
        owner: u32,
        value: u32,
        old: u32,
        node: u32,
        code: &mut Vec<W<'static>>,
    ) {
        field(self.deque, side.end(), owner, code);
        code.push(W::LocalSet(old));
        code.push(W::LocalGet(value));
        match side {
            Side::First => code.extend([W::RefNull(NULL_REF), W::LocalGet(old)]),
            Side::Last => code.extend([W::LocalGet(old), W::RefNull(NULL_REF)]),
        }
        code.extend([W::StructNew(self.node), W::LocalSet(node)]);
        put(self.deque, side.end(), owner, W::LocalGet(node), code);
        code.extend([W::LocalGet(old), W::RefIsNull, W::If(BlockType::Empty)]);
        put(self.deque, side.other(), owner, W::LocalGet(node), code);
        code.push(W::Else);
        put(self.node, side.retreat(), old, W::LocalGet(node), code);
        code.push(W::End);
        self.resize(owner, 1, code);
    }

    pub(super) fn unlink(
        self,
        owner: u32,
        cell: u32,
        [previous, next]: [u32; 2],
        side: Option<Side>,
        code: &mut Vec<W<'static>>,
    ) {
        field(self.node, PREVIOUS, cell, code);
        code.push(W::LocalSet(previous));
        field(self.node, NEXT, cell, code);
        code.push(W::LocalSet(next));
        code.extend([W::LocalGet(previous), W::RefIsNull, W::If(BlockType::Empty)]);
        put(self.deque, FIRST, owner, W::LocalGet(next), code);
        code.push(W::Else);
        put(self.node, NEXT, previous, W::LocalGet(next), code);
        code.push(W::End);
        code.extend([W::LocalGet(next), W::RefIsNull, W::If(BlockType::Empty)]);
        put(self.deque, LAST, owner, W::LocalGet(previous), code);
        code.push(W::Else);
        put(self.node, PREVIOUS, next, W::LocalGet(previous), code);
        code.push(W::End);
        put(self.node, ITEM, cell, W::RefNull(NULL_REF), code);

        // An iterator on a removed endpoint can resume at the current end.
        // An iterator on a removed middle node can continue from its neighbor.
        if !matches!(side, Some(Side::Last)) {
            code.extend([W::LocalGet(previous), W::RefIsNull, W::If(BlockType::Empty)]);
            put(self.node, NEXT, cell, W::LocalGet(cell), code);
            code.push(W::End);
        }
        if !matches!(side, Some(Side::First)) {
            code.extend([W::LocalGet(next), W::RefIsNull]);
            if side.is_none() {
                code.extend([W::LocalGet(previous), W::RefIsNull, W::I32Eqz, W::I32And]);
            }
            code.push(W::If(BlockType::Empty));
            put(self.node, PREVIOUS, cell, W::LocalGet(cell), code);
            code.push(W::End);
        }
        self.resize(owner, -1, code);
    }

    fn resize(self, owner: u32, change: i32, code: &mut Vec<W<'static>>) {
        let size = if self.bounded {
            SIZE
        } else {
            super::unbounded::SIZE
        };
        code.extend([W::LocalGet(owner), cast(self.deque)]);
        field(self.deque, size, owner, code);
        code.extend([
            W::I32Const(change),
            W::I32Add,
            W::StructSet {
                struct_type_index: self.deque,
                field_index: size,
            },
        ]);
    }
}

pub(super) fn put(
    class: u32,
    offset: u32,
    receiver: u32,
    value: W<'static>,
    code: &mut Vec<W<'static>>,
) {
    debug_assert!(offset < FIELDS.len() as u32);
    code.extend([
        W::LocalGet(receiver),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: offset,
        },
    ]);
}

pub(in crate::wasm::bytecode::concurrent) const NODE_FIELDS: &[wasm_encoder::ValType] =
    &[PAYLOAD; 3];
