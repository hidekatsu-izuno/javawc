//! BigInteger entry points for compiled Java archives.

mod prime;

use std::io::Seek;

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{ABSTRACT, PUBLIC, STATIC},
    wasm::{
        archive_runtime::{Import, big_integer as op},
        bytecode::standard,
    },
};

use super::{
    Builtin, Class, Class::*, EXTERN, Linker, array_length, cast, fail_if, field, instance, native,
    nonnull, set_field,
};

const INTEGER: &str = "(Ljava/math/BigInteger;)Ljava/math/BigInteger;";
const RESULT: &str = "()Ljava/math/BigInteger;";
const INT_RESULT: &str = "(I)Ljava/math/BigInteger;";
const I32_RESULT: &str = "()I";
const ARITHMETIC: Builtin = Builtin::ArithmeticException;
const NUMBER_FORMAT: Builtin = Builtin::NumberFormatException;

#[derive(Clone, Copy)]
pub(super) enum Read {
    Compare(bool),
    Equals,
    Number(i32),
    Exact(u8),
}

#[derive(Clone, Copy)]
pub(super) enum Op {
    Parse(bool),
    Random(bool),
    ProbablePrime,
    TestPrime(bool),
    Bytes { signed: bool, range: bool },
    Value,
    String(bool),
    ToBytes,
    Read(Read),
    Binary(i32),
    ParallelMultiply,
    Unary(i32, bool),
    Pair(bool),
    ModPow,
}

