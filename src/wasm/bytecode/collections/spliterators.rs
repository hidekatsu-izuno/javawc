//! Reference spliterators with lazy collection binding and batched splits.

mod long_iterator;
pub(super) use long_iterator::FIELDS as LONG_ADAPTER_FIELDS;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{PUBLIC, STATIC};
use crate::wasm::bytecode::{
    Body, Value,
    documents::{field, nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    sam,
};

use super::{Class, Class::*, HAS_NEXT, ITERATOR, NEXT, sorted_set::COMPARATOR};

const SPLIT: &str = "()Ljava/util/Spliterator;";
const ADVANCE: &str = "(Ljava/util/function/Consumer;)Z";
const EACH: &str = "(Ljava/util/function/Consumer;)V";
const ACCEPT: &str = "(Ljava/lang/Object;)V";
const SORTED: i32 = 0x4;
pub(super) const DISTINCT: i32 = 0x1;
pub(super) const ORDERED: i32 = 0x10;
pub(super) const SIZED: i32 = 0x40 | 0x4000;
const CONCURRENT: i32 = 0x1000;
pub(super) const BATCH_UNIT: i32 = 1 << 10;
pub(super) const MAX_BATCH: i32 = 1 << 25;

const SOURCE: u32 = 0;
const CURSOR: u32 = 1;
const SIZE: u32 = 2;
const FLAGS: u32 = 3;
const BATCH: u32 = 4;
pub(super) const ITERATOR_FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, ValType::I64, ValType::I32, ValType::I32];

const ADAPTER_SOURCE: u32 = 0;
const ADAPTER_VALUE: u32 = 1;
const ADAPTER_READY: u32 = 2;
pub(super) const ADAPTER_FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, ValType::I32];

