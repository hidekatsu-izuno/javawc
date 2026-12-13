//! Incremental ZIP checksums and checked stream adapters.

use super::{Builtin, Class, Linker, Read, Result, Seek, ValType, W};
use crate::{
    java::classfile::{ABSTRACT, PUBLIC},
    wasm::{
        archive_runtime::Import,
        bytecode::{
            documents::{cast, field, nonnull, throw, virtual_call},
            exceptions::PAYLOAD,
            nio, resource,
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
    Reset(Class),
    Value,
    Byte(Class),
    Range(Class),
    Array(Class),
    Buffer(Class),
    Init(bool),
    Get(bool),
    Read(bool),
    Write(bool),
    Skip,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Crc | Class::Crc32c | Class::Adler, "<init>" | "reset", "()V") => Self::Reset(class),
        (Class::Crc | Class::Crc32c | Class::Adler, "getValue", "()J") => Self::Value,
        (Class::Crc | Class::Crc32c | Class::Adler, "update", "(I)V") => Self::Byte(class),
        (Class::Crc | Class::Crc32c | Class::Adler, "update", RANGE) => Self::Range(class),
        (Class::Crc | Class::Adler | Class::Checksum, "update", "([B)V") => Self::Array(class),
        (Class::Crc | Class::Adler | Class::Crc32c | Class::Checksum, "update", BUFFER) => Self::Buffer(class),
        (Class::Checksum, "update", "(I)V" | RANGE) => Self::Abstract,
        (Class::Checksum, "getValue", "()J") => Self::Abstract,
        (Class::Checksum, "reset", "()V") => Self::Abstract,
        (Class::CheckedInput, "<init>", "(Ljava/io/InputStream;Ljava/util/zip/Checksum;)V") => Self::Init(true),
        (Class::CheckedOutput, "<init>", "(Ljava/io/OutputStream;Ljava/util/zip/Checksum;)V") => Self::Init(false),
        (Class::CheckedInput | Class::CheckedOutput, "getChecksum", "()Ljava/util/zip/Checksum;") => Self::Get(class == Class::CheckedInput),
        (Class::CheckedInput, "read", "()I" | "([BII)I") => Self::Read(descriptor != "()I"),
        (Class::CheckedInput, "skip", "(J)J") => Self::Skip,
        (Class::CheckedOutput, "write", "(I)V" | RANGE) => Self::Write(descriptor == RANGE),
    }

    pub(super) fn since(self) -> u16 {
        if matches!(
            self,
            Self::Array(Class::Checksum) | Self::Buffer(Class::Checksum)
        ) {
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
            Self::Reset(kind) => code.extend([
                W::LocalGet(0),
                cast(class),
                W::I32Const(i32::from(kind == Class::Adler)),
                store(class),
            ]),
            Self::Byte(kind) => {
                code.extend([W::LocalGet(0), cast(class)]);
                field(class, 0, 0, code);
                if kind == Class::Adler {
                    // A' = (A + byte) mod 65521, B' = (B + A') mod 65521.
                    code.extend([
                        W::I32Const(65535),
                        W::I32And,
                        W::LocalGet(1),
                        W::I32Const(255),
                        W::I32And,
                        W::I32Add,
                        W::I32Const(65521),
                        W::I32RemU,
                        W::LocalTee(2),
                    ]);
                    field(class, 0, 0, code);
                    code.extend([
                        W::I32Const(16),
                        W::I32ShrU,
                        W::LocalGet(2),
                        W::I32Add,
                        W::I32Const(65521),
                        W::I32RemU,
                        W::I32Const(16),
                        W::I32Shl,
                        W::I32Or,
                    ]);
                } else {
                    update_byte(
                        1,
                        2,
                        if kind == Class::Crc32c {
                            0x82f6_3b78
                        } else {
                            0xedb8_8320
                        },
                        code,
                    );
                }
                code.push(store(class));
                return Ok(vec![ValType::I32]);
            }
            Self::Range(kind) => {
                range(array, Builtin::ArrayIndexOutOfBoundsException, linker, code);
                code.extend([W::LocalGet(0), cast(class)]);
                field(class, 0, 0, code);
                code.extend([W::LocalGet(1), cast(array), W::LocalGet(2), W::LocalGet(3)]);
                code.extend([W::Call(linker.import(algorithm(kind))), store(class)]);
            }
            Self::Array(kind) => {
                nonnull(1, linker, code);
                let source = Builtin::ZipReader(kind);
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
            Self::Buffer(kind) => return buffer(class, kind, array, linker, code),
            Self::Init(input) => {
                super::set(class, 0, 0, [W::LocalGet(1)], code);
                super::set(class, 0, checksum_slot(input), [W::LocalGet(2)], code);
            }
            Self::Get(input) => field(class, checksum_slot(input), 0, code),
            Self::Read(bulk) | Self::Write(bulk) => {
                return checked_io(class, matches!(self, Self::Read(_)), bulk, linker, code);
            }
            Self::Skip => unreachable!("emitted by generic_skip"),
        }
        Ok(vec![])
    }
}

fn update_byte(byte: u32, index: u32, polynomial: u32, code: &mut Vec<W<'static>>) {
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
            remainder = (remainder >> 1) ^ (polynomial & 0_u32.wrapping_sub(remainder & 1));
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
    class: u32,
    kind: Class,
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
    let update = virtual_call(CHECKSUM, "update", RANGE, linker)?;
    nonnull(1, linker, code);
    buffer.remaining(1, code);
    code.extend([
        W::LocalTee(2),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Nio(nio::Class::ByteBuffer),
            "hasArray",
            "()Z",
            linker,
        )?),
        W::If(BlockType::Empty),
    ]);
    begin_update(class, kind, code);
    buffer.positioned_contents(1, code);
    code.push(W::LocalGet(2));
    end_update(class, kind, update, linker, code);
    buffer.set(1, nio::POSITION, code, |code| {
        buffer.get(1, nio::LIMIT, code)
    });
    code.extend([W::Return, W::End]);
    let chunk = if kind == Class::Checksum { 4096 } else { 16384 };
    code.extend([
        W::LocalGet(2),
        W::I32Const(chunk),
        W::LocalGet(2),
        W::I32Const(chunk),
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
    ]);
    begin_update(class, kind, code);
    code.extend([W::LocalGet(3), cast(array), W::I32Const(0), W::LocalGet(4)]);
    end_update(class, kind, update, linker, code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(4),
        W::I32Sub,
        W::LocalTee(2),
        W::BrIf(0),
        W::End,
    ]);
    Ok(vec![ValType::I32, PAYLOAD, ValType::I32])
}

