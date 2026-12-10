//! Integer and long atomic operations over a single WasmGC field.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{FINAL, MethodRef, PUBLIC},
    wasm::bytecode::{boxing::Primitive, classes::OBJECT, exceptions::Builtin, link::Linker},
};

use super::{ATOMIC_VALUE, Class, Class::*, cast, get, nonnull, set};

#[derive(Clone, Copy)]
enum Operation {
    Default,
    Initialize,
    Read,
    Write,
    Exchange,
    Compare(bool),
    Add(Increment, Return),
    Update(Callback, Return),
    Numeric(Primitive),
    Text,
}

#[derive(Clone, Copy)]
enum Increment {
    One,
    MinusOne,
    Argument,
}

#[derive(Clone, Copy)]
enum Callback {
    Unary,
    Binary,
}

#[derive(Clone, Copy)]
enum Return {
    Previous,
    New,
}

macro_rules! operations {
    (
        $class:ident, $getter:literal, $setter:literal, $unary:literal, $binary:literal,
        $exchange:literal, $compare:literal, $witness:literal
    ) => {
        runtime_methods! {
            class, _name, _descriptor => (Operation, u16);
                ($class, "<init>", "()V") => (Operation::Default, 8),
                ($class, "<init>", $setter) => (Operation::Initialize, 8),
                ($class, "get", $getter) => (Operation::Read, 8),
                ($class, "getPlain" | "getOpaque" | "getAcquire", $getter) => (Operation::Read, 9),
                ($class, "set" | "lazySet", $setter) => (Operation::Write, 8),
                ($class, "setPlain" | "setOpaque" | "setRelease", $setter) => (Operation::Write, 9),
                ($class, "getAndSet", $exchange) => (Operation::Exchange, 8),
                ($class, "compareAndSet" | "weakCompareAndSet", $compare) => (Operation::Compare(false), 8),
                ($class, "weakCompareAndSetPlain" | "weakCompareAndSetVolatile" | "weakCompareAndSetAcquire" | "weakCompareAndSetRelease",
                    $compare) => (Operation::Compare(false), 9),
                ($class, "compareAndExchange" | "compareAndExchangeAcquire" | "compareAndExchangeRelease",
                    $witness) => (Operation::Compare(true), 9),
                ($class, "getAndIncrement", $getter) => (Operation::Add(Increment::One, Return::Previous), 8),
                ($class, "getAndDecrement", $getter) => (Operation::Add(Increment::MinusOne, Return::Previous), 8),
                ($class, "getAndAdd", $exchange) => (Operation::Add(Increment::Argument, Return::Previous), 8),
                ($class, "incrementAndGet", $getter) => (Operation::Add(Increment::One, Return::New), 8),
                ($class, "decrementAndGet", $getter) => (Operation::Add(Increment::MinusOne, Return::New), 8),
                ($class, "addAndGet", $exchange) => (Operation::Add(Increment::Argument, Return::New), 8),
                ($class, "getAndUpdate", $unary) => (Operation::Update(Callback::Unary, Return::Previous), 8),
                ($class, "updateAndGet", $unary) => (Operation::Update(Callback::Unary, Return::New), 8),
                ($class, "getAndAccumulate", $binary) => (Operation::Update(Callback::Binary, Return::Previous), 8),
                ($class, "accumulateAndGet", $binary) => (Operation::Update(Callback::Binary, Return::New), 8),
                ($class, "intValue", "()I") => (Operation::Numeric(Primitive::Int), 8),
                ($class, "longValue", "()J") => (Operation::Numeric(Primitive::Long), 8),
                ($class, "floatValue", "()F") => (Operation::Numeric(Primitive::Float), 8),
                ($class, "doubleValue", "()D") => (Operation::Numeric(Primitive::Double), 8),
                ($class, "toString", "()Ljava/lang/String;") => (Operation::Text, 8),
        }
    };
}

struct Integer;

impl Integer {
    operations!(
        AtomicInteger,
        "()I",
        "(I)V",
        "(Ljava/util/function/IntUnaryOperator;)I",
        "(ILjava/util/function/IntBinaryOperator;)I",
        "(I)I",
        "(II)Z",
        "(II)I"
    );
}

struct Long;

impl Long {
    operations!(
        AtomicLong,
        "()J",
        "(J)V",
        "(Ljava/util/function/LongUnaryOperator;)J",
        "(JLjava/util/function/LongBinaryOperator;)J",
        "(J)J",
        "(JJ)Z",
        "(JJ)J"
    );
}

#[derive(Clone, Copy)]
pub(super) struct Method {
    operation: Operation,
    wide: bool,
    since: u16,
}

