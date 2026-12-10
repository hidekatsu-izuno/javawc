//! Timer queue ownership, wait deadlines and task execution on one Java thread.

use super::*;

const HEAP: u32 = 0;
const ACCEPTING: u32 = 1;
const OBJECT_RESULT: &str = "()Ljava/lang/Object;";
const ADD: &str = "(Ljava/lang/Object;)Z";

pub(super) fn emit<R: Read + Seek>(
    method: Method,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match method {
        Method::Enqueue => enqueue(class, linker, code),
        Method::WorkerCancel => cancel(class, linker, code),
        Method::WorkerStop => stop(class, linker, code),
        Method::WorkerPurge => purge(class, linker, code),
        Method::WorkerTake => take(class, linker, code),
        Method::WorkerWait => wait(linker, code),
        Method::WorkerRun => run(linker, code),
        _ => unreachable!("timer worker method"),
    }
}

fn enqueue<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TASK_VALUE: u32 = 1;
    const DEADLINE: u32 = 2;
    const PERIOD: u32 = 3;
    code.extend([
        W::LocalGet(DEADLINE),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
    ]);
    fail(
        Builtin::IllegalArgumentException,
        "Illegal execution time.",
        linker,
        code,
    );
    code.push(W::End);
    field(class, ACCEPTING, 0, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    fail(
        Builtin::IllegalStateException,
        "Timer already cancelled.",
        linker,
        code,
    );
    code.push(W::End);
    nonnull(TASK_VALUE, linker, code);
    let task = linker.classes.load_builtin(TASK);
    field(task, TASK_STATE, TASK_VALUE, code);
    code.extend([W::I32Const(VIRGIN), W::I32Ne, W::If(BlockType::Empty)]);
    fail(
        Builtin::IllegalStateException,
        "Task already scheduled or cancelled",
        linker,
        code,
    );
    code.push(W::End);
    set(task, TASK_VALUE, TASK_TIME, code, |code| {
        code.push(W::LocalGet(DEADLINE))
    });
    set(task, TASK_VALUE, TASK_PERIOD, code, |code| {
        code.push(W::LocalGet(PERIOD))
    });
    set(task, TASK_VALUE, TASK_STATE, code, |code| {
        code.push(W::I32Const(SCHEDULED))
    });

    let entry = linker.builtin_instance(ENTRY);
    let add = virtual_call(QUEUE, "add", ADD, linker)?;
    field(class, HEAP, 0, code);
    code.extend([
        W::LocalGet(TASK_VALUE),
        W::StructNew(entry),
        W::Call(add),
        W::Drop,
    ]);
    notify(linker, code)?;
    Ok(Vec::new())
}

fn cancel<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, HEAP, 0, code);
    code.push(W::Call(virtual_call(QUEUE, "clear", "()V", linker)?));
    stop(class, linker, code)
}

fn stop<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    set(class, 0, ACCEPTING, code, |code| code.push(W::I32Const(0)));
    notify(linker, code)?;
    Ok(Vec::new())
}

