//! ArrayDeque operations over a circular WasmGC reference array.

mod bulk;
mod iteration;
mod reverse;
mod ring;
mod spliterator;
pub(in crate::wasm::bytecode) mod wire;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, BRIDGE, MethodRef, PUBLIC, SYNTHETIC},
    wasm::bytecode::{
        Body, Signature, Value,
        arrays::Helper as ArrayHelper,
        concat,
        documents::{nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD, TAG},
        link::{Linker, NULL_REF},
    },
};

use super::{
    CONSUMER, Class,
    Class::*,
    HAS_NEXT, ITERATOR, NEXT,
    empty::{REMOVE_IF, TYPED_ARRAY},
};
use ring::{ELEMENTS, GENERATION, HEAD, Layout, STATE_LOCALS, State, TAIL, step};

const ADD: &str = "(Ljava/lang/Object;)Z";
const PUSH: &str = "(Ljava/lang/Object;)V";
const COLLECTION: &str = "(Ljava/util/Collection;)Z";
const EACH: &str = "(Ljava/util/function/Consumer;)V";
const ARRAY: &str = "()[Ljava/lang/Object;";
const REVERSE: &str = "()Ljava/util/Deque;";
const SEQUENCED: &str = "()Ljava/util/SequencedCollection;";
const SPLIT: &str = "()Ljava/util/Spliterator;";

pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, ValType::I32, ValType::I32];
pub(super) use iteration::FIELDS as ITERATOR_FIELDS;
pub(super) use spliterator::FIELDS as SPLITERATOR_FIELDS;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(Init),
    Add(bool),
    End {
        last: bool,
        remove: bool,
        throwing: bool,
    },
    Alias(&'static str, &'static str, bool),
    Contains {
        last: bool,
        remove: bool,
    },
    Size(bool),
    AddAll,
    Accept,
    Clear,
    ToArray(bool),
    Clone,
    CloneBridge,
    Iterator(bool),
    Traverse(iteration::Method),
    Bulk(bulk::Operation),
    Reverse(reverse::Method),
    Split(spliterator::Method),
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Init {
    Empty,
    Capacity,
    Collection,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (ArrayDeque, "<init>", "()V") => Self::Init(Init::Empty),
        (ArrayDeque, "<init>", "(I)V") => Self::Init(Init::Capacity),
        (ArrayDeque, "<init>", "(Ljava/util/Collection;)V") => Self::Init(Init::Collection),
        (ArrayDeque, "addFirst" | "addLast", PUSH) => Self::Add(name == "addFirst"),
        (ArrayDeque, "peekFirst" | "peekLast", NEXT) => Self::End { last: name == "peekLast", remove: false, throwing: false },
        (ArrayDeque, "pollFirst" | "pollLast", NEXT) => Self::End { last: name == "pollLast", remove: true, throwing: false },
        (ArrayDeque, "getFirst" | "getLast", NEXT) => Self::End { last: name == "getLast", remove: false, throwing: true },
        (ArrayDeque, "removeFirst" | "removeLast", NEXT) => Self::Alias(if name == "removeFirst" { "pollFirst" } else { "pollLast" }, NEXT, true),
        (ArrayDeque, "element", NEXT) => Self::Alias("getFirst", NEXT, false),
        (ArrayDeque, "pop" | "remove", NEXT) => Self::Alias("removeFirst", NEXT, false),
        (ArrayDeque, "peek", NEXT) => Self::Alias("peekFirst", NEXT, false),
        (ArrayDeque, "poll", NEXT) => Self::Alias("pollFirst", NEXT, false),
        (ArrayDeque, "push", PUSH) => Self::Alias("addFirst", PUSH, false),
        (ArrayDeque, "offerFirst" | "offerLast" | "add", ADD) => Self::Alias(if name == "offerFirst" { "addFirst" } else { "addLast" }, PUSH, true),
        (ArrayDeque, "offer", ADD) => Self::Alias("offerLast", ADD, false),
        (ArrayDeque, "contains", ADD) => Self::Contains { last: false, remove: false },
        (ArrayDeque, "removeFirstOccurrence" | "removeLastOccurrence", ADD) => Self::Contains { last: name == "removeLastOccurrence", remove: true },
        (ArrayDeque, "remove", ADD) => Self::Alias("removeFirstOccurrence", ADD, false),
        (ArrayDeque, "size", "()I") => Self::Size(false),
        (ArrayDeque, "isEmpty", "()Z") => Self::Size(true),
        (ArrayDeque, "addAll", COLLECTION) => Self::AddAll,
        (ArrayDequeAppendConsumer, "accept", PUSH) => Self::Accept,
        (ArrayDeque, "clear", "()V") => Self::Clear,
        (ArrayDeque, "toArray", ARRAY | TYPED_ARRAY) => Self::ToArray(descriptor == TYPED_ARRAY),
        (ArrayDeque, "clone", "()Ljava/util/ArrayDeque;") => Self::Clone,
        (ArrayDeque, "clone", NEXT) => Self::CloneBridge,
        (ArrayDeque, "iterator" | "descendingIterator", ITERATOR) => Self::Iterator(name == "descendingIterator"),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| iteration::Method::operation(class, name, descriptor).map(Self::Traverse))
            .or_else(|| bulk::Operation::operation(class, name, descriptor).map(Self::Bulk))
            .or_else(|| reverse::Method::operation(class, name, descriptor).map(Self::Reverse))
            .or_else(|| spliterator::Method::operation(class, name, descriptor).map(Self::Split))
    }

    pub(super) fn signatures(
        class: Class,
    ) -> impl std::iter::Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(iteration::Method::operation_signatures(class))
            .chain(bulk::Operation::operation_signatures(class))
            .chain(reverse::Method::operation_signatures(class))
            .chain(spliterator::Method::operation_signatures(class))
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::CloneBridge => PUBLIC | BRIDGE | SYNTHETIC,
            Self::Reverse(method) => method.access(),
            Self::Split(method) => method.access(),
            _ => PUBLIC,
        }
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::AddAll | Self::Accept | Self::Bulk(_) => 11,
            Self::Reverse(_) => 21,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let layout = Layout::load(linker)?;
        let locals = match self {
            Self::Init(init) => initialize(layout, init, linker, &mut code)?,
            Self::Add(first) => ring::add(layout, first, linker, &mut code),
            Self::End {
                last,
                remove,
                throwing,
            } => ring::access_end(layout, last, remove, throwing, linker, &mut code),
            Self::Alias(name, descriptor, post) => {
                alias(class, name, descriptor, post, linker, &mut code)?
            }
            Self::Contains { last, remove } => search(layout, last, remove, linker, &mut code)?,
            Self::Size(false) => ring::size(layout, &mut code),
            Self::Size(true) => {
                read(layout.deque, HEAD, 0, &mut code);
                read(layout.deque, TAIL, 0, &mut code);
                code.push(W::I32Eq);
                Vec::new()
            }
            Self::AddAll => add_all(layout, linker, &mut code)?,
            Self::Accept => {
                read(class, 0, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_method(class, ArrayDeque, "addLast", PUSH, linker)?),
                ]);
                Vec::new()
            }
            Self::Clear => ring::clear(layout, &mut code),
            Self::ToArray(typed) => to_array(layout, typed, linker, &mut code)?,
            Self::Clone => clone(layout, linker, &mut code),
            Self::CloneBridge => alias(
                class,
                "clone",
                "()Ljava/util/ArrayDeque;",
                false,
                linker,
                &mut code,
            )?,
            Self::Iterator(descending) => iteration::create(layout, descending, linker, &mut code)?,
            Self::Traverse(method) => method.emit(layout, class, linker, &mut code)?,
            Self::Bulk(operation) => operation.emit(layout, linker, &mut code)?,
            Self::Reverse(method) => method.emit(class, linker, &mut code)?,
            Self::Split(method) => method.emit(layout, class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Helper {
    Reserve,
    Delete,
    Append,
}

impl Helper {
    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
    ) -> Result<(Signature, Body)> {
        let layout = Layout::load(linker)?;
        let mut code = Vec::new();
        let (second, result, locals) = match self {
            Self::Reserve => (Value::Int, None, ring::reserve(layout, linker, &mut code)?),
            Self::Delete => (
                Value::Int,
                Some(Value::Int),
                ring::delete(layout, linker, &mut code),
            ),
            Self::Append => (
                Value::Ref(
                    linker
                        .classes
                        .load_builtin(Builtin::Collections(Collection)),
                ),
                None,
                append(layout, linker, &mut code)?,
            ),
        };
        code.push(W::End);
        Ok((
            Signature {
                params: vec![Value::Ref(layout.deque), second],
                result,
            },
            Body::new(locals, code),
        ))
    }
}

