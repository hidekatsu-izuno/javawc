//! Optional operations shared by archive code, HTTP, and streams.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        concat,
        documents::{field, nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
        sam,
    },
};

use super::Class;

const OBJECT: &str = "()Ljava/lang/Object;";
const OPTIONAL_NAME: &str = "java/util/Optional";
const OPTIONAL_TYPE: &str = "()Ljava/util/Optional;";
const OPTIONAL_FACTORY: &str = "(Ljava/lang/Object;)Ljava/util/Optional;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Filter,
    FlatMap,
    Or,
    Supplier(bool),
    Present(bool),
    ThrowEmpty,
    Equals,
    Hash,
    Text,
}

impl Method {
    pub(super) fn since(self) -> u16 {
        match self {
            Self::Or | Self::Present(true) => 9,
            Self::ThrowEmpty => 10,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let locals = match self {
            Self::Filter | Self::FlatMap | Self::Or => transform(self, class, linker, code)?,
            Self::Supplier(throw) => supply(class, throw, linker, code)?,
            Self::Present(otherwise) => {
                let value = if otherwise { 3 } else { 2 };
                let accept = virtual_call(
                    Builtin::Sam(sam::CONSUMER),
                    "accept",
                    "(Ljava/lang/Object;)V",
                    linker,
                )?;
                field(class, 0, 0, code);
                code.extend([W::LocalTee(value), W::RefIsNull, W::If(BlockType::Empty)]);
                if otherwise {
                    let run = virtual_call(Builtin::Sam(sam::RUNNABLE), "run", "()V", linker)?;
                    code.extend([W::LocalGet(2), W::Call(run)]);
                }
                code.extend([
                    W::Else,
                    W::LocalGet(1),
                    W::LocalGet(value),
                    W::Call(accept),
                    W::End,
                ]);
                vec![PAYLOAD]
            }
            Self::ThrowEmpty => {
                field(class, 0, 0, code);
                code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
                let description = concat::word("No value present", linker);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::NoSuchElementException),
                    W::Call(description),
                    code,
                );
                code.extend([W::End, W::LocalGet(1)]);
                vec![PAYLOAD]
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
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                field(class, 0, 0, code);
                field(class, 0, 1, code);
                let equals = linker.call(
                    class,
                    &MethodRef {
                        class: Builtin::Objects.name().into(),
                        name: "equals".into(),
                        descriptor: "(Ljava/lang/Object;Ljava/lang/Object;)Z".into(),
                    },
                    false,
                )?;
                code.push(W::Call(equals));
                vec![]
            }
            Self::Hash | Self::Text => {
                field(class, 0, 0, code);
                code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
                if matches!(self, Self::Hash) {
                    code.extend([W::I32Const(0), W::Return, W::End, W::LocalGet(1)]);
                    code.push(W::Call(virtual_call(
                        Builtin::Object,
                        "hashCode",
                        "()I",
                        linker,
                    )?));
                } else {
                    code.extend([
                        W::Call(concat::word("Optional.empty", linker)),
                        W::Return,
                        W::End,
                        W::Call(concat::word("Optional[", linker)),
                    ]);
                    concat::object_string(1, linker, code)?;
                    code.extend([
                        W::Call(concat::word("]", linker)),
                        W::Call(linker.concatenate_strings(3)),
                    ]);
                }
                vec![PAYLOAD]
            }
        };
        Ok(locals)
    }
}

pub(super) fn create<R: Read + Seek>(
    class: u32,
    nullable: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if nullable {
        code.extend([
            W::LocalGet(0),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Call(empty(class, linker)?),
            W::Return,
            W::End,
        ]);
    } else {
        nonnull(0, linker, code);
    }
    code.extend([
        W::LocalGet(0),
        W::StructNew(linker.builtin_instance(Builtin::Http(Class::Optional))),
    ]);
    Ok(())
}

fn factory<R: Read + Seek>(
    class: u32,
    method: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        class,
        &MethodRef {
            class: OPTIONAL_NAME.into(),
            name: method.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}

pub(super) fn empty<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    factory(class, "empty", OPTIONAL_TYPE, linker)
}

pub(super) fn of_nullable<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    factory(class, "ofNullable", OPTIONAL_FACTORY, linker)
}

fn supplier<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    Ok(linker
        .virtual_call(
            class,
            &MethodRef {
                class: "java/util/function/Supplier".into(),
                name: "get".into(),
                descriptor: OBJECT.into(),
            },
            true,
        )?
        .0)
}

fn transform<R: Read + Seek>(
    method: Method,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    field(class, 0, 0, code);
    code.extend([W::LocalTee(2), W::RefIsNull]);
    if matches!(method, Method::Or) {
        code.push(W::I32Eqz);
    }
    code.push(W::If(BlockType::Empty));
    if matches!(method, Method::FlatMap) {
        code.push(W::Call(empty(class, linker)?));
    } else {
        code.push(W::LocalGet(0));
    }
    code.extend([W::Return, W::End, W::LocalGet(1)]);
    if matches!(method, Method::Filter) {
        let test = linker
            .virtual_call(
                class,
                &MethodRef {
                    class: "java/util/function/Predicate".into(),
                    name: "test".into(),
                    descriptor: "(Ljava/lang/Object;)Z".into(),
                },
                true,
            )?
            .0;
        code.extend([
            W::LocalGet(2),
            W::Call(test),
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(0),
            W::Else,
            W::Call(empty(class, linker)?),
            W::End,
        ]);
    } else {
        if matches!(method, Method::Or) {
            code.push(W::Call(supplier(class, linker)?));
        } else {
            let apply = virtual_call(
                Builtin::Sam(sam::FUNCTION),
                "apply",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                linker,
            )?;
            code.extend([W::LocalGet(2), W::Call(apply)]);
        }
        linker.checked_cast(class, 2, code);
        code.push(W::LocalSet(2));
        nonnull(2, linker, code);
        code.push(W::LocalGet(2));
    }
    Ok(vec![PAYLOAD])
}

fn supply<R: Read + Seek>(
    class: u32,
    throw: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, 0, 0, code);
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(supplier(class, linker)?),
    ]);
    if throw {
        let throwable = linker.classes.load_builtin(Builtin::Throwable);
        linker.checked_cast(throwable, 2, code);
        code.push(W::LocalSet(2));
        nonnull(2, linker, code);
        code.extend([W::LocalGet(2), W::Throw(exceptions::TAG)]);
    }
    Ok(vec![PAYLOAD])
}
