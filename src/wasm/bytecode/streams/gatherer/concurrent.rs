//! Ordered virtual-thread mapping. Each work item is its own Runnable and
//! completion record, linked into the per-traversal queue in encounter order.
use super::*;
use crate::wasm::bytecode::{exceptions::TAG, instant::static_call};

const FIRST: u32 = 0;
const LAST: u32 = 1;
const SIZE: u32 = 2;

const MAPPER: u32 = 0;
const VALUE: u32 = 1;
const THREAD: u32 = 2;
const FAILURE: u32 = 3;
const NEXT: u32 = 4;
const CANCELLED: u32 = 5;

pub(super) fn factory<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Vec<ValType> {
    c.extend([
        W::LocalGet(0),
        W::I32Const(1),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    let message = W::Call(concat::word("'maxConcurrency' must be greater than 0", l));
    exceptions::throw_new_with_message(l.exception(Builtin::IllegalArgumentException), message, c);
    c.extend([
        W::End,
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    let message = W::Call(concat::word("'mapper' must not be null", l));
    exceptions::throw_new_with_message(l.exception(Builtin::NullPointerException), message, c);
    c.extend([
        W::End,
        W::LocalGet(0),
        W::LocalGet(1),
        W::StructNew(instance(GatherConcurrent, l)),
        W::LocalTee(2),
        W::LocalGet(2),
        W::Call(l.stream_helper(Helper::GatherSingleton(GatherDefault))),
        W::LocalGet(2),
        W::StructNew(instance(GathererImpl, l)),
    ]);
    vec![PAYLOAD]
}

pub(super) fn run<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let work = instance(GatherWork, l);
    c.extend(field(work, 0, CANCELLED));
    c.extend([W::If(BlockType::Empty), W::Return, W::End]);
    exceptions::open_catch(c);
    c.extend([W::LocalGet(0), cast(work)]);
    c.extend(field(work, 0, MAPPER));
    c.extend(field(work, 0, VALUE));
    c.extend([
        W::Call(call(
            FUNCTION,
            "apply",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        set(work, VALUE),
        W::Return,
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalSet(1));
    c.extend(write(work, 0, FAILURE, W::LocalGet(1)));
    Ok(vec![PAYLOAD])
}

fn enqueue<R: Read + Seek>(item: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let callback = instance(GatherConcurrent, l);
    let queue = instance(GatherQueue, l);
    let work = instance(GatherWork, l);
    let start = static_call(
        callback,
        Builtin::Thread,
        "startVirtualThread",
        "(Ljava/lang/Runnable;)Ljava/lang/Thread;",
        l,
    )?;
    c.extend(field(callback, 0, 1));
    c.extend([
        W::LocalGet(2),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::StructNew(work),
        W::LocalSet(item),
    ]);
    c.extend([
        W::LocalGet(item),
        cast(work),
        W::LocalGet(item),
        W::Call(start),
        set(work, THREAD),
    ]);
    c.extend(field(queue, 1, LAST));
    c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    c.extend(write(queue, 1, FIRST, W::LocalGet(item)));
    c.push(W::Else);
    c.extend(field(queue, 1, LAST));
    c.extend([cast(work), W::LocalGet(item), set(work, NEXT), W::End]);
    c.extend(write(queue, 1, LAST, W::LocalGet(item)));
    c.extend([W::LocalGet(1), cast(queue)]);
    c.extend(field(queue, 1, SIZE));
    c.extend([W::I32Const(1), W::I32Add, set(queue, SIZE)]);
    Ok(())
}

// Like FutureTask.get in the JDK gatherer, retry the wait and restore the
// interrupt status on the thread that invoked this particular callback.
fn join<R: Read + Seek>(
    item: u32,
    interrupted: u32,
    caught: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let work = instance(GatherWork, l);
    c.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    exceptions::open_catch(c);
    c.extend(field(work, item, THREAD));
    c.extend([
        W::Call(call("java/lang/Thread", "join", "()V", l)?),
        W::Br(3),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(caught),
        W::RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::InterruptedException),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(caught),
        W::Throw(TAG),
        W::End,
        W::I32Const(1),
        W::LocalSet(interrupted),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn restore<R: Read + Seek>(
    interrupted: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(interrupted),
        W::If(BlockType::Empty),
        W::Call(l.current_thread()),
        W::Call(call("java/lang/Thread", "interrupt", "()V", l)?),
        W::End,
    ]);
    Ok(())
}

pub(super) fn flush<R: Read + Seek>(
    finish: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let queue = instance(GatherQueue, l);
    let work = instance(GatherWork, l);
    let downstream = if finish { 2 } else { 3 };
    let item = downstream + 1;
    let interrupted = item + 1;
    let caught = item + 2;
    let proceed = item + 3;
    let failure = item + 4;
    if !finish {
        enqueue(item, l, c)?;
    }
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(downstream),
        W::Call(call(Downstream.name(), "isRejecting", "()Z", l)?),
        W::I32Eqz,
        W::LocalSet(proceed),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(proceed),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    c.extend(field(queue, 1, FIRST));
    c.extend([W::LocalTee(item), W::RefIsNull, W::BrIf(1)]);
    if !finish {
        // Below capacity, only drain completed items at the head.
        c.extend(field(queue, 1, SIZE));
        c.extend(field(instance(GatherConcurrent, l), 0, 0));
        c.extend([W::I32LtS, W::If(BlockType::Empty)]);
        c.extend(field(work, item, THREAD));
        c.extend([
            W::Call(call("java/lang/Thread", "isAlive", "()Z", l)?),
            W::BrIf(2),
            W::End,
        ]);
    }
    join(item, interrupted, caught, l, c)?;
    c.extend(field(work, item, FAILURE));
    c.extend([
        W::LocalTee(caught),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let runtime = l.exception(Builtin::RuntimeException);
    c.extend([
        W::LocalGet(caught),
        W::RefTestNonNull(HeapType::Concrete(runtime)),
        W::If(BlockType::Empty),
        W::LocalGet(caught),
        W::Throw(TAG),
        W::End,
        W::LocalGet(caught),
        W::Call(call(
            "java/lang/Object",
            "toString",
            "()Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(item),
    ]);
    c.extend(exceptions::new_throwable(
        runtime,
        W::LocalGet(caught),
        W::LocalGet(item),
        true,
    ));
    c.extend([W::Throw(TAG), W::End, W::LocalGet(downstream)]);
    c.extend(field(work, item, VALUE));
    c.extend([
        W::Call(call(Downstream.name(), "push", "(Ljava/lang/Object;)Z", l)?),
        W::LocalSet(proceed),
        W::LocalGet(1),
        cast(queue),
    ]);
    c.extend(field(work, item, NEXT));
    c.extend([set(queue, FIRST), W::LocalGet(1), cast(queue)]);
    c.extend(field(queue, 1, SIZE));
    c.extend([W::I32Const(1), W::I32Sub, set(queue, SIZE)]);
    c.extend(field(queue, 1, SIZE));
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    c.extend(write(queue, 1, LAST, W::RefNull(NULL_REF)));
    c.extend([W::End, W::Br(0), W::End, W::End, W::Br(2)]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalSet(failure),
        W::I32Const(0),
        W::LocalSet(proceed),
        W::End,
        W::LocalGet(proceed),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(call(GatherCleanup.name(), "cancelPending", "()V", l)?),
        W::End,
    ]);
    restore(interrupted, l, c)?;
    c.extend([
        W::LocalGet(failure),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(failure),
        W::Throw(TAG),
        W::End,
    ]);
    if !finish {
        c.push(W::LocalGet(proceed));
    }
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, ValType::I32, PAYLOAD])
}

pub(super) fn cleanup<R: Read + Seek>(
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let ty = l.classes.load_builtin(Builtin::Streams(GatherCleanup));
    c.push(W::LocalGet(local));
    l.type_test(ty, c);
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(local),
        W::Call(call(GatherCleanup.name(), "cancelPending", "()V", l)?),
        W::End,
    ]);
    Ok(())
}

pub(super) fn cancel<R: Read + Seek>(
    kind: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if kind == GatherPair {
        for side in 0..2 {
            c.extend(field(instance(GatherPair, l), 0, side));
            c.push(W::LocalSet(1));
            cleanup(1, l, c)?;
        }
        return Ok(vec![PAYLOAD]);
    }
    let queue = instance(GatherQueue, l);
    let work = instance(GatherWork, l);
    // Send every cancellation before joining any worker.
    for wait in [false, true] {
        c.extend(field(queue, 0, FIRST));
        c.extend([
            W::LocalSet(1),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(1),
            W::RefIsNull,
            W::BrIf(1),
        ]);
        if wait {
            join(1, 2, 3, l, c)?;
        } else {
            c.extend(write(work, 1, CANCELLED, W::I32Const(1)));
            c.extend(field(work, 1, THREAD));
            c.extend([W::Call(call("java/lang/Thread", "interrupt", "()V", l)?)]);
        }
        c.extend(field(work, 1, NEXT));
        c.extend([W::LocalSet(1), W::Br(0), W::End, W::End]);
    }
    for slot in [FIRST, LAST] {
        c.extend(write(queue, 0, slot, W::RefNull(NULL_REF)));
    }
    c.extend(write(queue, 0, SIZE, W::I32Const(0)));
    restore(2, l, c)?;
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}