const STORAGE: u32 = 0;
const INDEX: u32 = 1;
const FENCE: u32 = 2;
// The array form shares the characteristics field index with the iterator form.
const ESTIMATE: u32 = 4;
pub(super) const ARRAY_FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I64,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    DefaultIterator,
    DefaultCollection(i32),
    DefaultSortedSet,
    SortedSetComparator,
    CollectionFactory,
    IteratorFactory(bool),
    ArrayFactory(bool),
    EmptyFactory,
    EmptyAdvance(bool),
    EmptySplit,
    EmptyEstimate,
    EmptyCharacteristics,
    IteratorAdapter,
    AdapterAccept,
    AdapterHasNext,
    AdapterNext,
    AdapterRemaining,
    LongAdapter(long_iterator::Method),
    IteratorAdvance(bool),
    IteratorEstimate,
    IteratorSplit,
    ArrayAdvance(bool),
    ArrayEstimate,
    ArraySplit,
    Characteristics,
    Comparator,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Iterable, "spliterator", SPLIT) => Self::DefaultIterator,
        (Collection, "spliterator", SPLIT) => Self::DefaultCollection(0),
        (Set, "spliterator", SPLIT) => Self::DefaultCollection(1),
        (List, "spliterator", SPLIT) => Self::DefaultCollection(ORDERED),
        (SortedSet, "spliterator", SPLIT) => Self::DefaultSortedSet,
        (SortedSetSpliterator, "getComparator", COMPARATOR) => Self::SortedSetComparator,
        (Spliterators, "spliterator", "(Ljava/util/Collection;I)Ljava/util/Spliterator;") => Self::CollectionFactory,
        (Spliterators, "spliterator", "(Ljava/util/Iterator;JI)Ljava/util/Spliterator;") => Self::IteratorFactory(true),
        (Spliterators, "spliteratorUnknownSize", "(Ljava/util/Iterator;I)Ljava/util/Spliterator;") => Self::IteratorFactory(false),
        (Spliterators, "spliterator", "([Ljava/lang/Object;I)Ljava/util/Spliterator;") => Self::ArrayFactory(false),
        (Spliterators, "spliterator", "([Ljava/lang/Object;III)Ljava/util/Spliterator;") => Self::ArrayFactory(true),
        (Spliterators, "emptySpliterator", SPLIT) => Self::EmptyFactory,
        (EmptySpliterator, "tryAdvance", "(Ljava/lang/Object;)Z") => Self::EmptyAdvance(false),
        (EmptySpliterator, "forEachRemaining", ACCEPT) => Self::EmptyAdvance(true),
        (EmptyReferenceSpliterator, "tryAdvance", ADVANCE) => Self::EmptyAdvance(false),
        (EmptyReferenceSpliterator, "forEachRemaining", EACH) => Self::EmptyAdvance(true),
        (EmptySpliterator, "trySplit", SPLIT) => Self::EmptySplit,
        (EmptySpliterator, "estimateSize", "()J") => Self::EmptyEstimate,
        (EmptySpliterator, "characteristics", "()I") => Self::EmptyCharacteristics,
        (Spliterators, "iterator", "(Ljava/util/Spliterator;)Ljava/util/Iterator;") => Self::IteratorAdapter,
        (SpliteratorIterator, "accept", ACCEPT) => Self::AdapterAccept,
        (SpliteratorIterator, "hasNext", HAS_NEXT) => Self::AdapterHasNext,
        (SpliteratorIterator, "next", NEXT) => Self::AdapterNext,
        (SpliteratorIterator, "forEachRemaining", EACH) => Self::AdapterRemaining,
        (IteratorSpliterator, "tryAdvance", ADVANCE) => Self::IteratorAdvance(false),
        (IteratorSpliterator, "forEachRemaining", EACH) => Self::IteratorAdvance(true),
        (IteratorSpliterator, "estimateSize", "()J") => Self::IteratorEstimate,
        (IteratorSpliterator, "trySplit", SPLIT) => Self::IteratorSplit,
        (ArraySpliterator, "tryAdvance", ADVANCE) => Self::ArrayAdvance(false),
        (ArraySpliterator, "forEachRemaining", EACH) => Self::ArrayAdvance(true),
        (ArraySpliterator, "estimateSize", "()J") => Self::ArrayEstimate,
        (ArraySpliterator, "trySplit", SPLIT) => Self::ArraySplit,
        (IteratorSpliterator | ArraySpliterator, "characteristics", "()I") => Self::Characteristics,
        (IteratorSpliterator | ArraySpliterator, "getComparator", "()Ljava/util/Comparator;") => Self::Comparator,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor).or_else(|| {
            long_iterator::Method::operation(class, name, descriptor).map(Self::LongAdapter)
        })
    }

    pub(super) fn signatures(
        class: Class,
    ) -> impl std::iter::Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class).chain(long_iterator::Method::operation_signatures(class))
    }

    pub fn access(self) -> u16 {
        if let Self::LongAdapter(method) = self {
            return method.access();
        }
        PUBLIC
            | if matches!(
                self,
                Self::CollectionFactory
                    | Self::IteratorFactory(_)
                    | Self::ArrayFactory(_)
                    | Self::EmptyFactory
                    | Self::IteratorAdapter
            ) {
                STATIC
            } else {
                0
            }
    }

    pub fn since(self) -> u16 {
        match self {
            Self::AdapterRemaining => 17,
            Self::LongAdapter(method) => method.since(),
            _ => 8,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::LongAdapter(method) => return method.emit(class, linker, code),
            Self::DefaultIterator => {
                code.extend([
                    W::RefNull(NULL_REF),
                    W::LocalGet(0),
                    W::Call(method(Iterable, "iterator", ITERATOR, linker)?),
                    W::I64Const(i64::MAX),
                    W::I32Const(0),
                    W::I32Const(0),
                    W::StructNew(instance(IteratorSpliterator, linker)),
                ]);
                Vec::new()
            }
            Self::DefaultCollection(_) | Self::CollectionFactory => {
                let flags = if let Self::DefaultCollection(flags) = self {
                    W::I32Const(flags)
                } else {
                    nonnull(0, linker, &mut code);
                    W::LocalGet(1)
                };
                code.extend([W::LocalGet(0), W::RefNull(NULL_REF), W::I64Const(0)]);
                sized_flags(flags, &mut code);
                code.extend([
                    W::I32Const(0),
                    W::StructNew(instance(IteratorSpliterator, linker)),
                ]);
                Vec::new()
            }
            Self::DefaultSortedSet => {
                code.extend([
                    W::LocalGet(0),
                    W::RefNull(NULL_REF),
                    W::I64Const(0),
                    W::I32Const(DISTINCT | SORTED | ORDERED | SIZED),
                    W::I32Const(0),
                    W::StructNew(instance(SortedSetSpliterator, linker)),
                ]);
                Vec::new()
            }
            Self::SortedSetComparator => {
                field(class, SOURCE, 0, &mut code);
                code.push(W::Call(method(
                    SortedSet,
                    "comparator",
                    COMPARATOR,
                    linker,
                )?));
                Vec::new()
            }
            Self::IteratorFactory(known) => {
                nonnull(0, linker, &mut code);
                code.extend([W::RefNull(NULL_REF), W::LocalGet(0)]);
                if known {
                    code.push(W::LocalGet(1));
                    sized_flags(W::LocalGet(2), &mut code);
                } else {
                    code.extend([
                        W::I64Const(i64::MAX),
                        W::LocalGet(1),
                        W::I32Const(!SIZED),
                        W::I32And,
                    ]);
                }
                code.extend([
                    W::I32Const(0),
                    W::StructNew(instance(IteratorSpliterator, linker)),
                ]);
                Vec::new()
            }
            Self::EmptyFactory => {
                let empty = instance(EmptyReferenceSpliterator, linker);
                let global = linker.global(Value::Ref(empty));
                code.extend(
                    super::super::resource::singleton(empty, global, []).into_instructions(),
                );
                return Ok(Body::new([], code));
            }
            Self::EmptyAdvance(all) => {
                nonnull(1, linker, &mut code);
                if !all {
                    code.push(W::I32Const(0));
                }
                Vec::new()
            }
            Self::EmptySplit => {
                code.push(W::RefNull(NULL_REF));
                Vec::new()
            }
            Self::EmptyEstimate => {
                code.push(W::I64Const(0));
                Vec::new()
            }
            Self::EmptyCharacteristics => {
                code.push(W::I32Const(SIZED));
                Vec::new()
            }
            Self::IteratorAdapter => {
                nonnull(0, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::RefNull(NULL_REF),
                    W::I32Const(0),
                    W::StructNew(instance(SpliteratorIterator, linker)),
                ]);
                Vec::new()
            }
            Self::AdapterAccept => {
                receiver(class, &mut code);
                code.extend([W::I32Const(1), set(class, ADAPTER_READY)]);
                receiver(class, &mut code);
                code.extend([W::LocalGet(1), set(class, ADAPTER_VALUE)]);
                Vec::new()
            }
            Self::AdapterHasNext | Self::AdapterNext => {
                let advance = method(Spliterator, "tryAdvance", ADVANCE, linker)?;
                advance_adapter(class, advance, &mut code);
                if matches!(self, Self::AdapterNext) {
                    require_adapter_value(
                        class,
                        linker.classes.target_release() >= 17,
                        linker,
                        &mut code,
                    );
                }
                Vec::new()
            }
            Self::AdapterRemaining => {
                nonnull(1, linker, &mut code);
                field(class, ADAPTER_READY, 0, &mut code);
                code.extend([W::If(BlockType::Empty), W::LocalGet(1)]);
                take_adapter_value(class, true, &mut code);
                code.extend([W::Call(consumer(linker)?), W::End]);
                field(class, ADAPTER_SOURCE, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(method(Spliterator, "forEachRemaining", EACH, linker)?),
                ]);
                Vec::new()
            }
            Self::ArrayFactory(range) => {
                nonnull(0, linker, &mut code);
                let heap = reference_storage(linker)?;
                let length = [
                    W::LocalGet(0),
                    W::RefCastNonNull(HeapType::Concrete(heap)),
                    W::ArrayLen,
                ];
                if range {
                    code.extend([W::LocalGet(1), W::LocalGet(2), W::I32GtU]);
                    code.extend(length.clone());
                    code.extend([W::LocalGet(2), W::I32LtU, W::I32Or, W::If(BlockType::Empty)]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::ArrayIndexOutOfBoundsException),
                    ));
                    code.push(W::End);
                }
                code.push(W::LocalGet(0));
                if range {
                    code.extend([W::LocalGet(1), W::LocalGet(2), W::LocalGet(3)]);
                } else {
                    code.push(W::I32Const(0));
                    code.extend(length);
                    code.push(W::LocalGet(1));
                }
                code.extend([
                    W::I32Const(SIZED),
                    W::I32Or,
                    W::I64Const(-1),
                    W::StructNew(instance(ArraySpliterator, linker)),
                ]);
                Vec::new()
            }
            Self::IteratorEstimate => {
                bind(class, 1, linker, &mut code)?;
                field(class, SIZE, 0, &mut code);
                vec![PAYLOAD]
            }
            Self::IteratorAdvance(all) => {
                nonnull(1, linker, &mut code);
                bind(class, 2, linker, &mut code)?;
                if all {
                    code.extend([
                        W::LocalGet(2),
                        W::LocalGet(1),
                        W::Call(method(Iterator, "forEachRemaining", EACH, linker)?),
                    ]);
                } else {
                    code.extend([
                        W::LocalGet(2),
                        W::Call(method(Iterator, "hasNext", HAS_NEXT, linker)?),
                        W::If(BlockType::Result(ValType::I32)),
                        W::LocalGet(1),
                        W::LocalGet(2),
                        W::Call(method(Iterator, "next", NEXT, linker)?),
                        W::Call(consumer(linker)?),
                        W::I32Const(1),
                        W::Else,
                        W::I32Const(0),
                        W::End,
                    ]);
                }
                vec![PAYLOAD]
            }
            Self::IteratorSplit => iterator_split(class, linker, &mut code)?,
            Self::ArrayEstimate => {
                field(class, ESTIMATE, 0, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::I64Const(-1),
                    W::I64Eq,
                    W::If(BlockType::Result(ValType::I64)),
                ]);
                field(class, FENCE, 0, &mut code);
                field(class, INDEX, 0, &mut code);
                code.extend([W::I32Sub, W::I64ExtendI32U, W::Else, W::LocalGet(1), W::End]);
                vec![ValType::I64]
            }
            Self::ArrayAdvance(all) => array_advance(class, all, linker, &mut code)?,
            Self::ArraySplit => array_split(class, linker, &mut code),
            Self::Characteristics => {
                field(class, FLAGS, 0, &mut code);
                Vec::new()
            }
            Self::Comparator => {
                field(class, FLAGS, 0, &mut code);
                code.extend([
                    W::I32Const(SORTED),
                    W::I32And,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::IllegalStateException),
                ));
                code.extend([W::End, W::RefNull(NULL_REF)]);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn take_adapter_value(class: u32, clear: bool, code: &mut Vec<W<'static>>) {
    receiver(class, code);
    code.extend([W::I32Const(0), set(class, ADAPTER_READY)]);
    field(class, ADAPTER_VALUE, 0, code);
    if clear {
        receiver(class, code);
        code.extend([W::RefNull(NULL_REF), set(class, ADAPTER_VALUE)]);
    }
}

