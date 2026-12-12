//! Bridges a Spliterator to the stream pipeline without eagerly consuming it.

mod fork;

use super::*;
use long_split::concat::{self, Kind};
use pipeline::{ARGUMENT, FENCE, KIND, LONG_FENCE, POSITION, Stage, any_stage};

pub(super) use fork::split_pipeline;

const SOURCE: u32 = 0;
const VALUE: u32 = 1;
const READY: u32 = 2;
const SPLITERATOR: &str = "java/util/Spliterator";
const SPLIT: &str = "()Ljava/util/Spliterator;";
const SORTED: i32 = 4;
const SIZED: i32 = 0x40;
const ORDERED: i32 = 0x10;
const VIEW_STREAM: u32 = 0;
const CAN_SPLIT: u32 = 1;
const TRAVERSED: u32 = 2;

pub(super) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, ValType::I32];
pub(super) const VIEW_FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Stream,
    Supplied,
    DelegateText(Class),
    Delegate(&'static str, &'static str),
    View,
    HasNext,
    Next,
    Accept,
    Advance(bool),
    Estimate,
    Flags,
    Split,
    Comparator,
    Concat,
    ConcatAdvance(bool),
    ConcatEstimate,
    ConcatFlags,
    ConcatSplit,
    ConcatComparator,
    ConcatClose,
}

impl Method {
    pub fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let locals = match self {
            Self::Supplied => {
                nonnull(0, linker, code);
                code.extend([
                    W::LocalGet(0),
                    W::RefNull(NULL_REF),
                    W::StructNew(instance(DeferredReferenceSplit, linker)),
                    W::RefNull(NULL_REF),
                    W::I32Const(0),
                    W::StructNew(instance(SpliteratorCursor, linker)),
                    W::LocalSet(3),
                ]);
                pipeline::source(
                    Stage::ReferenceSpliterator,
                    W::LocalGet(3),
                    W::I32Const(0),
                    W::LocalGet(1),
                    linker,
                    code,
                );
                code.push(W::LocalTee(3));
                pipeline::set_parallel(3, W::LocalGet(2), linker, code);
                vec![PAYLOAD]
            }
            Self::DelegateText(class) => {
                use crate::wasm::bytecode::concat::{object_string, word};
                let resolve = match class {
                    DeferredLongSplit => Helper::ResolveLongSplit,
                    DeferredReferenceSplit => Helper::ResolveReferenceSplit,
                    _ => unreachable!(),
                };
                let prefix = format!("{}[", class.name().replace('/', "."));
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.stream_helper(resolve)),
                    W::LocalSet(1),
                    W::Call(word(&prefix, linker)),
                ]);
                object_string(1, linker, code)?;
                code.extend([
                    W::Call(word("]", linker)),
                    W::Call(linker.concatenate_strings(3)),
                ]);
                vec![PAYLOAD]
            }
            Self::Delegate(name, descriptor) => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.stream_helper(Helper::ResolveReferenceSplit)),
                ]);
                if !descriptor.starts_with("()") {
                    code.push(W::LocalGet(1));
                }
                code.push(W::Call(call(SPLITERATOR, name, descriptor, linker)?));
                Vec::new()
            }
            Self::Stream => {
                let cursor = instance(SpliteratorCursor, linker);
                const CURSOR: u32 = 2;
                const CHARACTERISTICS: u32 = 3;
                nonnull(0, linker, code);
                let characteristics = call(SPLITERATOR, "characteristics", "()I", linker)?;
                let comparator = call(
                    SPLITERATOR,
                    "getComparator",
                    "()Ljava/util/Comparator;",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(characteristics),
                    W::LocalTee(CHARACTERISTICS),
                    W::I32Const(SORTED),
                    W::I32And,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Call(comparator),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(CHARACTERISTICS),
                    W::I32Const(!SORTED),
                    W::I32And,
                    W::LocalSet(CHARACTERISTICS),
                    W::End,
                    W::End,
                    W::LocalGet(0),
                    W::RefNull(NULL_REF),
                    W::I32Const(0),
                    W::StructNew(cursor),
                    W::LocalSet(CURSOR),
                ]);
                pipeline::source(
                    Stage::ReferenceSpliterator,
                    W::LocalGet(CURSOR),
                    W::I32Const(0),
                    W::LocalGet(CHARACTERISTICS),
                    linker,
                    code,
                );
                code.push(W::LocalTee(CURSOR));
                pipeline::set_parallel(CURSOR, W::LocalGet(1), linker, code);
                vec![PAYLOAD, ValType::I32]
            }
            Self::View => view(linker, code)?,
            Self::HasNext => {
                let cursor = instance(SpliteratorCursor, linker);
                let advance = call(
                    SPLITERATOR,
                    "tryAdvance",
                    "(Ljava/util/function/Consumer;)Z",
                    linker,
                )?;
                code.extend(field(cursor, 0, READY));
                code.extend([W::If(BlockType::Empty), W::I32Const(1), W::Return, W::End]);
                code.extend(field(cursor, 0, SOURCE));
                code.extend([W::LocalGet(0), W::Call(advance), W::LocalSet(1)]);
                code.extend(write(cursor, 0, READY, W::LocalGet(1)));
                code.push(W::LocalGet(1));
                vec![ValType::I32]
            }
            Self::Next => {
                let cursor = instance(SpliteratorCursor, linker);
                let has_next = call(ITER, "hasNext", "()Z", linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(has_next),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NoSuchElementException),
                ));
                code.push(W::End);
                code.extend(field(cursor, 0, VALUE));
                code.extend(write(cursor, 0, VALUE, W::RefNull(NULL_REF)));
                code.extend(write(cursor, 0, READY, W::I32Const(0)));
                Vec::new()
            }
            Self::Accept => {
                let cursor = instance(SpliteratorCursor, linker);
                code.extend(write(cursor, 0, VALUE, W::LocalGet(1)));
                Vec::new()
            }
            Self::Advance(each) => advance(each, linker, code)?,
            Self::Estimate | Self::Flags | Self::Comparator => {
                let view = instance(ReferenceSplit, linker);
                code.extend(field(view, 0, VIEW_STREAM));
                let helper = if matches!(self, Self::Estimate) {
                    Helper::LongSplitEstimate
                } else {
                    Helper::LongSplitFlags
                };
                code.push(W::Call(linker.stream_helper(helper)));
                if matches!(self, Self::Comparator) {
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
                }
                Vec::new()
            }
            Self::Split => split_view(linker, code),
            Self::Concat => concat::create(Kind::Reference, linker, code)?,
            Self::ConcatAdvance(each) => concat::advance(Kind::Reference, each, linker, code)?,
            Self::ConcatEstimate => concat::estimate(Kind::Reference, linker, code)?,
            Self::ConcatFlags => {
                concat::flags(Kind::Reference, linker, code)?;
                Vec::new()
            }
            Self::ConcatSplit => concat::split(Kind::Reference, linker, code)?,
            Self::ConcatComparator => {
                concat::comparator(Kind::Reference, linker, code)?;
                Vec::new()
            }
            Self::ConcatClose => concat::close(linker, code)?,
        };
        Ok(locals)
    }
}