fn initialize<R: Read + Seek>(
    layout: Layout,
    init: Init,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let legacy = linker.classes.target_release() == 8;
    receiver(layout.deque, 0, code);
    match init {
        Init::Empty => code.push(W::I32Const(if legacy { 16 } else { 17 })),
        Init::Capacity => ring::initial_length(1, legacy, code),
        Init::Collection => {
            code.extend([
                W::LocalGet(1),
                W::Call(virtual_method(
                    layout.deque,
                    Collection,
                    "size",
                    "()I",
                    linker,
                )?),
                W::LocalSet(2),
            ]);
            ring::initial_length(2, legacy, code);
        }
    }
    code.extend([
        W::ArrayNewDefault(layout.array),
        set(layout.deque, ELEMENTS),
    ]);
    if matches!(init, Init::Collection) {
        code.extend([W::LocalGet(0), W::LocalGet(1)]);
        if legacy {
            code.extend([
                W::Call(virtual_method(
                    layout.deque,
                    Collection,
                    "addAll",
                    COLLECTION,
                    linker,
                )?),
                W::Drop,
            ]);
        } else {
            code.push(W::Call(linker.deque_helper(Helper::Append)));
        }
        Ok(vec![ValType::I32])
    } else {
        Ok(Vec::new())
    }
}

fn add_all<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OLD: u32 = 2;
    let size = virtual_method(layout.deque, ArrayDeque, "size", "()I", linker)?;
    code.extend([
        W::LocalGet(0),
        W::Call(size),
        W::LocalSet(OLD),
        W::LocalGet(0),
        W::LocalGet(OLD),
        W::LocalGet(1),
        W::Call(virtual_method(
            layout.deque,
            Collection,
            "size",
            "()I",
            linker,
        )?),
        W::I32Add,
        W::Call(linker.deque_helper(Helper::Reserve)),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(linker.deque_helper(Helper::Append)),
    ]);
    code.extend([W::LocalGet(0), W::Call(size), W::LocalGet(OLD), W::I32GtS]);
    Ok(vec![ValType::I32])
}

fn append<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let consumer = linker.builtin_instance(Builtin::Collections(ArrayDequeAppendConsumer));
    let for_each = virtual_method(layout.deque, Iterable, "forEach", EACH, linker)?;
    code.extend([
        W::LocalGet(1),
        W::LocalGet(0),
        W::StructNew(consumer),
        W::Call(for_each),
    ]);
    Ok(Vec::new())
}

fn alias<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    post: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let call = virtual_method(class, ArrayDeque, name, descriptor, linker)?;
    code.push(W::LocalGet(0));
    if matches!(descriptor, ADD | PUSH) {
        code.push(W::LocalGet(1));
    }
    code.push(W::Call(call));
    if post && descriptor == PUSH {
        code.push(W::I32Const(1));
    } else if post {
        code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::NoSuchElementException),
        ));
        code.extend([W::End, W::LocalGet(1)]);
        return Ok(vec![PAYLOAD]);
    }
    Ok(Vec::new())
}

fn search<R: Read + Seek>(
    layout: Layout,
    last: bool,
    remove: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INDEX: u32 = 6;
    const GENERATION_LOCAL: u32 = 7;
    const MATCH: u32 = 8;
    let state = State::at(2);
    let equals = virtual_call(Builtin::Object, "equals", ADD, linker)?;
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    state.read(layout, 0, code);
    read(layout.deque, GENERATION, 0, code);
    code.push(W::LocalSet(GENERATION_LOCAL));
    let (begin, end) = if last {
        (state.tail, state.head)
    } else {
        (state.head, state.tail)
    };
    code.extend([
        W::LocalGet(begin),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    code.extend([W::LocalGet(INDEX), W::LocalGet(end), W::I32Eq, W::BrIf(1)]);
    if last {
        step(INDEX, state.length, true, code);
        code.push(W::LocalSet(INDEX));
    }
    code.push(W::LocalGet(1));
    state.element(layout, INDEX, code);
    code.extend([W::Call(equals), W::LocalSet(MATCH)]);
    version(layout, 0, GENERATION_LOCAL, linker, code);
    code.extend([W::LocalGet(MATCH), W::If(BlockType::Empty)]);
    if remove {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(INDEX),
            W::Call(linker.deque_helper(Helper::Delete)),
            W::Drop,
        ]);
    }
    code.extend([W::I32Const(1), W::Return, W::End]);
    if !last {
        step(INDEX, state.length, false, code);
        code.push(W::LocalSet(INDEX));
    }
    code.extend([W::Br(0), W::End, W::End, W::I32Const(0)]);
    Ok(STATE_LOCALS.into_iter().chain([ValType::I32; 3]).collect())
}

