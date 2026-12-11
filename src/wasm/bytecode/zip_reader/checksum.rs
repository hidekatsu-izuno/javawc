//! CRC-32 state backed by the ZIP codec's incremental checksum.

use super::{Builtin, Class, Linker, Read, Result, Seek, ValType, W};
use crate::{
    java::classfile::{ABSTRACT, PUBLIC},
    wasm::{
        archive_runtime::Import,
        bytecode::{
            documents::{cast, field, nonnull, throw, virtual_call},
            exceptions::PAYLOAD,
            nio,
        },
    },
};
use wasm_encoder::BlockType;

pub(super) const CRC: Builtin = Builtin::ZipReader(Class::Crc);
const CHECKSUM: Builtin = Builtin::ZipReader(Class::Checksum);
pub(super) const FIELDS: &[ValType] = &[ValType::I32];
const RANGE: &str = "([BII)V";
const BUFFER: &str = "(Ljava/nio/ByteBuffer;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Reset,
    Value,
    Byte,
    Range,
    Array(bool),
    Buffer(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Crc, "<init>" | "reset", "()V") => Self::Reset,
        (Class::Crc, "getValue", "()J") => Self::Value,
        (Class::Crc, "update", "(I)V") => Self::Byte,
        (Class::Crc, "update", RANGE) => Self::Range,
        (Class::Crc | Class::Checksum, "update", "([B)V") => Self::Array(class == Class::Checksum),
        (Class::Crc | Class::Checksum, "update", BUFFER) => Self::Buffer(class == Class::Checksum),
        (Class::Checksum, "update", "(I)V" | RANGE) => Self::Abstract,
        (Class::Checksum, "getValue", "()J") => Self::Abstract,
        (Class::Checksum, "reset", "()V") => Self::Abstract,
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Array(true) | Self::Buffer(true)) {
            9
        } else {
            8
        }
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Abstract) {
                ABSTRACT
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let array = linker.classes.load("[B")?;
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::Value => {
                field(class, 0, 0, code);
                code.push(W::I64ExtendI32U);
            }
            Self::Reset => code.extend([W::LocalGet(0), cast(class), W::I32Const(0), store(class)]),
            Self::Byte => {
                code.extend([W::LocalGet(0), cast(class)]);
                field(class, 0, 0, code);
                update_byte(1, 2, code);
                code.push(store(class));
                return Ok(vec![ValType::I32]);
            }
            Self::Range => {
                range(array, Builtin::ArrayIndexOutOfBoundsException, linker, code);
                code.extend([W::LocalGet(0), cast(class)]);
                field(class, 0, 0, code);
                code.extend([W::LocalGet(1), cast(array), W::LocalGet(2), W::LocalGet(3)]);
                code.extend([W::Call(linker.import(Import::ZipEntryCrc)), store(class)]);
            }
            Self::Array(interface) => {
                nonnull(1, linker, code);
                let source = if interface { CHECKSUM } else { CRC };
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::LocalGet(1),
                    cast(array),
                    W::ArrayLen,
                    W::Call(virtual_call(source, "update", RANGE, linker)?),
                ]);
            }
            Self::Buffer(interface) => {
                return buffer(if interface { CHECKSUM } else { CRC }, array, linker, code);
            }
        }
        Ok(vec![])
    }
}

fn update_byte(byte: u32, index: u32, code: &mut Vec<W<'static>>) {
    // zlib stores the complemented remainder. Advancing it by a byte is the
    // high 24 bits XOR the eight contributions from the byte's low bits.
    code.extend([
        W::I32Const(-1),
        W::I32Xor,
        W::LocalTee(index),
        W::I32Const(8),
        W::I32ShrU,
        W::LocalGet(index),
        W::LocalGet(byte),
        W::I32Xor,
        W::LocalSet(index),
    ]);
    for bit in 0..8 {
        let mut remainder = 1_u32 << bit;
        for _ in 0..8 {
            remainder = (remainder >> 1) ^ (0xedb8_8320 & 0_u32.wrapping_sub(remainder & 1));
        }
        code.extend([
            W::I32Const(remainder as i32),
            W::I32Const(0),
            W::LocalGet(index),
            W::I32Const(1 << bit),
            W::I32And,
            W::Select,
            W::I32Xor,
        ]);
    }
    code.extend([W::I32Const(-1), W::I32Xor]);
}

fn store(class: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: 0,
    }
}

pub(super) fn range<R: Read + Seek>(
    array: u32,
    error: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::I32GtU,
        W::LocalGet(3),
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::LocalGet(2),
        W::I32Sub,
        W::I32GtU,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    throw(error, linker, code);
    code.push(W::End);
}

fn buffer<R: Read + Seek>(
    source: Builtin,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let buffer = nio::Layout::load(linker)?;
    let get = virtual_call(
        Builtin::Nio(nio::Class::ByteBuffer),
        "get",
        "([BII)Ljava/nio/ByteBuffer;",
        linker,
    )?;
    let update = virtual_call(source, "update", RANGE, linker)?;
    nonnull(1, linker, code);
    buffer.remaining(1, code);
    code.extend([
        W::LocalTee(2),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(2),
        W::I32Const(16_384),
        W::LocalGet(2),
        W::I32Const(16_384),
        W::I32LtU,
        W::Select,
        W::ArrayNewDefault(array),
        W::LocalSet(3),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(3),
        cast(array),
        W::ArrayLen,
        W::LocalGet(2),
        W::LocalGet(3),
        cast(array),
        W::ArrayLen,
        W::I32LtU,
        W::Select,
        W::LocalSet(4),
        W::LocalGet(1),
        W::LocalGet(3),
        W::I32Const(0),
        W::LocalGet(4),
        W::Call(get),
        W::Drop,
        W::LocalGet(0),
        W::LocalGet(3),
        W::I32Const(0),
        W::LocalGet(4),
        W::Call(update),
        W::LocalGet(2),
        W::LocalGet(4),
        W::I32Sub,
        W::LocalTee(2),
        W::BrIf(0),
        W::End,
    ]);
    Ok(vec![ValType::I32, PAYLOAD, ValType::I32])
}
