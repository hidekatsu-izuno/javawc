//! Pull-based traversal and single-use lifecycle for sequential reference streams.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use super::*;
use crate::wasm::bytecode::{Signature, Value, exceptions::TAG};

pub(super) const STATE: u32 = 0;
pub(super) const PARENT: u32 = 1;
pub(super) const ARGUMENT: u32 = 2;
pub(super) const STORAGE: u32 = 3;
const CURRENT: u32 = 4;
pub(super) const KIND: u32 = 5;
const STATUS: u32 = 6;
const USED: u32 = 7;
pub(super) const POSITION: u32 = 8;
pub(super) const FENCE: u32 = 9;
pub(super) const REMAINING: u32 = 10;
const NESTED: u32 = 11;
pub(super) const LONG_VALUE: u32 = 12;
pub(super) const LONG_FENCE: u32 = 13;
const READY: i32 = 1;
const DONE: i32 = 2;

const HEAD: u32 = 0;
const TAIL: u32 = 1;
const CLOSED: u32 = 2;
const ACTIVE: u32 = 3;
const PARALLEL: u32 = 4;
const ACTION: u32 = 0;
const FOLLOWING: u32 = 1;

pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I64,
    PAYLOAD,
    ValType::I64,
    ValType::I64,
];

#[derive(Clone, Copy, Eq, PartialEq)]
#[repr(i32)]
pub(in crate::wasm::bytecode) enum Stage {
    Array,
    ReferenceSpliterator,
    Iterator,
    Generate,
    Filter,
    Map,
    Peek,
    Limit,
    Skip,
    Distinct,
    TakeWhile,
    DropWhile,
    FlatMap,
    SortNatural,
    Sort,
    LongArray,
    LongOne,
    LongRange,
    SizedGenerate,
    LongGenerate,
    LongIterate,
    LongSpliterator,
    LongFilter,
    LongMap,
    LongPeek,
    LongLimit,
    LongSkip,
    LongTakeWhile,
    LongDropWhile,
    LongDistinct,
    LongFlatMap,
    LongMapMulti,
    LongSort,
    LongUnordered,
    BoxLong,
    LongToObject,
    ObjectToLong,
    Unordered,
    IntArray,
    StringChars,
    StringCodePoints,
    ObjectToInt,
    ObjectToDouble,
    DoubleArray,
    DoubleFilter,
    DoubleMap,
    DoublePeek,
    DoubleDistinct,
    DoubleSort,
    DoubleSortPassthrough,
    BoxDouble,
    DoubleToObject,
    IntFilter,
    IntMap,
    IntPeek,
    BoxInt,
    IntToObject,
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Helper {
    RandomRange(collections::random::stream::Kind),
    CheckOpen,
    Claim,
    HasNext,
    Take,
    Advance,
    ExactSize,
    Close,
    ReleaseNested,
    Sort,
    CollectLong,
    CollectDouble,
    LongSplitFlags,
    LongSplitEstimate,
    SplitReference,
    ReleaseLongSplit,
    ResolveLongSplit,
    ResolveReferenceSplit,
    PrepareEmptyLimit,
    DoubleSorted,
}

impl Helper {
    pub fn emit<R: Read + Seek>(self, linker: &mut Linker<R>) -> Result<(Signature, Body)> {
        if self == Self::Sort {
            return super::sort::emit(linker);
        }
        if matches!(self, Self::CollectLong | Self::CollectDouble) {
            return super::long::collect_array(self == Self::CollectDouble, linker);
        }
        if self == Self::ReleaseLongSplit {
            return super::long_split::release(linker);
        }
        if self == Self::ResolveLongSplit {
            return super::long_split::resolve(DeferredLongSplit, linker);
        }
        if self == Self::ResolveReferenceSplit {
            return super::long_split::resolve(DeferredReferenceSplit, linker);
        }
        let stream = instance(Pipeline, linker);
        let (result, mut code, locals) = match self {
            Self::CheckOpen => (None, check_open(stream, linker), Vec::new()),
            Self::Claim => {
                let mut code = vec![
                    W::LocalGet(0),
                    W::Call(linker.stream_helper(Self::CheckOpen)),
                ];
                code.extend(write(stream, 0, USED, W::I32Const(1)));
                code.extend(field(stream, 0, STATE));
                let state = instance(State, linker);
                code.extend([
                    cast(state),
                    W::LocalGet(0),
                    W::StructSet {
                        struct_type_index: state,
                        field_index: ACTIVE,
                    },
                ]);
                (None, code, Vec::new())
            }
            Self::HasNext => (Some(Value::Int), has_next(stream, linker), Vec::new()),
            Self::Take => (Some(Value::Int), take(stream, linker), Vec::new()),
            Self::Advance => (
                Some(Value::Int),
                advance(stream, linker)?,
                vec![
                    ValType::I32,
                    PAYLOAD,
                    PAYLOAD,
                    PAYLOAD,
                    ValType::I64,
                    ValType::I32,
                ],
            ),
            Self::ExactSize => (
                Some(Value::Long),
                exact_size(stream, linker)?,
                vec![ValType::I32, ValType::I64],
            ),
            Self::Close => (None, close(stream, linker)?, vec![PAYLOAD; 4]),
            Self::ReleaseNested => (None, release_nested(stream, linker)?, vec![PAYLOAD; 2]),
            Self::PrepareEmptyLimit => (None, prepare_empty_limit(stream, linker), Vec::new()),
            Self::DoubleSorted => (Some(Value::Int), double_sorted(stream), vec![ValType::I32]),
            Self::LongSplitFlags => (
                Some(Value::Int),
                super::long_split::flags(stream, linker)?,
                vec![ValType::I32, ValType::I32],
            ),
            Self::LongSplitEstimate => (
                Some(Value::Long),
                super::long_split::estimate(stream, linker)?,
                vec![ValType::I64, PAYLOAD],
            ),
            Self::SplitReference => {
                let (code, locals) = super::spliterator::split_pipeline(stream, linker)?;
                (Some(Value::Ref(stream)), code, locals)
            }
            Self::RandomRange(kind) => return kind.range(linker),
            Self::Sort
            | Self::CollectLong
            | Self::CollectDouble
            | Self::ReleaseLongSplit
            | Self::ResolveLongSplit
            | Self::ResolveReferenceSplit => {
                unreachable!("helper with a separate signature")
            }
        };
        code.push(W::End);
        Ok((
            Signature {
                params: if self == Self::ReleaseNested {
                    vec![
                        Value::Ref(stream),
                        Value::Ref(linker.exception(Builtin::Throwable)),
                        Value::Int,
                    ]
                } else {
                    vec![Value::Ref(stream)]
                },
                result,
            },
            Body::new(locals, code),
        ))
    }
}

pub(in crate::wasm::bytecode) fn collection_stream<R: Read + Seek>(
    parallel: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let spliterator = call(
        COLLECTION,
        "spliterator",
        "()Ljava/util/Spliterator;",
        linker,
    )?;
    let factory = linker.call(
        0,
        &MethodRef {
            class: StreamSupport.name().into(),
            name: "stream".into(),
            descriptor: "(Ljava/util/Spliterator;Z)Ljava/util/stream/Stream;".into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(spliterator),
        W::I32Const(i32::from(parallel)),
        W::Call(factory),
        W::End,
    ]);
    Ok(Body::new([], code))
}

pub(in crate::wasm::bytecode) fn iterator_stream<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    source(
        Stage::Iterator,
        W::LocalGet(local),
        W::I32Const(0),
        W::I32Const(0),
        linker,
        code,
    );
}