fn advance_adapter(class: u32, advance: u32, code: &mut Vec<W<'static>>) {
    field(class, ADAPTER_READY, 0, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    field(class, ADAPTER_SOURCE, 0, code);
    code.extend([W::LocalGet(0), W::Call(advance), W::Drop, W::End]);
    field(class, ADAPTER_READY, 0, code);
}

fn require_adapter_value<R: Read + Seek>(
    class: u32,
    clear: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NoSuchElementException),
    ));
    code.push(W::End);
    take_adapter_value(class, clear, code);
}

fn sized_flags(flags: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        flags.clone(),
        W::I32Const(CONCURRENT),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Result(ValType::I32)),
        flags.clone(),
        W::I32Const(SIZED),
        W::I32Or,
        W::Else,
        flags,
        W::End,
    ]);
}

fn bind<R: Read + Seek>(
    class: u32,
    cursor: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, CURSOR, 0, code);
    code.extend([W::LocalTee(cursor), W::RefIsNull, W::If(BlockType::Empty)]);
    receiver(class, code);
    field(class, SOURCE, 0, code);
    code.extend([
        W::Call(method(Collection, "iterator", ITERATOR, linker)?),
        W::LocalTee(cursor),
        set(class, CURSOR),
    ]);
    receiver(class, code);
    field(class, SOURCE, 0, code);
    code.extend([
        W::Call(method(Collection, "size", "()I", linker)?),
        W::I64ExtendI32S,
        set(class, SIZE),
        W::End,
    ]);
    Ok(())
}

