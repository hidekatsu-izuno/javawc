use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::Instruction as W;

use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{boxing::Primitive, documents::virtual_call};

use super::{ATOMIC_VALUE, Builtin, Class, Linker, cast, get, set};

#[derive(Clone, Copy)]
enum Operation {
    Initialize,
    Add,
    Step(i64),
    Sum { reset: bool },
    Reset,
    Value(Primitive),
    Text,
}

#[derive(Clone, Copy)]
pub(super) struct Method(Operation, bool);

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::LongAdder | Class::DoubleAdder, "<init>", "()V") => Self(Operation::Initialize, false),
        (Class::LongAdder, "add", "(J)V") => Self(Operation::Add, false),
        (Class::DoubleAdder, "add", "(D)V") => Self(Operation::Add, true),
        (Class::LongAdder, "increment" | "decrement", "()V") => Self(Operation::Step(if name == "increment" { 1 } else { -1 }), false),
        (Class::LongAdder, "sum", "()J") => Self(Operation::Sum { reset: false }, false),
        (Class::DoubleAdder, "sum", "()D") => Self(Operation::Sum { reset: false }, true),
        (Class::LongAdder, "sumThenReset", "()J") => Self(Operation::Sum { reset: true }, false),
        (Class::DoubleAdder, "sumThenReset", "()D") => Self(Operation::Sum { reset: true }, true),
        (Class::LongAdder | Class::DoubleAdder, "reset", "()V") => Self(Operation::Reset, false),
        (Class::LongAdder | Class::DoubleAdder, "intValue", "()I") => Self(Operation::Value(Primitive::Int), class == Class::DoubleAdder),
        (Class::LongAdder | Class::DoubleAdder, "longValue", "()J") => Self(Operation::Value(Primitive::Long), class == Class::DoubleAdder),
        (Class::LongAdder | Class::DoubleAdder, "floatValue", "()F") => Self(Operation::Value(Primitive::Float), class == Class::DoubleAdder),
        (Class::LongAdder | Class::DoubleAdder, "doubleValue", "()D") => Self(Operation::Value(Primitive::Double), class == Class::DoubleAdder),
        (Class::LongAdder | Class::DoubleAdder, "toString", "()Ljava/lang/String;") => Self(Operation::Text, class == Class::DoubleAdder),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let read = |code: &mut Vec<W<'static>>| {
            code.extend(get(class, ATOMIC_VALUE, 0));
            if self.1 {
                code.push(W::F64ReinterpretI64);
            }
        };
        let reset = |code: &mut Vec<W<'static>>| {
            code.extend([
                W::LocalGet(0),
                cast(class),
                W::I64Const(0),
                set(class, ATOMIC_VALUE),
            ]);
        };
        let primitive = if self.1 {
            Primitive::Double
        } else {
            Primitive::Long
        };
        let owner = Builtin::Concurrent(if self.1 {
            Class::DoubleAdder
        } else {
            Class::LongAdder
        });
        match self.0 {
            Operation::Initialize => {}
            Operation::Add => {
                code.extend([W::LocalGet(0), cast(class)]);
                read(code);
                code.push(W::LocalGet(1));
                if self.1 {
                    code.extend([W::F64Add, W::I64ReinterpretF64]);
                } else {
                    code.push(W::I64Add);
                }
                code.push(set(class, ATOMIC_VALUE));
            }
            Operation::Step(delta) => {
                let add = virtual_call(owner, "add", "(J)V", linker)?;
                code.extend([W::LocalGet(0), W::I64Const(delta), W::Call(add)]);
            }
            Operation::Sum { reset: clear } => {
                read(code);
                if clear {
                    reset(code);
                }
            }
            Operation::Reset => reset(code),
            Operation::Value(_) | Operation::Text => {
                let sum = virtual_call(owner, "sum", if self.1 { "()D" } else { "()J" }, linker)?;
                code.extend([W::LocalGet(0), W::Call(sum)]);
                if let Operation::Value(target) = self.0 {
                    primitive.convert(target, code);
                } else {
                    let value_of = linker.call(
                        class,
                        &MethodRef {
                            class: Builtin::String.name().into(),
                            name: "valueOf".into(),
                            descriptor: format!("({})Ljava/lang/String;", primitive.descriptor()),
                        },
                        false,
                    )?;
                    code.push(W::Call(value_of));
                }
            }
        }
        Ok(())
    }
}