pub(super) fn set_parallel<R: Read + Seek>(
    stream: u32,
    value: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(field(instance(Pipeline, linker), stream, STATE));
    let state = instance(State, linker);
    code.extend([
        cast(state),
        value,
        W::StructSet {
            struct_type_index: state,
            field_index: PARALLEL,
        },
    ]);
}

pub(super) fn is_parallel<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend(field(instance(Pipeline, linker), 0, STATE));
    let state = instance(State, linker);
    code.extend([
        cast(state),
        W::StructGet {
            struct_type_index: state,
            field_index: PARALLEL,
        },
    ]);
}

pub(super) fn source<R: Read + Seek>(
    kind: Stage,
    argument: W<'static>,
    first: W<'static>,
    end: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    source_with_longs(
        kind,
        argument,
        (first, end),
        (W::I64Const(0), W::I64Const(0)),
        linker,
        code,
    );
}

pub(super) fn source_with_longs<R: Read + Seek>(
    kind: Stage,
    argument: W<'static>,
    (first, end): (W<'static>, W<'static>),
    (long_start, long_end): (W<'static>, W<'static>),
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::StructNewDefault(instance(State, linker)),
        W::RefNull(NULL_REF),
        argument,
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(kind as i32),
        W::I32Const(0),
        W::I32Const(0),
        first,
        end,
        long_start,
        W::RefNull(NULL_REF),
        W::I64Const(0),
        long_end,
        W::StructNew(instance(Pipeline, linker)),
    ]);
}

pub(super) fn long_array<R: Read + Seek>(
    array: W<'static>,
    bounds: (W<'static>, W<'static>),
    flags: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    source_with_longs(
        Stage::LongArray,
        array,
        bounds,
        (W::I64Const(0), flags),
        linker,
        code,
    );
}

pub(super) fn array_source<R: Read + Seek>(
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = references(linker)?;
    nonnull(0, linker, code);
    let length = if range { 3 } else { 1 };
    code.extend([
        W::LocalGet(0),
        cast(array),
        W::ArrayLen,
        W::LocalSet(length),
    ]);
    if range {
        code.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::I32GtS,
            W::LocalGet(1),
            W::I32Const(0),
            W::I32LtS,
            W::I32Or,
            W::LocalGet(2),
            W::LocalGet(length),
            W::I32GtS,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ArrayIndexOutOfBoundsException),
        ));
        code.push(W::End);
    }
    source_with_longs(
        Stage::Array,
        W::LocalGet(0),
        (
            if range {
                W::LocalGet(1)
            } else {
                W::I32Const(0)
            },
            W::LocalGet(if range { 2 } else { length }),
        ),
        (
            W::I64Const(0),
            W::I64Const(i64::from(long_split::ARRAY_FLAGS)),
        ),
        linker,
        code,
    );
    Ok(vec![ValType::I32])
}

pub(super) fn stream_of<R: Read + Seek>(
    method: Method,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let empty = |linker: &mut Linker<R>, code: &mut Vec<W<'static>>| {
        source_with_longs(
            Stage::Array,
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 0,
            },
            (W::I32Const(0), W::I32Const(0)),
            (
                W::I64Const(0),
                W::I64Const(i64::from(long_split::SIZE_FLAGS)),
            ),
            linker,
            code,
        );
    };
    if matches!(method, Method::Empty) {
        empty(linker, code);
    } else {
        if matches!(method, Method::One(true)) {
            code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
            empty(linker, code);
            code.extend([W::Return, W::End]);
        }
        code.extend([
            W::LocalGet(0),
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 1,
            },
            W::LocalSet(1),
        ]);
        source_with_longs(
            Stage::Array,
            W::LocalGet(1),
            (W::I32Const(0), W::I32Const(1)),
            (
                W::I64Const(0),
                W::I64Const(i64::from(long_split::ARRAY_FLAGS)),
            ),
            linker,
            code,
        );
        return Ok(vec![PAYLOAD]);
    }
    Ok(Vec::new())
}

