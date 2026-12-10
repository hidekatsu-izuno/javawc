//! Java's seeded Random generator and inherited primitive operations.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{MethodRef, PROTECTED, PUBLIC, SYNCHRONIZED},
    wasm::{
        archive_runtime::Import,
        bytecode::{
            Body, Value,
            concat::word,
            documents::{cast, field, nonnull, virtual_call},
            exceptions::{Builtin, throw_new_with_message},
            instant::static_call,
            link::Linker,
        },
    },
};

use super::{Class, Class::Random};
pub(in crate::wasm::bytecode) const OWNER: Builtin = Builtin::Collections(Random);
pub(in crate::wasm::bytecode) const FIELDS: &[ValType] =
    &[ValType::I64, ValType::F64, ValType::I32];
const SEED: u32 = 0;
const GAUSSIAN: u32 = 1;
const HAS_GAUSSIAN: u32 = 2;
const MULTIPLIER: i64 = 0x5deece66d;
const MASK: i64 = (1 << 48) - 1;
const ADDEND: i64 = 11;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Seed,
    Next,
    Int(bool),
    Long,
    Float,
    Double,
    Boolean,
    Bytes,
    Gaussian,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Random, "<init>", "()V") => Self::Init(false),
        (Random, "<init>", "(J)V") => Self::Init(true),
        (Random, "setSeed", "(J)V") => Self::Seed,
        (Random, "next", "(I)I") => Self::Next,
        (Random, "nextInt", "()I") => Self::Int(false),
        (Random, "nextInt", "(I)I") => Self::Int(true),
        (Random, "nextLong", "()J") => Self::Long,
        (Random, "nextFloat", "()F") => Self::Float,
        (Random, "nextDouble", "()D") => Self::Double,
        (Random, "nextBoolean", "()Z") => Self::Boolean,
        (Random, "nextBytes", "([B)V") => Self::Bytes,
        (Random, "nextGaussian", "()D") => Self::Gaussian,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Next => PROTECTED,
            Self::Seed | Self::Gaussian => PUBLIC | SYNCHRONIZED,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Init(explicit) => {
                let set_seed = virtual_call(OWNER, "setSeed", "(J)V", linker)?;
                code.push(W::LocalGet(0));
                if explicit {
                    code.push(W::LocalGet(1));
                    code.push(W::Call(set_seed));
                    vec![]
                } else {
                    let seed_counter = linker.global(Value::Long);
                    let clock = static_call(class, Builtin::System, "nanoTime", "()J", linker)?;
                    code.extend([
                        W::GlobalGet(seed_counter),
                        W::LocalTee(1),
                        W::I64Eqz,
                        W::If(BlockType::Result(ValType::I64)),
                        W::I64Const(8_682_522_807_148_012),
                        W::Else,
                        W::LocalGet(1),
                        W::End,
                        W::I64Const(if linker.classes.target_release() == 8 {
                            181_783_497_276_652_981
                        } else {
                            1_181_783_497_276_652_981
                        }),
                        W::I64Mul,
                        W::LocalTee(1),
                        W::GlobalSet(seed_counter),
                        W::LocalGet(1),
                        W::Call(clock),
                        W::I64Xor,
                        W::Call(set_seed),
                    ]);
                    vec![ValType::I64]
                }
            }
            Self::Seed => {
                store(
                    class,
                    SEED,
                    [
                        W::LocalGet(1),
                        W::I64Const(MULTIPLIER),
                        W::I64Xor,
                        W::I64Const(MASK),
                        W::I64And,
                    ],
                    &mut code,
                );
                store(class, HAS_GAUSSIAN, [W::I32Const(0)], &mut code);
                vec![]
            }
            Self::Next => {
                code.extend([W::LocalGet(0), cast(class)]);
                field(class, SEED, 0, &mut code);
                code.extend([
                    W::I64Const(MULTIPLIER),
                    W::I64Mul,
                    W::I64Const(ADDEND),
                    W::I64Add,
                    W::I64Const(MASK),
                    W::I64And,
                    W::LocalTee(2),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: SEED,
                    },
                    W::LocalGet(2),
                    W::I32Const(48),
                    W::LocalGet(1),
                    W::I32Sub,
                    W::I32Const(63),
                    W::I32And,
                    W::I64ExtendI32U,
                    W::I64ShrU,
                    W::I32WrapI64,
                ]);
                vec![ValType::I64]
            }
            Self::Int(false) | Self::Boolean => {
                let next = next_call(class, linker)?;
                draw(
                    if matches!(self, Self::Boolean) { 1 } else { 32 },
                    next,
                    &mut code,
                );
                vec![]
            }
            Self::Int(true) => {
                bounded_int(class, linker, &mut code)?;
                vec![ValType::I32; 3]
            }
            Self::Long => {
                let next = next_call(class, linker)?;
                draw(32, next, &mut code);
                code.extend([W::I64ExtendI32S, W::I64Const(32), W::I64Shl]);
                draw(32, next, &mut code);
                code.extend([W::I64ExtendI32S, W::I64Add]);
                vec![]
            }
            Self::Float => {
                let next = next_call(class, linker)?;
                draw(24, next, &mut code);
                code.extend([
                    W::F32ConvertI32S,
                    W::F32Const((1.0 / 16_777_216.0_f32).into()),
                    W::F32Mul,
                ]);
                vec![]
            }
            Self::Double => {
                let next = next_call(class, linker)?;
                draw(26, next, &mut code);
                code.extend([W::I64ExtendI32S, W::I64Const(27), W::I64Shl]);
                draw(27, next, &mut code);
                code.extend([
                    W::I64ExtendI32S,
                    W::I64Add,
                    W::F64ConvertI64S,
                    W::F64Const((1.0 / 9_007_199_254_740_992.0_f64).into()),
                    W::F64Mul,
                ]);
                vec![]
            }
            Self::Bytes => {
                fill(linker, &mut code)?;
                vec![ValType::I32; 4]
            }
            Self::Gaussian => {
                gaussian(class, linker, &mut code)?;
                vec![ValType::F64; 3]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn next_call<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    let target = MethodRef {
        class: OWNER.name().into(),
        name: "next".into(),
        descriptor: "(I)I".into(),
    };
    Ok(linker.virtual_call(class, &target, false)?.0)
}

