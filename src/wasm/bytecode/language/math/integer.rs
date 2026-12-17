//! Checked integer arithmetic for Math and StrictMath.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        concat,
        exceptions::{self, Builtin},
        language::Class,
        link::Linker,
    },
};

#[derive(Clone, Copy)]
enum Width {
    Int,
    Long,
}

use Width::{Int, Long};

impl Width {
    fn select<T>(self, int: T, long: T) -> T {
        match self {
            Int => int,
            Long => long,
        }
    }

    fn ty(self) -> ValType {
        self.select(ValType::I32, ValType::I64)
    }

    fn constant(self, value: i64) -> W<'static> {
        self.select(W::I32Const(value as i32), W::I64Const(value))
    }

    fn min(self) -> W<'static> {
        self.select(W::I32Const(i32::MIN), W::I64Const(i64::MIN))
    }

    fn max(self) -> W<'static> {
        self.select(W::I32Const(i32::MAX), W::I64Const(i64::MAX))
    }

    fn overflow(self, unsigned: bool) -> &'static str {
        match (self, unsigned) {
            (Int, false) => "integer overflow",
            (Long, false) => "long overflow",
            (Int, true) => "unsigned integer overflow",
            (Long, true) => "unsigned long overflow",
        }
    }
}

#[derive(Clone, Copy)]
enum Operation {
    Add,
    Subtract,
    Multiply {
        unsigned: bool,
        mixed: bool,
    },
    Divide(Rounding),
    Rounded {
        rounding: Rounding,
        modulo: bool,
        mixed: bool,
    },
    Increment,
    Decrement,
    Negate,
    Absolute,
    Narrow,
    Power(bool),
}

