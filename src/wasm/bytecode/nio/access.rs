//! Bounds-checked transfers over NIO buffer storage.

use std::io::{Read, Seek};

use wasm_encoder::{BlockType, Instruction as W, ValType};

use super::{
    CAPACITY, Class, LIMIT, Layout, MARK, OFFSET, POSITION, array_length, cast,
    char_buffer::Helper, check_range, mapping, nonnull, reject,
};
use crate::wasm::bytecode::{exceptions::Builtin, link::Linker};

const BYTE_BUFFER: &str = "()Ljava/nio/ByteBuffer;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Element {
        write: bool,
        indexed: bool,
    },
    Array {
        write: bool,
        indexed: bool,
        range: bool,
    },
    Buffer {
        indexed: bool,
    },
    Compact,
}

use Class::{ByteBuffer, CharBuffer};

impl Operation {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => (Self, u16);
        (ByteBuffer, "get", "()B" | "(I)B") => (Self::Element { write: false, indexed: descriptor == "(I)B" }, 8),
        (ByteBuffer, "put", "(B)Ljava/nio/ByteBuffer;" | "(IB)Ljava/nio/ByteBuffer;") =>
            (Self::Element { write: true, indexed: descriptor.starts_with("(I") }, 8),
        (ByteBuffer, "get" | "put", "([B)Ljava/nio/ByteBuffer;" | "([BII)Ljava/nio/ByteBuffer;") =>
            (Self::Array { write: name == "put", indexed: false, range: descriptor.starts_with("([BII") }, 8),
        (ByteBuffer, "get" | "put", "(I[B)Ljava/nio/ByteBuffer;" | "(I[BII)Ljava/nio/ByteBuffer;") =>
            (Self::Array { write: name == "put", indexed: true, range: descriptor.starts_with("(I[BII") }, 13),
        (ByteBuffer, "put", "(Ljava/nio/ByteBuffer;)Ljava/nio/ByteBuffer;") => (Self::Buffer { indexed: false }, 8),
        (ByteBuffer, "put", "(ILjava/nio/ByteBuffer;II)Ljava/nio/ByteBuffer;") => (Self::Buffer { indexed: true }, 16),
        (ByteBuffer, "compact", BYTE_BUFFER) => (Self::Compact, 8),
        (CharBuffer, "get", "()C" | "(I)C") => (Self::Element { write: false, indexed: descriptor == "(I)C" }, 8),
        (CharBuffer, "put", "(C)Ljava/nio/CharBuffer;" | "(IC)Ljava/nio/CharBuffer;") =>
            (Self::Element { write: true, indexed: descriptor.starts_with("(I") }, 8),
        (CharBuffer, "get" | "put", "([C)Ljava/nio/CharBuffer;" | "([CII)Ljava/nio/CharBuffer;") =>
            (Self::Array { write: name == "put", indexed: false, range: descriptor.starts_with("([CII") }, 8),
        (CharBuffer, "get" | "put", "(I[C)Ljava/nio/CharBuffer;" | "(I[CII)Ljava/nio/CharBuffer;") =>
            (Self::Array { write: name == "put", indexed: true, range: descriptor.starts_with("(I[CII") }, 13),
        (CharBuffer, "put", "(Ljava/nio/CharBuffer;)Ljava/nio/CharBuffer;") => (Self::Buffer { indexed: false }, 8),
        (CharBuffer, "put", "(ILjava/nio/CharBuffer;II)Ljava/nio/CharBuffer;") => (Self::Buffer { indexed: true }, 16),
        (CharBuffer, "compact", "()Ljava/nio/CharBuffer;") => (Self::Compact, 8),
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        layout: Layout,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> anyhow::Result<Vec<ValType>> {
        use super::integral_buffer::{self, Kind};
        if layout.character {
            match self {
                Self::Element {
                    write: true,
                    indexed,
                } => {
                    return integral_buffer::element(
                        Kind::Char,
                        layout,
                        true,
                        indexed,
                        linker,
                        code,
                    );
                }
                Self::Array {
                    write: true,
                    indexed,
                    range,
                } => {
                    return integral_buffer::array(
                        Kind::Char,
                        layout,
                        true,
                        indexed,
                        range,
                        linker,
                        code,
                    );
                }
                Self::Compact => return integral_buffer::compact(Kind::Char, layout, linker, code),
                _ => {}
            }
        }
        Ok(match self {
            Self::Element { write, indexed } => element(layout, write, indexed, linker, code),
            Self::Array {
                write,
                indexed,
                range,
            } => array(layout, write, indexed, range, linker, code),
            Self::Buffer { indexed } => buffer(layout, indexed, linker, code),
            Self::Compact => compact(layout, linker, code),
        })
    }
}

