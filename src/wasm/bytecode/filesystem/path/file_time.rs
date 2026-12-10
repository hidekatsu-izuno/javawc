//! Immutable FileTime values with their original Java precision.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{BRIDGE, PUBLIC, STATIC, SYNTHETIC},
    wasm::{
        archive_runtime::{Import, filesystem::file_time as abi, instant as limits},
        bytecode::{
            Body, concat,
            documents::{cast, field, nonnull, virtual_call},
            exceptions::{Builtin, PAYLOAD},
            instant,
            link::{Linker, NULL_REF},
        },
    },
};

use super::Class;

const TIME: Builtin = Builtin::NioPath(Class::FileTime);
const TIME_UNIT: &str = "java/util/concurrent/TimeUnit";
const TO_INSTANT: &str = "()Ljava/time/Instant;";
const COMPARE: &str = "(Ljava/nio/file/attribute/FileTime;)I";
const COMPARE_BRIDGE: &str = "(Ljava/lang/Object;)I";
const VALUE: u32 = 0;
const UNIT: u32 = 1;
const NANOS: u32 = 2;
const CACHED_INSTANT: u32 = 3;
const CACHED_STRING: u32 = 4;
pub(super) const FIELDS: &[ValType] = &[ValType::I64, ValType::I32, ValType::I32, PAYLOAD, PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    FromUnit,
    FromMillis,
    FromInstant,
    ToUnit,
    ToMillis,
    ToInstant,
    Compare(bool),
    Equals,
    Hash,
    Format,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::FileTime, "from", "(JLjava/util/concurrent/TimeUnit;)Ljava/nio/file/attribute/FileTime;") => Self::FromUnit,
        (Class::FileTime, "fromMillis", "(J)Ljava/nio/file/attribute/FileTime;") => Self::FromMillis,
        (Class::FileTime, "from", "(Ljava/time/Instant;)Ljava/nio/file/attribute/FileTime;") => Self::FromInstant,
        (Class::FileTime, "to", "(Ljava/util/concurrent/TimeUnit;)J") => Self::ToUnit,
        (Class::FileTime, "toMillis", "()J") => Self::ToMillis,
        (Class::FileTime, "toInstant", TO_INSTANT) => Self::ToInstant,
        (Class::FileTime, "compareTo", COMPARE) => Self::Compare(false),
        (Class::FileTime, "compareTo", COMPARE_BRIDGE) => Self::Compare(true),
        (Class::FileTime, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (Class::FileTime, "hashCode", "()I") => Self::Hash,
        (Class::FileTime, "toString", "()Ljava/lang/String;") => Self::Format,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::FromUnit | Self::FromMillis | Self::FromInstant => STATIC,
                Self::Compare(true) => BRIDGE | SYNTHETIC,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let time = if matches!(self, Self::FromUnit | Self::FromMillis | Self::FromInstant) {
            linker.builtin_instance(TIME)
        } else {
            linker.classes.load_builtin(TIME)
        };
        let locals = match self {
            Self::FromUnit | Self::FromMillis => {
                code.push(W::LocalGet(0));
                if matches!(self, Self::FromUnit) {
                    unit(1, linker, &mut code)?;
                } else {
                    code.push(W::I32Const(abi::MILLIS));
                }
                code.push(W::I32Const(0));
                new(time, &mut code);
                Vec::new()
            }
            Self::FromInstant => {
                nonnull(0, linker, &mut code);
                let instant = linker.classes.load_builtin(Builtin::Instant);
                field(instant, instant::SECONDS, 0, &mut code);
                code.push(W::I32Const(abi::INSTANT));
                field(instant, instant::NANOS, 0, &mut code);
                code.extend([W::LocalGet(0), W::RefNull(NULL_REF), W::StructNew(time)]);
                Vec::new()
            }
            Self::ToUnit | Self::ToMillis => {
                representation(time, 0, &mut code);
                if matches!(self, Self::ToUnit) {
                    unit(1, linker, &mut code)?;
                } else {
                    code.push(W::I32Const(abi::MILLIS_METHOD));
                }
                code.push(W::Call(linker.import(Import::FileTimeConvert)));
                Vec::new()
            }
            Self::ToInstant => to_instant(time, linker, &mut code)?,
            Self::Compare(bridge) => compare(time, bridge, linker, &mut code)?,
            Self::Equals => {
                let compare = virtual_call(TIME, "compareTo", COMPARE, linker)?;
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(time)),
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(compare),
                    W::I32Eqz,
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
                Vec::new()
            }
            Self::Hash => {
                let to_instant = virtual_call(TIME, "toInstant", TO_INSTANT, linker)?;
                let hash = virtual_call(Builtin::Instant, "hashCode", "()I", linker)?;
                code.extend([W::LocalGet(0), W::Call(to_instant), W::Call(hash)]);
                Vec::new()
            }
            Self::Format => format(time, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn new(time: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(time),
    ]);
}