fn purge<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITER: u32 = 1;
    const TASK_VALUE: u32 = 2;
    const REMOVED: u32 = 3;
    const ITERATOR: Builtin = Builtin::Collections(collections::Class::Iterator);
    let open = virtual_call(QUEUE, "iterator", "()Ljava/util/Iterator;", linker)?;
    let has = virtual_call(ITERATOR, "hasNext", "()Z", linker)?;
    let next = virtual_call(ITERATOR, "next", OBJECT_RESULT, linker)?;
    let remove = virtual_call(ITERATOR, "remove", "()V", linker)?;
    let entry = linker.classes.load_builtin(ENTRY);
    let task = linker.classes.load_builtin(TASK);
    field(class, HEAP, 0, code);
    code.extend([
        W::Call(open),
        W::LocalSet(ITER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(has),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(next),
        cast(entry),
        W::StructGet {
            struct_type_index: entry,
            field_index: 0,
        },
        W::LocalSet(TASK_VALUE),
    ]);
    field(task, TASK_STATE, TASK_VALUE, code);
    code.extend([
        W::I32Const(CANCELLED),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(remove),
        W::LocalGet(REMOVED),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(REMOVED),
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    // Clearing cancelled entries can change the earliest remaining deadline.
    code.extend([W::LocalGet(REMOVED), W::If(BlockType::Empty)]);
    notify(linker, code)?;
    code.extend([W::End, W::LocalGet(REMOVED)]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

fn take<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ENTRY_VALUE: u32 = 1;
    const TASK_VALUE: u32 = 2;
    const DEADLINE: u32 = 3;
    const NOW: u32 = 4;
    const PERIOD: u32 = 5;

    let entry = linker.classes.load_builtin(ENTRY);
    let task = linker.classes.load_builtin(TASK);
    let peek = virtual_call(QUEUE, "peek", OBJECT_RESULT, linker)?;
    let poll = virtual_call(QUEUE, "poll", OBJECT_RESULT, linker)?;
    let add = virtual_call(QUEUE, "add", ADD, linker)?;
    let wait = virtual_call(WORKER, "waitForWork", "(J)V", linker)?;
    code.push(W::Loop(BlockType::Empty));
    field(class, HEAP, 0, code);
    code.extend([
        W::Call(peek),
        W::LocalTee(ENTRY_VALUE),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    field(class, ACCEPTING, 0, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::LocalGet(0),
        W::I64Const(0),
        W::Call(wait),
        W::Br(1),
        W::End,
    ]);
    field(entry, 0, ENTRY_VALUE, code);
    code.push(W::LocalSet(TASK_VALUE));
    field(task, TASK_STATE, TASK_VALUE, code);
    code.extend([W::I32Const(CANCELLED), W::I32Eq, W::If(BlockType::Empty)]);
    field(class, HEAP, 0, code);
    code.extend([W::Call(poll), W::Drop, W::Br(1), W::End]);

    field(task, TASK_TIME, TASK_VALUE, code);
    code.push(W::LocalSet(DEADLINE));
    clock(class, linker, code)?;
    code.extend([
        W::LocalTee(NOW),
        W::LocalGet(DEADLINE),
        W::I64LtS,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(DEADLINE),
        W::LocalGet(NOW),
        W::I64Sub,
        W::Call(wait),
        W::Br(1),
        W::End,
    ]);

    field(class, HEAP, 0, code);
    code.extend([W::Call(poll), W::Drop]);
    field(task, TASK_PERIOD, TASK_VALUE, code);
    code.extend([W::LocalTee(PERIOD), W::I64Eqz, W::If(BlockType::Empty)]);
    set(task, TASK_VALUE, TASK_STATE, code, |code| {
        code.push(W::I32Const(EXECUTED))
    });
    code.push(W::Else);
    set(task, TASK_VALUE, TASK_TIME, code, |code| {
        code.extend([
            W::LocalGet(PERIOD),
            W::I64Const(0),
            W::I64LtS,
            W::If(BlockType::Result(ValType::I64)),
            W::LocalGet(NOW),
            W::LocalGet(PERIOD),
            W::I64Sub,
            W::Else,
            W::LocalGet(DEADLINE),
            W::LocalGet(PERIOD),
            W::I64Add,
            W::End,
        ]);
    });
    field(class, HEAP, 0, code);
    code.extend([
        W::LocalGet(ENTRY_VALUE),
        W::Call(add),
        W::Drop,
        W::End,
        W::LocalGet(TASK_VALUE),
        W::Return,
        W::End,
        W::Unreachable,
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I64,
        ValType::I64,
        ValType::I64,
    ])
}

fn wait<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let wait = virtual_call(Builtin::Object, "wait", "(J)V", linker)?;
    let interrupted = linker.classes.load_builtin(Builtin::InterruptedException);
    exceptions::open_catch(code);
    code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(wait), W::Return]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(2),
        W::RefTestNonNull(HeapType::Concrete(interrupted)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

fn run<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<Vec<ValType>> {
    let take = virtual_call(WORKER, "take", TASK_RESULT, linker)?;
    let run = virtual_call(TASK, "run", "()V", linker)?;
    let cancel = virtual_call(WORKER, "cancel", "()V", linker)?;
    code.extend([
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::Call(take),
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    exceptions::open_catch(code);
    code.extend([W::LocalGet(1), W::Call(run), W::Br(2)]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(1),
        W::LocalGet(0),
        W::Call(cancel),
        W::LocalGet(1),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

fn notify<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let notify = virtual_call(Builtin::Object, "notifyAll", "()V", linker)?;
    code.extend([W::LocalGet(0), W::Call(notify)]);
    Ok(())
}