impl Op {
    runtime_methods! {
        class, name, descriptor => Self;
        (BigInteger, "<init>", "(ILjava/util/Random;)V") => Self::Random(false),
        (BigInteger, "<init>", "(IILjava/util/Random;)V") => Self::Random(true),
        (BigInteger, "probablePrime", "(ILjava/util/Random;)Ljava/math/BigInteger;") => Self::ProbablePrime,
        (BigInteger, "isProbablePrime", "(I)Z") => Self::TestPrime(false),
        (BigInteger, "nextProbablePrime", RESULT) => Self::TestPrime(true),
        (BigInteger, "<init>", "(Ljava/lang/String;)V") => Self::Parse(false),
        (BigInteger, "<init>", "(Ljava/lang/String;I)V") => Self::Parse(true),
        (BigInteger, "<init>", "([B)V") => Self::Bytes { signed: false, range: false },
        (BigInteger, "<init>", "([BII)V") => Self::Bytes { signed: false, range: true },
        (BigInteger, "<init>", "(I[B)V") => Self::Bytes { signed: true, range: false },
        (BigInteger, "<init>", "(I[BII)V") => Self::Bytes { signed: true, range: true },
        (BigInteger, "valueOf", "(J)Ljava/math/BigInteger;") => Self::Value,
        (BigInteger, "toString", "()Ljava/lang/String;") => Self::String(false),
        (BigInteger, "toString", "(I)Ljava/lang/String;") => Self::String(true),
        (BigInteger, "toByteArray", "()[B") => Self::ToBytes,
        (BigInteger, "compareTo", "(Ljava/math/BigInteger;)I") => Self::Read(Read::Compare(false)),
        (BigInteger | Comparable, "compareTo", "(Ljava/lang/Object;)I") => Self::Read(Read::Compare(true)),
        (BigInteger, "equals", "(Ljava/lang/Object;)Z") => Self::Read(Read::Equals),
        (BigInteger, "signum", I32_RESULT) => Self::Read(Read::Number(op::SIGN)),
        (BigInteger, "bitLength", I32_RESULT) => Self::Read(Read::Number(op::BIT_LENGTH)),
        (BigInteger, "bitCount", I32_RESULT) => Self::Read(Read::Number(op::BIT_COUNT)),
        (BigInteger, "getLowestSetBit", I32_RESULT) => Self::Read(Read::Number(op::LOWEST_BIT)),
        (BigInteger, "testBit", "(I)Z") => Self::Read(Read::Number(op::TEST_BIT)),
        (BigInteger, "hashCode", I32_RESULT) => Self::Read(Read::Number(op::HASH)),
        (BigInteger, "intValue", I32_RESULT) => Self::Read(Read::Number(op::LONG)),
        (BigInteger, "longValue", "()J") => Self::Read(Read::Exact(64)),
        (BigInteger, "floatValue", "()F") => Self::Read(Read::Number(op::FLOAT_BITS)),
        (BigInteger, "doubleValue", "()D") => Self::Read(Read::Number(op::DOUBLE_BITS)),
        (BigInteger, "byteValueExact", "()B") => Self::Read(Read::Exact(7)),
        (BigInteger, "shortValueExact", "()S") => Self::Read(Read::Exact(15)),
        (BigInteger, "intValueExact", I32_RESULT) => Self::Read(Read::Exact(31)),
        (BigInteger, "longValueExact", "()J") => Self::Read(Read::Exact(63)),
        (BigInteger, "add", INTEGER) => Self::Binary(op::ADD),
        (BigInteger, "subtract", INTEGER) => Self::Binary(op::SUBTRACT),
        (BigInteger, "parallelMultiply", INTEGER) => Self::ParallelMultiply,
        (BigInteger, "multiply", INTEGER) => Self::Binary(op::MULTIPLY),
        (BigInteger, "divide", INTEGER) => Self::Binary(op::DIVIDE),
        (BigInteger, "divideAndRemainder", "(Ljava/math/BigInteger;)[Ljava/math/BigInteger;") => Self::Pair(true),
        (BigInteger, "remainder", INTEGER) => Self::Binary(op::REMAINDER),
        (BigInteger, "mod", INTEGER) => Self::Binary(op::MOD),
        (BigInteger, "gcd", INTEGER) => Self::Binary(op::GCD),
        (BigInteger, "modInverse", INTEGER) => Self::Binary(op::MOD_INVERSE),
        (BigInteger, "min", INTEGER) => Self::Binary(op::MIN),
        (BigInteger, "max", INTEGER) => Self::Binary(op::MAX),
        (BigInteger, "and", INTEGER) => Self::Binary(op::AND),
        (BigInteger, "or", INTEGER) => Self::Binary(op::OR),
        (BigInteger, "xor", INTEGER) => Self::Binary(op::XOR),
        (BigInteger, "andNot", INTEGER) => Self::Binary(op::AND_NOT),
        (BigInteger, "negate", RESULT) => Self::Unary(op::NEGATE, false),
        (BigInteger, "abs", RESULT) => Self::Unary(op::ABS, false),
        (BigInteger, "not", RESULT) => Self::Unary(op::NOT, false),
        (BigInteger, "sqrt", RESULT) => Self::Unary(op::SQRT, false),
        (BigInteger, "sqrtAndRemainder", "()[Ljava/math/BigInteger;") => Self::Pair(false),
        (BigInteger, "pow", INT_RESULT) => Self::Unary(op::POW, true),
        (BigInteger, "shiftLeft", INT_RESULT) => Self::Unary(op::SHIFT_LEFT, true),
        (BigInteger, "shiftRight", INT_RESULT) => Self::Unary(op::SHIFT_RIGHT, true),
        (BigInteger, "setBit", INT_RESULT) => Self::Unary(op::SET_BIT, true),
        (BigInteger, "clearBit", INT_RESULT) => Self::Unary(op::CLEAR_BIT, true),
        (BigInteger, "flipBit", INT_RESULT) => Self::Unary(op::FLIP_BIT, true),
        (BigInteger, "modPow", "(Ljava/math/BigInteger;Ljava/math/BigInteger;)Ljava/math/BigInteger;") => Self::ModPow,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn flags(self, owner: Class) -> u16 {
        PUBLIC
            | if owner == Comparable {
                ABSTRACT
            } else if matches!(self, Self::Value | Self::ProbablePrime) {
                STATIC
            } else {
                0
            }
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::ParallelMultiply) { return 19; }
        if matches!(
            self,
            Self::Bytes { range: true, .. } | Self::Unary(op::SQRT, _) | Self::Pair(false)
        ) {
            11
        } else {
            8
        }
    }