impl Method {
    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        let wide = class == AtomicLong;
        let (operation, since) = match class {
            AtomicInteger => Integer::operation(class, name, descriptor),
            AtomicLong => Long::operation(class, name, descriptor),
            _ => None,
        }?;
        Some(Self {
            operation,
            wide,
            since,
        })
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Integer::operation_signatures(class).chain(Long::operation_signatures(class))
    }

    pub(super) fn flags(self) -> u16 {
        match self.operation {
            Operation::Default
            | Operation::Initialize
            | Operation::Numeric(_)
            | Operation::Text => PUBLIC,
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
        let value_type = if self.wide {
            ValType::I64
        } else {
            ValType::I32
        };
        let primitive = if self.wide {
            Primitive::Long
        } else {
            Primitive::Int
        };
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
                code.extend([W::LocalGet(1), comparison(self.wide)]);
                if witness {
                    code.push(W::If(BlockType::Empty));
                    write(class, 2, code);
                    code.extend([W::End, W::LocalGet(3)]);
                    return Ok(vec![value_type]);
                }
                code.push(W::If(BlockType::Result(ValType::I32)));
                write(class, 2, code);
                code.extend([W::I32Const(1), W::Else, W::I32Const(0), W::End]);
            }
            Operation::Add(increment, result) => {
                let previous = match increment {
                    Increment::Argument => 2,
                    _ => 1,
                };
                let next = previous + 1;
                code.extend(get(class, ATOMIC_VALUE, 0));
                code.extend([
                    W::LocalTee(previous),
                    match (increment, self.wide) {
                        (Increment::Argument, _) => W::LocalGet(1),
                        (Increment::One, false) => W::I32Const(1),
                        (Increment::One, true) => W::I64Const(1),
                        (Increment::MinusOne, false) => W::I32Const(-1),
                        (Increment::MinusOne, true) => W::I64Const(-1),
                    },
                    if self.wide { W::I64Add } else { W::I32Add },
                    W::LocalSet(next),
                ]);
                write(class, next, code);
                code.push(W::LocalGet(result.local(previous, next)));
                return Ok(vec![value_type; 2]);
            }
            Operation::Update(callback, result) => {
                self.update(class, callback, result, linker, code)?;
                return Ok(vec![value_type; 2]);
            }
            Operation::Numeric(target) => {
                code.extend(get(class, ATOMIC_VALUE, 0));
                primitive.convert(target, code);
            }
            Operation::Text => {
                let method = MethodRef {
                    class: Builtin::String.name().into(),
                    name: "valueOf".into(),
                    descriptor: if self.wide {
                        "(J)Ljava/lang/String;"
                    } else {
                        "(I)Ljava/lang/String;"
                    }
                    .into(),
                };
                code.extend(get(class, ATOMIC_VALUE, 0));
                code.push(W::Call(linker.call(class, &method, false)?));
            }
        }
        Ok(Vec::new())
    }

    fn update<R: Read + Seek>(
        self,
        class: u32,
        kind: Callback,
        result: Return,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let binary = matches!(kind, Callback::Binary);
        let callback = if binary { 2 } else { 1 };
        let previous = callback + 1;
        let next = previous + 1;
        let (interface, descriptor) = match (self.wide, kind) {
            (false, Callback::Unary) => ("IntUnaryOperator", "(I)I"),
            (false, Callback::Binary) => ("IntBinaryOperator", "(II)I"),
            (true, Callback::Unary) => ("LongUnaryOperator", "(J)J"),
            (true, Callback::Binary) => ("LongBinaryOperator", "(JJ)J"),
        };
        let target = MethodRef {
            class: format!("java/util/function/{interface}"),
            name: if self.wide {
                "applyAsLong"
            } else {
                "applyAsInt"
            }
            .into(),
            descriptor: descriptor.into(),
        };
        let apply = linker.virtual_call(OBJECT, &target, true)?.0;
        nonnull(callback, linker, code);
        code.push(W::Loop(BlockType::Empty));
        code.extend(get(class, ATOMIC_VALUE, 0));
        code.extend([
            W::LocalSet(previous),
            W::LocalGet(callback),
            W::LocalGet(previous),
        ]);
        if binary {
            code.push(W::LocalGet(1));
        }
        code.extend([W::Call(apply), W::LocalSet(next)]);
        // The callback can run another guest thread or modify this field itself.
        // Retry on interference, and keep the witness read and write contiguous.
        code.extend(get(class, ATOMIC_VALUE, 0));
        code.extend([
            W::LocalGet(previous),
            comparison(self.wide),
            W::I32Eqz,
            W::BrIf(0),
        ]);
        write(class, next, code);
        code.extend([W::End, W::LocalGet(result.local(previous, next))]);
        Ok(())
    }
}

impl Return {
    fn local(self, previous: u32, next: u32) -> u32 {
        match self {
            Self::Previous => previous,
            Self::New => next,
        }
    }
}

fn comparison(wide: bool) -> W<'static> {
    if wide { W::I64Eq } else { W::I32Eq }
}

fn write(class: u32, value: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(value),
        set(class, ATOMIC_VALUE),
    ]);
}