#[derive(Clone, Copy)]
enum Rounding {
    TowardZero,
    Floor,
    Ceiling,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Method {
    operation: Operation,
    width: Width,
    strict: bool,
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = {
        use Operation::*;
        &[
            (
                "floorDiv",
                "(II)I",
                Self::new(
                    Rounded {
                        rounding: Rounding::Floor,
                        modulo: false,
                        mixed: false,
                    },
                    Int,
                ),
            ),
            (
                "floorDiv",
                "(JJ)J",
                Self::new(
                    Rounded {
                        rounding: Rounding::Floor,
                        modulo: false,
                        mixed: false,
                    },
                    Long,
                ),
            ),
            (
                "floorDiv",
                "(JI)J",
                Self::new(
                    Rounded {
                        rounding: Rounding::Floor,
                        modulo: false,
                        mixed: true,
                    },
                    Long,
                ),
            ),
            (
                "floorMod",
                "(II)I",
                Self::new(
                    Rounded {
                        rounding: Rounding::Floor,
                        modulo: true,
                        mixed: false,
                    },
                    Int,
                ),
            ),
            (
                "floorMod",
                "(JJ)J",
                Self::new(
                    Rounded {
                        rounding: Rounding::Floor,
                        modulo: true,
                        mixed: false,
                    },
                    Long,
                ),
            ),
            (
                "floorMod",
                "(JI)I",
                Self::new(
                    Rounded {
                        rounding: Rounding::Floor,
                        modulo: true,
                        mixed: true,
                    },
                    Long,
                ),
            ),
            (
                "ceilDiv",
                "(II)I",
                Self::new(
                    Rounded {
                        rounding: Rounding::Ceiling,
                        modulo: false,
                        mixed: false,
                    },
                    Int,
                ),
            ),
            (
                "ceilDiv",
                "(JJ)J",
                Self::new(
                    Rounded {
                        rounding: Rounding::Ceiling,
                        modulo: false,
                        mixed: false,
                    },
                    Long,
                ),
            ),
            (
                "ceilDiv",
                "(JI)J",
                Self::new(
                    Rounded {
                        rounding: Rounding::Ceiling,
                        modulo: false,
                        mixed: true,
                    },
                    Long,
                ),
            ),
            (
                "ceilMod",
                "(II)I",
                Self::new(
                    Rounded {
                        rounding: Rounding::Ceiling,
                        modulo: true,
                        mixed: false,
                    },
                    Int,
                ),
            ),
            (
                "ceilMod",
                "(JJ)J",
                Self::new(
                    Rounded {
                        rounding: Rounding::Ceiling,
                        modulo: true,
                        mixed: false,
                    },
                    Long,
                ),
            ),
            (
                "ceilMod",
                "(JI)I",
                Self::new(
                    Rounded {
                        rounding: Rounding::Ceiling,
                        modulo: true,
                        mixed: true,
                    },
                    Long,
                ),
            ),
            ("addExact", "(II)I", Self::new(Add, Int)),
            ("addExact", "(JJ)J", Self::new(Add, Long)),
            ("subtractExact", "(II)I", Self::new(Subtract, Int)),
            ("subtractExact", "(JJ)J", Self::new(Subtract, Long)),
            (
                "multiplyExact",
                "(II)I",
                Self::new(
                    Multiply {
                        unsigned: false,
                        mixed: false,
                    },
                    Int,
                ),
            ),
            (
                "multiplyExact",
                "(JJ)J",
                Self::new(
                    Multiply {
                        unsigned: false,
                        mixed: false,
                    },
                    Long,
                ),
            ),
            (
                "multiplyExact",
                "(JI)J",
                Self::new(
                    Multiply {
                        unsigned: false,
                        mixed: true,
                    },
                    Long,
                ),
            ),
            (
                "unsignedMultiplyExact",
                "(II)I",
                Self::new(
                    Multiply {
                        unsigned: true,
                        mixed: false,
                    },
                    Int,
                ),
            ),
            (
                "unsignedMultiplyExact",
                "(JJ)J",
                Self::new(
                    Multiply {
                        unsigned: true,
                        mixed: false,
                    },
                    Long,
                ),
            ),
            (
                "unsignedMultiplyExact",
                "(JI)J",
                Self::new(
                    Multiply {
                        unsigned: true,
                        mixed: true,
                    },
                    Long,
                ),
            ),
            (
                "divideExact",
                "(II)I",
                Self::new(Divide(Rounding::TowardZero), Int),
            ),
            (
                "divideExact",
                "(JJ)J",
                Self::new(Divide(Rounding::TowardZero), Long),
            ),
            (
                "floorDivExact",
                "(II)I",
                Self::new(Divide(Rounding::Floor), Int),
            ),
            (
                "floorDivExact",
                "(JJ)J",
                Self::new(Divide(Rounding::Floor), Long),
            ),
            (
                "ceilDivExact",
                "(II)I",
                Self::new(Divide(Rounding::Ceiling), Int),
            ),
            (
                "ceilDivExact",
                "(JJ)J",
                Self::new(Divide(Rounding::Ceiling), Long),
            ),
            ("incrementExact", "(I)I", Self::new(Increment, Int)),
            ("incrementExact", "(J)J", Self::new(Increment, Long)),
            ("decrementExact", "(I)I", Self::new(Decrement, Int)),
            ("decrementExact", "(J)J", Self::new(Decrement, Long)),
            ("negateExact", "(I)I", Self::new(Negate, Int)),
            ("negateExact", "(J)J", Self::new(Negate, Long)),
            ("absExact", "(I)I", Self::new(Absolute, Int)),
            ("absExact", "(J)J", Self::new(Absolute, Long)),
            ("toIntExact", "(J)I", Self::new(Narrow, Int)),
            ("powExact", "(II)I", Self::new(Power(false), Int)),
            ("powExact", "(JI)J", Self::new(Power(false), Long)),
            ("unsignedPowExact", "(II)I", Self::new(Power(true), Int)),
            ("unsignedPowExact", "(JI)J", Self::new(Power(true), Long)),
        ]
    };

    const fn new(operation: Operation, width: Width) -> Self {
        Self {
            operation,
            width,
            strict: false,
        }
    }

    pub(in crate::wasm::bytecode::language) fn find(
        name: &str,
        descriptor: &str,
        strict: bool,
    ) -> Option<Self> {
        Self::METHODS
            .iter()
            .find_map(|&(method, signature, value)| {
                ((name, descriptor) == (method, signature)).then_some(Self { strict, ..value })
            })
    }

    pub(in crate::wasm::bytecode::language) fn signatures()
    -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::METHODS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub(in crate::wasm::bytecode::language) fn since(self) -> u16 {
        match self.operation {
            Operation::Power(_) | Operation::Multiply { unsigned: true, .. } => 25,
            Operation::Divide(_)
            | Operation::Rounded {
                rounding: Rounding::Ceiling,
                ..
            } => 18,
            Operation::Rounded { mixed: true, .. } => 9,
            Operation::Absolute => 15,
            Operation::Increment | Operation::Decrement | Operation::Negate if self.strict => 14,
            Operation::Multiply { mixed: true, .. } => 9,
            _ => 8,
        }
    }

    pub(in crate::wasm::bytecode::language) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        use Operation::*;
        let width = self.width;
        Ok(match self.operation {
            Add | Subtract => sum(width, matches!(self.operation, Subtract), linker, code),
            Multiply {
                unsigned,
                mixed: true,
            } => {
                let call = multiply_method(class, width, unsigned, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    if unsigned {
                        W::I64ExtendI32U
                    } else {
                        W::I64ExtendI32S
                    },
                    W::Call(call),
                ]);
                Vec::new()
            }
            Multiply {
                unsigned,
                mixed: false,
            } => product(width, unsigned, linker, code),
            Divide(rounding) => divide(width, rounding, true, false, linker, code),
            Rounded {
                rounding,
                modulo,
                mixed: false,
            } => divide(width, rounding, false, modulo, linker, code),
            Rounded {
                rounding,
                modulo,
                mixed: true,
            } => {
                let name = match (rounding, modulo) {
                    (Rounding::Floor, false) => "floorDiv",
                    (Rounding::Floor, true) => "floorMod",
                    (_, false) => "ceilDiv",
                    (_, true) => "ceilMod",
                };
                let target = linker.call(
                    class,
                    &MethodRef {
                        class: "java/lang/Math".into(),
                        name: name.into(),
                        descriptor: "(JJ)J".into(),
                    },
                    false,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I64ExtendI32S,
                    W::Call(target),
                ]);
                if modulo {
                    code.push(W::I32WrapI64);
                }
                Vec::new()
            }
            Increment | Decrement | Negate | Absolute => {
                unary(width, self.operation, linker, code);
                Vec::new()
            }
            Narrow => {
                code.extend([
                    W::LocalGet(0),
                    W::I32WrapI64,
                    W::I64ExtendI32S,
                    W::LocalGet(0),
                    W::I64Ne,
                ]);
                reject(width.overflow(false), linker, code);
                code.extend([W::LocalGet(0), W::I32WrapI64]);
                Vec::new()
            }
            Power(unsigned) => power(class, width, unsigned, linker, code)?,
        })
    }
}