    pub(super) fn emit<R: std::io::Read + Seek>(
        self,
        class: u32,
        owner: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if owner == Comparable {
            code.push(W::Unreachable);
            return Ok(Vec::new());
        }
        match self {
            Self::Random(prime) => prime::generate(class, prime, false, linker, code),
            Self::ProbablePrime => prime::generate(class, true, true, linker, code),
            Self::TestPrime(next) => prime::test(class, next, linker, code),
            Self::Parse(radix) => {
                nonnull(1, linker, code);
                code.extend(standard::text(
                    1,
                    linker.runtime_string(),
                    linker.classes.load("[C")?,
                ));
                code.extend([
                    if radix {
                        W::LocalGet(2)
                    } else {
                        W::I32Const(10)
                    },
                    W::Call(linker.import(Import::BigIntegerParse)),
                ]);
                let output = if radix { 3 } else { 2 };
                checked(output, NUMBER_FORMAT, linker, code);
                set_field(class, 0, [W::LocalGet(output)], code);
                Ok(vec![EXTERN])
            }
            Self::Bytes { signed, range } => bytes(class, signed, range, linker, code),
            Self::Value => {
                // A static factory may be the only allocation in the archive.
                // Register its result as a receiver for virtual calls.
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.import(Import::BigIntegerFromLong)),
                    W::StructNew(instance(BigInteger, linker)),
                ]);
                Ok(vec![])
            }
            Self::String(radix) => {
                native(class, code);
                code.push(if radix {
                    W::LocalGet(1)
                } else {
                    W::I32Const(10)
                });
                witness("[C", linker, code)?;
                code.extend([
                    W::Call(linker.import(Import::BigIntegerRender)),
                    W::StructNew(linker.runtime_string()),
                ]);
                Ok(vec![])
            }
            Self::ToBytes => {
                native(class, code);
                witness("[B", linker, code)?;
                code.push(W::Call(linker.import(Import::BigIntegerToBytes)));
                Ok(vec![])
            }
            Self::Read(read) => emit_read(class, read, linker, code),
            Self::Binary(_) | Self::ParallelMultiply => {
                let operation = if let Self::Binary(op) = self { op } else { op::MULTIPLY };
                nonnull(1, linker, code);
                native(class, code);
                operand(class, 1, code);
                code.extend([
                    W::I32Const(operation),
                    W::Call(linker.import(Import::BigIntegerBinary)),
                ]);
                result(class, 2, linker, code);
                Ok(vec![EXTERN])
            }
            Self::Unary(operation, arg) => {
                native(class, code);
                code.extend([
                    W::I32Const(operation),
                    if arg { W::LocalGet(1) } else { W::I32Const(0) },
                    W::Call(linker.import(Import::BigIntegerUnary)),
                ]);
                result(class, if arg { 2 } else { 1 }, linker, code);
                Ok(vec![EXTERN])
            }
            Self::ModPow => {
                nonnull(1, linker, code);
                nonnull(2, linker, code);
                native(class, code);
                operand(class, 1, code);
                operand(class, 2, code);
                code.push(W::Call(linker.import(Import::BigIntegerModPow)));
                result(class, 3, linker, code);
                Ok(vec![EXTERN])
            }
            Self::Pair(divide) => {
                if divide {
                    nonnull(1, linker, code);
                }
                native(class, code);
                if divide {
                    operand(class, 1, code);
                } else {
                    code.push(W::RefNull(RefType::EXTERNREF.heap_type));
                }
                let first = if divide { 2 } else { 1 };
                let remainder = first + 1;
                let operation = if divide { op::DIVIDE } else { op::SQRT };
                code.extend([
                    W::I32Const(operation),
                    W::Call(linker.import(Import::BigIntegerPair)),
                    W::LocalSet(remainder),
                ]);
                checked(first, ARITHMETIC, linker, code);
                code.extend([
                    W::LocalGet(first),
                    W::StructNew(class),
                    W::LocalGet(remainder),
                    W::StructNew(class),
                    W::ArrayNewFixed {
                        array_type_index: linker.classes.load("[Ljava/math/BigInteger;")?,
                        array_size: 2,
                    },
                ]);
                Ok(vec![EXTERN, EXTERN])
            }
        }
    }
}

fn operand(class: u32, local: u32, code: &mut Vec<W<'static>>) {
    field(class, 0, local, code);
    code.push(W::RefAsNonNull);
}

fn witness<R: std::io::Read + Seek>(
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load(name)?),
    ]);
    Ok(())
}

fn checked<R: std::io::Read + Seek>(
    local: u32,
    error: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalTee(local), W::RefIsNull]);
    fail_if(error, linker, code);
}

