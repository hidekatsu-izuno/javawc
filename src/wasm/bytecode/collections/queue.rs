use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, PROTECTED, PUBLIC, STATIC};
use crate::wasm::bytecode::{
    Body, concat,
    documents::{nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
};

use super::{
    Class,
    Class::*,
    HAS_NEXT, ITERATOR, NEXT,
    empty::{GENERATED_ARRAY, REMOVE_IF, TYPED_ARRAY},
    list::get,
    set::call,
};

const INSERT: &str = "(Ljava/lang/Object;)Z";
const PUSH: &str = "(Ljava/lang/Object;)V";
const DEQUE: Builtin = Builtin::Collections(Deque);
const COLLECTION: Builtin = Builtin::Collections(Collection);
const STREAM: &str = "()Ljava/util/stream/Stream;";
const BULK: &str = "(Ljava/util/Collection;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Lifo,
    Forward(Builtin, &'static str, &'static str),
    Abstract,
    Constructor,
    Add,
    Head(&'static str),
    Clear,
    AddAll,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Collections, "asLifoQueue", "(Ljava/util/Deque;)Ljava/util/Queue;") => Self::Lifo,
        (AsLifoQueue, "add", INSERT) => Self::Forward(DEQUE, "addFirst", PUSH),
        (AsLifoQueue, "offer", INSERT) => Self::Forward(DEQUE, "offerFirst", INSERT),
        (AsLifoQueue, "remove", NEXT) => Self::Forward(DEQUE, "removeFirst", NEXT),
        (AsLifoQueue, "poll", NEXT) => Self::Forward(DEQUE, "pollFirst", NEXT),
        (AsLifoQueue, "element", NEXT) => Self::Forward(DEQUE, "getFirst", NEXT),
        (AsLifoQueue, "peek", NEXT) => Self::Forward(DEQUE, "peekFirst", NEXT),
        (AsLifoQueue, "size", "()I") => Self::Forward(COLLECTION, "size", "()I"),
        (AsLifoQueue, "isEmpty", "()Z") => Self::Forward(COLLECTION, "isEmpty", "()Z"),
        (AsLifoQueue, "clear", "()V") => Self::Forward(COLLECTION, "clear", "()V"),
        (AsLifoQueue, "contains", INSERT) => Self::Forward(COLLECTION, "contains", INSERT),
        (AsLifoQueue, "remove", INSERT) => Self::Forward(COLLECTION, "remove", INSERT),
        (AsLifoQueue, "containsAll", BULK) => Self::Forward(COLLECTION, "containsAll", BULK),
        (AsLifoQueue, "removeAll", BULK) => Self::Forward(COLLECTION, "removeAll", BULK),
        (AsLifoQueue, "retainAll", BULK) => Self::Forward(COLLECTION, "retainAll", BULK),
        (AsLifoQueue, "iterator", ITERATOR) => Self::Forward(COLLECTION, "iterator", ITERATOR),
        (AsLifoQueue, "toArray", "()[Ljava/lang/Object;") => Self::Forward(COLLECTION, "toArray", "()[Ljava/lang/Object;"),
        (AsLifoQueue, "toArray", TYPED_ARRAY) => Self::Forward(COLLECTION, "toArray", TYPED_ARRAY),
        (AsLifoQueue, "toArray", GENERATED_ARRAY) => Self::Forward(COLLECTION, "toArray", GENERATED_ARRAY),
        (AsLifoQueue, "toString", "()Ljava/lang/String;") => Self::Forward(Builtin::Object, "toString", "()Ljava/lang/String;"),
        (AsLifoQueue, "removeIf", REMOVE_IF) => Self::Forward(COLLECTION, "removeIf", REMOVE_IF),
        (AsLifoQueue, "forEach", "(Ljava/util/function/Consumer;)V") => Self::Forward(Builtin::Collections(Iterable), "forEach", "(Ljava/util/function/Consumer;)V"),
        (AsLifoQueue, "spliterator", "()Ljava/util/Spliterator;") => Self::Forward(COLLECTION, "spliterator", "()Ljava/util/Spliterator;"),
        (AsLifoQueue, "stream", STREAM) => Self::Forward(COLLECTION, "stream", STREAM),
        (AsLifoQueue, "parallelStream", STREAM) => Self::Forward(COLLECTION, "parallelStream", STREAM),
        (Queue, "add" | "offer", INSERT) => Self::Abstract,
        (Queue, "remove" | "poll" | "element" | "peek", NEXT) => Self::Abstract,
        (AbstractQueue, "<init>", "()V") => Self::Constructor,
        (AbstractQueue, "add", INSERT) => Self::Add,
        (AbstractQueue, "element", NEXT) => Self::Head("peek"),
        (AbstractQueue, "remove", NEXT) => Self::Head("poll"),
        (AbstractQueue, "clear", "()V") => Self::Clear,
        (AbstractQueue, "addAll", BULK) => Self::AddAll,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Forward(_, _, GENERATED_ARRAY)) {
            11
        } else {
            8
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Lifo => PUBLIC | STATIC,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Constructor => PROTECTED,
            _ => PUBLIC,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Lifo => {
                if linker.classes.target_release() > 8 {
                    nonnull(0, linker, &mut code);
                }
                let view = linker.builtin_instance(Builtin::Collections(AsLifoQueue));
                code.extend([W::LocalGet(0), W::StructNew(view)]);
                vec![]
            }
            Self::Forward(owner, name, descriptor) => {
                // AbstractQueue.addAll calls add for each element, so each
                // insertion goes through the deque's front in encounter order.
                code.extend(get(class, 0, 0));
                let count = linker.signature(descriptor)?.params.len() as u32;
                code.extend((1..=count).map(W::LocalGet));
                code.push(W::Call(virtual_call(owner, name, descriptor, linker)?));
                if descriptor == PUSH {
                    code.push(W::I32Const(1));
                }
                vec![]
            }
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Constructor => Vec::new(),
            Self::Add => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(call(linker, Queue, "offer", INSERT)?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::Call(concat::word("Queue full", linker)),
                    W::LocalSet(2),
                ]);
                code.extend(exceptions::new_throwable(
                    linker.exception(Builtin::IllegalStateException),
                    W::RefNull(NULL_REF),
                    W::LocalGet(2),
                    false,
                ));
                code.extend([W::Throw(exceptions::TAG), W::End, W::I32Const(1)]);
                vec![PAYLOAD]
            }
            Self::Head(method) => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(call(linker, Queue, method, NEXT)?),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NoSuchElementException),
                ));
                code.extend([W::End, W::LocalGet(1)]);
                vec![PAYLOAD]
            }
            Self::Clear => {
                code.extend([
                    W::Loop(BlockType::Empty),
                    W::LocalGet(0),
                    W::Call(call(linker, Queue, "poll", NEXT)?),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::BrIf(0),
                    W::End,
                ]);
                Vec::new()
            }
            Self::AddAll => add_all(linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn add_all<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const VALUES: u32 = 1;
    const TRAVERSAL: u32 = 2;
    const MODIFIED: u32 = 3;
    nonnull(VALUES, linker, code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(VALUES),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalArgumentException),
    ));
    code.extend([
        W::End,
        W::LocalGet(VALUES),
        W::Call(call(linker, Collection, "iterator", ITERATOR)?),
        W::LocalSet(TRAVERSAL),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(TRAVERSAL),
        W::Call(call(linker, Iterator, "hasNext", HAS_NEXT)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(TRAVERSAL),
        W::Call(call(linker, Iterator, "next", NEXT)?),
        W::Call(call(linker, Queue, "add", INSERT)?),
        W::LocalGet(MODIFIED),
        W::I32Or,
        W::LocalSet(MODIFIED),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(MODIFIED),
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}
