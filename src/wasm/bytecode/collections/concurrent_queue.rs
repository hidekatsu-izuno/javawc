//! ConcurrentLinkedQueue over guest-owned nodes and weakly consistent cursors.

pub(in crate::wasm::bytecode) mod split;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::bytecode::{
    Body,
    documents::{field, nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
};

use super::{Class, Class::*, HAS_NEXT, ITERATOR, NEXT};

const HEAD: u32 = 0;
const TAIL: u32 = 1;
const SIZE: u32 = 2;
const ITEM: u32 = 0;
const SUCCESSOR: u32 = 1;
const PREDECESSOR: u32 = 2;
const OWNER: u32 = 0;
const NEXT_NODE: u32 = 1;
const NEXT_ITEM: u32 = 2;
const LAST_NODE: u32 = 3;
const ADD: &str = "(Ljava/lang/Object;)Z";
const BULK: &str = "(Ljava/util/Collection;)Z";

pub(super) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, ValType::I32];
pub(super) const NODE_FIELDS: &[ValType] = &[PAYLOAD; 3];
pub(super) const ITERATOR_FIELDS: &[ValType] = &[PAYLOAD; 4];
pub(super) use split::FIELDS as SPLITERATOR_FIELDS;

const QUEUE: Builtin = Builtin::Collections(ConcurrentLinkedQueue);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Add,
    Offer,
    AddAll,
    Head(bool),
    Size,
    Empty,
    Find(bool),
    Clear,
    Iterator,
    HasNext,
    Next,
    Remove,
    Split(split::Method),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ConcurrentLinkedQueue, "<init>", "()V") => Self::Init(false),
        (ConcurrentLinkedQueue, "<init>", "(Ljava/util/Collection;)V") => Self::Init(true),
        (ConcurrentLinkedQueue, "add", ADD) => Self::Add,
        (ConcurrentLinkedQueue, "offer", ADD) => Self::Offer,
        (ConcurrentLinkedQueue, "addAll", BULK) => Self::AddAll,
        (ConcurrentLinkedQueue, "poll" | "peek", NEXT) => Self::Head(name == "poll"),
        (ConcurrentLinkedQueue, "size", "()I") => Self::Size,
        (ConcurrentLinkedQueue, "isEmpty", HAS_NEXT) => Self::Empty,
        (ConcurrentLinkedQueue, "contains" | "remove", ADD) => Self::Find(name == "remove"),
        (ConcurrentLinkedQueue, "clear", "()V") => Self::Clear,
        (ConcurrentLinkedQueue, "iterator", ITERATOR) => Self::Iterator,
        (ConcurrentLinkedQueueIterator, "hasNext", HAS_NEXT) => Self::HasNext,
        (ConcurrentLinkedQueueIterator, "next", NEXT) => Self::Next,
        (ConcurrentLinkedQueueIterator, "remove", "()V") => Self::Remove,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| split::Method::operation(class, name, descriptor).map(Self::Split))
    }

    pub(super) fn signatures(
        class: Class,
    ) -> impl std::iter::Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class).chain(split::Method::operation_signatures(class))
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let layout = Layout {
            queue: linker.classes.load_builtin(QUEUE),
            node: linker.builtin_instance(Builtin::Collections(ConcurrentLinkedQueueNode)),
        };
        let locals = match self {
            Self::Init(false) => vec![],
            Self::Init(true) | Self::AddAll => {
                bulk(layout, matches!(self, Self::AddAll), linker, &mut code)?
            }
            Self::Add => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(QUEUE, "offer", ADD, linker)?),
                ]);
                vec![]
            }
            Self::Offer => {
                nonnull(1, linker, &mut code);
                layout.node(1, &mut code);
                code.push(W::LocalSet(2));
                layout.append(2, 2, 3, 4, W::I32Const(1), &mut code);
                code.push(W::I32Const(1));
                vec![PAYLOAD; 3]
            }
            Self::Head(remove) => {
                field(class, HEAD, 0, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    null(),
                    W::Return,
                    W::End,
                ]);
                field(layout.node, ITEM, 1, &mut code);
                if remove {
                    code.push(W::LocalSet(2));
                    layout.unlink(0, 1, 3, 4, &mut code);
                    code.extend([W::Drop, W::LocalGet(2)]);
                    vec![PAYLOAD; 4]
                } else {
                    vec![PAYLOAD]
                }
            }
            Self::Size | Self::Empty => {
                field(class, SIZE, 0, &mut code);
                if matches!(self, Self::Empty) {
                    code.push(W::I32Eqz);
                }
                vec![]
            }
            Self::Find(remove) => find(layout, remove, linker, &mut code)?,
            Self::Clear => {
                field(class, HEAD, 0, &mut code);
                code.extend([
                    W::LocalSet(1),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::BrIf(1),
                ]);
                layout.unlink(0, 1, 2, 3, &mut code);
                code.push(W::Drop);
                field(layout.node, SUCCESSOR, 1, &mut code);
                code.extend([W::LocalSet(1), W::Br(0), W::End, W::End]);
                vec![PAYLOAD; 3]
            }
            Self::Iterator => {
                let iterator =
                    linker.builtin_instance(Builtin::Collections(ConcurrentLinkedQueueIterator));
                field(class, HEAD, 0, &mut code);
                code.extend([
                    W::LocalSet(1),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    null(),
                    W::Else,
                ]);
                field(layout.node, ITEM, 1, &mut code);
                code.extend([W::End, null(), W::StructNew(iterator)]);
                vec![PAYLOAD]
            }
            Self::HasNext => {
                field(class, NEXT_ITEM, 0, &mut code);
                code.extend([W::RefIsNull, W::I32Eqz]);
                vec![]
            }
            Self::Next => next(layout, class, linker, &mut code),
            Self::Remove => {
                field(class, LAST_NODE, 0, &mut code);
                code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
                raise(Builtin::IllegalStateException, linker, &mut code);
                code.push(W::End);
                field(class, OWNER, 0, &mut code);
                code.push(W::LocalSet(2));
                layout.unlink(2, 1, 3, 4, &mut code);
                code.push(W::Drop);
                put(class, LAST_NODE, 0, [null()], &mut code);
                vec![PAYLOAD; 4]
            }
            Self::Split(method) => method.emit(class, layout.into(), linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

#[derive(Clone, Copy)]
struct Layout {
    queue: u32,
    node: u32,
}

impl Layout {
    fn node(self, item: u32, code: &mut Vec<W<'static>>) {
        code.extend([W::LocalGet(item), null(), null(), W::StructNew(self.node)]);
    }

    fn append(
        self,
        first: u32,
        last: u32,
        tail: u32,
        predecessor: u32,
        count: W<'static>,
        code: &mut Vec<W<'static>>,
    ) {
        field(self.queue, TAIL, 0, code);
        code.extend([W::LocalTee(tail), W::RefIsNull, W::If(BlockType::Empty)]);
        put(self.queue, HEAD, 0, [W::LocalGet(first)], code);
        code.push(W::Else);
        put(self.node, SUCCESSOR, tail, [W::LocalGet(first)], code);
        field(self.node, ITEM, tail, code);
        code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
        // Retire the old tombstone only after linking its successor for cached iterators.
        field(self.node, PREDECESSOR, tail, code);
        code.push(W::LocalSet(predecessor));
        self.relink(0, first, predecessor, code);
        put(self.node, PREDECESSOR, tail, [null()], code);
        code.push(W::Else);
        put(self.node, PREDECESSOR, first, [W::LocalGet(tail)], code);
        code.extend([W::End, W::End]);
        put(self.queue, TAIL, 0, [W::LocalGet(last)], code);
        let mut size = Vec::new();
        field(self.queue, SIZE, 0, &mut size);
        size.extend([count, W::I32Add]);
        put(self.queue, SIZE, 0, size, code);
    }

    fn unlink(
        self,
        owner: u32,
        node: u32,
        predecessor: u32,
        successor: u32,
        code: &mut Vec<W<'static>>,
    ) {
        field(self.node, ITEM, node, code);
        code.extend([
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(0),
            W::Else,
        ]);
        put(self.node, ITEM, node, [null()], code);
        field(self.node, SUCCESSOR, node, code);
        code.extend([
            W::LocalTee(successor),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        field(self.node, PREDECESSOR, node, code);
        code.push(W::LocalSet(predecessor));
        self.relink(owner, successor, predecessor, code);
        put(self.node, PREDECESSOR, node, [null()], code);
        code.push(W::End);
        let mut size = Vec::new();
        field(self.queue, SIZE, owner, &mut size);
        size.extend([W::I32Const(1), W::I32Sub]);
        put(self.queue, SIZE, owner, size, code);
        code.extend([W::I32Const(1), W::End]);
    }

    fn relink(self, owner: u32, next: u32, previous: u32, code: &mut Vec<W<'static>>) {
        put(self.node, PREDECESSOR, next, [W::LocalGet(previous)], code);
        code.extend([W::LocalGet(previous), W::RefIsNull, W::If(BlockType::Empty)]);
        put(self.queue, HEAD, owner, [W::LocalGet(next)], code);
        code.push(W::Else);
        put(self.node, SUCCESSOR, previous, [W::LocalGet(next)], code);
        code.push(W::End);
    }
}

fn bulk<R: Read + Seek>(
    layout: Layout,
    append: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (iterator, first, last, item, node, count) = (2, 3, 4, 5, 6, 7);
    let (tail, predecessor) = (8, 9);
    nonnull(1, linker, code);
    if append {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        raise(Builtin::IllegalArgumentException, linker, code);
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Collections(Collection),
            "iterator",
            ITERATOR,
            linker,
        )?),
        W::LocalSet(iterator),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(iterator),
        W::Call(virtual_call(
            Builtin::Collections(Iterator),
            "hasNext",
            HAS_NEXT,
            linker,
        )?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(iterator),
        W::Call(virtual_call(
            Builtin::Collections(Iterator),
            "next",
            NEXT,
            linker,
        )?),
        W::LocalSet(item),
    ]);
    nonnull(item, linker, code);
    layout.node(item, code);
    code.extend([
        W::LocalSet(node),
        W::LocalGet(last),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(node),
        W::LocalSet(first),
        W::Else,
    ]);
    put(layout.node, SUCCESSOR, last, [W::LocalGet(node)], code);
    put(layout.node, PREDECESSOR, node, [W::LocalGet(last)], code);
    code.extend([
        W::End,
        W::LocalGet(node),
        W::LocalSet(last),
        W::LocalGet(count),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(count),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(first),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    if append {
        code.push(W::I32Const(0));
    }
    code.extend([W::Return, W::End]);
    layout.append(first, last, tail, predecessor, W::LocalGet(count), code);
    if append {
        code.push(W::I32Const(1));
    }
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn find<R: Read + Seek>(
    layout: Layout,
    remove: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (node, item, previous, next) = (2, 3, 4, 5);
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    field(layout.queue, HEAD, 0, code);
    code.extend([
        W::LocalSet(node),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(node),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(layout.node, ITEM, node, code);
    code.extend([
        W::LocalTee(item),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(item),
        W::Call(virtual_call(Builtin::Object, "equals", ADD, linker)?),
        W::If(BlockType::Empty),
    ]);
    if remove {
        layout.unlink(0, node, previous, next, code);
        code.push(W::If(BlockType::Empty));
    }
    code.extend([W::I32Const(1), W::Return]);
    if remove {
        code.push(W::End);
    }
    code.extend([W::End, W::End]);
    field(layout.node, SUCCESSOR, node, code);
    code.extend([W::LocalSet(node), W::Br(0), W::End, W::End, W::I32Const(0)]);
    Ok(vec![PAYLOAD; if remove { 4 } else { 2 }])
}

fn next<R: Read + Seek>(
    layout: Layout,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let (value, node, item) = (1, 2, 3);
    field(class, NEXT_ITEM, 0, code);
    code.extend([W::LocalTee(value), W::RefIsNull, W::If(BlockType::Empty)]);
    raise(Builtin::NoSuchElementException, linker, code);
    code.push(W::End);
    field(class, NEXT_NODE, 0, code);
    code.push(W::LocalSet(node));
    put(class, LAST_NODE, 0, [W::LocalGet(node)], code);
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    field(layout.node, SUCCESSOR, node, code);
    code.extend([W::LocalTee(node), W::RefIsNull, W::BrIf(1)]);
    field(layout.node, ITEM, node, code);
    code.extend([W::LocalTee(item), W::RefIsNull, W::BrIf(0), W::End, W::End]);
    put(class, NEXT_NODE, 0, [W::LocalGet(node)], code);
    put(class, NEXT_ITEM, 0, [W::LocalGet(item)], code);
    code.push(W::LocalGet(value));
    vec![PAYLOAD; 3]
}

fn put(
    class: u32,
    index: u32,
    receiver: u32,
    instructions: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(receiver),
        W::RefCastNonNull(wasm_encoder::HeapType::Concrete(class)),
    ]);
    code.extend(instructions);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: index,
    });
}

fn null() -> W<'static> {
    W::RefNull(NULL_REF)
}

fn raise<R: Read + Seek>(class: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend(exceptions::throw_new(linker.exception(class)));
}