fn reject<R: Read + Seek>(message: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let message = concat::word(message, linker);
    let error = linker.exception(Builtin::ArithmeticException);
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(error, W::Call(message), code);
    code.push(W::End);
}

fn sum<R: Read + Seek>(
    width: Width,
    subtract: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const RESULT: u32 = 2;
    let arithmetic = if subtract {
        width.select(W::I32Sub, W::I64Sub)
    } else {
        width.select(W::I32Add, W::I64Add)
    };
    let xor = width.select(W::I32Xor, W::I64Xor);
    // An addition changes both signs on overflow. A subtraction changes the
    // left sign when the two inputs have different signs.
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        arithmetic,
        W::LocalSet(RESULT),
        W::LocalGet(0),
        W::LocalGet(RESULT),
        xor.clone(),
        W::LocalGet(1),
        W::LocalGet(if subtract { 0 } else { RESULT }),
        xor,
        width.select(W::I32And, W::I64And),
        width.constant(0),
        width.select(W::I32LtS, W::I64LtS),
    ]);
    reject(width.overflow(false), linker, code);
    code.push(W::LocalGet(RESULT));
    vec![width.ty()]
}

fn product<R: Read + Seek>(
    width: Width,
    unsigned: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    match width {
        Int => {
            let extend = if unsigned {
                W::I64ExtendI32U
            } else {
                W::I64ExtendI32S
            };
            code.extend([
                W::LocalGet(0),
                extend.clone(),
                W::LocalGet(1),
                extend,
                W::I64Mul,
                W::LocalTee(2),
            ]);
            if unsigned {
                code.extend([W::I64Const(i64::from(u32::MAX)), W::I64GtU]);
            } else {
                code.extend([W::I32WrapI64, W::I64ExtendI32S, W::LocalGet(2), W::I64Ne]);
            }
            reject(width.overflow(unsigned), linker, code);
            code.extend([W::LocalGet(2), W::I32WrapI64]);
            vec![ValType::I64]
        }
        Long => {
            let mut locals = super::multiply_high(!unsigned, code).to_vec();
            if unsigned {
                code.extend([W::I64Eqz, W::I32Eqz]);
                reject(width.overflow(true), linker, code);
                code.extend([W::LocalGet(0), W::LocalGet(1), W::I64Mul]);
            } else {
                // A signed product fits when its upper half is the sign
                // extension of its lower half.
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I64Mul,
                    W::LocalTee(5),
                    W::I64Const(63),
                    W::I64ShrS,
                    W::I64Ne,
                ]);
                reject(width.overflow(false), linker, code);
                code.push(W::LocalGet(5));
                locals.push(ValType::I64);
            }
            locals
        }
    }
}

