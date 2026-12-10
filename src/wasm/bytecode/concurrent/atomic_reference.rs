//! Atomic reference operations over one guest object field.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{FINAL, MethodRef, PUBLIC},
    wasm::bytecode::{classes::OBJECT, concat, exceptions::PAYLOAD, link::Linker},
};

use super::{ATOMIC_VALUE, Class, Class::AtomicReference, cast, get, nonnull, set};

#[derive(Clone, Copy)]
enum Operation {
    Default,
    Initialize,
    Read,
    Write,
    Exchange,
    Compare(bool),
    Update(Callback, ResultValue),
    Text,
}

#[derive(Clone, Copy)]
enum Callback {
    Unary,
    Binary,
}

#[derive(Clone, Copy)]
enum ResultValue {
    Previous,
    Updated,
}

const GET: &str = "()Ljava/lang/Object;";
const SET: &str = "(Ljava/lang/Object;)V";
const UNARY: &str = "(Ljava/util/function/UnaryOperator;)Ljava/lang/Object;";
const BINARY: &str = "(Ljava/lang/Object;Ljava/util/function/BinaryOperator;)Ljava/lang/Object;";
const EXCHANGE: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const COMPARE: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Z";
const WITNESS: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";

#[derive(Clone, Copy)]
pub(super) struct Method {
    operation: Operation,
    since: u16,
}

impl Method {
    runtime_methods! {
        class, _name, _descriptor => (Operation, u16);
            (AtomicReference, "<init>", "()V") => (Operation::Default, 8),
            (AtomicReference, "<init>", SET) => (Operation::Initialize, 8),
            (AtomicReference, "get", GET) => (Operation::Read, 8),
            (AtomicReference, "getPlain" | "getOpaque" | "getAcquire", GET) => (Operation::Read, 9),
            (AtomicReference, "set" | "lazySet", SET) => (Operation::Write, 8),
            (AtomicReference, "setPlain" | "setOpaque" | "setRelease", SET) => (Operation::Write, 9),
            (AtomicReference, "getAndSet", EXCHANGE) => (Operation::Exchange, 8),
            (AtomicReference, "compareAndSet" | "weakCompareAndSet", COMPARE) => (Operation::Compare(false), 8),
            (AtomicReference, "weakCompareAndSetPlain" | "weakCompareAndSetVolatile" | "weakCompareAndSetAcquire" | "weakCompareAndSetRelease",
                COMPARE) => (Operation::Compare(false), 9),
            (AtomicReference, "compareAndExchange" | "compareAndExchangeAcquire" | "compareAndExchangeRelease",
                WITNESS) => (Operation::Compare(true), 9),
            (AtomicReference, "getAndUpdate", UNARY) => (Operation::Update(Callback::Unary, ResultValue::Previous), 8),
            (AtomicReference, "updateAndGet", UNARY) => (Operation::Update(Callback::Unary, ResultValue::Updated), 8),
            (AtomicReference, "getAndAccumulate", BINARY) => (Operation::Update(Callback::Binary, ResultValue::Previous), 8),
            (AtomicReference, "accumulateAndGet", BINARY) => (Operation::Update(Callback::Binary, ResultValue::Updated), 8),
            (AtomicReference, "toString", "()Ljava/lang/String;") => (Operation::Text, 8),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        let (operation, since) = Self::operation(class, name, descriptor)?;
        Some(Self { operation, since })
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }

    pub(super) fn flags(self) -> u16 {
        match self.operation {
            Operation::Default | Operation::Initialize | Operation::Text => PUBLIC,
            _ => PUBLIC | FINAL,
        }
    }

    pub(super) fn since(self) -> u16 {
        self.since
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self.operation {
            Operation::Default => {}
            Operation::Read => code.extend(get(class, ATOMIC_VALUE, 0)),
            Operation::Initialize | Operation::Write => write(class, 1, code),
            Operation::Exchange => {
                code.extend(get(class, ATOMIC_VALUE, 0));
                write(class, 1, code);
            }
            Operation::Compare(witness) => {
                code.extend(get(class, ATOMIC_VALUE, 0));
                if witness {
                    code.push(W::LocalTee(3));
                }
                code.extend([W::LocalGet(1), W::RefEq]);
                if witness {
                    code.push(W::If(BlockType::Empty));
                    write(class, 2, code);
                    code.extend([W::End, W::LocalGet(3)]);
                    return Ok(vec![PAYLOAD]);
                }
                code.push(W::If(BlockType::Result(ValType::I32)));
                write(class, 2, code);
                code.extend([W::I32Const(1), W::Else, W::I32Const(0), W::End]);
            }
            Operation::Update(callback, result) => {
                update(class, callback, result, linker, code)?;
                return Ok(vec![PAYLOAD; 2]);
            }
            Operation::Text => {
                code.extend(get(class, ATOMIC_VALUE, 0));
                code.push(W::LocalSet(1));
                concat::object_string(1, linker, code)?;
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(Vec::new())
    }
}

fn update<R: Read + Seek>(
    class: u32,
    callback: Callback,
    result: ResultValue,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let binary = matches!(callback, Callback::Binary);
    let (interface, descriptor) = match callback {
        Callback::Unary => ("java/util/function/UnaryOperator", EXCHANGE),
        Callback::Binary => ("java/util/function/BinaryOperator", WITNESS),
    };
    let updater = if binary { 2 } else { 1 };
    let previous = updater + 1;
    let next = previous + 1;
    let apply = MethodRef {
        class: interface.into(),
        name: "apply".into(),
        descriptor: descriptor.into(),
    };
    let apply = linker.virtual_call(OBJECT, &apply, true)?.0;
    nonnull(updater, linker, code);
    code.push(W::Loop(BlockType::Empty));
    code.extend(get(class, ATOMIC_VALUE, 0));
    code.extend([
        W::LocalSet(previous),
        W::LocalGet(updater),
        W::LocalGet(previous),
    ]);
    if binary {
        code.push(W::LocalGet(1));
    }
    code.extend([W::Call(apply), W::LocalSet(next)]);
    // The callback can yield or mutate the reference itself. Keep the witness read and write together.
    code.extend(get(class, ATOMIC_VALUE, 0));
    code.extend([W::LocalGet(previous), W::RefEq, W::I32Eqz, W::BrIf(0)]);
    write(class, next, code);
    let selected = match result {
        ResultValue::Previous => previous,
        ResultValue::Updated => next,
    };
    code.extend([W::End, W::LocalGet(selected)]);
    Ok(())
}

fn write(class: u32, value: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(value),
        set(class, ATOMIC_VALUE),
    ]);
}
