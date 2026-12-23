//! Shared raw byte I/O and channel ownership for java.io file streams.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::{
    archive_runtime::{Import, filesystem::channel as abi},
    bytecode::{
        documents::{field, nonnull, throw, virtual_call},
        exceptions::{Builtin, PAYLOAD},
        link::Linker,
    },
};

use super::{Class, cast, channel, descriptor, output, system::EXTERN};

pub(super) const CHANNEL: u32 = 0;
pub(super) const DESCRIPTOR: u32 = 1;
pub(super) const RAW_BYTE: u32 = 2;
const CLOSED: u32 = 3;
const EXPOSED: u32 = 4;
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32];
const NATIVE: Builtin = Builtin::NioPath(Class::Channel(channel::Kind::WasiFile));

pub(super) fn set(
    class: u32,
    index: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(value);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: index,
    });
}

pub(super) fn from_descriptor<R: Read + Seek>(
    class: u32,
    mode: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SOURCE: u32 = 2;
    const LIST: u32 = 3;
    nonnull(1, linker, code);
    let fd = linker.classes.load_builtin(descriptor::KIND);
    let channel = linker.builtin_instance(NATIVE);
    field(fd, descriptor::CHANNEL, 1, code);
    code.push(W::LocalSet(SOURCE));
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::I32Const(0),
        W::I32Const(mode),
        W::LocalGet(SOURCE),
        W::RefIsNull,
        W::If(BlockType::Result(EXTERN)),
        W::Call(linker.import(Import::NioChannelEmpty)),
        W::Else,
    ]);
    field(channel, channel::HANDLE, SOURCE, code);
    code.extend([
        W::End,
        W::LocalGet(0),
        W::StructNew(channel),
        W::StructSet {
            struct_type_index: class,
            field_index: CHANNEL,
        },
    ]);
    set(class, DESCRIPTOR, [W::LocalGet(1)], code);
    scratch_byte(class, linker, code)?;
    descriptor::attach(1, LIST, linker, code)?;
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn scratch_byte<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let bytes = linker.classes.load("[B")?;
    set(
        class,
        RAW_BYTE,
        [W::I32Const(1), W::ArrayNewDefault(bytes)],
        code,
    );
    Ok(())
}

pub(super) fn get_channel<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, EXPOSED, 0, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    set(class, EXPOSED, [W::I32Const(1)], code);
    if linker.classes.target_release() > 8 {
        field(class, CLOSED, 0, code);
        code.push(W::If(BlockType::Empty));
        field(class, CHANNEL, 0, code);
        code.extend([W::Call(channel_close(linker)?), W::End]);
    }
    code.push(W::End);
    field(class, CHANNEL, 0, code);
    Ok(Vec::new())
}

fn channel_close<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(
        Builtin::NioPath(Class::Channel(channel::Kind::File)),
        "close",
        "()V",
        linker,
    )
}

pub(super) fn close<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, CLOSED, 0, code);
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    set(class, CLOSED, [W::I32Const(1)], code);
    field(class, EXPOSED, 0, code);
    code.push(W::If(BlockType::Empty));
    field(class, CHANNEL, 0, code);
    code.extend([W::Call(channel_close(linker)?), W::End]);
    field(class, DESCRIPTOR, 0, code);
    code.push(W::LocalSet(1));
    let mut locals = vec![PAYLOAD];
    locals.extend(descriptor::close_all(1, 2, linker, code)?);
    Ok(locals)
}

fn native_handle<R: Read + Seek>(
    class: u32,
    index: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let native = linker.classes.load_builtin(NATIVE);
    field(class, index, 0, code);
    code.extend([
        cast(native),
        W::StructGet {
            struct_type_index: native,
            field_index: channel::HANDLE,
        },
        W::RefAsNonNull,
    ]);
}

pub(super) fn host_state<R: Read + Seek>(
    class: u32,
    index: u32,
    operation: i32,
    argument: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    native_handle(class, index, linker, code);
    code.extend([
        W::I32Const(operation),
        argument,
        W::Call(linker.import(Import::NioChannelState)),
    ]);
}

pub(super) fn io_error<R: Read + Seek>(
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    output::throw_message(Builtin::IOException, message, linker, code);
}