fn element<R: Read + Seek>(
    layout: Layout,
    write: bool,
    indexed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    if write {
        layout.require_writable(0, linker, code);
    }
    if indexed {
        code.push(W::LocalGet(1));
        layout.get(0, LIMIT, code);
        code.push(W::I32GeU);
        reject(Builtin::IndexOutOfBoundsException, linker, code);
    } else {
        layout.remaining(0, code);
        code.push(W::I32Eqz);
        reject(
            if write {
                Builtin::BufferOverflowException
            } else {
                Builtin::BufferUnderflowException
            },
            linker,
            code,
        );
    }
    if !write && layout.character {
        code.push(W::LocalGet(0));
        if indexed {
            code.push(W::LocalGet(1));
        } else {
            layout.get(0, POSITION, code);
            advance(layout, 0, W::I32Const(1), code);
        }
        code.push(W::Call(linker.char_buffer_helper(Helper::Read)));
        return Vec::new();
    }
    let address = |code: &mut Vec<W<'static>>| {
        if indexed {
            layout.address(0, 1, code);
        } else {
            layout.position_address(0, code);
        }
    };
    if !layout.character {
        mapping::test(layout, 0, code);
        code.push(W::If(if write {
            BlockType::Empty
        } else {
            BlockType::Result(ValType::I32)
        }));
        let value = if write {
            vec![W::LocalGet(if indexed { 2 } else { 1 }), W::I64ExtendI32U]
        } else {
            vec![W::I64Const(0)]
        };
        mapping::bits(
            layout,
            0,
            address,
            1,
            W::I32Const(1),
            value,
            write,
            linker,
            code,
        );
        if !write {
            code.extend([W::I32WrapI64, W::I32Extend8S]);
        }
        code.push(W::Else);
    }
    layout.array_contents(0, code);
    address(code);
    if write {
        code.extend([
            W::LocalGet(if indexed { 2 } else { 1 }),
            W::ArraySet(layout.array),
        ]);
    } else {
        code.push(W::ArrayGetS(layout.array));
    }
    if !layout.character {
        code.push(W::End);
    }
    if !indexed {
        advance(layout, 0, W::I32Const(1), code);
    }
    if write {
        code.push(W::LocalGet(0));
    }
    Vec::new()
}

fn array<R: Read + Seek>(
    layout: Layout,
    write: bool,
    indexed: bool,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let array = if indexed { 2 } else { 1 };
    let length = if range { array + 3 } else { array + 1 };
    let count = if range { array + 2 } else { length };
    let offset = if range {
        W::LocalGet(array + 1)
    } else {
        W::I32Const(0)
    };
    if write {
        layout.require_writable(0, linker, code);
    }
    array_length(array, length, layout, linker, code);
    if range {
        check_range(array + 1, count, length, linker, code);
    }
    if indexed {
        layout.get(0, LIMIT, code);
        code.push(W::LocalSet(length + 1));
        check_range(1, count, length + 1, linker, code);
    } else {
        code.push(W::LocalGet(count));
        layout.remaining(0, code);
        code.push(W::I32GtU);
        reject(
            if write {
                Builtin::BufferOverflowException
            } else {
                Builtin::BufferUnderflowException
            },
            linker,
            code,
        );
    }
    if !layout.character {
        mapping::test(layout, 0, code);
        code.push(W::If(BlockType::Empty));
        let buffer = mapping::Operand::Buffer(0, indexed.then_some(1));
        let bytes = mapping::Operand::Array(array, offset.clone());
        let (source, target) = if write {
            (bytes, buffer)
        } else {
            (buffer, bytes)
        };
        mapping::copy(layout, source, target, count, linker, code);
        code.push(W::Else);
    }
    let buffer_operand = |code: &mut Vec<W<'static>>| {
        layout.array_contents(0, code);
        if indexed {
            layout.address(0, 1, code)
        } else {
            layout.position_address(0, code)
        }
    };
    let array_operand = |code: &mut Vec<W<'static>>| {
        code.extend([W::LocalGet(array), cast(layout.array), offset]);
    };
    if write {
        buffer_operand(code);
        array_operand(code);
        code.extend([W::LocalGet(count), layout.copy()]);
    } else {
        array_operand(code);
        copy_from_buffer(layout, 0, indexed.then_some(1), count, linker, code);
    }
    if !layout.character {
        code.push(W::End);
    }
    if !indexed {
        advance(layout, 0, W::LocalGet(count), code);
    }
    code.push(W::LocalGet(0));
    vec![ValType::I32; if indexed { 2 } else { 1 }]
}