fn draw(bits: i32, next: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), W::I32Const(bits), W::Call(next)]);
}

fn bounded_int<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const BOUND: u32 = 1;
    const MASK: u32 = 2;
    const BITS: u32 = 3;
    const VALUE: u32 = 4;
    code.extend([
        W::LocalGet(BOUND),
        W::I32Const(0),
        W::I32LeS,
        W::If(BlockType::Empty),
    ]);
    throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(word("bound must be positive", linker)),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(BOUND),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(MASK),
    ]);
    let next = next_call(class, linker)?;
    draw(31, next, code);
    code.extend([
        W::LocalSet(BITS),
        W::LocalGet(BOUND),
        W::LocalGet(MASK),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(BOUND),
        W::I64ExtendI32U,
        W::LocalGet(BITS),
        W::I64ExtendI32U,
        W::I64Mul,
        W::I64Const(31),
        W::I64ShrU,
        W::I32WrapI64,
        W::Return,
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(BITS),
        W::LocalGet(BITS),
        W::LocalGet(BOUND),
        W::I32RemS,
        W::LocalTee(VALUE),
        W::I32Sub,
        W::LocalGet(MASK),
        W::I32Add,
        W::I32Const(0),
        W::I32GeS,
        W::BrIf(1),
    ]);
    draw(31, next, code);
    code.extend([
        W::LocalSet(BITS),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(VALUE),
    ]);
    Ok(())
}

fn fill<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let array = linker.classes.load("[B")?;
    let next = virtual_call(OWNER, "nextInt", "()I", linker)?;
    let [length, offset, word, limit] = [2, 3, 4, 5];
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::LocalSet(length),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(offset),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        W::Call(next),
        W::LocalSet(word),
        W::LocalGet(length),
        W::LocalGet(offset),
        W::I32Sub,
        W::LocalTee(limit),
        W::I32Const(4),
        W::LocalGet(limit),
        W::I32Const(4),
        W::I32LtU,
        W::Select,
        W::LocalGet(offset),
        W::I32Add,
        W::LocalSet(limit),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(offset),
        W::LocalGet(limit),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(offset),
        W::LocalGet(word),
        W::ArraySet(array),
        W::LocalGet(word),
        W::I32Const(8),
        W::I32ShrS,
        W::LocalSet(word),
        W::LocalGet(offset),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(offset),
        W::Br(0),
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn gaussian<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let next = virtual_call(OWNER, "nextDouble", "()D", linker)?;
    field(class, HAS_GAUSSIAN, 0, code);
    code.push(W::If(BlockType::Empty));
    store(class, HAS_GAUSSIAN, [W::I32Const(0)], code);
    field(class, GAUSSIAN, 0, code);
    code.extend([W::Return, W::End, W::Loop(BlockType::Empty)]);
    for coordinate in [1, 2] {
        code.extend([
            W::F64Const(2.0.into()),
            W::LocalGet(0),
            W::Call(next),
            W::F64Mul,
            W::F64Const(1.0.into()),
            W::F64Sub,
            W::LocalSet(coordinate),
        ]);
    }
    code.extend([
        W::LocalGet(1),
        W::LocalGet(1),
        W::F64Mul,
        W::LocalGet(2),
        W::LocalGet(2),
        W::F64Mul,
        W::F64Add,
        W::LocalTee(3),
        W::F64Const(1.0.into()),
        W::F64Ge,
        W::LocalGet(3),
        W::F64Const(0.0.into()),
        W::F64Eq,
        W::I32Or,
        W::BrIf(0),
        W::End,
        W::LocalGet(3),
        W::Call(linker.import(Import::RandomGaussianScale)),
        W::LocalSet(3),
    ]);
    store(
        class,
        GAUSSIAN,
        [W::LocalGet(2), W::LocalGet(3), W::F64Mul],
        code,
    );
    store(class, HAS_GAUSSIAN, [W::I32Const(1)], code);
    code.extend([W::LocalGet(1), W::LocalGet(3), W::F64Mul]);
    Ok(())
}

fn store(
    class: u32,
    slot: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(value);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: slot,
    });
}