fn to_array<R: Read + Seek>(
    layout: Layout,
    typed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let start = if typed { 2 } else { 1 };
    let state = State::at(start);
    let (size, first, output) = (start + 4, start + 5, start + 6);
    if typed {
        nonnull(1, linker, code);
    }
    state.read(layout, 0, code);
    state.size(code);
    code.push(W::LocalSet(size));
    if typed {
        select_destination(layout.storage, 1, size, output, linker, code);
    } else {
        code.extend([
            W::LocalGet(size),
            W::ArrayNewDefault(layout.array),
            W::LocalSet(output),
        ]);
    }
    let copy = if typed {
        Some(java_array_copy(layout.deque, linker)?)
    } else {
        None
    };
    ring::copy(layout, state, output, size, first, copy, code);
    if typed {
        terminate_array(layout.storage, output, size, code);
    }
    code.push(W::LocalGet(output));
    Ok(STATE_LOCALS
        .into_iter()
        .chain([ValType::I32, ValType::I32, PAYLOAD])
        .collect())
}

fn select_destination<R: Read + Seek>(
    array: u32,
    prototype: u32,
    size: u32,
    output: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(prototype),
        cast(array),
        W::ArrayLen,
        W::LocalGet(size),
        W::I32LtU,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(prototype),
        W::LocalGet(size),
        W::Call(linker.array_helper(ArrayHelper::NewLike)),
        W::Else,
        W::LocalGet(prototype),
        W::End,
        W::LocalSet(output),
    ]);
}

fn terminate_array(array: u32, output: u32, size: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(size),
        W::LocalGet(output),
        cast(array),
        W::ArrayLen,
        W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(output),
        cast(array),
        W::LocalGet(size),
        W::RefNull(NULL_REF),
        W::ArraySet(array),
        W::End,
    ]);
}

fn java_array_copy<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    linker.call(
        class,
        &MethodRef {
            class: "java/lang/System".into(),
            name: "arraycopy".into(),
            descriptor: "(Ljava/lang/Object;ILjava/lang/Object;II)V".into(),
        },
        false,
    )
}

fn clone<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    code.extend([
        W::LocalGet(0),
        W::Call(linker.object_clone()),
        W::LocalSet(1),
    ]);
    receiver(layout.deque, 1, code);
    read(layout.deque, ELEMENTS, 0, code);
    code.extend([
        W::Call(linker.array_helper(ArrayHelper::Clone)),
        set(layout.deque, ELEMENTS),
        W::LocalGet(1),
    ]);
    vec![PAYLOAD]
}

fn virtual_method<R: Read + Seek>(
    from: u32,
    class: Class,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    super::map::virtual_method(from, class, name, descriptor, linker)
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn receiver(class: u32, local: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(local), cast(class)]);
}

fn read(class: u32, field_index: u32, local: u32, code: &mut Vec<W<'static>>) {
    receiver(class, local, code);
    code.push(W::StructGet {
        struct_type_index: class,
        field_index,
    });
}

fn set(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}

fn put(class: u32, local: u32, field: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    receiver(class, local, code);
    code.extend([value, set(class, field)]);
}

fn increment(class: u32, field: u32, local: u32, code: &mut Vec<W<'static>>) {
    receiver(class, local, code);
    read(class, field, local, code);
    code.extend([W::I32Const(1), W::I32Add, set(class, field)]);
}

fn version<R: Read + Seek>(
    layout: Layout,
    owner: u32,
    expected: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    read(layout.deque, GENERATION, owner, code);
    code.extend([W::LocalGet(expected), W::I32Ne, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ConcurrentModificationException),
    ));
    code.push(W::End);
}
