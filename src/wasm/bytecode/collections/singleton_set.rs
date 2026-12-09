use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{PUBLIC, STATIC};
use crate::wasm::bytecode::{
    Body,
    arrays::Helper as ArrayHelper,
    documents::{field, nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    sam,
};

use super::{Class, Class::*, HAS_NEXT, ITERATOR, NEXT};

const ELEMENT: u32 = 0;
const AVAILABLE: u32 = 1;
const EACH: &str = "(Ljava/util/function/Consumer;)V";
const SPLIT: &str = "()Ljava/util/Spliterator;";
const ARRAY: &str = "[Ljava/lang/Object;";
const NONNULL: i32 = 0x100;
const DISTINCT: i32 = 1;
const ORDERED: i32 = 0x10;
const SIZED: i32 = 0x40;
const IMMUTABLE: i32 = 0x400;
const SUBSIZED: i32 = 0x4000;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory,
    Size,
    Contains,
    Hash,
    Cursor(bool),
    Next,
    HasNext,
    TryAdvance,
    TrySplit,
    Estimate,
    Flags,
    Each,
    Clear,
    ToArray(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Collections, "singleton", "(Ljava/lang/Object;)Ljava/util/Set;") => Self::Factory,
        (SingletonSet, "size", "()I") => Self::Size,
        (SingletonSet, "contains", "(Ljava/lang/Object;)Z") => Self::Contains,
        (SingletonSet, "hashCode", "()I") => Self::Hash,
        (SingletonSet, "iterator", ITERATOR) => Self::Cursor(false),
        (SingletonSet, "spliterator", SPLIT) => Self::Cursor(true),
        (SingletonSet, "forEach", EACH) => Self::Each,
        (SingletonSet, "clear", "()V") => Self::Clear,
        (SingletonSet, "removeIf", "(Ljava/util/function/Predicate;)Z") => Self::Clear,
        (SingletonSet, "toArray", "()[Ljava/lang/Object;") => Self::ToArray(false),
        (SingletonSet, "toArray", "([Ljava/lang/Object;)[Ljava/lang/Object;") => Self::ToArray(true),
        (SingletonSetIterator, "next", NEXT) => Self::Next,
        (SingletonSetIterator, "hasNext", HAS_NEXT) => Self::HasNext,
        (SingletonSetSpliterator, "tryAdvance", "(Ljava/util/function/Consumer;)Z") => Self::TryAdvance,
        (SingletonSetSpliterator, "trySplit", SPLIT) => Self::TrySplit,
        (SingletonSetSpliterator, "estimateSize", "()J") => Self::Estimate,
        (SingletonSetSpliterator, "characteristics", "()I") => Self::Flags,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Factory) {
                STATIC
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        match self {
            Self::Factory => code.extend([
                W::LocalGet(0),
                W::StructNew(linker.builtin_instance(Builtin::Collections(SingletonSet))),
            ]),
            Self::Size => code.push(W::I32Const(1)),
            Self::Contains => {
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                field(class, ELEMENT, 0, &mut code);
                code.extend([W::RefIsNull, W::Else, W::LocalGet(1)]);
                field(class, ELEMENT, 0, &mut code);
                code.extend([
                    W::Call(virtual_call(
                        Builtin::Object,
                        "equals",
                        "(Ljava/lang/Object;)Z",
                        linker,
                    )?),
                    W::End,
                ]);
            }
            Self::Hash => {
                field(class, ELEMENT, 0, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                    W::LocalGet(1),
                    W::Call(virtual_call(Builtin::Object, "hashCode", "()I", linker)?),
                    W::End,
                ]);
                locals.push(PAYLOAD);
            }
            Self::Cursor(spliterator) => {
                let cursor = if spliterator {
                    SingletonSetSpliterator
                } else {
                    SingletonSetIterator
                };
                field(class, ELEMENT, 0, &mut code);
                code.extend([
                    W::I32Const(1),
                    W::StructNew(linker.builtin_instance(Builtin::Collections(cursor))),
                ]);
            }
            Self::HasNext => field(class, AVAILABLE, 0, &mut code),
            Self::Estimate => {
                field(class, AVAILABLE, 0, &mut code);
                code.push(W::I64ExtendI32U);
            }
            Self::TrySplit => code.push(W::RefNull(NULL_REF)),
            Self::Flags => {
                field(class, ELEMENT, 0, &mut code);
                code.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                    W::I32Const(NONNULL),
                    W::End,
                    W::I32Const(DISTINCT | ORDERED | SIZED | IMMUTABLE | SUBSIZED),
                    W::I32Or,
                ]);
            }
            Self::Next | Self::TryAdvance => {
                let consume = matches!(self, Self::TryAdvance);
                if consume {
                    nonnull(1, linker, &mut code);
                }
                field(class, AVAILABLE, 0, &mut code);
                code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                if consume {
                    code.extend([W::I32Const(0), W::Return]);
                } else {
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::NoSuchElementException),
                    ));
                }
                code.extend([
                    W::End,
                    W::LocalGet(0),
                    W::RefCastNonNull(HeapType::Concrete(class)),
                    W::I32Const(0),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: AVAILABLE,
                    },
                ]);
                if consume {
                    call_consumer(class, linker, &mut code)?;
                    code.push(W::I32Const(1));
                } else {
                    field(class, ELEMENT, 0, &mut code);
                }
            }
            Self::Each => call_consumer(class, linker, &mut code)?,
            Self::Clear => code.extend(exceptions::throw_new(
                linker.exception(Builtin::UnsupportedOperationException),
            )),
            Self::ToArray(typed) => {
                let array = linker.classes.load(ARRAY)?;
                if typed {
                    typed_array(class, linker, &mut code);
                    locals.push(ValType::I32);
                } else {
                    field(class, ELEMENT, 0, &mut code);
                    code.push(W::ArrayNewFixed {
                        array_type_index: array,
                        array_size: 1,
                    });
                }
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn call_consumer<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let accept = virtual_call(
        Builtin::Sam(sam::CONSUMER),
        "accept",
        "(Ljava/lang/Object;)V",
        linker,
    )?;
    code.push(W::LocalGet(1));
    field(class, ELEMENT, 0, code);
    code.push(W::Call(accept));
    Ok(())
}

fn typed_array<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let storage = linker.classes.reference_array().unwrap();
    let heap = HeapType::Concrete(storage);
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::RefCastNonNull(heap),
        W::ArrayLen,
        W::LocalTee(2),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::I32Const(1),
        W::Call(linker.array_helper(ArrayHelper::NewLike)),
        W::LocalSet(1),
        W::End,
        W::LocalGet(1),
    ]);
    field(class, ELEMENT, 0, code);
    code.extend([
        W::Call(linker.array_helper(ArrayHelper::Store)),
        W::LocalGet(1),
        W::RefCastNonNull(heap),
        W::I32Const(0),
    ]);
    field(class, ELEMENT, 0, code);
    code.extend([
        W::ArraySet(storage),
        W::LocalGet(2),
        W::I32Const(1),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::RefCastNonNull(heap),
        W::I32Const(1),
        W::RefNull(NULL_REF),
        W::ArraySet(storage),
        W::End,
        W::LocalGet(1),
    ]);
}
