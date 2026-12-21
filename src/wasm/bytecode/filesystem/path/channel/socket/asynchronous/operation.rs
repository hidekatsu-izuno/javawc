//! Completion dispatch and per-direction pending operations.

use super::{
    GET, Kind, TASK, TIMED_OUT, Work, builtin, cast, cast_heap, field, group, pending_array,
    socket_call, virtual_call, wrap_socket,
};
use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{
    boxing::Primitive,
    exceptions::{self, Builtin, PAYLOAD, TAG},
    filesystem::path::channel::Kind as ChannelKind,
    link::{Linker, NULL_REF},
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

const OP_CHANNEL: u32 = 0;
const OP_ARGUMENT: u32 = 1;
const OP_KIND: u32 = 2;
const OP_DEADLINE: u32 = 3;
const OP_COUNT: u32 = 4;
const OP_BACKING: u32 = 5;
const OP_PENDING: u32 = 6;
const OP_OPEN: u32 = 7;
const OP_GROUP: u32 = 8;
const WORK_OP: u32 = 0;
const WORK_FUTURE: u32 = 1;
const WORK_ATTACHMENT: u32 = 2;
const WORK_HANDLER: u32 = 3;
const WORK_CALLBACK: u32 = 4;
const COMPLETE: &str = "(Ljava/lang/Object;Ljava/lang/Object;)V";
const FAIL: &str = "(Ljava/lang/Throwable;Ljava/lang/Object;)V";

fn clear_pending<R: Read + Seek>(
    operation_class: u32,
    operation: u32,
    [array_ref, index]: [u32; 2],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = pending_array(linker)?;
    field(operation_class, OP_PENDING, operation, code);
    code.extend([W::LocalTee(array_ref), cast(array)]);
    field(operation_class, OP_KIND, operation, code);
    code.extend([
        W::LocalTee(index),
        W::ArrayGet(array),
        W::LocalGet(operation),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(array_ref),
        cast(array),
        W::LocalGet(index),
        W::RefNull(NULL_REF),
        W::ArraySet(array),
        W::End,
    ]);
    Ok(())
}

pub(super) fn call<R: Read + Seek>(
    native: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SOCKET: u32 = 1;
    const ARGUMENT: u32 = 2;
    const KIND: u32 = 3;
    const RESULT: u32 = 4;
    const FAILURE: u32 = 5;
    const PENDING_LOCALS: [u32; 2] = [6, 7];
    const OWNER: u32 = 8;
    let operation = linker
        .classes
        .load_builtin(builtin(Kind::AsyncSocketOperation));
    field(operation, OP_BACKING, 0, code);
    code.push(W::LocalSet(SOCKET));
    field(operation, OP_ARGUMENT, 0, code);
    code.push(W::LocalSet(ARGUMENT));
    field(operation, OP_KIND, 0, code);
    code.push(W::LocalSet(KIND));

    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(KIND),
        W::I32Const(Work::Accept as i32),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(operation, OP_OPEN, 0, code);
    code.push(W::I32Eqz);
    let closed = Builtin::IoException(crate::wasm::bytecode::exceptions::io::Class::ClosedChannel);
    super::super::fail_if(closed, linker, code);
    code.extend([
        W::LocalGet(SOCKET),
        W::Call(super::super::adaptor::internal(
            true,
            "acceptAsynchronously",
            "()Ljava/nio/channels/SocketChannel;",
            linker,
        )?),
    ]);
    code.push(W::LocalSet(RESULT));
    field(operation, OP_GROUP, 0, code);
    code.push(W::LocalSet(OWNER));
    group::check_accepted(OWNER, RESULT, linker, code)?;
    field(operation, OP_CHANNEL, 0, code);
    code.push(W::LocalSet(ARGUMENT));
    field(
        linker.classes.load_builtin(builtin(Kind::AsyncServer)),
        super::PROVIDER,
        ARGUMENT,
        code,
    );
    code.push(W::LocalGet(RESULT));
    wrap_socket(false, OWNER, ARGUMENT, linker, code)?;
    code.extend([
        W::Else,
        W::LocalGet(KIND),
        W::I32Const(Work::Connect as i32),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(SOCKET),
        W::LocalGet(ARGUMENT),
        W::Call(socket_call(
            "connect",
            "(Ljava/net/SocketAddress;)Z",
            linker,
        )?),
        W::Drop,
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(KIND),
        W::I32Const(Work::Read as i32),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    transfer(operation, true, [SOCKET, ARGUMENT], linker, code)?;
    code.push(W::Else);
    transfer(operation, false, [SOCKET, ARGUMENT], linker, code)?;
    code.extend([W::End, W::End, W::End, W::LocalSet(RESULT)]);
    clear_pending(operation, 0, PENDING_LOCALS, linker, code)?;
    code.extend([W::LocalGet(RESULT), W::Return]);
    exceptions::close_catch(code);
    let timeout = linker
        .classes
        .load_builtin(builtin(Kind::InterruptedTimeout));
    code.extend([
        W::LocalTee(FAILURE),
        W::RefTestNonNull(cast_heap(timeout)),
        W::If(BlockType::Empty),
    ]);
    field(operation, OP_CHANNEL, 0, code);
    code.extend([cast(native), W::LocalTee(RESULT), cast(native)]);
    field(native, TIMED_OUT, RESULT, code);
    code.extend([
        W::I32Const(1),
        W::LocalGet(KIND),
        W::I32Shl,
        W::I32Or,
        W::StructSet {
            struct_type_index: native,
            field_index: TIMED_OUT,
        },
        W::End,
    ]);
    clear_pending(operation, 0, PENDING_LOCALS, linker, code)?;
    code.extend([W::LocalGet(FAILURE), W::Throw(TAG)]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}

fn transfer<R: Read + Seek>(
    operation: u32,
    read: bool,
    [socket, argument]: [u32; 2],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(operation, OP_COUNT, 0, code);
    code.extend([
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(socket),
        W::LocalGet(argument),
    ]);
    field(operation, OP_DEADLINE, 0, code);
    code.extend([
        W::Call(deadline_target(read, "(Ljava/nio/ByteBuffer;J)I", linker)?),
        W::Call(linker.wrapper_factory(Primitive::Int)),
        W::Else,
        W::LocalGet(socket),
        W::LocalGet(argument),
        W::I32Const(0),
    ]);
    field(operation, OP_COUNT, 0, code);
    field(operation, OP_DEADLINE, 0, code);
    code.extend([
        W::Call(deadline_target(
            read,
            "([Ljava/nio/ByteBuffer;IIJ)J",
            linker,
        )?),
        W::Call(linker.wrapper_factory(Primitive::Long)),
        W::End,
    ]);
    Ok(())
}

fn deadline_target<R: Read + Seek>(
    read: bool,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let socket = builtin(Kind::Native);
    let owner = linker.classes.load_builtin(socket);
    let target = MethodRef {
        class: socket.name().into(),
        name: if read {
            "readWithDeadline"
        } else {
            "writeWithDeadline"
        }
        .into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(owner, &target, false)?.0)
}

pub(super) fn run<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FUTURE: u32 = 1;
    const OPERATION: u32 = 2;
    const HANDLER: u32 = 3;
    const ATTACHMENT: u32 = 4;
    const RESULT: u32 = 5;
    const FAILURE: u32 = 6;
    const CAUSE: u32 = 7;
    const PENDING_LOCALS: [u32; 2] = [8, 9];
    const OWNER: u32 = 10;
    let work = linker.classes.load_builtin(builtin(Kind::AsyncSocketTask));
    let operation = linker
        .classes
        .load_builtin(builtin(Kind::AsyncSocketOperation));
    let handler = super::super::super::builtin(ChannelKind::CompletionHandler);
    field(work, WORK_FUTURE, 0, code);
    code.push(W::LocalSet(FUTURE));
    field(work, WORK_OP, 0, code);
    code.push(W::LocalSet(OPERATION));
    field(work, WORK_HANDLER, 0, code);
    code.push(W::LocalSet(HANDLER));
    field(work, WORK_CALLBACK, 0, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FUTURE),
        W::Call(virtual_call(TASK, "run", "()V", linker)?),
    ]);
    // A future cancelled before it starts can skip the callable altogether.
    clear_pending(operation, OPERATION, PENDING_LOCALS, linker, code)?;
    field(operation, OP_GROUP, OPERATION, code);
    code.extend([
        W::LocalTee(OWNER),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(HANDLER),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    let execute = group::executor(OWNER, linker, code)?;
    for slot in [WORK_OP, WORK_FUTURE, WORK_ATTACHMENT, WORK_HANDLER] {
        field(work, slot, 0, code);
    }
    code.extend([
        W::I32Const(1),
        W::StructNew(work),
        W::Call(execute),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(FAILURE));
    group::complete(OWNER, linker, code)?;
    code.extend([W::LocalGet(FAILURE), W::Throw(TAG), W::End, W::End]);
    group::complete(OWNER, linker, code)?;
    code.extend([W::Return, W::End, W::End]);
    code.extend([
        W::LocalGet(HANDLER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    field(work, WORK_ATTACHMENT, 0, code);
    code.push(W::LocalSet(ATTACHMENT));

    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(FUTURE),
        W::Call(virtual_call(TASK, "get", GET, linker)?),
        W::LocalSet(RESULT),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(FAILURE),
        W::LocalGet(HANDLER),
        W::LocalGet(FAILURE),
        W::Call(virtual_call(
            Builtin::Throwable,
            "getCause",
            "()Ljava/lang/Throwable;",
            linker,
        )?),
        W::LocalTee(CAUSE),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(FAILURE),
        W::Else,
        W::LocalGet(CAUSE),
        W::End,
        W::LocalGet(ATTACHMENT),
        W::Call(virtual_call(handler, "failed", FAIL, linker)?),
        W::Return,
        W::End,
        W::LocalGet(HANDLER),
        W::LocalGet(RESULT),
        W::LocalGet(ATTACHMENT),
        W::Call(virtual_call(handler, "completed", COMPLETE, linker)?),
    ]);
    let mut locals = vec![PAYLOAD; 8];
    locals.extend([ValType::I32, PAYLOAD]);
    Ok(locals)
}
