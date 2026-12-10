//! Signed, saturating time conversions and timed operations for TimeUnit.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::documents::virtual_call;
use crate::wasm::bytecode::http::Class as HttpClass;

use super::{Builtin, Linker, get, nonnull};

pub(in crate::wasm::bytecode) const NAMES: [&str; 7] = [
    "NANOSECONDS",
    "MICROSECONDS",
    "MILLISECONDS",
    "SECONDS",
    "MINUTES",
    "HOURS",
    "DAYS",
];
pub(super) const NANO: i64 = 1;
pub(super) const MICRO: i64 = 1_000 * NANO;
pub(super) const MILLI: i64 = 1_000 * MICRO;
pub(super) const SECOND: i64 = 1_000 * MILLI;
pub(super) const MINUTE: i64 = 60 * SECOND;
pub(super) const HOUR: i64 = 60 * MINUTE;
pub(super) const DAY: i64 = 24 * HOUR;
pub(in crate::wasm::bytecode) const SCALES: [i64; NAMES.len()] =
    [NANO, MICRO, MILLI, SECOND, MINUTE, HOUR, DAY];

const SCALE: u32 = 2;

#[derive(Clone, Copy)]
pub(super) enum Method {
    To(i64),
    FromUnit,
    FromDuration,
    Wait,
    Join,
    Sleep,
}

impl Method {
    pub(super) fn since(self) -> u16 {
        match self {
            Self::FromDuration => 11,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        Ok(match self {
            Self::To(NANO) => {
                to_nanos(class, 0, 1, 2, code);
                vec![ValType::I64]
            }
            Self::To(target) => {
                code.extend(get(class, SCALE, 0));
                code.push(W::LocalSet(2));
                convert(1, W::LocalGet(2), W::I64Const(target), 2, code);
                vec![ValType::I64]
            }
            Self::FromUnit => {
                nonnull(2, linker, code);
                code.extend(get(class, SCALE, 2));
                code.push(W::LocalSet(3));
                code.extend(get(class, SCALE, 0));
                code.push(W::LocalSet(4));
                convert(1, W::LocalGet(3), W::LocalGet(4), 3, code);
                vec![ValType::I64; 2]
            }
            Self::FromDuration => from_duration(class, linker, code),
            Self::Wait | Self::Join | Self::Sleep => self.timed(class, linker, code)?,
        })
    }

    fn timed<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let sleep = matches!(self, Self::Sleep);
        let value = if sleep { 1 } else { 2 };
        let scale = value + 1;
        let factor = scale + 1;
        let call = match self {
            Self::Wait => virtual_call(Builtin::Object, "wait", "(JI)V", linker)?,
            Self::Join => virtual_call(Builtin::Thread, "join", "(JI)V", linker)?,
            _ => linker.call(
                class,
                &MethodRef {
                    class: Builtin::Thread.name().into(),
                    name: "sleep".into(),
                    descriptor: "(JI)V".into(),
                },
                false,
            )?,
        };
        code.extend([
            W::LocalGet(value),
            W::I64Const(0),
            W::I64LeS,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
        if !sleep {
            code.push(W::LocalGet(1));
        }
        code.extend(get(class, SCALE, 0));
        code.push(W::LocalSet(scale));
        convert(value, W::LocalGet(scale), W::I64Const(MILLI), factor, code);

        // For sub-millisecond units, reduce the count before multiplication.
        code.extend([
            W::LocalGet(scale),
            W::I64Const(MILLI),
            W::I64LtU,
            W::If(BlockType::Result(ValType::I32)),
            W::LocalGet(value),
            W::I64Const(MILLI),
            W::LocalGet(scale),
            W::I64DivU,
            W::I64RemU,
            W::LocalGet(scale),
            W::I64Mul,
            W::I32WrapI64,
            W::Else,
            W::I32Const(0),
            W::End,
            W::Call(call),
        ]);
        Ok(vec![ValType::I64; 2])
    }
}

pub(super) fn to_nanos(
    class: u32,
    receiver: u32,
    value: u32,
    scale: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend(get(class, SCALE, receiver));
    code.push(W::LocalSet(scale));
    multiply(value, scale, code);
}

fn convert(
    value: u32,
    source: W<'static>,
    target: W<'static>,
    ratio: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        source.clone(),
        target.clone(),
        W::I64LtU,
        W::If(BlockType::Result(ValType::I64)),
        W::LocalGet(value),
        target.clone(),
        source.clone(),
        W::I64DivU,
        W::I64DivS,
        W::Else,
        source,
        target,
        W::I64DivU,
        W::LocalSet(ratio),
    ]);
    multiply(value, ratio, code);
    code.push(W::End);
}

fn multiply(value: u32, scale: u32, code: &mut Vec<W<'static>>) {
    for (bound, beyond) in [(i64::MAX, W::I64GtS), (i64::MIN, W::I64LtS)] {
        code.extend([
            W::LocalGet(value),
            W::I64Const(bound),
            W::LocalGet(scale),
            W::I64DivS,
            beyond,
            W::If(BlockType::Result(ValType::I64)),
            W::I64Const(bound),
            W::Else,
        ]);
    }
    code.extend([
        W::LocalGet(value),
        W::LocalGet(scale),
        W::I64Mul,
        W::End,
        W::End,
    ]);
}

fn from_duration<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const SECONDS: u32 = 2;
    const FRACTION: u32 = 3;
    const TARGET: u32 = 4;
    const RATIO: u32 = 5;
    const RESULT: u32 = 6;

    let duration = linker
        .classes
        .load_builtin(Builtin::Http(HttpClass::Duration));
    nonnull(1, linker, code);
    code.extend(get(duration, 0, 1));
    code.push(W::LocalSet(SECONDS));
    code.extend(get(duration, 1, 1));
    code.extend([
        W::I64ExtendI32U,
        W::LocalTee(FRACTION),
        W::I64Const(0),
        W::I64GtS,
        W::LocalGet(SECONDS),
        W::I64Const(0),
        W::I64LtS,
        W::I32And,
        W::If(BlockType::Empty),
        // Give the whole seconds and the fraction the same sign.
        W::LocalGet(SECONDS),
        W::I64Const(1),
        W::I64Add,
        W::LocalSet(SECONDS),
        W::LocalGet(FRACTION),
        W::I64Const(SECOND),
        W::I64Sub,
        W::LocalSet(FRACTION),
        W::End,
    ]);
    code.extend(get(class, SCALE, 0));
    code.push(W::LocalSet(TARGET));
    convert(
        SECONDS,
        W::I64Const(SECOND),
        W::LocalGet(TARGET),
        RATIO,
        code,
    );
    code.extend([
        W::LocalTee(SECONDS),
        W::LocalGet(FRACTION),
        W::LocalGet(TARGET),
        W::I64DivS,
        W::LocalTee(FRACTION),
        W::I64Add,
        W::LocalTee(RESULT),
        W::LocalGet(SECONDS),
        W::I64Xor,
        W::LocalGet(RESULT),
        W::LocalGet(FRACTION),
        W::I64Xor,
        W::I64And,
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(i64::MIN),
        W::I64Const(i64::MAX),
        W::LocalGet(SECONDS),
        W::I64Const(0),
        W::I64LtS,
        W::Select,
        W::Else,
        W::LocalGet(RESULT),
        W::End,
    ]);
    vec![ValType::I64; 5]
}
