//! Multibyte reads and writes in the buffer's selected byte order.

use std::io::{Read, Seek};

use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::bytecode::{exceptions::Builtin, link::Linker};

use super::{Class, LIMIT, LITTLE_ENDIAN, Layout, POSITION, cast, mapping, reject};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Kind {
    Char,
    Short,
    Int,
    Long,
    Float,
    Double,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Operation {
    kind: Kind,
    write: bool,
    indexed: bool,
}

use Class::ByteBuffer;

impl Operation {
    runtime_methods! {
        class, name, descriptor => Self;
        (ByteBuffer, "getChar", "()C" | "(I)C") => Self::read(Kind::Char, descriptor),
        (ByteBuffer, "getShort", "()S" | "(I)S") => Self::read(Kind::Short, descriptor),
        (ByteBuffer, "getInt", "()I" | "(I)I") => Self::read(Kind::Int, descriptor),
        (ByteBuffer, "getLong", "()J" | "(I)J") => Self::read(Kind::Long, descriptor),
        (ByteBuffer, "getFloat", "()F" | "(I)F") => Self::read(Kind::Float, descriptor),
        (ByteBuffer, "getDouble", "()D" | "(I)D") => Self::read(Kind::Double, descriptor),
        (ByteBuffer, "putChar", "(C)Ljava/nio/ByteBuffer;" | "(IC)Ljava/nio/ByteBuffer;") => Self::write(Kind::Char, descriptor),
        (ByteBuffer, "putShort", "(S)Ljava/nio/ByteBuffer;" | "(IS)Ljava/nio/ByteBuffer;") => Self::write(Kind::Short, descriptor),
        (ByteBuffer, "putInt", "(I)Ljava/nio/ByteBuffer;" | "(II)Ljava/nio/ByteBuffer;") => Self::write(Kind::Int, descriptor),
        (ByteBuffer, "putLong", "(J)Ljava/nio/ByteBuffer;" | "(IJ)Ljava/nio/ByteBuffer;") => Self::write(Kind::Long, descriptor),
        (ByteBuffer, "putFloat", "(F)Ljava/nio/ByteBuffer;" | "(IF)Ljava/nio/ByteBuffer;") => Self::write(Kind::Float, descriptor),
        (ByteBuffer, "putDouble", "(D)Ljava/nio/ByteBuffer;" | "(ID)Ljava/nio/ByteBuffer;") => Self::write(Kind::Double, descriptor),
    }

    pub(super) fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(ByteBuffer, name, descriptor)
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }

    fn read(kind: Kind, descriptor: &str) -> Self {
        Self {
            kind,
            write: false,
            indexed: descriptor.starts_with("(I"),
        }
    }

    fn write(kind: Kind, descriptor: &str) -> Self {
        Self {
            kind,
            write: true,
            indexed: descriptor.find(')') == Some(3),
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        layout: Layout,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        let width = self.kind.width();
        let base = 1 + u32::from(self.indexed) + u32::from(self.write);
        let array = base + 1;
        let little = base + 2;
        let bits = base + 3;
        let mut locals = vec![ValType::I32, super::PAYLOAD, ValType::I32];
        if self.write {
            layout.require_writable(0, linker, code);
        }
        if self.indexed {
            code.push(W::LocalGet(1));
            layout.get(0, LIMIT, code);
            code.push(W::I32GtU);
            code.push(W::I32Const(width));
            layout.get(0, LIMIT, code);
            code.extend([W::LocalGet(1), W::I32Sub, W::I32GtU, W::I32Or]);
            reject(Builtin::IndexOutOfBoundsException, linker, code);
            layout.address(0, 1, code);
        } else {
            layout.remaining(0, code);
            code.extend([W::I32Const(width), W::I32LtU]);
            reject(
                if self.write {
                    Builtin::BufferOverflowException
                } else {
                    Builtin::BufferUnderflowException
                },
                linker,
                code,
            );
            layout.position_address(0, code);
        }
        code.push(W::LocalSet(base));
        layout.flag(0, LITTLE_ENDIAN, code);
        code.push(W::LocalSet(little));

        if self.write {
            code.push(W::LocalGet(if self.indexed { 2 } else { 1 }));
            self.kind.to_bits(code);
            code.push(W::LocalSet(bits));
            locals.push(ValType::I64);
        }
        mapping::test(layout, 0, code);
        code.push(W::If(if self.write {
            BlockType::Empty
        } else {
            BlockType::Result(ValType::I64)
        }));
        mapping::bits(
            layout,
            0,
            |code| code.push(W::LocalGet(base)),
            width,
            W::LocalGet(little),
            [if self.write {
                W::LocalGet(bits)
            } else {
                W::I64Const(0)
            }],
            self.write,
            linker,
            code,
        );
        code.push(W::Else);
        layout.array_contents(0, code);
        code.push(W::LocalSet(array));
        packed_access(
            layout.array,
            array,
            base,
            little,
            self.write.then_some(bits),
            width,
            code,
        );
        code.push(W::End);
        if !self.indexed {
            layout.set(0, POSITION, code, |code| {
                layout.get(0, POSITION, code);
                code.extend([W::I32Const(width), W::I32Add]);
            });
        }
        if self.write {
            code.push(W::LocalGet(0));
        } else {
            self.kind.from_bits(code);
        }
        locals
    }
}

/// Read packed bytes as low-to-high significance or write the supplied bits.
pub(in crate::wasm::bytecode) fn packed_access(
    array_type: u32,
    array: u32,
    base: u32,
    little: u32,
    write_bits: Option<u32>,
    width: i32,
    code: &mut Vec<W<'static>>,
) {
    if write_bits.is_none() {
        code.push(W::I64Const(0));
    }
    for index in 0..width {
        code.extend([
            W::LocalGet(array),
            cast(array_type),
            W::LocalGet(base),
            W::I32Const(index),
            W::I32Const(width - 1 - index),
            W::LocalGet(little),
            W::Select,
            W::I32Add,
        ]);
        let shift = W::I64Const(i64::from(index * 8));
        if let Some(bits) = write_bits {
            code.extend([
                W::LocalGet(bits),
                shift,
                W::I64ShrU,
                W::I32WrapI64,
                W::ArraySet(array_type),
            ]);
        } else {
            code.extend([
                W::ArrayGetU(array_type),
                W::I64ExtendI32U,
                shift,
                W::I64Shl,
                W::I64Or,
            ]);
        }
    }
}

impl Kind {
    pub(in crate::wasm::bytecode) fn width(self) -> i32 {
        match self {
            Self::Char | Self::Short => 2,
            Self::Int | Self::Float => 4,
            Self::Long | Self::Double => 8,
        }
    }

    pub(in crate::wasm::bytecode) fn to_bits(self, code: &mut Vec<W<'static>>) {
        match self {
            Self::Char | Self::Short | Self::Int => code.push(W::I64ExtendI32U),
            Self::Float => code.extend([W::I32ReinterpretF32, W::I64ExtendI32U]),
            Self::Double => code.push(W::I64ReinterpretF64),
            Self::Long => {}
        }
    }

    pub(in crate::wasm::bytecode) fn from_bits(self, code: &mut Vec<W<'static>>) {
        match self {
            Self::Char | Self::Int => code.push(W::I32WrapI64),
            Self::Short => code.extend([W::I32WrapI64, W::I32Extend16S]),
            Self::Float => code.extend([W::I32WrapI64, W::F32ReinterpretI32]),
            Self::Double => code.push(W::F64ReinterpretI64),
            Self::Long => {}
        }
    }
}