pub(super) fn fork_stateless(stream: u32, parent: u32, stage: u32, code: &mut Vec<W<'static>>) {
    code.extend(field(stream, 0, STATE));
    code.push(W::LocalGet(parent));
    code.extend(field(stream, 0, ARGUMENT));
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::LocalGet(stage),
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(0),
        W::I64Const(0),
        W::RefNull(NULL_REF),
        W::I64Const(0),
        W::I64Const(0),
        W::StructNew(stream),
    ]);
}
pub(super) fn append<R: Read + Seek>(
    stage: Stage,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    if matches!(
        stage,
        Stage::Limit | Stage::Skip | Stage::LongLimit | Stage::LongSkip
    ) {
        code.extend([
            W::LocalGet(1),
            W::I64Const(0),
            W::I64LtS,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalArgumentException),
        ));
        code.push(W::End);
        if stage == Stage::Skip {
            code.extend([
                W::LocalGet(1),
                W::I64Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::Return,
                W::End,
            ]);
        }
    }
    let callback = matches!(
        stage,
        Stage::Filter
            | Stage::Map
            | Stage::Peek
            | Stage::TakeWhile
            | Stage::DropWhile
            | Stage::FlatMap
            | Stage::Sort
            | Stage::LongFilter
            | Stage::LongMap
            | Stage::LongPeek
            | Stage::LongTakeWhile
            | Stage::LongDropWhile
            | Stage::LongFlatMap
            | Stage::LongMapMulti
            | Stage::LongToObject
            | Stage::ObjectToLong
            | Stage::ObjectToInt
            | Stage::ObjectToDouble
            | Stage::DoubleFilter
            | Stage::DoubleMap
            | Stage::DoublePeek
            | Stage::DoubleToObject
            | Stage::IntFilter
            | Stage::IntMap
            | Stage::IntPeek
            | Stage::IntToObject
    );
    if callback {
        nonnull(1, linker, code);
    }
    code.extend([W::LocalGet(0), W::Call(linker.stream_helper(Helper::Claim))]);
    let stream = instance(Pipeline, linker);
    code.extend(field(stream, 0, STATE));
    code.extend([
        W::LocalGet(0),
        if callback {
            W::LocalGet(1)
        } else {
            W::RefNull(NULL_REF)
        },
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
    ]);
    if stage == Stage::DoubleSort {
        code.extend([
            W::I32Const(Stage::DoubleSortPassthrough as i32),
            W::I32Const(Stage::DoubleSort as i32),
            W::LocalGet(0),
            W::Call(linker.stream_helper(Helper::DoubleSorted)),
            W::Select,
        ]);
    } else {
        code.push(W::I32Const(stage as i32));
    }
    code.extend([
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(0),
        match stage {
            Stage::Limit | Stage::Skip | Stage::LongLimit | Stage::LongSkip => W::LocalGet(1),
            Stage::DropWhile | Stage::LongDropWhile => W::I64Const(1),
            _ => W::I64Const(0),
        },
        W::RefNull(NULL_REF),
        W::I64Const(0),
        W::I64Const(0),
        W::StructNew(stream),
    ]);
    Vec::new()
}

