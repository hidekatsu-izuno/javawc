//! PriorityQueue's binary heap stores Java references in a WasmGC array.

mod bulk;
mod iteration;
mod spliterator;
pub(in crate::wasm::bytecode) mod wire;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{MethodRef, PRIVATE, PUBLIC},
    wasm::bytecode::{
        Body,
        arrays::Helper as ArrayHelper,
        documents::{nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        link::{Linker, NULL_REF},
        sam::{COMPARABLE, COMPARATOR},
    },
};

use super::{Class, Class::*, HAS_NEXT, ITERATOR, NEXT, empty::TYPED_ARRAY, sorted_set};

const ELEMENTS: u32 = 0;
const SIZE: u32 = 1;
const ORDERING: u32 = 2;
const MOD_COUNT: u32 = 3;
const INSERT: &str = "(Ljava/lang/Object;)Z";
const OBJECT_ARRAY: &str = "()[Ljava/lang/Object;";
const ORDERING_TYPE: &str = "()Ljava/util/Comparator;";
const SIFT: &str = "(ILjava/lang/Object;)V";
const REMOVE_AT: &str = "(I)Ljava/lang/Object;";
const REMOVE_EQ: &str = "(Ljava/lang/Object;)V";

pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, PAYLOAD, ValType::I32];
pub(super) use iteration::FIELDS as ITERATOR_FIELDS;
pub(super) use spliterator::FIELDS as SPLITERATOR_FIELDS;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm::bytecode) enum CopySource {
    Collection,
    Queue,
    SortedSet,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Initialize { capacity: bool, comparator: bool },
    Copy(CopySource),
    Add,
    Offer,
    Head(bool),
    Search(bool),
    RemoveAt,
    RemoveEq,
    Sift(bool),
    Size,
    Comparator,
    Clear,
    ToArray(bool),
    Iterator,
    HasNext,
    Next,
    Remove,
    Spliterator(spliterator::Method),
    Bulk(bulk::Method),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (PriorityQueue, "<init>", "()V") => Self::Initialize { capacity: false, comparator: false },
        (PriorityQueue, "<init>", "(I)V") => Self::Initialize { capacity: true, comparator: false },
        (PriorityQueue, "<init>", "(Ljava/util/Comparator;)V") => Self::Initialize { capacity: false, comparator: true },
        (PriorityQueue, "<init>", "(ILjava/util/Comparator;)V") => Self::Initialize { capacity: true, comparator: true },
        (PriorityQueue, "<init>", "(Ljava/util/Collection;)V") => Self::Copy(CopySource::Collection),
        (PriorityQueue, "<init>", "(Ljava/util/PriorityQueue;)V") => Self::Copy(CopySource::Queue),
        (PriorityQueue, "<init>", "(Ljava/util/SortedSet;)V") => Self::Copy(CopySource::SortedSet),
        (PriorityQueue, "add", INSERT) => Self::Add,
        (PriorityQueue, "offer", INSERT) => Self::Offer,
        (PriorityQueue, "peek" | "poll", NEXT) => Self::Head(name == "poll"),
        (PriorityQueue, "contains" | "remove", INSERT) => Self::Search(name == "remove"),
        (PriorityQueue, "removeAt", REMOVE_AT) => Self::RemoveAt,
        (PriorityQueue, "removeEq", REMOVE_EQ) => Self::RemoveEq,
        (PriorityQueue, "siftUp" | "siftDown", SIFT) => Self::Sift(name == "siftUp"),
        (PriorityQueue, "size", "()I") => Self::Size,
        (PriorityQueue, "comparator", ORDERING_TYPE) => Self::Comparator,
        (PriorityQueue, "clear", "()V") => Self::Clear,
        (PriorityQueue, "toArray", OBJECT_ARRAY | TYPED_ARRAY) => Self::ToArray(descriptor == TYPED_ARRAY),
        (PriorityQueue, "iterator", ITERATOR) => Self::Iterator,
        (PriorityQueueIterator, "hasNext", HAS_NEXT) => Self::HasNext,
        (PriorityQueueIterator, "next", NEXT) => Self::Next,
        (PriorityQueueIterator, "remove", "()V") => Self::Remove,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| {
                spliterator::Method::operation(class, name, descriptor).map(Self::Spliterator)
            })
            .or_else(|| bulk::Method::operation(class, name, descriptor).map(Self::Bulk))
    }

    pub(super) fn signatures(
        class: Class,
    ) -> impl std::iter::Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(spliterator::Method::operation_signatures(class))
            .chain(bulk::Method::operation_signatures(class))
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Bulk(_)) { 9 } else { 8 }
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Sift(_) => PRIVATE,
            Self::RemoveAt | Self::RemoveEq => 0,
            Self::Spliterator(method) => method.access(),
            _ => PUBLIC,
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
            Self::Initialize {
                capacity,
                comparator,
            } => initialize(layout, capacity, comparator, linker, &mut code),
            Self::Copy(source) => initialize_collection(layout, source, linker, &mut code)?,
            Self::Add => {
                let offer =
                    virtual_call(Builtin::Collections(PriorityQueue), "offer", INSERT, linker)?;
                code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(offer)]);
                Vec::new()
            }
            Self::Offer => offer(layout, linker, &mut code)?,
            Self::Head(remove) => head(layout, remove, linker, &mut code)?,
            Self::Search(remove) => search(layout, remove, false, linker, &mut code)?,
            Self::RemoveAt => remove_at(layout, linker, &mut code)?,
            Self::RemoveEq => search(layout, true, true, linker, &mut code)?,
            Self::Sift(up) => sift(layout, up, linker, &mut code)?,
            Self::Size => {
                read(layout.queue, SIZE, 0, &mut code);
                Vec::new()
            }
            Self::Comparator => {
                read(layout.queue, ORDERING, 0, &mut code);
                Vec::new()
            }
            Self::Clear => {
                increment(layout.queue, MOD_COUNT, 0, &mut code);
                layout.heap(0, &mut code);
                code.extend([W::I32Const(0), W::RefNull(NULL_REF)]);
                read(layout.queue, SIZE, 0, &mut code);
                code.push(W::ArrayFill(layout.array));
                put(layout.queue, SIZE, 0, W::I32Const(0), &mut code);
                Vec::new()
            }
            Self::ToArray(typed) => to_array(layout, typed, linker, &mut code)?,
            Self::Iterator => iteration::create(layout, linker, &mut code),
            Self::HasNext => iteration::has_next(layout, class, linker, &mut code)?,
            Self::Next => iteration::next(layout, class, linker, &mut code)?,
            Self::Remove => iteration::remove(layout, class, linker, &mut code)?,
            Self::Spliterator(method) => method.emit(layout, class, linker, &mut code)?,
            Self::Bulk(method) => method.emit(layout, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

#[derive(Clone, Copy)]
struct Layout {
    queue: u32,
    object_array: u32,
    array: u32,
}

impl Layout {
    fn load<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        let object_array = linker.classes.load("[Ljava/lang/Object;")?;
        Ok(Self {
            queue: linker
                .classes
                .load_builtin(Builtin::Collections(PriorityQueue)),
            object_array,
            array: linker.classes.reference_array().unwrap(),
        })
    }

    fn heap(self, owner: u32, code: &mut Vec<W<'static>>) {
        read(self.queue, ELEMENTS, owner, code);
        code.push(cast(self.array));
    }

    fn internal<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        name: &str,
        descriptor: &str,
    ) -> Result<u32> {
        let reference = MethodRef {
            class: PriorityQueue.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        };
        Ok(linker.special_call(self.queue, &reference, false)?.0)
    }

    fn clone_array(self, source: u32, length: u32, output: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(length),
            W::ArrayNewDefault(self.object_array),
            W::LocalTee(output),
            cast(self.array),
            W::I32Const(0),
            W::LocalGet(source),
            cast(self.array),
            W::I32Const(0),
            W::LocalGet(length),
            W::ArrayCopy {
                array_type_index_dst: self.array,
                array_type_index_src: self.array,
            },
        ]);
    }
}

