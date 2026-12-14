//! Await asynchronous byte-channel operations on behalf of a blocking stream.

use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive,
    concurrent,
    exceptions::{self, TAG},
};

const BUFFER: u32 = 4;
const INTERRUPTED: u32 = 5;
const RESULT: u32 = 6;
const OBJECT: u32 = 7;
const DETAIL: u32 = 8;

pub(super) fn transfer<R: Read + Seek>(
    kind: Kind,
    input: bool,
    wrap: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let stream = linker.classes.load_builtin(builtin(kind));
    let submit = virtual_call(
        builtin(Kind::AsyncByte),
        io_name(input),
        "(Ljava/nio/ByteBuffer;)Ljava/util/concurrent/Future;",
        linker,
    )?;
    let get = virtual_call(
        Builtin::Concurrent(concurrent::Class::Future),
        "get",
        "()Ljava/lang/Object;",
        linker,
    )?;
    let interrupt = virtual_call(Builtin::Thread, "interrupt", "()V", linker)?;
    let current = linker.current_thread();
    let restore = |code: &mut Vec<W<'static>>| {
        code.extend([
            W::LocalGet(INTERRUPTED),
            W::If(BlockType::Empty),
            W::Call(current),
            W::Call(interrupt),
            W::End,
        ]);
    };
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(wrap),
        W::LocalSet(BUFFER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    if !input {
        nio::Layout::load(linker)?.remaining(BUFFER, code);
        code.extend([W::I32Eqz, W::BrIf(1)]);
    }
    exceptions::open_catch(code);
    field(stream, DELEGATE, 0, code);
    code.extend([W::LocalGet(BUFFER), W::Call(submit), W::Call(get)]);
    if input {
        let integer = linker
            .classes
            .load_builtin(Builtin::Wrapper(Primitive::Int));
        linker.checked_cast(integer, OBJECT, code);
        code.push(W::LocalSet(OBJECT));
        nonnull(OBJECT, linker, code);
        field(integer, 0, OBJECT, code);
        code.extend([W::LocalSet(RESULT), W::Br(3)]);
    } else {
        // A partial write advances the shared ByteBuffer. Keep submitting its remainder.
        code.extend([W::Drop, W::Br(2)]);
    }
    exceptions::close_catch(code);
    code.extend([W::LocalTee(OBJECT)]);
    let interrupted = linker.classes.load_builtin(Builtin::InterruptedException);
    linker.type_test(interrupted, code);
    // Retry on interruption and restore the Java thread's status on either exit path.
    code.extend([
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::LocalSet(INTERRUPTED),
        W::Br(1),
        W::End,
    ]);
    restore(code);
    code.push(W::LocalGet(OBJECT));
    let execution = linker.classes.load_builtin(Builtin::ExecutionException);
    linker.type_test(execution, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(OBJECT),
        W::Call(virtual_call(
            Builtin::Throwable,
            "getCause",
            "()Ljava/lang/Throwable;",
            linker,
        )?),
        W::LocalTee(OBJECT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(OBJECT),
        W::Call(virtual_call(
            Builtin::Object,
            "toString",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(DETAIL),
        W::End,
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IOException),
        W::LocalGet(OBJECT),
        W::LocalGet(DETAIL),
        true,
    ));
    code.extend([
        W::Throw(TAG),
        W::End,
        W::LocalGet(OBJECT),
        W::Throw(TAG),
        W::End,
        W::End,
    ]);
    restore(code);
    if input {
        code.push(W::LocalGet(RESULT));
    }
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32, PAYLOAD, PAYLOAD])
}