fn algorithm(kind: Class) -> Import {
    match kind {
        Class::Adler => Import::ZipAdler32,
        Class::Crc32c => Import::ZipCrc32c,
        Class::Crc => Import::ZipEntryCrc,
        _ => unreachable!(),
    }
}

// Checksum's default method dispatches to a user implementation. The concrete
// algorithms update their state directly, even when a subclass overrides update(byte[],int,int).
fn begin_update(class: u32, kind: Class, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(0));
    if kind != Class::Checksum {
        code.push(cast(class));
        field(class, 0, 0, code);
    }
}

fn end_update<R: Read + Seek>(
    class: u32,
    kind: Class,
    update: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if kind == Class::Checksum {
        code.push(W::Call(update));
    } else {
        code.extend([W::Call(linker.import(algorithm(kind))), store(class)]);
    }
}

fn checksum_slot(input: bool) -> u32 {
    if input {
        resource::filter::IN + 1
    } else {
        resource::output::FILTER_FIELDS.len() as u32
    }
}

fn checked_io<R: Read + Seek>(
    class: u32,
    input: bool,
    bulk: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (owner, name, descriptor) = if input {
        (
            Builtin::InputStream,
            "read",
            if bulk { "([BII)I" } else { "()I" },
        )
    } else {
        (
            Builtin::OutputStream,
            "write",
            if bulk { RANGE } else { "(I)V" },
        )
    };
    let result = if bulk { 4 } else { 1 };
    let temp = if input {
        result + 1
    } else if bulk {
        4
    } else {
        2
    };
    field(class, 0, 0, code);
    code.push(W::LocalSet(temp));
    nonnull(temp, linker, code);
    code.push(W::LocalGet(temp));
    let count = if bulk {
        3
    } else if input {
        0
    } else {
        1
    };
    code.extend((1..=count).map(W::LocalGet));
    code.push(W::Call(virtual_call(owner, name, descriptor, linker)?));
    if input {
        code.extend([
            W::LocalTee(result),
            W::I32Const(-1),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
    }
    // Commit only after a successful write, or for the actual bytes read.
    field(class, checksum_slot(input), 0, code);
    code.push(W::LocalSet(temp));
    nonnull(temp, linker, code);
    code.push(W::LocalGet(temp));
    if bulk {
        code.extend([W::LocalGet(1), W::LocalGet(2)]);
    }
    code.push(W::LocalGet(if input {
        result
    } else if bulk {
        3
    } else {
        1
    }));
    code.push(W::Call(virtual_call(
        CHECKSUM,
        "update",
        if bulk { RANGE } else { "(I)V" },
        linker,
    )?));
    if input {
        code.extend([W::End, W::LocalGet(result)]);
        Ok(vec![ValType::I32, PAYLOAD])
    } else {
        Ok(vec![PAYLOAD])
    }
}
