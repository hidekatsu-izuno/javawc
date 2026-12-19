//! FileChannel.map and its three standard mapping modes.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::{
    archive_runtime::{Import, filesystem::mapping as abi},
    bytecode::{
        Body,
        documents::{field, throw, virtual_call},
        exceptions::{Builtin, PAYLOAD},
        foreign,
        instant::static_call,
        link::Linker,
        nio,
    },
};

use super::{
    Class, Kind, builtin, check_file_interrupted, check_mode, check_open, handle, nonnegative,
    output, status,
};

const MAP: &str = "(Ljava/nio/channels/FileChannel$MapMode;JJ)Ljava/nio/MappedByteBuffer;";
const MAP_SEGMENT: &str = "(Ljava/nio/channels/FileChannel$MapMode;JJLjava/lang/foreign/Arena;)Ljava/lang/foreign/MemorySegment;";
const ORDINAL: u32 = 1;
pub(in crate::wasm::bytecode) const MODES: &[&str] = &["READ_ONLY", "READ_WRITE", "PRIVATE"];
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Map,
    SegmentFallback,
    MapSegment,
    Name,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(Kind::File), "map", MAP) => Self::Abstract,
        (Class::Channel(Kind::WasiFile), "map", MAP) => Self::Map,
        (Class::Channel(Kind::File), "map", MAP_SEGMENT) => Self::SegmentFallback,
        (Class::Channel(Kind::WasiFile), "map", MAP_SEGMENT) => Self::MapSegment,
        (Class::Channel(Kind::MapMode), "toString", "()Ljava/lang/String;") => Self::Name,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Name => {
                let mode = linker.classes.load_builtin(builtin(Kind::MapMode));
                field(mode, 0, 0, &mut code);
                Vec::new()
            }
            Self::Map => map(linker, &mut code)?,
            Self::SegmentFallback => {
                // Custom providers need not implement the Java 22 overload.
                throw(Builtin::UnsupportedOperationException, linker, &mut code);
                Vec::new()
            }
            Self::MapSegment => {
                map_segment(linker, &mut code)?;
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn map_segment<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    // The arena overload checks the caller's scope and negative ranges even
    // on a closed channel, before any operation that could extend the file.
    for (local, message) in [(1, "Mode is null"), (4, "Arena is null")] {
        code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
        output::throw_message(Builtin::NullPointerException, message, linker, code);
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(4),
        W::Call(virtual_call(
            Builtin::Foreign(foreign::Class::Arena),
            "scope",
            "()Ljava/lang/foreign/MemorySegment$Scope;",
            linker,
        )?),
        W::Call(foreign::scope_check_function(linker)?),
    ]);
    nonnegative(
        2,
        Some("Requested bytes offset must be >= 0."),
        linker,
        code,
    );
    nonnegative(3, Some("Requested bytes size must be >= 0."), linker, code);

    // Reuse the mapped buffer's region and page-relative offset. The buffer
    // implementation also enforces the current signed 32-bit storage limit.
    let heap = Builtin::Foreign(foreign::Class::Heap);
    let caller = linker.classes.load_builtin(heap);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(builtin(Kind::File), "map", MAP, linker)?),
        W::LocalGet(4),
        W::Call(static_call(
            caller,
            heap,
            "mappedSegment",
            "(Ljava/nio/MappedByteBuffer;Ljava/lang/foreign/Arena;)Ljava/lang/foreign/MemorySegment;",
            linker,
        )?),
    ]);
    Ok(())
}

fn map<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<Vec<ValType>> {
    const MODE: u32 = 4;
    const REGION: u32 = 5;
    const OFFSET: u32 = 6;
    const ERROR: u32 = 7;
    let early_null = linker.classes.target_release() >= 17;
    if !early_null {
        check_open(linker, code);
    }
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    output::throw_message(Builtin::NullPointerException, "Mode is null", linker, code);
    code.push(W::End);
    if early_null {
        check_open(linker, code);
    }
    nonnegative(2, Some("Negative position"), linker, code);
    nonnegative(3, Some("Negative size"), linker, code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(3),
        W::I64Add,
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
    ]);
    output::throw_message(
        Builtin::IllegalArgumentException,
        "Position + size overflow",
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(3),
        W::I64Const(i64::from(i32::MAX)),
        W::I64GtS,
        W::If(BlockType::Empty),
    ]);
    output::throw_message(
        Builtin::IllegalArgumentException,
        "Size exceeds Integer.MAX_VALUE",
        linker,
        code,
    );
    code.push(W::End);

    let mode = linker.classes.load_builtin(builtin(Kind::MapMode));
    field(mode, ORDINAL, 1, code);
    code.push(W::LocalSet(MODE));
    check_mode(true, linker, code);
    code.extend([
        W::LocalGet(MODE),
        W::I32Const(abi::READ_ONLY),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    check_mode(false, linker, code);
    code.push(W::End);
    check_file_interrupted(linker, code)?;

    handle(linker, code);
    code.extend([
        W::LocalGet(MODE),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(linker.import(Import::NioChannelMap)),
        W::LocalSet(ERROR),
        W::LocalSet(OFFSET),
        W::LocalSet(REGION),
        W::LocalGet(ERROR),
        W::If(BlockType::Empty),
        W::LocalGet(ERROR),
        W::I32Const(abi::CANNOT_EXTEND),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    output::throw_message(
        Builtin::IOException,
        "Channel not open for writing - cannot extend file to required size",
        linker,
        code,
    );
    code.push(W::End);
    status(ERROR, linker, code);
    code.push(W::End);
    nio::mapping::construct(MODE, 3, OFFSET, REGION, linker, code);
    crate::wasm::bytecode::language::management::buffer_pool::allocated(true, 3, linker, code);
    Ok(vec![
        ValType::I32,
        nio::mapping::EXTERN,
        ValType::I32,
        ValType::I32,
    ])
}