fn unit<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    linker.classes.load(TIME_UNIT)?;
    nonnull(local, linker, code);
    let ordinal = virtual_call(Builtin::Enum, "ordinal", "()I", linker)?;
    code.extend([W::LocalGet(local), W::Call(ordinal)]);
    Ok(())
}

fn representation(time: u32, local: u32, code: &mut Vec<W<'static>>) {
    for index in [VALUE, UNIT, NANOS] {
        field(time, index, local, code);
    }
}

fn cached(time: u32, index: u32, local: u32, code: &mut Vec<W<'static>>) {
    field(time, index, 0, code);
    code.extend([
        W::LocalTee(local),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(local),
        W::Return,
        W::End,
    ]);
}

fn cache(time: u32, index: u32, local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalSet(local),
        W::LocalGet(0),
        cast(time),
        W::LocalGet(local),
        W::StructSet {
            struct_type_index: time,
            field_index: index,
        },
        W::LocalGet(local),
    ]);
}

fn to_instant<R: Read + Seek>(
    time: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CACHED: u32 = 1;
    const SECONDS: u32 = 2;
    const SUBSECOND: u32 = 3;
    cached(time, CACHED_INSTANT, CACHED, code);
    representation(time, 0, code);
    code.extend([
        W::Call(linker.import(Import::FileTimeInstant)),
        W::LocalSet(SUBSECOND),
        W::LocalSet(SECONDS),
    ]);
    let instant = linker.builtin_instance(Builtin::Instant);
    let init = linker.initialize(instant);
    code.extend([W::LocalGet(0), cast(time)]);
    for (name, limit, nanos) in [
        ("MIN", limits::MIN_SECOND, 0),
        ("MAX", limits::MAX_SECOND, 999_999_999),
        ("EPOCH", 0, 0),
    ] {
        let constant = linker.object_constant(Builtin::Instant, name).index;
        code.extend([
            W::LocalGet(SECONDS),
            W::I64Const(limit),
            W::I64Eq,
            W::LocalGet(SUBSECOND),
            W::I32Const(nanos),
            W::I32Eq,
            W::I32And,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(init),
            W::GlobalGet(constant),
            W::Else,
        ]);
    }
    code.extend([
        W::LocalGet(SECONDS),
        W::LocalGet(SUBSECOND),
        W::StructNew(instant),
        W::End,
        W::End,
        W::End,
        W::LocalTee(CACHED),
        W::StructSet {
            struct_type_index: time,
            field_index: CACHED_INSTANT,
        },
        W::LocalGet(CACHED),
    ]);
    Ok(vec![PAYLOAD, ValType::I64, ValType::I32])
}

fn compare<R: Read + Seek>(
    time: u32,
    bridge: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if bridge {
        let compare = virtual_call(TIME, "compareTo", COMPARE, linker)?;
        code.extend([W::LocalGet(0), W::LocalGet(1)]);
        linker.checked_cast(time, 2, code);
        code.push(W::Call(compare));
        return Ok(vec![PAYLOAD]);
    }
    nonnull(1, linker, code);
    let to_instant = virtual_call(TIME, "toInstant", TO_INSTANT, linker)?;
    field(time, UNIT, 0, code);
    field(time, UNIT, 1, code);
    code.extend([W::I32Ne, W::If(BlockType::Empty)]);
    for local in [0, 1] {
        code.extend([W::LocalGet(local), W::Call(to_instant), W::Drop]);
    }
    code.push(W::End);
    representation(time, 0, code);
    representation(time, 1, code);
    code.push(W::Call(linker.import(Import::FileTimeCompare)));
    Ok(Vec::new())
}

fn format<R: Read + Seek>(
    time: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    cached(time, CACHED_STRING, 1, code);
    let string = linker.classes.load_builtin(Builtin::String);
    let chars = linker.classes.load("[C")?;
    code.extend([
        W::Call(concat::word("", linker)),
        cast(string),
        W::StructGet {
            struct_type_index: string,
            field_index: 0,
        },
        cast(chars),
    ]);
    representation(time, 0, code);
    field(time, CACHED_INSTANT, 0, code);
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::Call(linker.import(Import::FileTimeString)),
        cast(chars),
        W::StructNew(string),
    ]);
    cache(time, CACHED_STRING, 1, code);
    Ok(vec![PAYLOAD])
}