fn iterator_split<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITER: u32 = 1;
    const REMAINING: u32 = 2;
    const LIMIT: u32 = 3;
    const ARRAY: u32 = 4;
    const COUNT: u32 = 5;
    const SIZE_HINT: u32 = 6;
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let storage = reference_storage(linker)?;
    let has_next = method(Iterator, "hasNext", HAS_NEXT, linker)?;
    let next = method(Iterator, "next", NEXT, linker)?;
    bind(class, ITER, linker, code)?;
    field(class, SIZE, 0, code);
    code.extend([
        W::LocalTee(REMAINING),
        W::I64Const(1),
        W::I64LeS,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(ITER),
        W::Call(has_next),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    field(class, BATCH, 0, code);
    code.extend([
        W::I32Const(BATCH_UNIT),
        W::I32Add,
        W::LocalTee(LIMIT),
        W::I32Const(MAX_BATCH),
        W::LocalGet(LIMIT),
        W::I32Const(MAX_BATCH),
        W::I32LtU,
        W::Select,
        W::LocalTee(LIMIT),
        W::LocalGet(REMAINING),
        W::I32WrapI64,
        W::LocalGet(LIMIT),
        W::I64ExtendI32U,
        W::LocalGet(REMAINING),
        W::I64LtU,
        W::Select,
        W::LocalTee(LIMIT),
        W::ArrayNewDefault(array),
        W::LocalSet(ARRAY),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ARRAY),
        W::RefCastNonNull(HeapType::Concrete(storage)),
        W::LocalGet(COUNT),
        W::LocalGet(ITER),
        W::Call(next),
        W::ArraySet(storage),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(COUNT),
        W::LocalGet(LIMIT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(has_next),
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    receiver(class, code);
    code.extend([
        W::LocalGet(COUNT),
        set(class, BATCH),
        W::I64Const(-1),
        W::LocalSet(SIZE_HINT),
        W::LocalGet(REMAINING),
        W::I64Const(i64::MAX),
        W::I64Ne,
        W::If(BlockType::Empty),
    ]);
    receiver(class, code);
    code.extend([
        W::LocalGet(REMAINING),
        W::LocalGet(COUNT),
        W::I64ExtendI32U,
        W::I64Sub,
        set(class, SIZE),
    ]);
    if linker.classes.target_release() >= 21 {
        code.extend([W::Else, W::I64Const(i64::MAX / 2), W::LocalSet(SIZE_HINT)]);
    }
    code.extend([
        W::End,
        W::LocalGet(ARRAY),
        W::I32Const(0),
        W::LocalGet(COUNT),
    ]);
    field(class, FLAGS, 0, code);
    code.extend([
        W::LocalSet(LIMIT),
        W::LocalGet(SIZE_HINT),
        W::I64Const(-1),
        W::I64Eq,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(LIMIT),
        W::I32Const(SIZED),
        W::I32Or,
        W::Else,
        W::LocalGet(LIMIT),
        W::I32Const(!SIZED),
        W::I32And,
        W::End,
        W::LocalGet(SIZE_HINT),
        W::StructNew(instance(ArraySpliterator, linker)),
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I64,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I64,
    ])
}

fn array_split<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const LO: u32 = 1;
    const MID: u32 = 2;
    const PREFIX_SIZE: u32 = 3;
    field(class, INDEX, 0, code);
    code.push(W::LocalTee(LO));
    field(class, FENCE, 0, code);
    code.extend([
        W::I32Add,
        W::I32Const(1),
        W::I32ShrU,
        W::LocalTee(MID),
        W::LocalGet(LO),
        W::I32LeU,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    receiver(class, code);
    code.extend([W::LocalGet(MID), set(class, INDEX)]);
    field(class, ESTIMATE, 0, code);
    code.extend([
        W::LocalTee(PREFIX_SIZE),
        W::I64Const(-1),
        W::I64Ne,
        W::If(BlockType::Empty),
    ]);
    receiver(class, code);
    field(class, ESTIMATE, 0, code);
    code.extend([
        W::LocalGet(PREFIX_SIZE),
        W::I64Const(1),
        W::I64ShrU,
        W::LocalTee(PREFIX_SIZE),
        W::I64Sub,
        set(class, ESTIMATE),
        W::End,
    ]);
    field(class, STORAGE, 0, code);
    code.extend([W::LocalGet(LO), W::LocalGet(MID)]);
    field(class, FLAGS, 0, code);
    code.extend([
        W::LocalGet(PREFIX_SIZE),
        W::StructNew(instance(ArraySpliterator, linker)),
    ]);
    vec![ValType::I32, ValType::I32, ValType::I64]
}

fn array_advance<R: Read + Seek>(
    class: u32,
    all: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const POSITION: u32 = 2;
    const LIMIT: u32 = 3;
    let storage = reference_storage(linker)?;
    let accept = consumer(linker)?;
    nonnull(1, linker, code);
    field(class, INDEX, 0, code);
    code.push(W::LocalTee(POSITION));
    field(class, FENCE, 0, code);
    code.extend([W::LocalTee(LIMIT), W::I32GeU, W::If(BlockType::Empty)]);
    if !all {
        code.push(W::I32Const(0));
    }
    code.extend([W::Return, W::End]);
    receiver(class, code);
    if all {
        code.push(W::LocalGet(LIMIT));
    } else {
        code.extend([W::LocalGet(POSITION), W::I32Const(1), W::I32Add]);
    }
    code.push(set(class, INDEX));
    if all {
        code.push(W::Loop(BlockType::Empty));
    }
    code.push(W::LocalGet(1));
    field(class, STORAGE, 0, code);
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(storage)),
        W::LocalGet(POSITION),
        W::ArrayGet(storage),
        W::Call(accept),
    ]);
    if all {
        code.extend([
            W::LocalGet(POSITION),
            W::I32Const(1),
            W::I32Add,
            W::LocalTee(POSITION),
            W::LocalGet(LIMIT),
            W::I32LtU,
            W::BrIf(0),
            W::End,
        ]);
    } else {
        code.push(W::I32Const(1));
    }
    Ok(vec![ValType::I32, ValType::I32])
}

fn reference_storage<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    linker.classes.load("[Ljava/lang/Object;")?;
    Ok(linker.classes.reference_array().unwrap())
}

fn consumer<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(Builtin::Sam(sam::CONSUMER), "accept", ACCEPT, linker)
}

fn receiver(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))]);
}

fn set(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}

fn instance<R: Read + Seek>(class: Class, linker: &mut Linker<R>) -> u32 {
    linker.builtin_instance(Builtin::Collections(class))
}

fn method<R: Read + Seek>(
    class: Class,
    name: &str,
    sig: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    virtual_call(Builtin::Collections(class), name, sig, linker)
}