fn check_open<R: Read + Seek>(stream: u32, linker: &mut Linker<R>) -> Vec<W<'static>> {
    let state = instance(State, linker);
    let mut code = field(stream, 0, USED).to_vec();
    code.extend(field(stream, 0, STATE));
    code.extend([
        cast(state),
        W::StructGet {
            struct_type_index: state,
            field_index: CLOSED,
        },
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    let illegal = linker.exception(Builtin::IllegalStateException);
    let detail =
        super::super::concat::word("stream has already been operated upon or closed", linker);
    code.extend(exceptions::new_throwable(
        illegal,
        W::RefNull(NULL_REF),
        W::Call(detail),
        false,
    ));
    code.extend([W::Throw(TAG), W::End]);
    code
}

fn has_next<R: Read + Seek>(stream: u32, linker: &mut Linker<R>) -> Vec<W<'static>> {
    let mut code = field(stream, 0, STATUS).to_vec();
    code.extend([
        W::I32Const(READY),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    code.extend(field(stream, 0, STATUS));
    code.extend([
        W::I32Const(DONE),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(linker.stream_helper(Helper::Advance)),
        W::If(BlockType::Empty),
    ]);
    code.extend(write(stream, 0, STATUS, W::I32Const(READY)));
    code.extend([W::I32Const(1), W::Return, W::End]);
    code.extend(write(stream, 0, STATUS, W::I32Const(DONE)));
    code.push(W::I32Const(0));
    code
}

fn take<R: Read + Seek>(stream: u32, linker: &mut Linker<R>) -> Vec<W<'static>> {
    let mut code = vec![
        W::LocalGet(0),
        W::Call(linker.stream_helper(Helper::HasNext)),
        W::If(BlockType::Empty),
    ];
    code.extend(write(stream, 0, STATUS, W::I32Const(0)));
    code.extend([W::I32Const(1), W::Return, W::End, W::I32Const(0)]);
    code
}

pub(super) fn current(stream: u32) -> [W<'static>; 2] {
    [
        cast(stream),
        W::StructGet {
            struct_type_index: stream,
            field_index: CURRENT,
        },
    ]
}

pub(super) fn each(
    local: u32,
    take: u32,
    code: &mut Vec<W<'static>>,
    operation: impl FnOnce(&mut Vec<W<'static>>),
) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(local),
        W::Call(take),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    operation(code);
    code.extend([W::Br(0), W::End, W::End]);
}

fn advance<R: Read + Seek>(stream: u32, linker: &mut Linker<R>) -> Result<Vec<W<'static>>> {
    const STAGE: u32 = 1;
    const VALUE: u32 = 2;
    const UPSTREAM: u32 = 3;
    const TEMPORARY: u32 = 4;
    let mut code = field(stream, 0, KIND).to_vec();
    code.push(W::LocalSet(STAGE));
    let case = |stage: Stage| {
        [
            W::LocalGet(STAGE),
            W::I32Const(stage as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]
    };
    let array = references(linker)?;
    code.extend(case(Stage::Array));
    advance_array(stream, array, ARGUMENT, VALUE, &mut code);
    code.push(W::End);

    any_stage(
        STAGE,
        &[Stage::Iterator, Stage::ReferenceSpliterator],
        &mut code,
    );
    code.extend(field(stream, 0, ARGUMENT));
    code.push(W::LocalSet(TEMPORARY));
    advance_iterator(stream, TEMPORARY, VALUE, linker, &mut code)?;
    code.push(W::End);

    code.extend(case(Stage::Generate));
    code.extend(field(stream, 0, ARGUMENT));
    code.extend([
        W::Call(call(SUPPLIER, "get", OBJECT, linker)?),
        W::LocalSet(VALUE),
    ]);
    finish(stream, VALUE, &mut code);
    code.push(W::End);

    code.extend(field(stream, 0, PARENT));
    code.push(W::LocalSet(UPSTREAM));
    let take = linker.stream_helper(Helper::Take);
    super::long::advance_sources(stream, &case, linker, &mut code)?;
    super::int::advance_sources(stream, &case, linker, &mut code)?;
    code.extend(case(Stage::FlatMap));
    flat_map(stream, false, linker, &mut code)?;
    code.push(W::End);
    code.extend(case(Stage::LongFlatMap));
    flat_map(stream, true, linker, &mut code)?;
    code.push(W::End);
    if linker.classes.target_release() >= 16 {
        code.extend(case(Stage::LongMapMulti));
        super::long::pull_multi(stream, UPSTREAM, TEMPORARY, linker, &mut code)?;
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(STAGE),
        W::I32Const(Stage::Sort as i32),
        W::I32Eq,
        W::LocalGet(STAGE),
        W::I32Const(Stage::SortNatural as i32),
        W::I32Eq,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    sorted(stream, array, linker, &mut code)?;
    advance_array(stream, array, STORAGE, VALUE, &mut code);
    code.push(W::End);

    code.extend(stage_pair(STAGE, Stage::Limit, Stage::LongLimit));
    code.extend(field(stream, 0, REMAINING));
    code.extend([
        W::I64Eqz,
        W::If(BlockType::Empty),
        // Bind a supplied source or let a blocking sort consume its input.
        W::LocalGet(UPSTREAM),
        W::Call(linker.stream_helper(Helper::PrepareEmptyLimit)),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    decrement(stream, &mut code);
    code.push(W::End);

    code.extend(stage_pair(STAGE, Stage::Skip, Stage::LongSkip));
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    code.extend(field(stream, 0, REMAINING));
    code.extend([
        W::I64Eqz,
        W::BrIf(1),
        W::LocalGet(UPSTREAM),
        W::Call(take),
        W::I32Eqz,
    ]);
    return_if_exhausted(&mut code);
    decrement(stream, &mut code);
    code.extend([W::Br(0), W::End, W::End, W::End]);

    code.push(W::Loop(BlockType::Empty));
    code.extend([W::LocalGet(UPSTREAM), W::Call(take), W::I32Eqz]);
    return_if_exhausted(&mut code);
    super::long::advance_stage(stream, &case, linker, &mut code)?;
    code.push(W::LocalGet(UPSTREAM));
    code.extend(current(stream));
    code.push(W::LocalSet(VALUE));

    let predicate = call(PREDICATE, "test", "(Ljava/lang/Object;)Z", linker)?;
    code.extend(case(Stage::Filter));
    apply(stream, VALUE, predicate, &mut code);
    code.extend([W::I32Eqz, W::BrIf(1), W::End]);
    code.extend(case(Stage::Map));
    apply(
        stream,
        VALUE,
        call(
            FUNCTION,
            "apply",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?,
        &mut code,
    );
    code.extend([W::LocalSet(VALUE), W::End]);
    code.extend(case(Stage::Peek));
    apply(
        stream,
        VALUE,
        call(CONSUMER, "accept", "(Ljava/lang/Object;)V", linker)?,
        &mut code,
    );
    code.push(W::End);
    code.extend(case(Stage::TakeWhile));
    apply(stream, VALUE, predicate, &mut code);
    code.push(W::I32Eqz);
    return_if_exhausted(&mut code);
    code.push(W::End);
    code.extend(case(Stage::DropWhile));
    code.extend(field(stream, 0, REMAINING));
    code.extend([W::I64Eqz, W::I32Eqz, W::If(BlockType::Empty)]);
    apply(stream, VALUE, predicate, &mut code);
    code.push(W::BrIf(2));
    code.extend(write(stream, 0, REMAINING, W::I64Const(0)));
    code.extend([W::End, W::End]);
    code.extend(case(Stage::Distinct));
    distinct(stream, VALUE, TEMPORARY, linker, &mut code)?;
    code.extend([W::I32Eqz, W::BrIf(1), W::End]);
    finish(stream, VALUE, &mut code);
    code.extend([W::End, W::Unreachable]);
    Ok(code)
}

pub(super) fn distinct<R: Read + Seek>(
    stream: u32,
    value: u32,
    temporary: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(field(stream, 0, STORAGE));
    code.extend([
        W::LocalTee(temporary),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    let (set, init) = construct(collections::Class::HashSet, linker)?;
    code.extend([
        W::StructNewDefault(set),
        W::LocalTee(temporary),
        W::Call(init),
    ]);
    code.extend(write(stream, 0, STORAGE, W::LocalGet(temporary)));
    code.extend([
        W::End,
        W::LocalGet(temporary),
        W::LocalGet(value),
        W::Call(call(
            "java/util/HashSet",
            "add",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
    ]);
    Ok(())
}

fn stage_pair(stage: u32, first: Stage, second: Stage) -> [W<'static>; 8] {
    [
        W::LocalGet(stage),
        W::I32Const(first as i32),
        W::I32Eq,
        W::LocalGet(stage),
        W::I32Const(second as i32),
        W::I32Eq,
        W::I32Or,
        W::If(BlockType::Empty),
    ]
}

fn advance_iterator<R: Read + Seek>(
    stream: u32,
    iterator: u32,
    value: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(iterator),
        W::Call(call(ITER, "hasNext", "()Z", linker)?),
        W::I32Eqz,
    ]);
    return_if_exhausted(code);
    code.extend([
        W::LocalGet(iterator),
        W::Call(call(ITER, "next", OBJECT, linker)?),
        W::LocalSet(value),
    ]);
    finish(stream, value, code);
    Ok(())
}

fn advance_array(stream: u32, array: u32, source: u32, value: u32, code: &mut Vec<W<'static>>) {
    code.extend(field(stream, 0, POSITION));
    code.extend(field(stream, 0, FENCE));
    code.push(W::I32GeU);
    return_if_exhausted(code);
    code.extend(field(stream, 0, source));
    code.push(cast(array));
    code.extend(field(stream, 0, POSITION));
    code.extend([W::ArrayGet(array), W::LocalSet(value)]);
    code.extend([W::LocalGet(0), cast(stream)]);
    code.extend(field(stream, 0, POSITION));
    code.extend([
        W::I32Const(1),
        W::I32Add,
        W::StructSet {
            struct_type_index: stream,
            field_index: POSITION,
        },
    ]);
    finish(stream, value, code);
}

pub(super) fn return_if_exhausted(code: &mut Vec<W<'static>>) {
    code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
}

pub(super) fn finish(stream: u32, value: u32, code: &mut Vec<W<'static>>) {
    code.extend(write(stream, 0, CURRENT, W::LocalGet(value)));
    code.extend([W::I32Const(1), W::Return]);
}

fn apply(stream: u32, value: u32, function: u32, code: &mut Vec<W<'static>>) {
    code.extend(field(stream, 0, ARGUMENT));
    code.extend([W::LocalGet(value), W::Call(function)]);
}

pub(super) fn decrement(stream: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(stream)]);
    code.extend(field(stream, 0, REMAINING));
    code.extend([
        W::I64Const(1),
        W::I64Sub,
        W::StructSet {
            struct_type_index: stream,
            field_index: REMAINING,
        },
    ]);
}

fn prepare_empty_limit<R: Read + Seek>(stream: u32, linker: &mut Linker<R>) -> Vec<W<'static>> {
    let mut code = vec![W::Loop(BlockType::Empty)];
    code.extend(field(stream, 0, KIND));
    code.extend([
        W::I32Const(Stage::ReferenceSpliterator as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    super::spliterator::reference_source(stream, 0, linker, &mut code);
    code.extend([
        W::Call(linker.stream_helper(Helper::ResolveReferenceSplit)),
        W::Drop,
        W::Return,
        W::End,
    ]);
    code.extend(field(stream, 0, KIND));
    code.extend([
        W::I32Const(Stage::DoubleSort as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(linker.stream_helper(Helper::Take)),
        W::Drop,
        W::Return,
        W::End,
    ]);
    code.extend(field(stream, 0, KIND));
    code.extend([
        W::I32Const(Stage::LongSpliterator as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(field(stream, 0, ARGUMENT));
    code.extend([
        W::Call(linker.stream_helper(Helper::ResolveLongSplit)),
        W::Drop,
        W::Return,
        W::End,
    ]);
    code.extend(field(stream, 0, PARENT));
    code.extend([W::LocalTee(0), W::RefIsNull, W::I32Eqz, W::BrIf(0), W::End]);
    code
}

fn double_sorted(stream: u32) -> Vec<W<'static>> {
    const STAGE: u32 = 1;
    let mut code = vec![W::Loop(BlockType::Empty)];
    code.extend(field(stream, 0, KIND));
    code.push(W::LocalSet(STAGE));
    any_stage(
        STAGE,
        &[Stage::DoubleSort, Stage::DoubleSortPassthrough],
        &mut code,
    );
    code.extend([W::I32Const(1), W::Return, W::End]);
    any_stage(
        STAGE,
        &[
            Stage::DoubleFilter,
            Stage::DoublePeek,
            Stage::LongLimit,
            Stage::LongSkip,
            Stage::LongUnordered,
        ],
        &mut code,
    );
    code.extend(field(stream, 0, PARENT));
    code.extend([W::LocalSet(0), W::Br(1), W::End, W::End, W::I32Const(0)]);
    code
}

fn exact_size<R: Read + Seek>(stream: u32, linker: &mut Linker<R>) -> Result<Vec<W<'static>>> {
    const STAGE: u32 = 1;
    const SIZE: u32 = 2;
    let mut code = field(stream, 0, KIND).to_vec();
    code.push(W::LocalSet(STAGE));
    any_stage(
        STAGE,
        &[
            Stage::Array,
            Stage::LongArray,
            Stage::LongOne,
            Stage::IntArray,
            Stage::DoubleArray,
            Stage::StringChars,
        ],
        &mut code,
    );
    code.extend(field(stream, 0, FENCE));
    code.extend(field(stream, 0, POSITION));
    code.extend([W::I32Sub, W::I64ExtendI32U, W::Return, W::End]);
    any_stage(STAGE, &[Stage::ReferenceSpliterator], &mut code);
    super::spliterator::exact_size(stream, linker, &mut code)?;
    code.extend([W::Return, W::End]);
    any_stage(STAGE, &[Stage::SizedGenerate], &mut code);
    code.extend(field(stream, 0, REMAINING));
    code.extend([W::Return, W::End]);
    any_stage(STAGE, &[Stage::LongRange], &mut code);
    code.extend(field(stream, 0, LONG_FENCE));
    code.extend(field(stream, 0, REMAINING));
    code.extend([
        W::I64LtS,
        W::If(BlockType::Empty),
        W::I64Const(0),
        W::Return,
        W::End,
    ]);
    code.extend(field(stream, 0, LONG_FENCE));
    code.extend(field(stream, 0, REMAINING));
    code.extend([
        W::I64Sub,
        W::LocalTee(SIZE),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
        W::I64Const(-1),
        W::Return,
        W::End,
        W::LocalGet(SIZE),
    ]);
    code.extend(field(stream, 0, POSITION));
    code.extend([
        W::I64ExtendI32U,
        W::I64Add,
        W::LocalTee(SIZE),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
        W::I64Const(-1),
        W::Return,
        W::End,
        W::LocalGet(SIZE),
        W::Return,
        W::End,
    ]);
    any_stage(STAGE, &[Stage::LongSpliterator], &mut code);
    code.extend(field(stream, 0, FENCE));
    code.extend([
        W::I32Const(long_split::SIZED),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I64Const(-1),
        W::Return,
        W::End,
    ]);
    code.extend(field(stream, 0, ARGUMENT));
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I64Const(0),
        W::Return,
        W::End,
    ]);
    code.extend(field(stream, 0, ARGUMENT));
    code.extend([
        W::Call(call(
            "java/util/Spliterator",
            "getExactSizeIfKnown",
            "()J",
            linker,
        )?),
        W::Return,
        W::End,
    ]);
    any_stage(
        STAGE,
        &[
            Stage::Map,
            Stage::Peek,
            Stage::Unordered,
            Stage::SortNatural,
            Stage::Sort,
            Stage::LongMap,
            Stage::LongPeek,
            Stage::BoxLong,
            Stage::LongToObject,
            Stage::ObjectToLong,
            Stage::ObjectToInt,
            Stage::ObjectToDouble,
            Stage::DoubleMap,
            Stage::DoublePeek,
            Stage::DoubleSort,
            Stage::DoubleSortPassthrough,
            Stage::BoxDouble,
            Stage::DoubleToObject,
            Stage::IntMap,
            Stage::IntPeek,
            Stage::BoxInt,
            Stage::IntToObject,
            Stage::LongSort,
            Stage::LongUnordered,
        ],
        &mut code,
    );
    code.extend(field(stream, 0, PARENT));
    code.extend([
        W::Call(linker.stream_helper(Helper::ExactSize)),
        W::Return,
        W::End,
    ]);
    if linker.classes.target_release() >= 17 {
        any_stage(
            STAGE,
            &[Stage::Limit, Stage::Skip, Stage::LongLimit, Stage::LongSkip],
            &mut code,
        );
        code.extend(field(stream, 0, PARENT));
        code.extend([
            W::Call(linker.stream_helper(Helper::ExactSize)),
            W::LocalTee(SIZE),
            W::I64Const(0),
            W::I64LtS,
            W::If(BlockType::Empty),
            W::I64Const(-1),
            W::Return,
            W::End,
        ]);
        any_stage(STAGE, &[Stage::Limit, Stage::LongLimit], &mut code);
        code.push(W::LocalGet(SIZE));
        code.extend(field(stream, 0, REMAINING));
        code.extend([
            W::I64LtS,
            W::If(BlockType::Empty),
            W::LocalGet(SIZE),
            W::Return,
            W::End,
        ]);
        code.extend(field(stream, 0, REMAINING));
        code.extend([W::Return, W::End, W::LocalGet(SIZE)]);
        code.extend(field(stream, 0, REMAINING));
        code.extend([W::I64GtS, W::If(BlockType::Empty), W::LocalGet(SIZE)]);
        code.extend(field(stream, 0, REMAINING));
        code.extend([
            W::I64Sub,
            W::Return,
            W::End,
            W::I64Const(0),
            W::Return,
            W::End,
        ]);
    }
    code.push(W::I64Const(-1));
    Ok(code)
}

pub(super) fn any_stage(local: u32, stages: &[Stage], code: &mut Vec<W<'static>>) {
    for (index, stage) in stages.iter().enumerate() {
        code.extend([W::LocalGet(local), W::I32Const(*stage as i32), W::I32Eq]);
        if index != 0 {
            code.push(W::I32Or);
        }
    }
    code.push(W::If(BlockType::Empty));
}

pub(super) fn on_close<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const SHARED: u32 = 2;
    const NODE: u32 = 3;
    const LAST: u32 = 4;
    let stream = instance(Pipeline, linker);
    let state = instance(State, linker);
    let handler = instance(CloseHandler, linker);
    code.extend([
        W::LocalGet(0),
        W::Call(linker.stream_helper(Helper::CheckOpen)),
    ]);
    nonnull(1, linker, code);
    code.extend(field(stream, 0, STATE));
    code.extend([
        W::LocalSet(SHARED),
        W::LocalGet(1),
        W::RefNull(NULL_REF),
        W::StructNew(handler),
        W::LocalSet(NODE),
    ]);
    code.extend(field(state, SHARED, TAIL));
    code.extend([W::LocalTee(LAST), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(write(state, SHARED, HEAD, W::LocalGet(NODE)));
    code.push(W::Else);
    code.extend(write(handler, LAST, FOLLOWING, W::LocalGet(NODE)));
    code.push(W::End);
    code.extend(write(state, SHARED, TAIL, W::LocalGet(NODE)));
    code.push(W::LocalGet(0));
    vec![PAYLOAD; 3]
}

fn close<R: Read + Seek>(stream: u32, linker: &mut Linker<R>) -> Result<Vec<W<'static>>> {
    const SHARED: u32 = 1;
    const NEXT: u32 = 2;
    const PRIMARY: u32 = 3;
    const FAILURE: u32 = 4;
    let state = instance(State, linker);
    let handler = instance(CloseHandler, linker);
    let run = call("java/lang/Runnable", "run", "()V", linker)?;
    let suppress = call(
        "java/lang/Throwable",
        "addSuppressed",
        "(Ljava/lang/Throwable;)V",
        linker,
    )?;
    let mut code = field(stream, 0, STATE).to_vec();
    code.push(W::LocalSet(SHARED));
    code.extend(field(state, SHARED, CLOSED));
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    code.extend(write(state, SHARED, CLOSED, W::I32Const(1)));
    let mut release = field(state, SHARED, ACTIVE).to_vec();
    release.extend([
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::Call(linker.stream_helper(Helper::ReleaseNested)),
    ]);
    catch_close(release, PRIMARY, FAILURE, suppress, &mut code);
    code.extend(write(state, SHARED, ACTIVE, W::RefNull(NULL_REF)));
    code.extend(field(state, SHARED, HEAD));
    code.push(W::LocalSet(NEXT));
    code.extend(write(state, SHARED, HEAD, W::RefNull(NULL_REF)));
    code.extend(write(state, SHARED, TAIL, W::RefNull(NULL_REF)));
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(NEXT),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    let mut invoke = field(handler, NEXT, ACTION).to_vec();
    invoke.push(W::Call(run));
    catch_close(invoke, PRIMARY, FAILURE, suppress, &mut code);
    code.extend(field(handler, NEXT, FOLLOWING));
    code.extend([
        W::LocalSet(NEXT),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(PRIMARY),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(PRIMARY),
        W::Throw(TAG),
        W::End,
    ]);
    Ok(code)
}

fn sorted<R: Read + Seek>(
    stream: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const LIST: u32 = 2;
    const UPSTREAM: u32 = 3;
    const RESULT: u32 = 4;
    code.extend(field(stream, 0, STORAGE));
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    super::collector::new_collection(collections::Class::ArrayList, LIST, linker, code)?;
    let add = call(
        "java/util/ArrayList",
        "add",
        "(Ljava/lang/Object;)Z",
        linker,
    )?;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(UPSTREAM),
        W::Call(linker.stream_helper(Helper::Take)),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(LIST),
        W::LocalGet(UPSTREAM),
    ]);
    code.extend(current(stream));
    code.extend([W::Call(add), W::Drop, W::Br(0), W::End, W::End]);
    code.extend([
        W::LocalGet(LIST),
        W::Call(call("java/util/ArrayList", "toArray", ARRAY, linker)?),
        W::LocalTee(RESULT),
        W::I32Const(0),
        W::LocalGet(RESULT),
        cast(array),
        W::ArrayLen,
    ]);
    code.extend(field(stream, 0, ARGUMENT));
    code.push(W::Call(linker.stream_helper(Helper::Sort)));
    code.extend(write(stream, 0, STORAGE, W::LocalGet(RESULT)));
    code.extend([
        W::LocalGet(0),
        cast(stream),
        W::LocalGet(RESULT),
        cast(array),
        W::ArrayLen,
        W::StructSet {
            struct_type_index: stream,
            field_index: FENCE,
        },
        W::End,
    ]);
    Ok(())
}

fn flat_map<R: Read + Seek>(
    stream: u32,
    long: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const VALUE: u32 = 2;
    const UPSTREAM: u32 = 3;
    const TEMPORARY: u32 = 4;
    let base = Base.name();
    let sequential = call(base, "sequential", BASE, linker)?;
    let iterator = call(base, "iterator", ITERATOR, linker)?;
    let close = call(base, "close", "()V", linker)?;
    let mapped = linker
        .classes
        .load(if long { LongStream } else { Stream }.name())?;
    let map = call(
        if long {
            "java/util/function/LongFunction"
        } else {
            FUNCTION
        },
        "apply",
        if long {
            "(J)Ljava/lang/Object;"
        } else {
            "(Ljava/lang/Object;)Ljava/lang/Object;"
        },
        linker,
    )?;
    code.push(W::Loop(BlockType::Empty));
    code.extend(field(stream, 0, STORAGE));
    code.extend([
        W::LocalTee(TEMPORARY),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(UPSTREAM),
        W::Call(linker.stream_helper(Helper::Take)),
        W::I32Eqz,
    ]);
    return_if_exhausted(code);
    if long {
        code.extend(field(stream, 0, ARGUMENT));
        code.extend(field(stream, UPSTREAM, LONG_VALUE));
        code.push(W::Call(map));
    } else {
        code.push(W::LocalGet(UPSTREAM));
        code.extend(current(stream));
        code.push(W::LocalSet(VALUE));
        apply(stream, VALUE, map, code);
    }
    linker.checked_cast(mapped, TEMPORARY, code);
    code.extend([W::LocalTee(TEMPORARY), W::RefIsNull, W::BrIf(1)]);
    code.extend(write(stream, 0, NESTED, W::LocalGet(TEMPORARY)));
    code.extend([
        W::LocalGet(TEMPORARY),
        W::Call(sequential),
        W::Call(iterator),
        W::LocalSet(TEMPORARY),
    ]);
    code.extend(write(stream, 0, STORAGE, W::LocalGet(TEMPORARY)));
    code.extend([
        W::End,
        W::LocalGet(TEMPORARY),
        W::Call(call(ITER, "hasNext", "()Z", linker)?),
        W::If(BlockType::Empty),
        W::LocalGet(TEMPORARY),
        W::Call(if long {
            call(LongIterator.name(), "nextLong", "()J", linker)?
        } else {
            call(ITER, "next", OBJECT, linker)?
        }),
    ]);
    if long {
        code.push(W::LocalSet(5));
        super::long::finish(stream, 5, code);
    } else {
        code.push(W::LocalSet(VALUE));
        finish(stream, VALUE, code);
    }
    code.push(W::End);
    code.extend(field(stream, 0, NESTED));
    code.extend(write(stream, 0, NESTED, W::RefNull(NULL_REF)));
    code.extend(write(stream, 0, STORAGE, W::RefNull(NULL_REF)));
    code.extend([W::Call(close), W::Br(0), W::End, W::Unreachable]);
    Ok(())
}

fn release_nested<R: Read + Seek>(stream: u32, linker: &mut Linker<R>) -> Result<Vec<W<'static>>> {
    const STAGE: u32 = 0;
    const PRIMARY: u32 = 1;
    const DISCARD: u32 = 2;
    const NEST: u32 = 3;
    const FAILURE: u32 = 4;
    let state = instance(State, linker);
    let close = call(Base.name(), "close", "()V", linker)?;
    let suppress = call(
        "java/lang/Throwable",
        "addSuppressed",
        "(Ljava/lang/Throwable;)V",
        linker,
    )?;
    let mut code = vec![W::LocalGet(DISCARD), W::If(BlockType::Empty)];
    code.extend(field(stream, STAGE, STATE));
    code.extend([
        cast(state),
        W::RefNull(NULL_REF),
        W::StructSet {
            struct_type_index: state,
            field_index: ACTIVE,
        },
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(STAGE),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    code.extend(field(stream, STAGE, NESTED));
    code.push(W::LocalSet(NEST));
    code.extend(field(stream, STAGE, KIND));
    code.extend([
        W::I32Const(Stage::LongSpliterator as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    let mut release_source = field(stream, STAGE, ARGUMENT).to_vec();
    release_source.push(W::Call(linker.stream_helper(Helper::ReleaseLongSplit)));
    catch_close(release_source, PRIMARY, FAILURE, suppress, &mut code);
    code.push(W::End);
    code.extend([
        W::LocalGet(DISCARD),
        W::LocalGet(NEST),
        W::RefIsNull,
        W::I32Eqz,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    code.extend(write(stream, STAGE, STORAGE, W::RefNull(NULL_REF)));
    code.push(W::End);
    code.extend([W::LocalGet(DISCARD), W::If(BlockType::Empty)]);
    for slot in [ARGUMENT, CURRENT] {
        code.extend(write(stream, STAGE, slot, W::RefNull(NULL_REF)));
    }
    code.extend([
        W::End,
        W::LocalGet(NEST),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(write(stream, STAGE, NESTED, W::RefNull(NULL_REF)));
    catch_close(
        [W::LocalGet(NEST), W::Call(close)],
        PRIMARY,
        FAILURE,
        suppress,
        &mut code,
    );
    code.push(W::End);
    code.extend(field(stream, STAGE, PARENT));
    code.extend([
        W::LocalSet(STAGE),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(PRIMARY),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(PRIMARY),
        W::Throw(TAG),
        W::End,
    ]);
    Ok(code)
}

pub(super) fn catch_close(
    invoke: impl IntoIterator<Item = W<'static>>,
    primary: u32,
    failure: u32,
    suppress: u32,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend(invoke);
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(failure),
        W::LocalGet(primary),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(failure),
        W::LocalSet(primary),
        W::Else,
        W::LocalGet(primary),
        W::LocalGet(failure),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(primary),
        W::LocalGet(failure),
        W::Call(suppress),
        W::End,
        W::End,
        W::End,
    ]);
}
