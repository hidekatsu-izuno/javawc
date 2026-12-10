//! Indexed atomic references over a private Object[].

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{FINAL, MethodRef, PUBLIC},
    wasm::bytecode::{classes::OBJECT, exceptions::PAYLOAD},
};

use super::{
    ATOMIC_VALUE, Class, Linker,
    atomic_array::{check_index, check_length, check_nonnull},
    cast, get, set,
};

const ARRAY: &str = "[Ljava/lang/Object;";
const GET: &str = "(I)Ljava/lang/Object;";
const SET: &str = "(ILjava/lang/Object;)V";
const EXCHANGE: &str = "(ILjava/lang/Object;)Ljava/lang/Object;";
const COMPARE: &str = "(ILjava/lang/Object;Ljava/lang/Object;)Z";
const WITNESS: &str = "(ILjava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const UNARY: &str = "(ILjava/util/function/UnaryOperator;)Ljava/lang/Object;";
const BINARY: &str = "(ILjava/lang/Object;Ljava/util/function/BinaryOperator;)Ljava/lang/Object;";

#[derive(Clone, Copy)]
enum Operation {
    New,
    Copy,
    Length,
    Text,
    Load,
    Store,
    Exchange,
    Compare { witness: bool },
    Update { binary: bool, previous: bool },
}

#[derive(Clone, Copy)]
pub(super) struct Method(Operation, u16);

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::AtomicReferenceArray, "<init>", "(I)V") => Self(Operation::New, 8),
        (Class::AtomicReferenceArray, "<init>", "([Ljava/lang/Object;)V") => Self(Operation::Copy, 8),
        (Class::AtomicReferenceArray, "length", "()I") => Self(Operation::Length, 8),
        (Class::AtomicReferenceArray, "toString", "()Ljava/lang/String;") => Self(Operation::Text, 8),
        (Class::AtomicReferenceArray, "get", GET) => Self(Operation::Load, 8),
        (Class::AtomicReferenceArray, "getPlain" | "getOpaque" | "getAcquire", GET) => Self(Operation::Load, 9),
        (Class::AtomicReferenceArray, "set" | "lazySet", SET) => Self(Operation::Store, 8),
        (Class::AtomicReferenceArray, "setPlain" | "setOpaque" | "setRelease", SET) => Self(Operation::Store, 9),
        (Class::AtomicReferenceArray, "getAndSet", EXCHANGE) => Self(Operation::Exchange, 8),
        (Class::AtomicReferenceArray, "compareAndSet" | "weakCompareAndSet", COMPARE) => Self(Operation::Compare { witness: false }, 8),
        (Class::AtomicReferenceArray, "weakCompareAndSetPlain" | "weakCompareAndSetVolatile" | "weakCompareAndSetAcquire" | "weakCompareAndSetRelease", COMPARE) => Self(Operation::Compare { witness: false }, 9),
        (Class::AtomicReferenceArray, "compareAndExchange" | "compareAndExchangeAcquire" | "compareAndExchangeRelease", WITNESS) => Self(Operation::Compare { witness: true }, 9),
        (Class::AtomicReferenceArray, "getAndUpdate", UNARY) => Self(Operation::Update { binary: false, previous: true }, 8),
        (Class::AtomicReferenceArray, "updateAndGet", UNARY) => Self(Operation::Update { binary: false, previous: false }, 8),
        (Class::AtomicReferenceArray, "getAndAccumulate", BINARY) => Self(Operation::Update { binary: true, previous: true }, 8),
        (Class::AtomicReferenceArray, "accumulateAndGet", BINARY) => Self(Operation::Update { binary: true, previous: false }, 8),
    }

    pub(super) fn flags(self) -> u16 {
        match self.0 {
            Operation::New | Operation::Copy | Operation::Text => PUBLIC,
            _ => PUBLIC | FINAL,
        }
    }

    pub(super) fn since(self) -> u16 {
        self.1
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let array = linker.classes.load(ARRAY)?;
        let layout = Layout {
            class,
            storage: linker
                .classes
                .reference_array()
                .expect("loaded reference array storage"),
        };
        let operation = self.0;
        match operation {
            Operation::New => {
                check_length(class, linker, code)?;
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::ArrayNewDefault(array),
                    set(class, ATOMIC_VALUE),
                ]);
            }
            Operation::Copy => return layout.copy(array, linker, code),
            Operation::Length => layout.length(code),
            Operation::Text => {
                let render = linker.call(
                    class,
                    &MethodRef {
                        class: "java/util/Arrays".into(),
                        name: "toString".into(),
                        descriptor: "([Ljava/lang/Object;)Ljava/lang/String;".into(),
                    },
                    false,
                )?;
                layout.array(code);
                code.push(W::Call(render));
            }
            _ => {
                check_index(class, |code| layout.length(code), linker, code)?;
                match operation {
                    Operation::Load => layout.read(code),
                    Operation::Store => layout.write(2, code),
                    Operation::Exchange => {
                        layout.read(code);
                        layout.write(2, code);
                    }
                    Operation::Compare { witness } => {
                        layout.read(code);
                        if witness {
                            code.push(W::LocalTee(4));
                        }
                        code.extend([W::LocalGet(2), W::RefEq]);
                        if witness {
                            code.push(W::If(BlockType::Empty));
                            layout.write(3, code);
                            code.extend([W::End, W::LocalGet(4)]);
                            return Ok(vec![PAYLOAD]);
                        }
                        code.push(W::If(BlockType::Result(ValType::I32)));
                        layout.write(3, code);
                        code.extend([W::I32Const(1), W::Else, W::I32Const(0), W::End]);
                    }
                    Operation::Update { binary, previous } => {
                        layout.update(binary, previous, linker, code)?;
                        return Ok(vec![PAYLOAD; 2]);
                    }
                    _ => unreachable!("indexed atomic operation"),
                }
            }
        }
        Ok(Vec::new())
    }
}

