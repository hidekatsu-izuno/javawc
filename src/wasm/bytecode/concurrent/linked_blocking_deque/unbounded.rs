//! ConcurrentLinkedDeque using guest-owned nodes and weak iterators.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::bytecode::{
    collections::concurrent_queue::split,
    documents::{field, nonnull, throw, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
};

use super::{
    COLLECTION, Class, ELEMENT, INSERT, ITERATOR, OBJECT, ReadEnd, WITH_ITERATOR, cursor, read,
    storage::{ITEM, Layout, NEXT, PREVIOUS, Side, put},
};

pub(super) const SIZE: u32 = 2;
pub(in crate::wasm::bytecode::concurrent) const FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, ValType::I32];
const DEQUE: Builtin = Builtin::Concurrent(Class::ConcurrentLinkedDeque);
const COPY: &str = "(Ljava/util/Collection;)V";
const BULK: &str = "(Ljava/util/Collection;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::concurrent) enum Method {
    Init,
    AddAll(bool),
    Read(Side, bool),
    Write(Side, bool),
    Delegate(&'static str, &'static str, bool),
    Require(&'static str),
    IsEmpty,
    Size,
    Find(Side, bool),
    Clear,
    Iterator(Side),
    Cursor(cursor::Method),
    Split(split::Method),
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::concurrent) fn] class, name, descriptor => Self;
        (Class::ConcurrentLinkedDeque, "<init>", "()V") => Self::Init,
        (Class::ConcurrentLinkedDeque, "<init>", COPY) => Self::AddAll(true),
        (Class::ConcurrentLinkedDeque, "addAll", BULK) => Self::AddAll(false),
        (Class::ConcurrentLinkedDeque, "peekFirst" | "peekLast", OBJECT) => Self::Read(super::end(name), false),
        (Class::ConcurrentLinkedDeque, "pollFirst" | "pollLast", OBJECT) => Self::Read(super::end(name), true),
        (Class::ConcurrentLinkedDeque, "getFirst", OBJECT) => Self::Require("peekFirst"),
        (Class::ConcurrentLinkedDeque, "getLast", OBJECT) => Self::Require("peekLast"),
        (Class::ConcurrentLinkedDeque, "removeFirst", OBJECT) => Self::Require("pollFirst"),
        (Class::ConcurrentLinkedDeque, "removeLast", OBJECT) => Self::Require("pollLast"),
        (Class::ConcurrentLinkedDeque, "addFirst" | "addLast", INSERT) => Self::Write(super::insert_end(name), false),
        (Class::ConcurrentLinkedDeque, "offerFirst" | "offerLast", ELEMENT) => Self::Write(super::insert_end(name), true),
        (Class::ConcurrentLinkedDeque, "add" | "offer", ELEMENT) => Self::Delegate("offerLast", ELEMENT, true),
        (Class::ConcurrentLinkedDeque, "push", INSERT) => Self::Delegate("addFirst", INSERT, true),
        (Class::ConcurrentLinkedDeque, "peek", OBJECT) => Self::Delegate("peekFirst", OBJECT, false),
        (Class::ConcurrentLinkedDeque, "poll", OBJECT) => Self::Delegate("pollFirst", OBJECT, false),
        (Class::ConcurrentLinkedDeque, "remove" | "pop", OBJECT) => Self::Delegate("removeFirst", OBJECT, false),
        (Class::ConcurrentLinkedDeque, "element", OBJECT) => Self::Delegate("getFirst", OBJECT, false),
        (Class::ConcurrentLinkedDeque, "remove", ELEMENT) => Self::Delegate("removeFirstOccurrence", ELEMENT, true),
        (Class::ConcurrentLinkedDeque, "isEmpty", "()Z") => Self::IsEmpty,
        (Class::ConcurrentLinkedDeque, "size", "()I") => Self::Size,
        (Class::ConcurrentLinkedDeque, "contains", ELEMENT) => Self::Find(Side::First, false),
        (Class::ConcurrentLinkedDeque, "removeFirstOccurrence" | "removeLastOccurrence", ELEMENT) =>
            Self::Find(if name == "removeFirstOccurrence" { Side::First } else { Side::Last }, true),
        (Class::ConcurrentLinkedDeque, "clear", "()V") => Self::Clear,
        (Class::ConcurrentLinkedDeque, "iterator", WITH_ITERATOR) => Self::Iterator(Side::First),
        (Class::ConcurrentLinkedDeque, "descendingIterator", WITH_ITERATOR) => Self::Iterator(Side::Last),
        (Class::ConcurrentDequeIterator | Class::ConcurrentDequeDescendingIterator, "hasNext", "()Z") =>
            Self::Cursor(cursor::Method::HasNext),
        (Class::ConcurrentDequeIterator, "next", OBJECT) => Self::Cursor(cursor::Method::Next(Side::First)),
        (Class::ConcurrentDequeDescendingIterator, "next", OBJECT) => Self::Cursor(cursor::Method::Next(Side::Last)),
        (Class::ConcurrentDequeIterator | Class::ConcurrentDequeDescendingIterator, "remove", "()V") =>
            Self::Cursor(cursor::Method::Remove),
        (Class::ConcurrentLinkedDeque, "spliterator", "()Ljava/util/Spliterator;") => Self::Split(split::Method::Create),
        (Class::ConcurrentDequeSpliterator, "trySplit", "()Ljava/util/Spliterator;") => Self::Split(split::Method::Split),
        (Class::ConcurrentDequeSpliterator, "tryAdvance", "(Ljava/util/function/Consumer;)Z") => Self::Split(split::Method::Advance(false)),
        (Class::ConcurrentDequeSpliterator, "forEachRemaining", "(Ljava/util/function/Consumer;)V") => Self::Split(split::Method::Advance(true)),
        (Class::ConcurrentDequeSpliterator, "estimateSize", "()J") => Self::Split(split::Method::Size),
        (Class::ConcurrentDequeSpliterator, "characteristics", "()I") => Self::Split(split::Method::Characteristics),
    }

    pub(in crate::wasm::bytecode::concurrent) fn signatures(
        class: Class,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }

    pub(in crate::wasm::bytecode::concurrent) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let layout = Layout::unbounded(linker);
        match self {
            Self::Init => {}
            Self::AddAll(constructing) => return add_all(layout, constructing, linker, code),
            Self::Read(side, remove) => {
                let mode = if remove { ReadEnd::Poll } else { ReadEnd::Peek };
                return read(layout, side, mode, linker, code);
            }
            Self::Write(side, result) => {
                nonnull(1, linker, code);
                layout.append(side, 0, 1, 2, 3, code);
                if result {
                    code.push(W::I32Const(1));
                }
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Delegate(name, descriptor, argument) => {
                code.push(W::LocalGet(0));
                if argument {
                    code.push(W::LocalGet(1));
                }
                code.push(W::Call(virtual_call(DEQUE, name, descriptor, linker)?));
            }
            Self::Require(name) => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(DEQUE, name, OBJECT, linker)?),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::NoSuchElementException, linker, code);
                code.extend([W::End, W::LocalGet(1)]);
                return Ok(vec![PAYLOAD]);
            }
            Self::IsEmpty => code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(DEQUE, "peekFirst", OBJECT, linker)?),
                W::RefIsNull,
            ]),
            Self::Size => field(layout.deque, SIZE, 0, code),
            Self::Find(side, remove) => return find(layout, side, remove, linker, code),
            Self::Clear => code.extend([
                W::Loop(BlockType::Empty),
                W::LocalGet(0),
                W::Call(virtual_call(DEQUE, "pollFirst", OBJECT, linker)?),
                W::RefIsNull,
                W::I32Eqz,
                W::BrIf(0),
                W::End,
            ]),
            Self::Iterator(side) => return Ok(cursor::create(layout, side, linker, code)),
            Self::Cursor(method) => return method.emit(class, layout, linker, code),
            Self::Split(method) => {
                return method.emit(
                    class,
                    split::Source {
                        queue: layout.deque,
                        node: layout.node,
                        successor: NEXT,
                        deque: true,
                        spliterator: Builtin::Concurrent(Class::ConcurrentDequeSpliterator),
                    },
                    linker,
                    code,
                );
            }
        }
        Ok(vec![])
    }
}