fn unary<R: Read + Seek>(
    width: Width,
    operation: Operation,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    use Operation::*;
    let message = if matches!(operation, Absolute) {
        width.select(
            "Overflow to represent absolute value of Integer.MIN_VALUE",
            "Overflow to represent absolute value of Long.MIN_VALUE",
        )
    } else {
        width.overflow(false)
    };
    code.extend([
        W::LocalGet(0),
        if matches!(operation, Increment) {
            width.max()
        } else {
            width.min()
        },
        width.select(W::I32Eq, W::I64Eq),
    ]);
    reject(message, linker, code);
    let subtract = width.select(W::I32Sub, W::I64Sub);
    match operation {
        Increment | Decrement => {
            code.extend([
                W::LocalGet(0),
                width.constant(1),
                if matches!(operation, Increment) {
                    width.select(W::I32Add, W::I64Add)
                } else {
                    subtract
                },
            ]);
        }
        Negate => code.extend([width.constant(0), W::LocalGet(0), subtract]),
        Absolute => code.extend([
            W::LocalGet(0),
            width.constant(0),
            W::LocalGet(0),
            subtract,
            W::LocalGet(0),
            width.constant(0),
            width.select(W::I32GeS, W::I64GeS),
            W::Select,
        ]),
        _ => unreachable!("unary exact arithmetic"),
    }
}

fn divide<R: Read + Seek>(
    width: Width,
    rounding: Rounding,
    exact: bool,
    modulo: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    code.extend([W::LocalGet(1), width.select(W::I32Eqz, W::I64Eqz)]);
    reject("/ by zero", linker, code);
    let eq = width.select(W::I32Eq, W::I64Eq);
    code.extend([
        W::LocalGet(0),
        width.min(),
        eq.clone(),
        W::LocalGet(1),
        width.constant(-1),
        eq,
        W::I32And,
    ]);
    if exact {
        reject(width.overflow(false), linker, code);
    } else {
        // Wasm signed division traps here. Java wraps MIN_VALUE / -1.
        code.extend([
            W::If(BlockType::Empty),
            if modulo {
                width.constant(0)
            } else {
                width.min()
            },
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        width.select(W::I32DivS, W::I64DivS),
    ]);
    if matches!(rounding, Rounding::TowardZero) {
        return Vec::new();
    }
    let floor = matches!(rounding, Rounding::Floor);
    let adjust = if floor { -1 } else { 1 };
    code.extend([
        W::LocalSet(2),
        W::LocalGet(0),
        W::LocalGet(1),
        width.select(W::I32Xor, W::I64Xor),
        width.constant(0),
        if floor {
            width.select(W::I32LtS, W::I64LtS)
        } else {
            width.select(W::I32GeS, W::I64GeS)
        },
        W::LocalGet(0),
        W::LocalGet(1),
        width.select(W::I32RemS, W::I64RemS),
        width.select(W::I32Eqz, W::I64Eqz),
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        width.constant(adjust),
        width.select(W::I32Add, W::I64Add),
        W::LocalSet(2),
        W::End,
    ]);
    if modulo {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(2),
            W::LocalGet(1),
            width.select(W::I32Mul, W::I64Mul),
            width.select(W::I32Sub, W::I64Sub),
        ]);
    } else {
        code.push(W::LocalGet(2));
    }
    vec![width.ty()]
}

fn power<R: Read + Seek>(
    class: u32,
    width: Width,
    unsigned: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let multiply = multiply_method(class, width, unsigned, linker)?;
    code.extend([W::LocalGet(1), W::I32Const(0), W::I32LtS]);
    reject("negative exponent", linker, code);
    code.extend([
        width.constant(1),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(1),
        W::I32Const(1),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(0),
        W::Call(multiply),
        W::LocalSet(2),
        W::End,
        W::LocalGet(1),
        W::I32Const(1),
        W::I32ShrU,
        W::LocalTee(1),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(0),
        W::Call(multiply),
        W::LocalSet(0),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(2),
    ]);
    Ok(vec![width.ty()])
}

fn multiply_method<R: Read + Seek>(
    class: u32,
    width: Width,
    unsigned: bool,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        class,
        &MethodRef {
            class: Builtin::Language(Class::Math).name().into(),
            name: if unsigned {
                "unsignedMultiplyExact"
            } else {
                "multiplyExact"
            }
            .into(),
            descriptor: width.select("(II)I", "(JJ)J").into(),
        },
        false,
    )
}