fn initialize<R: Read + Seek>(
    layout: Layout,
    capacity: bool,
    comparator: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    if capacity {
        code.extend([
            W::LocalGet(1),
            W::I32Const(1),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IllegalArgumentException, linker, code);
        code.push(W::End);
    }
    receiver(layout.queue, 0, code);
    code.extend([
        if capacity {
            W::LocalGet(1)
        } else {
            W::I32Const(11)
        },
        W::ArrayNewDefault(layout.object_array),
        set(layout.queue, ELEMENTS),
    ]);
    if comparator {
        put(
            layout.queue,
            ORDERING,
            0,
            W::LocalGet(1 + u32::from(capacity)),
            code,
        );
    }
    Vec::new()
}

const SOURCE: u32 = 1;
const SOURCE_ARRAY: u32 = 2;
const COPY_LENGTH: u32 = 3;
const COPY_STORAGE: u32 = 4;
const COPY_INDEX: u32 = 5;
const SORTED_SOURCE: u32 = 6;

fn initialize_collection<R: Read + Seek>(
    layout: Layout,
    source: CopySource,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let to_array = virtual_call(
        Builtin::Collections(Collection),
        "toArray",
        OBJECT_ARRAY,
        linker,
    )?;
    let sift_down = layout.internal(linker, "siftDown", SIFT)?;
    nonnull(SOURCE, linker, code);
    if source == CopySource::Collection {
        let sorted = linker.classes.load_builtin(Builtin::Collections(SortedSet));
        code.push(W::LocalGet(SOURCE));
        linker.type_test(sorted, code);
        code.extend([W::LocalTee(SORTED_SOURCE), W::If(BlockType::Empty)]);
    }
    if source != CopySource::Queue {
        let comparator =
            sorted_set::invoke(SortedSet, "comparator", sorted_set::COMPARATOR, linker)?;
        copy_ordering(layout, comparator, code);
    }
    if source == CopySource::Collection {
        code.extend([
            W::Else,
            W::LocalGet(SOURCE),
            W::RefTestNonNull(HeapType::Concrete(layout.queue)),
            W::If(BlockType::Empty),
        ]);
    }
    if source != CopySource::SortedSet {
        copy_priority_queue(layout, linker, code)?;
    }
    if source == CopySource::Collection {
        code.extend([W::End, W::End]);
    }

    code.extend([
        W::LocalGet(SOURCE),
        W::Call(to_array),
        W::LocalTee(SOURCE_ARRAY),
        cast(layout.array),
        W::ArrayLen,
        W::LocalSet(COPY_LENGTH),
    ]);
    layout.clone_array(SOURCE_ARRAY, COPY_LENGTH, COPY_STORAGE, code);
    put(layout.queue, ELEMENTS, 0, W::LocalGet(COPY_STORAGE), code);
    put(layout.queue, SIZE, 0, W::LocalGet(COPY_LENGTH), code);

    // A sorted source can supply the heap order directly. As in OpenJDK,
    // check every element when the source supplies a custom comparator.
    read(layout.queue, ORDERING, 0, code);
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::LocalGet(COPY_LENGTH),
        W::I32Const(1),
        W::I32Eq,
        W::I32Or,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(COPY_INDEX),
        W::LocalGet(COPY_LENGTH),
        W::I32GeU,
        W::BrIf(1),
    ]);
    element(layout.array, COPY_STORAGE, COPY_INDEX, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    throw(Builtin::NullPointerException, linker, code);
    code.push(W::End);
    // Only singletons reach this loop with natural ordering. Heapifying
    // them performs no comparison, so validate the element here.
    read(layout.queue, ORDERING, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    element(layout.array, COPY_STORAGE, COPY_INDEX, code);
    let comparable = linker.classes.load_builtin(Builtin::Sam(COMPARABLE));
    linker.type_test(comparable, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    throw(Builtin::ClassCastException, linker, code);
    code.extend([
        W::End,
        W::End,
        W::LocalGet(COPY_INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(COPY_INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    if source == CopySource::Collection {
        code.extend([
            W::LocalGet(SORTED_SOURCE),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
    }
    if source != CopySource::SortedSet {
        heapify(
            layout,
            0,
            COPY_STORAGE,
            COPY_LENGTH,
            COPY_INDEX,
            sift_down,
            code,
        );
    }
    if source == CopySource::Collection {
        code.push(W::End);
    }

    Ok(vec![
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}

fn copy_ordering(layout: Layout, comparator: u32, code: &mut Vec<W<'static>>) {
    receiver(layout.queue, 0, code);
    code.extend([
        W::LocalGet(SOURCE),
        W::Call(comparator),
        set(layout.queue, ORDERING),
    ]);
}

fn copy_priority_queue<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let comparator = virtual_call(
        Builtin::Collections(PriorityQueue),
        "comparator",
        ORDERING_TYPE,
        linker,
    )?;
    copy_ordering(layout, comparator, code);
    let get_class = linker.object_class_function();
    code.extend([
        W::LocalGet(SOURCE),
        W::Call(get_class),
        W::Call(linker.class_mirror(layout.queue).1),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    read(layout.queue, SIZE, SOURCE, code);
    code.push(W::LocalSet(COPY_LENGTH));
    read(layout.queue, ELEMENTS, SOURCE, code);
    code.push(W::LocalSet(SOURCE_ARRAY));
    layout.clone_array(SOURCE_ARRAY, COPY_LENGTH, COPY_STORAGE, code);
    put(layout.queue, ELEMENTS, 0, W::LocalGet(COPY_STORAGE), code);
    put(layout.queue, SIZE, 0, W::LocalGet(COPY_LENGTH), code);
    code.extend([W::Return, W::End]);
    Ok(())
}

fn heapify(
    layout: Layout,
    owner: u32,
    storage: u32,
    length: u32,
    index: u32,
    sift_down: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(length),
        W::I32Const(1),
        W::I32ShrU,
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(owner),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(index),
    ]);
    element(layout.array, storage, index, code);
    code.extend([W::Call(sift_down), W::Br(0), W::End, W::End]);
}

fn offer<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INDEX: u32 = 2;
    const OLD: u32 = 3;
    const CAPACITY: u32 = 4;
    const NEW_HEAP: u32 = 5;
    let sift_up = layout.internal(linker, "siftUp", SIFT)?;
    nonnull(1, linker, code);
    increment(layout.queue, MOD_COUNT, 0, code);
    read(layout.queue, SIZE, 0, code);
    code.push(W::LocalSet(INDEX));
    read(layout.queue, ELEMENTS, 0, code);
    code.extend([
        W::LocalTee(OLD),
        cast(layout.array),
        W::ArrayLen,
        W::LocalGet(INDEX),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(INDEX),
        W::I32Const(2),
        W::I32ShrU,
        W::LocalGet(INDEX),
        W::I32Add,
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(CAPACITY),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::OutOfMemoryError, linker, code);
    code.extend([
        W::End,
        W::LocalGet(CAPACITY),
        W::ArrayNewDefault(layout.object_array),
        W::LocalTee(NEW_HEAP),
        cast(layout.array),
        W::I32Const(0),
        W::LocalGet(OLD),
        cast(layout.array),
        W::I32Const(0),
        W::LocalGet(INDEX),
        W::ArrayCopy {
            array_type_index_dst: layout.array,
            array_type_index_src: layout.array,
        },
    ]);
    put(layout.queue, ELEMENTS, 0, W::LocalGet(NEW_HEAP), code);
    code.extend([
        W::End,
        W::LocalGet(0),
        W::LocalGet(INDEX),
        W::LocalGet(1),
        W::Call(sift_up),
    ]);
    receiver(layout.queue, 0, code);
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        set(layout.queue, SIZE),
        W::I32Const(1),
    ]);
    Ok(vec![ValType::I32, PAYLOAD, ValType::I32, PAYLOAD])
}

fn head<R: Read + Seek>(
    layout: Layout,
    remove: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    read(layout.queue, SIZE, 0, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    layout.heap(0, code);
    code.extend([W::I32Const(0), W::ArrayGet(layout.array)]);
    if remove {
        let remove_at = layout.internal(linker, "removeAt", REMOVE_AT)?;
        code.extend([W::LocalGet(0), W::I32Const(0), W::Call(remove_at), W::Drop]);
    }
    Ok(Vec::new())
}

fn search<R: Read + Seek>(
    layout: Layout,
    remove: bool,
    identity: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INDEX: u32 = 2;
    const HEAP: u32 = 3;
    const SIZE_LOCAL: u32 = 4;
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    if !identity {
        code.push(W::I32Const(0));
    }
    code.extend([W::Return, W::End]);
    read(layout.queue, ELEMENTS, 0, code);
    code.push(W::LocalSet(HEAP));
    read(layout.queue, SIZE, 0, code);
    code.extend([
        W::LocalSet(SIZE_LOCAL),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(INDEX),
        W::LocalGet(SIZE_LOCAL),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(HEAP),
        cast(layout.array),
        W::LocalGet(INDEX),
        W::ArrayGet(layout.array),
    ]);
    if identity {
        code.push(W::RefEq);
    } else {
        code.push(W::Call(virtual_call(
            Builtin::Object,
            "equals",
            INSERT,
            linker,
        )?));
    }
    code.push(W::If(BlockType::Empty));
    if remove {
        let remove_at = layout.internal(linker, "removeAt", REMOVE_AT)?;
        code.extend([
            W::LocalGet(0),
            W::LocalGet(INDEX),
            W::Call(remove_at),
            W::Drop,
        ]);
    }
    if !identity {
        code.push(W::I32Const(1));
    }
    code.extend([
        W::Return,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if !identity {
        code.push(W::I32Const(0));
    }
    Ok(vec![ValType::I32, PAYLOAD, ValType::I32])
}

fn remove_at<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LAST: u32 = 2;
    const MOVED: u32 = 3;
    let sift_down = layout.internal(linker, "siftDown", SIFT)?;
    let sift_up = layout.internal(linker, "siftUp", SIFT)?;
    increment(layout.queue, MOD_COUNT, 0, code);
    receiver(layout.queue, 0, code);
    read(layout.queue, SIZE, 0, code);
    code.extend([
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(LAST),
        set(layout.queue, SIZE),
    ]);
    layout.heap(0, code);
    code.extend([
        W::LocalGet(LAST),
        W::ArrayGet(layout.array),
        W::LocalSet(MOVED),
    ]);
    layout.heap(0, code);
    code.extend([
        W::LocalGet(LAST),
        W::RefNull(NULL_REF),
        W::ArraySet(layout.array),
    ]);
    code.extend([
        W::LocalGet(LAST),
        W::LocalGet(1),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(MOVED),
        W::Call(sift_down),
    ]);
    layout.heap(0, code);
    code.extend([
        W::LocalGet(1),
        W::ArrayGet(layout.array),
        W::LocalGet(MOVED),
        W::RefEq,
        W::LocalGet(1),
        W::I32Eqz,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(MOVED),
        W::Call(sift_up),
    ]);
    layout.heap(0, code);
    code.extend([
        W::LocalGet(1),
        W::ArrayGet(layout.array),
        W::LocalGet(MOVED),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(MOVED),
        W::Return,
        W::End,
        W::End,
        W::End,
        W::RefNull(NULL_REF),
    ]);
    Ok(vec![ValType::I32, PAYLOAD])
}

pub(in crate::wasm::bytecode) fn remove_identity<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<u32> {
    Layout::load(linker)?.internal(linker, "removeEq", REMOVE_EQ)
}

fn sift<R: Read + Seek>(
    layout: Layout,
    up: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const POSITION: u32 = 1;
    const VALUE: u32 = 2;
    const HEAP: u32 = 3;
    const COMPARATOR_LOCAL: u32 = 4;
    const CHILD: u32 = 5;
    const RIGHT: u32 = 6;
    const SIZE_LOCAL: u32 = 7;
    const OTHER: u32 = 8;
    const RIGHT_VALUE: u32 = 9;
    let comparable = linker.classes.load_builtin(Builtin::Sam(COMPARABLE));
    let compare_to = virtual_call(
        Builtin::Sam(COMPARABLE),
        COMPARABLE.method,
        COMPARABLE.descriptor,
        linker,
    )?;
    let compare = virtual_call(
        Builtin::Sam(COMPARATOR),
        COMPARATOR.method,
        COMPARATOR.descriptor,
        linker,
    )?;
    read(layout.queue, ELEMENTS, 0, code);
    code.push(W::LocalSet(HEAP));
    read(layout.queue, ORDERING, 0, code);
    code.extend([
        W::LocalTee(COMPARATOR_LOCAL),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
    ]);
    linker.checked_cast(comparable, VALUE, code);
    code.extend([W::Drop, W::End]);
    read(layout.queue, SIZE, 0, code);
    code.extend([
        W::LocalSet(SIZE_LOCAL),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    if up {
        code.extend([
            W::LocalGet(POSITION),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(POSITION),
            W::I32Const(1),
            W::I32Sub,
            W::I32Const(1),
            W::I32ShrU,
            W::LocalSet(CHILD),
        ]);
    } else {
        code.extend([
            W::LocalGet(POSITION),
            W::LocalGet(SIZE_LOCAL),
            W::I32Const(1),
            W::I32ShrU,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(POSITION),
            W::I32Const(1),
            W::I32Shl,
            W::I32Const(1),
            W::I32Add,
            W::LocalTee(CHILD),
            W::I32Const(1),
            W::I32Add,
            W::LocalTee(RIGHT),
            W::LocalGet(SIZE_LOCAL),
            W::I32LtU,
            W::If(BlockType::Empty),
        ]);
        element(layout.array, HEAP, CHILD, code);
        code.push(W::LocalSet(OTHER));
        code.extend([
            W::LocalGet(COMPARATOR_LOCAL),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(OTHER),
        ]);
        linker.checked_cast(comparable, OTHER, code);
        code.extend([W::Drop, W::End]);
        element(layout.array, HEAP, RIGHT, code);
        code.push(W::LocalSet(RIGHT_VALUE));
        comparison(
            COMPARATOR_LOCAL,
            OTHER,
            RIGHT_VALUE,
            compare_to,
            compare,
            code,
        );
        code.extend([
            W::I32Const(0),
            W::I32GtS,
            W::If(BlockType::Empty),
            W::LocalGet(RIGHT),
            W::LocalSet(CHILD),
            W::End,
            W::End,
        ]);
    }
    element(layout.array, HEAP, CHILD, code);
    code.push(W::LocalSet(OTHER));
    comparison(COMPARATOR_LOCAL, VALUE, OTHER, compare_to, compare, code);
    code.extend([
        W::I32Const(0),
        if up { W::I32GeS } else { W::I32LeS },
        W::BrIf(1),
    ]);
    code.extend([
        W::LocalGet(HEAP),
        cast(layout.array),
        W::LocalGet(POSITION),
        W::LocalGet(OTHER),
        W::ArraySet(layout.array),
        W::LocalGet(CHILD),
        W::LocalSet(POSITION),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(HEAP),
        cast(layout.array),
        W::LocalGet(POSITION),
        W::LocalGet(VALUE),
        W::ArraySet(layout.array),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn comparison(
    ordering: u32,
    left: u32,
    right: u32,
    compare_to: u32,
    compare: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(ordering),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(left),
        W::LocalGet(right),
        W::Call(compare_to),
        W::Else,
        W::LocalGet(ordering),
        W::LocalGet(left),
        W::LocalGet(right),
        W::Call(compare),
        W::End,
    ]);
}

fn to_array<R: Read + Seek>(
    layout: Layout,
    typed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let heap = if typed { 2 } else { 1 };
    let length = heap + 1;
    let output = length + 1;
    if typed {
        nonnull(1, linker, code);
    }
    read(layout.queue, ELEMENTS, 0, code);
    code.push(W::LocalSet(heap));
    read(layout.queue, SIZE, 0, code);
    code.push(W::LocalSet(length));
    if typed {
        let copy = linker.call(
            layout.queue,
            &MethodRef {
                class: "java/lang/System".into(),
                name: "arraycopy".into(),
                descriptor: "(Ljava/lang/Object;ILjava/lang/Object;II)V".into(),
            },
            false,
        )?;
        code.extend([
            W::LocalGet(1),
            cast(layout.array),
            W::ArrayLen,
            W::LocalGet(length),
            W::I32LtU,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(1),
            W::LocalGet(length),
            W::Call(linker.array_helper(ArrayHelper::NewLike)),
            W::Else,
            W::LocalGet(1),
            W::End,
            W::LocalSet(output),
            W::LocalGet(heap),
            W::I32Const(0),
            W::LocalGet(output),
            W::I32Const(0),
            W::LocalGet(length),
            W::Call(copy),
            W::LocalGet(length),
            W::LocalGet(output),
            cast(layout.array),
            W::ArrayLen,
            W::I32LtU,
            W::If(BlockType::Empty),
            W::LocalGet(output),
            cast(layout.array),
            W::LocalGet(length),
            W::RefNull(NULL_REF),
            W::ArraySet(layout.array),
            W::End,
        ]);
    } else {
        layout.clone_array(heap, length, output, code);
    }
    code.push(W::LocalGet(output));
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn receiver(class: u32, local: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(local), cast(class)]);
}

fn read(class: u32, index: u32, local: u32, code: &mut Vec<W<'static>>) {
    receiver(class, local, code);
    code.push(W::StructGet {
        struct_type_index: class,
        field_index: index,
    });
}

fn set(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}

fn put(class: u32, index: u32, local: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    receiver(class, local, code);
    code.extend([value, set(class, index)]);
}

fn increment(class: u32, index: u32, local: u32, code: &mut Vec<W<'static>>) {
    receiver(class, local, code);
    read(class, index, local, code);
    code.extend([W::I32Const(1), W::I32Add, set(class, index)]);
}

fn element(array: u32, heap: u32, index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(heap),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
    ]);
}

fn throw<R: Read + Seek>(error: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend(exceptions::throw_new(linker.exception(error)));
}