fn buffer<R: Read + Seek>(
    layout: Layout,
    indexed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    layout.require_writable(0, linker, code);
    if indexed {
        nonnull(2, linker, code);
        layout.get(2, LIMIT, code);
        code.push(W::LocalSet(5));
        check_range(3, 4, 5, linker, code);
        layout.get(0, LIMIT, code);
        code.push(W::LocalSet(5));
        check_range(1, 4, 5, linker, code);
        transfer(layout, 2, Some(3), Some(1), 4, linker, code);
    } else {
        code.extend([W::LocalGet(0), W::LocalGet(1), W::RefEq]);
        reject(Builtin::IllegalArgumentException, linker, code);
        nonnull(1, linker, code);
        layout.remaining(1, code);
        code.push(W::LocalTee(2));
        layout.remaining(0, code);
        code.push(W::I32GtU);
        reject(Builtin::BufferOverflowException, linker, code);
        transfer(layout, 1, None, None, 2, linker, code);
        advance(layout, 0, W::LocalGet(2), code);
        advance(layout, 1, W::LocalGet(2), code);
    }
    code.push(W::LocalGet(0));
    vec![ValType::I32]
}

fn transfer<R: Read + Seek>(
    layout: Layout,
    source: u32,
    source_index: Option<u32>,
    target_index: Option<u32>,
    count: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if layout.character {
        for (buffer, index) in [(0, target_index), (source, source_index)] {
            code.push(W::LocalGet(buffer));
            if let Some(index) = index {
                code.push(W::LocalGet(index));
            } else {
                layout.get(buffer, POSITION, code);
            }
        }
        code.extend([
            W::LocalGet(count),
            W::Call(linker.char_buffer_helper(Helper::Transfer)),
        ]);
        return;
    }
    {
        mapping::test(layout, 0, code);
        mapping::test(layout, source, code);
        code.extend([W::I32Or, W::If(BlockType::Empty)]);
        mapping::copy(
            layout,
            mapping::Operand::Buffer(source, source_index),
            mapping::Operand::Buffer(0, target_index),
            count,
            linker,
            code,
        );
        code.push(W::Else);
    }
    layout.array_contents(0, code);
    if let Some(index) = target_index {
        layout.address(0, index, code);
    } else {
        layout.position_address(0, code);
    }
    copy_from_buffer(layout, source, source_index, count, linker, code);
    code.push(W::End);
}

fn copy_from_buffer<R: Read + Seek>(
    layout: Layout,
    source: u32,
    index: Option<u32>,
    count: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if layout.character {
        code.push(W::LocalGet(source));
        if let Some(index) = index {
            code.push(W::LocalGet(index));
        } else {
            layout.get(source, POSITION, code);
        }
        code.extend([
            W::LocalGet(count),
            W::Call(linker.char_buffer_helper(Helper::Copy)),
        ]);
    } else {
        layout.array_contents(source, code);
        if let Some(index) = index {
            layout.address(source, index, code);
        } else {
            layout.position_address(source, code);
        }
        code.extend([W::LocalGet(count), layout.copy()]);
    }
}

fn compact<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    layout.require_writable(0, linker, code);
    layout.remaining(0, code);
    code.push(W::LocalSet(1));
    if !layout.character {
        mapping::test(layout, 0, code);
        code.push(W::If(BlockType::Empty));
        mapping::copy(
            layout,
            mapping::Operand::Buffer(0, None),
            mapping::Operand::Start,
            1,
            linker,
            code,
        );
        code.push(W::Else);
    }
    layout.array_contents(0, code);
    layout.get(0, OFFSET, code);
    layout.array_contents(0, code);
    layout.position_address(0, code);
    code.extend([W::LocalGet(1), layout.copy()]);
    if !layout.character {
        code.push(W::End);
    }
    layout.set(0, POSITION, code, |code| code.push(W::LocalGet(1)));
    layout.set(0, LIMIT, code, |code| layout.get(0, CAPACITY, code));
    layout.set(0, MARK, code, |code| code.push(W::I32Const(-1)));
    code.push(W::LocalGet(0));
    vec![ValType::I32]
}

pub(super) fn advance(layout: Layout, object: u32, count: W<'static>, code: &mut Vec<W<'static>>) {
    layout.set(object, POSITION, code, |code| {
        layout.get(object, POSITION, code);
        code.extend([count, W::I32Add]);
    });
}