fn native_transfer<R: Read + Seek>(
    read: bool,
    class: u32,
    array: impl FnOnce(&mut Vec<W<'static>>),
    offset_and_length: impl IntoIterator<Item = W<'static>>,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    native_handle(class, CHANNEL, linker, code);
    array(code);
    code.extend(offset_and_length);
    code.extend([
        W::I64Const(-1),
        W::I32Const(i32::from(read)),
        W::Call(linker.import(Import::NioChannelTransferBuffer)),
        W::LocalTee(result),
        W::I32Const(abi::CLOSED),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    io_error("Stream Closed", linker, code);
    code.extend([
        W::End,
        W::LocalGet(result),
        W::I32Const(abi::NOT_WRITABLE),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    io_error("Bad file descriptor", linker, code);
    code.extend([
        W::End,
        W::LocalGet(result),
        W::I32Const(abi::EOF),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    io_error("Input/output error", linker, code);
    code.push(W::End);
}

pub(super) fn read_single<R: Read + Seek>(
    class: u32,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let bytes = linker.classes.load("[B")?;
    native_transfer(
        true,
        class,
        |code| {
            field(class, RAW_BYTE, 0, code);
            code.push(cast(bytes));
        },
        [W::I32Const(0), W::I32Const(1)],
        result,
        linker,
        code,
    );
    code.extend([
        W::LocalGet(result),
        W::I32Const(abi::EOF),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(-1),
        W::Else,
    ]);
    field(class, RAW_BYTE, 0, code);
    code.extend([cast(bytes), W::I32Const(0), W::ArrayGetU(bytes), W::End]);
    Ok(())
}

pub(super) fn write_single<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = linker.classes.load("[B")?;
    field(class, RAW_BYTE, 0, code);
    code.extend([
        cast(bytes),
        W::I32Const(0),
        W::LocalGet(1),
        W::ArraySet(bytes),
    ]);
    native_transfer(
        false,
        class,
        |code| {
            field(class, RAW_BYTE, 0, code);
            code.push(cast(bytes));
        },
        [W::I32Const(0), W::I32Const(1)],
        2,
        linker,
        code,
    );
    Ok(vec![ValType::I32])
}

pub(super) fn array_transfer<R: Read + Seek>(
    class: u32,
    read: bool,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OFFSET: u32 = 2;
    const LENGTH: u32 = 3;
    const RESULT: u32 = 4;
    const WRITTEN: u32 = 5;
    let bytes = linker.classes.load("[B")?;
    nonnull(1, linker, code);
    if range {
        code.extend([
            W::LocalGet(OFFSET),
            W::I32Const(0),
            W::I32LtS,
            W::LocalGet(LENGTH),
            W::I32Const(0),
            W::I32LtS,
            W::I32Or,
            W::LocalGet(OFFSET),
            W::LocalGet(1),
            cast(bytes),
            W::ArrayLen,
            W::LocalGet(LENGTH),
            W::I32Sub,
            W::I32GtS,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IndexOutOfBoundsException, linker, code);
        code.push(W::End);
    } else {
        code.extend([
            W::LocalGet(1),
            cast(bytes),
            W::ArrayLen,
            W::LocalSet(LENGTH),
        ]);
    }
    code.extend([W::LocalGet(LENGTH), W::I32Eqz, W::If(BlockType::Empty)]);
    if read {
        code.push(W::I32Const(0));
    }
    code.extend([W::Return, W::End]);
    if !read {
        code.push(W::Loop(BlockType::Empty));
    }
    let offset = [W::LocalGet(OFFSET), W::LocalGet(WRITTEN), W::I32Add];
    let length = [W::LocalGet(LENGTH), W::LocalGet(WRITTEN), W::I32Sub];
    native_transfer(
        read,
        class,
        |code| code.extend([W::LocalGet(1), cast(bytes)]),
        offset.into_iter().chain(length),
        RESULT,
        linker,
        code,
    );
    if read {
        code.push(W::LocalGet(RESULT));
    } else {
        code.extend([W::LocalGet(RESULT), W::I32Eqz, W::If(BlockType::Empty)]);
        io_error("Input/output error", linker, code);
        code.extend([
            W::End,
            W::LocalGet(WRITTEN),
            W::LocalGet(RESULT),
            W::I32Add,
            W::LocalTee(WRITTEN),
            W::LocalGet(LENGTH),
            W::I32LtS,
            W::BrIf(0),
            W::End,
        ]);
    }
    Ok(vec![ValType::I32; if range { 2 } else { 4 }])
}
