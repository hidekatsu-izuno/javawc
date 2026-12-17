//! A guest daemon waits cooperatively so a slow child cannot occupy a
//! common-pool worker or prevent the guest from exiting. Each registration
//! owns a separate future, never the permission to terminate its child.
use super::*;
use crate::wasm::bytecode::{
    collections,
    concat::word,
    concurrent,
    documents::{field, virtual_call},
    exceptions,
    instant::static_call,
};
use wasm_encoder::{BlockType, HeapType};

const FUTURE: Builtin = Builtin::Concurrent(concurrent::Class::Completable);

pub(super) fn start<R: Read + Seek>(
    class: u32,
    handle: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if handle {
        field(class, 0, 0, c);
        c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
        exceptions::throw_new_with_message(
            l.exception(Builtin::IllegalStateException),
            W::Call(word("onExit for current process not allowed", l)),
            c,
        );
        c.push(W::End);
    }
    let (future, init) = collections::constructor(class, FUTURE, VOID, l)?;
    let (thread, spawn) = collections::constructor(
        class,
        Builtin::Thread,
        "(Ljava/lang/Runnable;Ljava/lang/String;)V",
        l,
    )?;
    let waiter = l.builtin_instance(Builtin::Process(Class::ExitWaiter));
    c.extend([
        W::Call(l.initialize(future)),
        l.new_object(future),
        W::LocalTee(1),
        W::Call(init),
        W::Call(l.initialize(thread)),
        l.new_object(thread),
        W::LocalTee(2),
        W::LocalGet(0),
        W::LocalGet(1),
        W::I32Const(i32::from(handle)),
        W::StructNew(waiter),
        W::Call(word("process reaper", l)),
        W::Call(spawn),
        W::LocalGet(2),
        W::I32Const(1),
        W::Call(virtual_call(Builtin::Thread, "setDaemon", "(Z)V", l)?),
        W::LocalGet(2),
        W::Call(virtual_call(Builtin::Thread, "start", VOID, l)?),
        W::LocalGet(1),
    ]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn run<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, 0, 0, c);
    c.push(W::LocalSet(1));
    field(class, 1, 0, c);
    c.extend([
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::Call(virtual_call(FUTURE, "isDone", "()Z", l)?),
        W::BrIf(1),
    ]);
    exceptions::open_catch(c);
    field(class, 2, 0, c);
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Process(Class::Handle),
            "isAlive",
            "()Z",
            l,
        )?),
        W::If(BlockType::Empty),
        W::I64Const(10),
        W::Call(static_call(class, Builtin::Thread, "sleep", "(J)V", l)?),
        W::Br(4),
        W::End,
        W::Else,
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Process(Class::Process),
            "waitFor",
            INT,
            l,
        )?),
        W::Drop,
        W::End,
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(virtual_call(
            FUTURE,
            "complete",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::Drop,
        W::Return,
    ]);
    exceptions::close_catch(c);
    let interrupted = l.exception(Builtin::InterruptedException);
    c.extend([
        W::LocalTee(3),
        W::RefTestNonNull(HeapType::Concrete(interrupted)),
        W::BrIf(0),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(
            FUTURE,
            "completeExceptionally",
            "(Ljava/lang/Throwable;)Z",
            l,
        )?),
        W::Drop,
        W::End,
        W::End,
    ]);
    Ok(vec![PAYLOAD; 3])
}