fn result<R: std::io::Read + Seek>(
    class: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    checked(local, ARITHMETIC, linker, code);
    code.extend([W::LocalGet(local), W::StructNew(class)]);
}

pub(super) fn local_value<R: std::io::Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    operand(instance(BigInteger, linker), local, code);
}

fn bytes<R: std::io::Read + Seek>(
    class: u32,
    signed: bool,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let input = if signed { 2 } else { 1 };
    let output = if range { input + 3 } else { input + 1 };
    let array = linker.classes.load("[B")?;
    nonnull(input, linker, code);
    if range {
        let offset = input + 1;
        let length = input + 2;
        array_length(input, array, code);
        code.extend([W::LocalGet(offset), W::I32LtU]);
        fail_if(Builtin::IndexOutOfBoundsException, linker, code);
        array_length(input, array, code);
        code.extend([
            W::LocalGet(offset),
            W::I32Sub,
            W::LocalGet(length),
            W::I32LtU,
        ]);
        fail_if(Builtin::IndexOutOfBoundsException, linker, code);
    }
    code.extend([
        if signed {
            W::LocalGet(1)
        } else {
            W::I32Const(op::TWOS_COMPLEMENT)
        },
        W::LocalGet(input),
        cast(array),
    ]);
    if range {
        code.extend([W::LocalGet(input + 1), W::LocalGet(input + 2)]);
    } else {
        code.push(W::I32Const(0));
        array_length(input, array, code);
    }
    if signed {
        code.extend([
            W::LocalGet(1),
            W::I32Const(1),
            W::I32Add,
            W::I32Const(2),
            W::I32GtU,
        ]);
        fail_if(NUMBER_FORMAT, linker, code);
    }
    code.push(W::Call(linker.import(Import::BigIntegerFromBytes)));
    checked(output, NUMBER_FORMAT, linker, code);
    set_field(class, 0, [W::LocalGet(output)], code);
    Ok(vec![EXTERN])
}

fn read_scalar<R: std::io::Read + Seek>(
    class: u32,
    operation: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    native(class, code);
    code.extend([
        W::I32Const(operation),
        if operation == op::TEST_BIT {
            W::LocalGet(1)
        } else {
            W::I32Const(0)
        },
        W::Call(linker.import(Import::BigIntegerRead)),
    ]);
}

fn emit_read<R: std::io::Read + Seek>(
    class: u32,
    read: Read,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match read {
        Read::Compare(generic) => {
            nonnull(1, linker, code);
            if generic {
                code.push(W::LocalGet(1));
                linker.type_test(class, code);
                code.push(W::I32Eqz);
                fail_if(Builtin::ClassCastException, linker, code);
            }
            native(class, code);
            operand(class, 1, code);
            code.push(W::Call(linker.import(Import::BigIntegerCompare)));
        }
        Read::Equals => {
            code.push(W::LocalGet(1));
            linker.type_test(class, code);
            code.push(W::If(BlockType::Result(ValType::I32)));
            native(class, code);
            operand(class, 1, code);
            code.extend([
                W::Call(linker.import(Import::BigIntegerCompare)),
                W::I32Eqz,
                W::Else,
                W::I32Const(0),
                W::End,
            ]);
        }
        Read::Number(operation) => {
            if operation == op::TEST_BIT {
                code.extend([W::LocalGet(1), W::I32Const(0), W::I32LtS]);
                fail_if(ARITHMETIC, linker, code);
            }
            read_scalar(class, operation, linker, code);
            match operation {
                op::DOUBLE_BITS => code.push(W::F64ReinterpretI64),
                op::FLOAT_BITS => code.extend([W::I32WrapI64, W::F32ReinterpretI32]),
                _ => code.push(W::I32WrapI64),
            }
        }
        Read::Exact(bits) => {
            if bits != 64 {
                read_scalar(class, op::BIT_LENGTH, linker, code);
                code.extend([W::I64Const(i64::from(bits)), W::I64GtS]);
                fail_if(ARITHMETIC, linker, code);
            }
            read_scalar(class, op::LONG, linker, code);
            if bits < 63 {
                code.push(W::I32WrapI64);
            }
        }
    }
    Ok(vec![])
}
