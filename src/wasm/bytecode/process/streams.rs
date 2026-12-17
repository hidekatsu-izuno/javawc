//! Process status and cooperative reads from native child pipes.

use super::*;
use wasm_encoder::{BlockType, HeapType};

use crate::java::classfile::MethodRef;
use crate::wasm::{
    archive_runtime::{Import, process as abi},
    bytecode::{
        arrays::ARRAY_HEAP,
        documents::{field, nonnull, virtual_call},
        exceptions::{self, TAG},
        threads::scheduler::Operation,
    },
};

pub(super) fn emit<R: Read + Seek>(
    operation: Method,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let base = linker.classes.builtin(class) == Some(Builtin::Process(Class::Process));
    match operation {
        Method::Stream(member) => field(class, CHILD_HANDLE + member, 0, code),
        Method::DurationWait => {
            let unit = Builtin::Concurrent(crate::wasm::bytecode::concurrent::Class::TimeUnit);
            let nanos = linker.object_constant(unit, "NANOSECONDS");
            nonnull(1, linker, code);
            code.extend([
                W::Call(linker.initialize(nanos.owner)),
                W::LocalGet(0),
                W::GlobalGet(nanos.index),
                W::LocalGet(1),
                W::Call(virtual_call(
                    unit,
                    "convert",
                    "(Ljava/time/Duration;)J",
                    linker,
                )?),
                W::GlobalGet(nanos.index),
                W::Call(virtual_call(
                    Builtin::Process(Class::Process),
                    "waitFor",
                    "(JLjava/util/concurrent/TimeUnit;)Z",
                    linker,
                )?),
            ]);
        }
        Method::TimedWait => return timed_wait(class, linker, code),
        Method::Wait => {
            let sleep = sleep(linker, class)?;
            code.push(W::Loop(BlockType::Empty));
            poll_status(class, linker, code);
            code.extend([
                W::LocalSet(1),
                W::LocalTee(2),
                W::I32Const(abi::DONE),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Return,
                W::End,
            ]);
            check_status(2, linker, code);
            code.extend([
                W::I64Const(1),
                W::Call(sleep),
                W::Br(0),
                W::End,
                W::Unreachable,
            ]);
            return Ok(vec![ValType::I32, ValType::I32]);
        }
        Method::ExitValue => {
            poll_status(class, linker, code);
            code.extend([W::LocalSet(1), W::LocalSet(2)]);
            check_status(2, linker, code);
            code.extend([
                W::LocalGet(2),
                W::I32Const(abi::PENDING),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            exceptions::throw_new_with_message(
                linker.exception(Builtin::IllegalThreadStateException),
                W::Call(super::super::concat::word("process hasn't exited", linker)),
                code,
            );
            code.extend([W::End, W::LocalGet(1)]);
            return Ok(vec![ValType::I32, ValType::I32]);
        }
        Method::IsAlive if base => {
            let process = Builtin::Process(Class::Process);
            let exit_value = virtual_call(process, "exitValue", INT, linker)?;
            exceptions::open_catch(code);
            code.extend([
                W::LocalGet(0),
                W::Call(exit_value),
                W::Drop,
                W::I32Const(0),
                W::Return,
            ]);
            exceptions::close_catch(code);
            let pending = linker
                .classes
                .load_builtin(Builtin::IllegalThreadStateException);
            code.extend([
                W::LocalTee(1),
                W::RefTestNonNull(HeapType::Concrete(pending)),
                W::If(BlockType::Empty),
            ]);
            code.extend([
                W::I32Const(1),
                W::Return,
                W::End,
                W::LocalGet(1),
                W::Throw(TAG),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        Method::IsAlive => {
            poll_status(class, linker, code);
            code.extend([W::Drop, W::LocalSet(1)]);
            check_status(1, linker, code);
            code.extend([W::LocalGet(1), W::I32Const(abi::PENDING), W::I32Eq]);
            return Ok(vec![ValType::I32]);
        }
        Method::Destroy(force) => {
            if base {
                let destroy =
                    virtual_call(Builtin::Process(Class::Process), "destroy", VOID, linker)?;
                code.extend([W::LocalGet(0), W::Call(destroy)]);
            } else {
                field(class, CHILD_HANDLE, 0, code);
                code.extend([
                    W::RefAsNonNull,
                    W::I32Const(if force {
                        abi::DESTROY_FORCIBLY
                    } else {
                        abi::DESTROY
                    }),
                    W::Call(linker.import(Import::ProcessAction)),
                ]);
            }
            if force {
                code.push(W::LocalGet(0));
            }
        }
        Method::Read(range) => return read(class, range, linker, code),
        Method::Write(range) => return write(class, range, linker, code),
        Method::Available => {
            field(class, 0, 0, code);
            code.push(W::RefAsNonNull);
            field(class, 1, 0, code);
            code.extend([
                W::Call(linker.import(Import::ProcessAvailable)),
                W::LocalSet(1),
            ]);
            check_io(1, linker, code);
            code.push(W::LocalGet(1));
            return Ok(vec![ValType::I32]);
        }
        Method::Close(output) => {
            field(class, 0, 0, code);
            code.push(W::RefAsNonNull);
            if output {
                code.push(W::I32Const(abi::STDIN));
            } else {
                field(class, 1, 0, code);
            }
            code.push(W::Call(linker.import(Import::ProcessAction)));
        }
        _ => unreachable!("subprocess operation"),
    }
    Ok(vec![])
}

// Poll exitValue so the default implementation also works for application
// subclasses. Elapsed time avoids overflowing an absolute deadline when
// TimeUnit saturates a large timeout to Long.MAX_VALUE.
fn timed_wait<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let unit = Builtin::Concurrent(crate::wasm::bytecode::concurrent::Class::TimeUnit);
    let process = Builtin::Process(Class::Process);
    let clock = linker.import(Import::SystemTime);
    let pending = linker
        .classes
        .load_builtin(Builtin::IllegalThreadStateException);
    let (start, remaining, error) = (3, 4, 5);
    nonnull(2, linker, code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(virtual_call(unit, "toNanos", "(J)J", linker)?),
        W::LocalSet(1),
        W::I32Const(1),
        W::Call(clock),
        W::LocalSet(start),
        W::Loop(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(process, "exitValue", INT, linker)?),
        W::Drop,
        W::I32Const(1),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(error),
        W::RefTestNonNull(HeapType::Concrete(pending)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(error),
        W::Throw(TAG),
        W::End,
        W::LocalGet(1),
        W::I64Const(0),
        W::I64LeS,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::I32Const(1),
        W::Call(clock),
        W::LocalGet(start),
        W::I64Sub,
        W::I64Sub,
        W::LocalTee(remaining),
        W::I64Const(0),
        W::I64LeS,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(remaining),
        W::I64Const(100_000_000),
        W::I64GeS,
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(100),
        W::Else,
        W::LocalGet(remaining),
        W::I64Const(1_000_000),
        W::I64DivU,
        W::I64Const(1),
        W::I64Add,
        W::End,
        W::Call(sleep(linker, class)?),
        W::Br(0),
        W::End,
        W::Unreachable,
    ]);
    Ok(vec![ValType::I64, ValType::I64, PAYLOAD])
}

fn poll_status<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    field(class, CHILD_HANDLE, 0, code);
    code.extend([
        W::RefAsNonNull,
        W::Call(linker.import(Import::ProcessStatus)),
    ]);
}

fn check_status<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(abi::IO),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalStateException),
        W::Call(super::super::concat::word(
            "Process status unavailable",
            linker,
        )),
        code,
    );
    code.push(W::End);
}

