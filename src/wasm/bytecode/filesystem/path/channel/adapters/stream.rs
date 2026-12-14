//! Channels.newChannel bridges to ordinary streams through bounded byte arrays.

use super::super::{cast, check_interrupted, check_open, throw};
use super::*;
use crate::wasm::bytecode::{exceptions, nio::Class as BufferClass, threads};

// AbstractInterruptibleChannel owns the closed flag in slot 0.
const STREAM: u32 = 1;
const SCRATCH: u32 = 2;
const CHUNK: i32 = 8192;

fn channel(input: bool) -> Builtin {
    builtin(if input {
        Kind::StreamReader
    } else {
        Kind::StreamWriter
    })
}

fn stream(input: bool) -> Builtin {
    if input {
        Builtin::InputStream
    } else {
        Builtin::OutputStream
    }
}

pub(super) fn create<R: Read + Seek>(
    input: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let name = if input { "in" } else { "out" };
    require(0, name, linker, code);

    // Only the exact file stream type bypasses adapter dispatch. Subclasses
    // may override read/write and must still receive virtual calls.
    let file = Builtin::NioPath(if input {
        Class::FileInput
    } else {
        Class::FileOutput
    });
    let class = linker.classes.load_builtin(file);
    let get = virtual_call(
        file,
        "getChannel",
        "()Ljava/nio/channels/FileChannel;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(linker.object_class_function()),
        W::Call(linker.class_mirror(class).1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(get),
        W::Return,
        W::End,
        W::I32Const(0),
        W::LocalGet(0),
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load("[B")?),
        W::StructNew(linker.builtin_instance(channel(input))),
    ]);
    Ok(())
}

pub(super) fn close<R: Read + Seek>(
    input: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(linker.classes.load_builtin(channel(input)), STREAM, 0, code);
    code.push(W::Call(virtual_call(
        stream(input),
        "close",
        "()V",
        linker,
    )?));
    Ok(())
}

pub(super) fn transfer<R: Read + Seek>(
    input: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BUFFER: u32 = 1;
    const TOTAL: u32 = 2;
    const REMAINING: u32 = 3;
    const COUNT: u32 = 4;
    const FAILURE: u32 = 5;
    const CURRENT: u32 = 6;
    const PREVIOUS: u32 = 7;
    let class = linker.classes.load_builtin(channel(input));
    let array = linker.classes.load("[B")?;
    let layout = nio::Layout::load(linker)?;
    // Java 8's writable wrapper still delegates writes after close.
    if input || linker.classes.target_release() >= 11 {
        check_open(linker, code);
    }
    nonnull(BUFFER, linker, code);
    if input && linker.classes.target_release() >= 21 {
        layout.read_only(BUFFER, code);
        code.push(W::If(BlockType::Empty));
        throw(Builtin::IllegalArgumentException, linker, code);
        code.push(W::End);
    }
    let io = virtual_call(
        stream(input),
        io_name(input),
        if input { "([BII)I" } else { "([BII)V" },
        linker,
    )?;
    let copy = virtual_call(
        Builtin::Nio(BufferClass::ByteBuffer),
        if input { "put" } else { "get" },
        "([BII)Ljava/nio/ByteBuffer;",
        linker,
    )?;
    layout.remaining(BUFFER, code);
    code.extend([
        W::LocalSet(REMAINING),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(REMAINING),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(REMAINING),
        W::I32Const(CHUNK),
        W::LocalGet(REMAINING),
        W::I32Const(CHUNK),
        W::I32LtU,
        W::Select,
        W::LocalSet(COUNT),
    ]);
    field(class, SCRATCH, 0, code);
    code.extend([
        cast(array),
        W::ArrayLen,
        W::LocalGet(COUNT),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(COUNT),
        W::ArrayNewDefault(array),
        W::StructSet {
            struct_type_index: class,
            field_index: SCRATCH,
        },
        W::End,
    ]);
    let call = |method, code: &mut Vec<W<'static>>| {
        field(class, SCRATCH, 0, code);
        code.extend([W::I32Const(0), W::LocalGet(COUNT), W::Call(method)]);
    };
    if input {
        // After making progress, never block waiting for another chunk.
        code.extend([W::LocalGet(TOTAL), W::If(BlockType::Empty)]);
        field(class, STREAM, 0, code);
        code.extend([
            W::Call(virtual_call(
                Builtin::InputStream,
                "available",
                "()I",
                linker,
            )?),
            W::I32Const(0),
            W::I32LeS,
            W::BrIf(2),
            W::End,
        ]);
    } else {
        code.push(W::LocalGet(BUFFER));
        call(copy, code);
        code.push(W::Drop);
    }
    // AbstractInterruptibleChannel.begin closes a pre-interrupted channel,
    // but the delegate still runs. end then supersedes its result or failure.
    let thread = linker.classes.load_builtin(Builtin::Thread);
    code.extend([
        W::Call(linker.current_thread()),
        cast(thread),
        W::StructGet {
            struct_type_index: thread,
            field_index: threads::INTERRUPTED,
        },
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            builtin(Kind::AbstractInterruptible),
            "close",
            "()V",
            linker,
        )?),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalTee(FAILURE));
    let io_error = linker.classes.load_builtin(Builtin::IOException);
    linker.type_test(io_error, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(exceptions::TAG),
        W::End,
        W::End,
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    field(class, STREAM, 0, code);
    call(io, code);
    if input {
        code.push(W::Drop);
    }
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.extend([W::Drop, W::End]);
    throw(builtin(Kind::ClosedByInterrupt), linker, code);
    code.push(W::End);
    // Keep the registration across a suspended guest call. An external
    // interrupt removes it even if the delegate consumes the interrupt flag.
    code.extend([W::Call(linker.current_thread()), W::LocalSet(CURRENT)]);
    field(thread, threads::IO_CHANNEL, CURRENT, code);
    code.push(W::LocalSet(PREVIOUS));
    threads::store(thread, CURRENT, threads::IO_CHANNEL, W::LocalGet(0), code);
    code.extend([
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::LocalSet(FAILURE),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    field(class, STREAM, 0, code);
    call(io, code);
    if input {
        code.push(W::LocalSet(COUNT));
    }
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.extend([W::LocalSet(FAILURE), W::End]);
    field(thread, threads::IO_CHANNEL, CURRENT, code);
    threads::store(
        thread,
        CURRENT,
        threads::IO_CHANNEL,
        W::LocalGet(PREVIOUS),
        code,
    );
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    throw(builtin(Kind::ClosedByInterrupt), linker, code);
    code.extend([
        W::End,
        W::LocalGet(FAILURE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    if linker.classes.target_release() == 8 {
        check_interrupted(linker, code)?;
    }
    if input {
        code.push(W::LocalGet(COUNT));
    }
    if input {
        code.extend([
            W::LocalTee(COUNT),
            W::I32Const(0),
            W::I32LeS,
            W::If(BlockType::Empty),
            W::LocalGet(TOTAL),
            W::LocalGet(COUNT),
            W::LocalGet(TOTAL),
            W::Select,
            W::Return,
            W::End,
            W::LocalGet(BUFFER),
        ]);
        call(copy, code);
        code.push(W::Drop);
    }
    code.extend([
        W::LocalGet(TOTAL),
        W::LocalGet(COUNT),
        W::I32Add,
        W::LocalSet(TOTAL),
        W::LocalGet(REMAINING),
        W::LocalGet(COUNT),
        W::I32Sub,
        W::LocalSet(REMAINING),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TOTAL),
    ]);
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}
