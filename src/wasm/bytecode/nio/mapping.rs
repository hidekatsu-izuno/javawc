//! Mapped byte-buffer storage and operations on its file-backed range.

use std::io::{Read, Seek};

use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::wasm::{
    archive_runtime::{Import, filesystem::mapping as abi},
    bytecode::{
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
    },
};

use super::{CAPACITY, CONTENT, Class, DIRECT, Layout, OFFSET, READ_ONLY, cast, check_range};

pub(in crate::wasm::bytecode) const EXTERN: ValType = ValType::Ref(RefType::EXTERNREF);
// The same file handle can also back a plain native segment obtained
// through a typed buffer. Only the original mapping exposes file controls.
pub(in crate::wasm::bytecode) const HAS_CONTROLS: u32 = 2;
pub(super) const STORAGE_FIELDS: &[ValType] = &[EXTERN, ValType::I32, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    IsLoaded,
    Load,
    Force(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::MappedByteBuffer, "isLoaded", "()Z") => Self::IsLoaded,
        (Class::MappedByteBuffer, "load", "()Ljava/nio/MappedByteBuffer;") => Self::Load,
        (Class::MappedByteBuffer, "force", "()Ljava/nio/MappedByteBuffer;" | "(II)Ljava/nio/MappedByteBuffer;") =>
            Self::Force(descriptor.starts_with("(II")),
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Force(true) => 13,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        layout: Layout,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        test(layout, 0, code);
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        finish(self, code);
        code.push(W::Return);
        code.push(W::End);

        let indexed = matches!(self, Self::Force(true));
        let scratch = if indexed { 3 } else { 1 };
        // Empty mappings have no file descriptor. force also skips
        // zero-capacity slices, including the indexed bounds check.
        layout.get(0, CONTENT, code);
        code.extend([
            cast(layout.mapped_type),
            W::StructGet {
                struct_type_index: layout.mapped_type,
                field_index: 1,
            },
            W::I32Eqz,
        ]);
        layout.get(0, CONTENT, code);
        code.extend([
            cast(layout.mapped_type),
            W::StructGet {
                struct_type_index: layout.mapped_type,
                field_index: HAS_CONTROLS,
            },
            W::I32Eqz,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        finish(self, code);
        code.extend([W::Return, W::End]);
        if matches!(self, Self::Force(_)) {
            layout.get(0, CAPACITY, code);
            code.push(W::LocalTee(scratch));
            code.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::Return,
                W::End,
            ]);
            if indexed {
                check_range(1, 2, scratch, linker, code);
            }
        }
        handle(layout, 0, code);
        code.push(W::I32Const(match self {
            Self::IsLoaded => abi::IS_LOADED,
            Self::Load => abi::LOAD,
            Self::Force(_) => abi::FORCE,
        }));
        if indexed {
            layout.address(0, 1, code);
            code.push(W::LocalGet(2));
        } else {
            layout.get(0, OFFSET, code);
            layout.get(0, CAPACITY, code);
        }
        code.extend([
            W::Call(linker.import(Import::NioMappedControl)),
            W::LocalTee(scratch),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        inaccessible(linker, code);
        code.push(W::End);
        if matches!(self, Self::IsLoaded) {
            code.push(W::LocalGet(scratch));
        } else {
            finish(self, code);
        }
        vec![ValType::I32]
    }
}

fn finish(method: Method, code: &mut Vec<W<'static>>) {
    code.push(if matches!(method, Method::IsLoaded) {
        W::I32Const(1)
    } else {
        W::LocalGet(0)
    });
}

pub(in crate::wasm::bytecode) fn construct<R: Read + Seek>(
    mode: u32,
    size: u32,
    offset: u32,
    backing: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let storage = linker.builtin_instance(Builtin::Nio(Class::MappedStorage));
    code.extend([
        W::LocalGet(mode),
        W::I32Const(abi::READ_ONLY),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    for read_only in [true, false] {
        let class = linker.builtin_instance(Builtin::Nio(if read_only {
            Class::DirectByteBufferR
        } else {
            Class::DirectByteBuffer
        }));
        code.extend([
            W::I32Const(-1),
            W::I32Const(0),
            W::LocalGet(size),
            W::I32WrapI64,
            W::LocalGet(size),
            W::I32WrapI64,
            W::LocalGet(backing),
            W::RefAsNonNull,
            W::LocalGet(offset),
            W::LocalGet(size),
            W::I32WrapI64,
            W::I32Add,
            W::I32Const(1),
            W::StructNew(storage),
            W::LocalGet(offset),
            W::I32Const(if read_only {
                DIRECT | READ_ONLY
            } else {
                DIRECT
            }),
            W::RefNull(crate::wasm::bytecode::link::NULL_REF),
            W::I64Const(0),
            W::StructNew(class),
            if read_only { W::Else } else { W::End },
        ]);
    }
}

pub(in crate::wasm::bytecode) fn test(layout: Layout, object: u32, code: &mut Vec<W<'static>>) {
    if layout.character || layout.integral.is_some() {
        layout.backing(object, code);
    } else {
        layout.view_backing(object, code);
    }
    code.push(W::RefTestNonNull(HeapType::Concrete(layout.mapped_type)));
}

fn handle(layout: Layout, object: u32, code: &mut Vec<W<'static>>) {
    // Check the direct buffer's arena at the point of actual access.
    layout.backing(object, code);
    code.extend([
        cast(layout.mapped_type),
        W::StructGet {
            struct_type_index: layout.mapped_type,
            field_index: 0,
        },
        W::RefAsNonNull,
    ]);
}

pub(in crate::wasm::bytecode) fn bits<R: Read + Seek>(
    layout: Layout,
    object: u32,
    address: impl FnOnce(&mut Vec<W<'static>>),
    width: i32,
    little: W<'static>,
    value: impl IntoIterator<Item = W<'static>>,
    write: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    handle(layout, object, code);
    address(code);
    code.extend([W::I32Const(width), little, W::I32Const(i32::from(write))]);
    code.extend(value);
    code.push(W::Call(linker.import(Import::NioMappedBits)));
    reject_status(linker, code);
    if write {
        code.push(W::Drop);
    }
}

pub(super) enum Operand {
    Buffer(u32, Option<u32>),
    Start,
    Array(u32, W<'static>),
}

impl Operand {
    fn emit(self, layout: Layout, code: &mut Vec<W<'static>>) {
        match self {
            Self::Buffer(object, index) => {
                layout.backing(object, code);
                if let Some(index) = index {
                    layout.address(object, index, code);
                } else {
                    layout.position_address(object, code);
                }
            }
            Self::Start => {
                layout.backing(0, code);
                layout.get(0, OFFSET, code);
            }
            Self::Array(object, offset) => code.extend([W::LocalGet(object), offset]),
        }
    }
}

pub(super) fn copy<R: Read + Seek>(
    layout: Layout,
    source: Operand,
    target: Operand,
    length: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    source.emit(layout, code);
    target.emit(layout, code);
    code.push(W::LocalGet(length));
    copy_bytes(linker, code);
}

// Source backing and byte offset, destination backing and byte offset, length.
pub(in crate::wasm::bytecode) fn copy_bytes<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::Call(linker.import(Import::NioMappedCopy)));
    reject_status(linker, code);
}

pub(in crate::wasm::bytecode) fn reject_status<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    inaccessible(linker, code);
    code.push(W::End);
}

fn inaccessible<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let reason = linker
        .string_literal(
            &"mapped byte buffer is inaccessible"
                .encode_utf16()
                .collect::<Vec<_>>(),
        )
        .1;
    exceptions::throw_new_with_message(
        linker.exception(Builtin::InternalError),
        W::Call(reason),
        code,
    );
}