pub(super) fn reference_source<R: Read + Seek>(
    stream: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let cursor = instance(SpliteratorCursor, linker);
    code.extend(field(stream, local, ARGUMENT));
    code.extend([
        cast(cursor),
        W::StructGet {
            struct_type_index: cursor,
            field_index: SOURCE,
        },
    ]);
}

pub(super) fn unordered<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    code.extend([
        W::LocalGet(0),
        W::Call(linker.stream_helper(Helper::LongSplitFlags)),
        W::I32Const(ORDERED),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    pipeline::append(Stage::Unordered, linker, code)
}

fn view<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let stream = instance(Pipeline, linker);
    code.extend([W::LocalGet(0), W::Call(linker.stream_helper(Helper::Claim))]);
    code.extend(field(stream, 0, KIND));
    code.push(W::LocalSet(1));
    any_stage(1, &[Stage::ReferenceSpliterator], code);
    reference_source(stream, 0, linker, code);
    code.extend([W::Return, W::End]);
    any_stage(1, &[Stage::Array], code);
    let array_factory = linker.call(
        0,
        &MethodRef {
            class: collections::Class::Spliterators.name().into(),
            name: "spliterator".into(),
            descriptor: "([Ljava/lang/Object;III)Ljava/util/Spliterator;".into(),
        },
        false,
    )?;
    for index in [ARGUMENT, POSITION, FENCE, LONG_FENCE] {
        code.extend(field(stream, 0, index));
    }
    code.extend([W::I32WrapI64, W::Call(array_factory), W::Return, W::End]);
    code.push(W::LocalGet(0));
    pipeline::is_parallel(linker, code);
    code.extend([
        W::LocalGet(1),
        W::I32Const(Stage::Generate as i32),
        W::I32Eq,
        W::I32Or,
        W::I32Const(0),
        W::StructNew(instance(ReferenceSplit, linker)),
    ]);
    Ok(vec![ValType::I32])
}

fn advance<R: Read + Seek>(
    each: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let view = instance(ReferenceSplit, linker);
    let stream = instance(Pipeline, linker);
    nonnull(1, linker, code);
    code.extend(write(view, 0, TRAVERSED, W::I32Const(1)));
    code.extend(field(view, 0, VIEW_STREAM));
    code.push(W::LocalSet(2));
    if each {
        code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    }
    code.extend([
        W::LocalGet(2),
        W::Call(linker.stream_helper(Helper::Take)),
        W::I32Eqz,
    ]);
    if each {
        code.push(W::BrIf(1));
    } else {
        pipeline::return_if_exhausted(code);
    }
    code.extend([W::LocalGet(1), W::LocalGet(2)]);
    code.extend(pipeline::current(stream));
    code.push(W::Call(call(
        CONSUMER,
        "accept",
        "(Ljava/lang/Object;)V",
        linker,
    )?));
    if each {
        code.extend([W::Br(0), W::End, W::End]);
    } else {
        code.push(W::I32Const(1));
    }
    Ok(vec![PAYLOAD])
}

fn split_view<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    let view = instance(ReferenceSplit, linker);
    code.extend(field(view, 0, CAN_SPLIT));
    code.extend(field(view, 0, TRAVERSED));
    code.extend([W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
    code.extend(field(view, 0, VIEW_STREAM));
    code.extend([
        W::Call(linker.stream_helper(Helper::SplitReference)),
        W::LocalTee(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Const(0),
        W::StructNew(view),
        W::Return,
        W::End,
        W::End,
        W::RefNull(NULL_REF),
    ]);
    vec![PAYLOAD]
}

pub(super) fn exact_size<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(field(stream, 0, FENCE));
    code.extend([
        W::I32Const(SIZED),
        W::I32And,
        W::If(BlockType::Result(ValType::I64)),
    ]);
    reference_source(stream, 0, linker, code);
    code.extend([
        W::Call(call(SPLITERATOR, "getExactSizeIfKnown", "()J", linker)?),
        W::Else,
        W::I64Const(-1),
        W::End,
    ]);
    Ok(())
}