struct Layout {
    class: u32,
    storage: u32,
}

impl Layout {
    fn array(&self, code: &mut Vec<W<'static>>) {
        code.extend(get(self.class, ATOMIC_VALUE, 0));
        code.push(cast(self.storage));
    }

    fn length(&self, code: &mut Vec<W<'static>>) {
        self.array(code);
        code.push(W::ArrayLen);
    }

    fn read(&self, code: &mut Vec<W<'static>>) {
        self.array(code);
        code.extend([W::LocalGet(1), W::ArrayGet(self.storage)]);
    }

    fn write(&self, value: u32, code: &mut Vec<W<'static>>) {
        self.array(code);
        code.extend([
            W::LocalGet(1),
            W::LocalGet(value),
            W::ArraySet(self.storage),
        ]);
    }

    fn copy<R: Read + Seek>(
        &self,
        array: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let message = match linker.classes.target_release() {
            8 | 11 => None,
            17 => Some(r#"Cannot read the array length because "<parameter1>" is null"#),
            _ => Some(r#"Cannot read the array length because "array" is null"#),
        };
        check_nonnull(1, message, linker, code);
        let copy = linker.call(
            self.class,
            &MethodRef {
                class: "java/lang/System".into(),
                name: "arraycopy".into(),
                descriptor: "(Ljava/lang/Object;ILjava/lang/Object;II)V".into(),
            },
            false,
        )?;
        code.extend([
            W::LocalGet(1),
            cast(self.storage),
            W::ArrayLen,
            W::LocalTee(2),
            W::ArrayNewDefault(array),
            W::LocalSet(3),
            W::LocalGet(1),
            W::I32Const(0),
            W::LocalGet(3),
            W::I32Const(0),
            W::LocalGet(2),
            W::Call(copy),
            W::LocalGet(0),
            cast(self.class),
            W::LocalGet(3),
            set(self.class, ATOMIC_VALUE),
        ]);
        Ok(vec![ValType::I32, PAYLOAD])
    }

    fn update<R: Read + Seek>(
        &self,
        binary: bool,
        previous: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let (callback, interface, parameters, invocation) = if binary {
            (
                3,
                "java/util/function/BinaryOperator",
                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                "java.util.function.BinaryOperator.apply(Object, Object)",
            )
        } else {
            (
                2,
                "java/util/function/UnaryOperator",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                "java.util.function.UnaryOperator.apply(Object)",
            )
        };
        let target = MethodRef {
            class: interface.into(),
            name: "apply".into(),
            descriptor: parameters.into(),
        };
        let apply = linker.virtual_call(OBJECT, &target, true)?.0;
        let name = match linker.classes.target_release() {
            8 | 11 => None,
            17 if binary => Some("<parameter3>"),
            17 => Some("<parameter2>"),
            _ if binary => Some("accumulatorFunction"),
            _ => Some("updateFunction"),
        };
        let message =
            name.map(|name| format!(r#"Cannot invoke "{invocation}" because "{name}" is null"#));
        check_nonnull(callback, message.as_deref(), linker, code);

        let old = callback + 1;
        let new = old + 1;
        code.push(W::Loop(BlockType::Empty));
        self.read(code);
        code.extend([W::LocalSet(old), W::LocalGet(callback), W::LocalGet(old)]);
        if binary {
            code.push(W::LocalGet(2));
        }
        code.extend([W::Call(apply), W::LocalSet(new)]);
        // The callback can yield or replace the slot. Commit only if the same reference remains.
        self.read(code);
        code.extend([W::LocalGet(old), W::RefEq, W::I32Eqz, W::BrIf(0)]);
        self.write(new, code);
        code.extend([W::End, W::LocalGet(if previous { old } else { new })]);
        Ok(())
    }
}