fn check_io<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(abi::IO),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IOException),
        W::Call(super::super::concat::word(
            "Process stream is closed or unavailable",
            linker,
        )),
        code,
    );
    code.push(W::End);
}

fn read<R: Read + Seek>(
    class: u32,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let value = if range { 4 } else { 1 };
    if range {
        check_range(linker, code)?;
        code.extend([
            W::LocalGet(3),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    }
    code.push(W::Loop(BlockType::Empty));
    field(class, 0, 0, code);
    code.push(W::RefAsNonNull);
    field(class, 1, 0, code);
    guest_array(range, false, code);
    code.extend([
        W::Call(linker.import(Import::ProcessRead)),
        W::LocalSet(value),
    ]);
    check_io(value, linker, code);
    code.extend([
        W::LocalGet(value),
        W::I32Const(abi::PENDING),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(value),
        W::Return,
        W::End,
    ]);
    park_pipe(linker, code);
    code.extend([W::Br(0), W::End, W::Unreachable]);
    Ok(vec![ValType::I32])
}

fn write<R: Read + Seek>(
    class: u32,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let value = if range { 4 } else { 2 };
    if range {
        check_range(linker, code)?;
    }
    code.push(W::Loop(BlockType::Empty));
    field(class, 0, 0, code);
    code.push(W::RefAsNonNull);
    guest_array(range, true, code);
    code.extend([
        W::Call(linker.import(Import::ProcessWrite)),
        W::LocalSet(value),
    ]);
    check_io(value, linker, code);
    code.extend([
        W::LocalGet(value),
        W::I32Const(abi::PENDING),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    park_pipe(linker, code);
    code.extend([W::Br(1), W::End]);
    if range {
        code.extend([
            W::LocalGet(2),
            W::LocalGet(value),
            W::I32Add,
            W::LocalSet(2),
            W::LocalGet(3),
            W::LocalGet(value),
            W::I32Sub,
            W::LocalTee(3),
            W::BrIf(0),
        ]);
    }
    code.push(W::End);
    Ok(vec![ValType::I32])
}

fn park_pipe<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let globals = linker.thread_globals();
    code.extend([
        W::GlobalGet(globals.current),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I64Const(1_000_000),
        W::Call(linker.import(Import::ThreadPark)),
        W::Else,
        W::I64Const(1),
        W::I32Const(0),
        W::Call(linker.thread_op(Operation::Deadline)),
        W::I32Const(0),
        W::Call(linker.thread_op(Operation::ParkLock)),
        W::End,
    ]);
}

fn guest_array(range: bool, write: bool, code: &mut Vec<W<'static>>) {
    if range {
        code.extend([
            W::LocalGet(1),
            W::RefCastNullable(ARRAY_HEAP),
            W::LocalGet(2),
            W::LocalGet(3),
        ]);
    } else {
        code.extend([
            W::RefNull(ARRAY_HEAP),
            if write {
                W::LocalGet(1)
            } else {
                W::I32Const(0)
            },
            W::I32Const(1),
        ]);
    }
}

fn check_range<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let array = linker.classes.load("[B")?;
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(2),
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(3),
        W::I32Const(0),
        W::I32LtS,
        W::I32Or,
        W::LocalGet(2),
        W::LocalGet(1),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::ArrayLen,
        W::LocalGet(3),
        W::I32Sub,
        W::I32GtS,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IndexOutOfBoundsException),
    ));
    code.push(W::End);
    Ok(())
}

fn sleep<R: Read + Seek>(linker: &mut Linker<R>, from: u32) -> Result<u32> {
    linker.call(
        from,
        &MethodRef {
            class: Builtin::Thread.name().into(),
            name: "sleep".into(),
            descriptor: "(J)V".into(),
        },
        false,
    )
}