fn add_all<R: Read + Seek>(
    layout: Layout,
    constructing: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITER: u32 = 2;
    const HEAD: u32 = 3;
    const TAIL: u32 = 4;
    const NODE: u32 = 5;
    const ITEM_VALUE: u32 = 6;
    const OLD_TAIL: u32 = 7;
    const COUNT: u32 = 8;
    if !constructing {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IllegalArgumentException, linker, code);
        code.push(W::End);
    }
    let iterate = virtual_call(COLLECTION, "iterator", WITH_ITERATOR, linker)?;
    let has_next = virtual_call(ITERATOR, "hasNext", "()Z", linker)?;
    let next = virtual_call(ITERATOR, "next", OBJECT, linker)?;
    code.extend([
        W::LocalGet(1),
        W::Call(iterate),
        W::LocalSet(ITER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(next),
        W::LocalSet(ITEM_VALUE),
    ]);
    nonnull(ITEM_VALUE, linker, code);
    // Build the chain separately so an exception in iteration leaves the deque alone.
    code.extend([
        W::LocalGet(ITEM_VALUE),
        W::LocalGet(TAIL),
        W::RefNull(NULL_REF),
        W::StructNew(layout.node),
        W::LocalSet(NODE),
        W::LocalGet(TAIL),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(NODE),
        W::LocalSet(HEAD),
        W::Else,
    ]);
    put(layout.node, NEXT, TAIL, W::LocalGet(NODE), code);
    code.extend([
        W::End,
        W::LocalGet(NODE),
        W::LocalSet(TAIL),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(COUNT),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(HEAD),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    if !constructing {
        code.push(W::I32Const(0));
    }
    code.extend([W::Return, W::End]);
    field(layout.deque, Side::Last.end(), 0, code);
    code.extend([W::LocalTee(OLD_TAIL), W::RefIsNull, W::If(BlockType::Empty)]);
    put(layout.deque, Side::First.end(), 0, W::LocalGet(HEAD), code);
    code.push(W::Else);
    put(layout.node, NEXT, OLD_TAIL, W::LocalGet(HEAD), code);
    put(layout.node, PREVIOUS, HEAD, W::LocalGet(OLD_TAIL), code);
    code.push(W::End);
    put(layout.deque, Side::Last.end(), 0, W::LocalGet(TAIL), code);
    field(layout.deque, SIZE, 0, code);
    code.extend([W::LocalGet(COUNT), W::I32Add, W::LocalSet(COUNT)]);
    put(layout.deque, SIZE, 0, W::LocalGet(COUNT), code);
    if !constructing {
        code.push(W::I32Const(1));
    }
    let mut locals = vec![PAYLOAD; 6];
    locals.push(ValType::I32);
    Ok(locals)
}

fn find<R: Read + Seek>(
    layout: Layout,
    side: Side,
    remove: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const NODE: u32 = 2;
    const ITEM_VALUE: u32 = 3;
    const FOLLOWING: u32 = 4;
    if remove {
        nonnull(1, linker, code);
    } else {
        code.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    }
    field(layout.deque, side.end(), 0, code);
    code.extend([
        W::LocalSet(NODE),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(NODE),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(layout.node, ITEM, NODE, code);
    code.extend([
        W::LocalTee(ITEM_VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(ITEM_VALUE),
        W::Call(virtual_call(Builtin::Object, "equals", ELEMENT, linker)?),
        W::If(BlockType::Empty),
    ]);
    if remove {
        // equals can reenter the deque. Remove only if the node still holds the item.
        field(layout.node, ITEM, NODE, code);
        code.extend([W::LocalGet(ITEM_VALUE), W::RefEq, W::If(BlockType::Empty)]);
        layout.unlink(0, NODE, [3, 4], None, code);
    }
    code.extend([W::I32Const(1), W::Return, W::End]);
    if remove {
        code.push(W::End);
    }
    code.push(W::End);
    field(layout.node, side.advance(), NODE, code);
    code.extend([
        W::LocalTee(FOLLOWING),
        W::LocalGet(NODE),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    field(layout.deque, side.end(), 0, code);
    code.extend([
        W::LocalSet(FOLLOWING),
        W::End,
        W::LocalGet(FOLLOWING),
        W::LocalSet(NODE),
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(0),
    ]);
    Ok(vec![PAYLOAD; 3])
}
