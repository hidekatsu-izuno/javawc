//! Collections.nCopies keeps a single reference regardless of the logical length.
use super::super::{map::raw_hash, singleton::nullable_equals};
use super::*;
use crate::wasm::bytecode::streams::Class as StreamClass;

const COUNT: u32 = 1;
const VALUE: u32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory,
    Stream(bool),
    Split,
    Apply,
    Size,
    Get,
    Contains,
    Index(bool),
    Slice,
    Array,
    TypedArray,
    Equals,
    Hash,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Collections, "nCopies", "(ILjava/lang/Object;)Ljava/util/List;") => Self::Factory,
        (CopiesList, "stream" | "parallelStream", "()Ljava/util/stream/Stream;") => Self::Stream(name == "parallelStream"),
        (CopiesList, "spliterator", "()Ljava/util/Spliterator;") => Self::Split,
        (CopiesFunction, "apply", GET) => Self::Apply,
        (CopiesList, "size", "()I") => Self::Size,
        (CopiesList, "get", GET) => Self::Get,
        (CopiesList, "contains", ADD) => Self::Contains,
        (CopiesList, "indexOf" | "lastIndexOf", QUERY) => Self::Index(name == "lastIndexOf"),
        (CopiesList, "subList", SUB_LIST) => Self::Slice,
        (CopiesList, "toArray", TO_ARRAY) => Self::Array,
        (CopiesList, "toArray", TYPED_ARRAY) => Self::TypedArray,
        (CopiesList, "equals", ADD) => Self::Equals,
        (CopiesList, "hashCode", "()I") => Self::Hash,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        match self {
            Self::Factory => {
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                    W::Call(concat::word("List length = ", linker)),
                ]);
                decimal(0, linker, &mut code)?;
                code.push(W::Call(linker.concatenate_strings(2)));
                throw_message(Builtin::IllegalArgumentException, 2, linker, &mut code);
                locals.push(PAYLOAD);
                let view = linker.builtin_instance(Builtin::Collections(CopiesList));
                code.extend([
                    W::End,
                    W::I32Const(0),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::StructNew(view),
                ]);
            }
            Self::Apply => code.extend(get(class, 0, 0)),
            Self::Stream(_) | Self::Split => {
                // Map a lazy integer range to a constant reference. The stream
                // owns the cursor and controls whether splitting is permitted.
                let int = StreamClass::IntStream.name();
                let range = linker.call(
                    class,
                    &MethodRef {
                        class: int.into(),
                        name: "range".into(),
                        descriptor: "(II)Ljava/util/stream/IntStream;".into(),
                    },
                    true,
                )?;
                code.push(W::I32Const(0));
                code.extend(get(class, COUNT, 0));
                code.push(W::Call(range));
                if matches!(self, Self::Stream(true)) {
                    code.push(W::Call(invoke(
                        linker,
                        int,
                        "parallel",
                        "()Ljava/util/stream/IntStream;",
                        true,
                    )?));
                }
                code.extend(get(class, VALUE, 0));
                code.push(W::StructNew(
                    linker.builtin_instance(Builtin::Collections(CopiesFunction)),
                ));
                code.push(W::Call(invoke(
                    linker,
                    int,
                    "mapToObj",
                    "(Ljava/util/function/IntFunction;)Ljava/util/stream/Stream;",
                    true,
                )?));
                if matches!(self, Self::Split) {
                    code.push(W::Call(invoke(
                        linker,
                        StreamClass::Base.name(),
                        "spliterator",
                        "()Ljava/util/Spliterator;",
                        true,
                    )?));
                }
            }
            Self::Size => code.extend(get(class, COUNT, 0)),
            Self::Get => {
                code.push(W::LocalGet(1));
                code.extend(get(class, COUNT, 0));
                if linker.classes.target_release() >= 21 {
                    code.push(W::Call(linker.list_helper(Helper::Bounds(false))));
                } else {
                    code.extend([
                        W::LocalTee(2),
                        W::I32GeU,
                        W::If(BlockType::Empty),
                        W::Call(concat::word("Index: ", linker)),
                    ]);
                    decimal(1, linker, &mut code)?;
                    code.push(W::Call(concat::word(", Size: ", linker)));
                    decimal(2, linker, &mut code)?;
                    code.push(W::Call(linker.concatenate_strings(4)));
                    throw_message(Builtin::IndexOutOfBoundsException, 3, linker, &mut code);
                    code.push(W::End);
                    locals.extend([ValType::I32, PAYLOAD]);
                }
                code.extend(get(class, VALUE, 0));
            }
            Self::Contains | Self::Index(_) => {
                code.extend(get(class, COUNT, 0));
                code.push(W::If(BlockType::Result(ValType::I32)));
                code.extend(get(class, VALUE, 0));
                code.push(W::LocalSet(2));
                locals.push(PAYLOAD);
                nullable_equals(1, 2, object_equals(linker)?, &mut code);
                code.extend([W::Else, W::I32Const(0), W::End]);
                if let Self::Index(last) = self {
                    code.push(W::If(BlockType::Result(ValType::I32)));
                    if last {
                        code.extend(get(class, COUNT, 0));
                        code.extend([W::I32Const(1), W::I32Sub]);
                    } else {
                        code.push(W::I32Const(0));
                    }
                    code.extend([W::Else, W::I32Const(-1), W::End]);
                }
            }
            Self::Slice => {
                sublist::check_range(get(class, COUNT, 0), linker, &mut code)?;
                locals.push(PAYLOAD);
                code.extend([W::I32Const(0), W::LocalGet(2), W::LocalGet(1), W::I32Sub]);
                code.extend(get(class, VALUE, 0));
                code.push(W::StructNew(class));
            }
            Self::Array => {
                code.extend(get(class, VALUE, 0));
                code.extend(get(class, COUNT, 0));
                code.push(W::ArrayNew(linker.classes.load("[Ljava/lang/Object;")?));
            }
            Self::TypedArray => {
                return abstract_methods::Method::ToArray(true).emit(class, linker, code);
            }
            Self::Equals => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Empty),
                ]);
                code.extend(get(class, COUNT, 0));
                code.extend(get(class, COUNT, 1));
                code.extend([
                    W::I32Ne,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                code.extend(get(class, COUNT, 0));
                code.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::Return,
                    W::End,
                ]);
                for receiver in 0..=1 {
                    code.extend(get(class, VALUE, receiver));
                    code.push(W::LocalSet(receiver + 2));
                }
                nullable_equals(2, 3, object_equals(linker)?, &mut code);
                code.extend([W::Return, W::End]);
                // The generic comparison has three reference locals, beginning at 2.
                return abstract_methods::Method::Equals.emit(class, linker, code);
            }
            Self::Hash => {
                locals = hash(class, linker, &mut code)?;
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn hash<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const N: u32 = 1;
    const ITEM: u32 = 2;
    const FACTOR: u32 = 3;
    const OFFSET: u32 = 4;
    const RESULT: u32 = 5;
    code.extend(get(class, COUNT, 0));
    code.extend([
        W::LocalTee(N),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    code.extend(get(class, VALUE, 0));
    code.push(W::LocalSet(ITEM));
    raw_hash(ITEM, linker, code)?;
    // Compose h -> 31*h + itemHash by squaring, modulo 2^32.
    code.extend([
        W::LocalSet(OFFSET),
        W::I32Const(31),
        W::LocalSet(FACTOR),
        W::I32Const(1),
        W::LocalSet(RESULT),
        W::Loop(BlockType::Empty),
        W::LocalGet(N),
        W::I32Const(1),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        W::LocalGet(FACTOR),
        W::I32Mul,
        W::LocalGet(OFFSET),
        W::I32Add,
        W::LocalSet(RESULT),
        W::End,
        W::LocalGet(FACTOR),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(OFFSET),
        W::I32Mul,
        W::LocalSet(OFFSET),
        W::LocalGet(FACTOR),
        W::LocalGet(FACTOR),
        W::I32Mul,
        W::LocalSet(FACTOR),
        W::LocalGet(N),
        W::I32Const(1),
        W::I32ShrU,
        W::LocalTee(N),
        W::BrIf(0),
        W::End,
        W::LocalGet(RESULT),
    ]);
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}
