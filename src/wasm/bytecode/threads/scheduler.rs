//! Cooperative Java scheduling over Wasm continuations in the same GC store.

use std::{
    borrow::Cow,
    io::{Read, Seek},
};

use anyhow::Result;
use wasm_encoder::{
    BlockType, ContType, FieldType, Handle, HeapType, Instruction as W, RefType, StorageType,
    TypeSection, ValType,
};

use crate::wasm::archive_runtime::Import;

use super::*;
use crate::wasm::bytecode::{Signature, classes::OBJECT, exceptions, monitor, stack_trace};

pub(in crate::wasm::bytecode) const TYPE_COUNT: u32 = 3;
pub(in crate::wasm::bytecode) const PAUSE: u32 = 1;
const CONT: u32 = u32::MAX - 2;
pub(in crate::wasm::bytecode) const ENTRY: u32 = u32::MAX - 1;
const OWNER: u32 = 0;
const CONTINUATION: u32 = 1;
const NEXT: u32 = 2;
const MAX_NANOS: i64 = i64::MAX;
const NANOS_PER_MILLI: i64 = 1_000_000;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Globals {
    pub current: u32,
    pub identifiers: u32,
    pub names: u32,
    head: u32,
    tail: u32,
    foreground: u32,
}

impl Globals {
    pub fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Self {
        Self {
            current: linker.global(Value::Ref(OBJECT)),
            identifiers: linker.global(Value::Long),
            names: linker.global(Value::Int),
            head: linker.global(Value::Ref(OBJECT)),
            tail: linker.global(Value::Ref(OBJECT)),
            foreground: linker.global(Value::Int),
        }
    }
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Operation {
    Enqueue,
    Drive,
    Worker,
    Tick,
    Deadline,
    BlockOnMonitor,
    Notify,
}

impl Operation {
    pub fn emit<R: Read + Seek>(self, linker: &mut Linker<R>) -> Result<(Signature, Body)> {
        let layout = linker.thread_globals();
        let thread = linker.classes.load_builtin(Builtin::Thread);
        let (params, result, body) = match self {
            Self::Enqueue => (vec![Value::Ref(OBJECT)], None, enqueue(layout)),
            Self::Drive => (vec![], None, drive(thread, layout, linker)),
            Self::Worker => (vec![], None, worker(thread, layout, linker)?),
            Self::Tick => (vec![], None, tick(layout)),
            Self::Deadline => (
                vec![Value::Long, Value::Int],
                Some(Value::Long),
                deadline(linker),
            ),
            Self::Notify => (
                vec![Value::Ref(OBJECT), Value::Int],
                None,
                notify(thread, layout),
            ),
            Self::BlockOnMonitor => {
                let mut code = vec![
                    W::GlobalGet(layout.current),
                    W::LocalSet(1),
                    W::LocalGet(1),
                    super::cast(thread),
                    W::LocalGet(0),
                    super::set(thread, WAIT_TARGET),
                ];
                store(thread, 1, DEADLINE, W::I64Const(0), &mut code);
                store(thread, 1, STATE, W::I32Const(BLOCKED), &mut code);
                code.extend([W::Suspend(PAUSE), W::End]);
                (vec![Value::Ref(OBJECT)], None, Body::new([PAYLOAD], code))
            }
        };
        Ok((Signature { params, result }, body))
    }
}

pub(in crate::wasm::bytecode) fn emit_types(types: &mut TypeSection, first: u32) {
    types.ty().function([], []);
    types.ty().cont(&ContType(first));
    types.ty().struct_([
        FieldType {
            element_type: StorageType::Val(PAYLOAD),
            mutable: false,
        },
        FieldType {
            element_type: StorageType::Val(ValType::Ref(RefType {
                nullable: true,
                heap_type: HeapType::Concrete(first + 1),
            })),
            mutable: true,
        },
        FieldType {
            element_type: StorageType::Val(PAYLOAD),
            mutable: true,
        },
    ]);
}

pub(in crate::wasm::bytecode) fn relocate(instruction: W<'static>, base: u32) -> W<'static> {
    fn ty(value: u32, base: u32) -> u32 {
        match value {
            CONT => base + 1,
            ENTRY => base + 2,
            _ => value,
        }
    }
    fn heap(value: HeapType, base: u32) -> HeapType {
        match value {
            HeapType::Concrete(index) => HeapType::Concrete(ty(index, base)),
            _ => value,
        }
    }
    match instruction {
        W::StructNew(index) => W::StructNew(ty(index, base)),
        W::StructGet {
            struct_type_index,
            field_index,
        } => W::StructGet {
            struct_type_index: ty(struct_type_index, base),
            field_index,
        },
        W::StructSet {
            struct_type_index,
            field_index,
        } => W::StructSet {
            struct_type_index: ty(struct_type_index, base),
            field_index,
        },
        W::ContNew(index) => W::ContNew(ty(index, base)),
        W::Resume {
            cont_type_index,
            resume_table,
        } => W::Resume {
            cont_type_index: ty(cont_type_index, base),
            resume_table,
        },
        W::Block(BlockType::Result(ValType::Ref(reference))) => {
            W::Block(BlockType::Result(ValType::Ref(RefType {
                heap_type: heap(reference.heap_type, base),
                ..reference
            })))
        }
        W::RefCastNonNull(index) => W::RefCastNonNull(heap(index, base)),
        W::RefNull(index) => W::RefNull(heap(index, base)),
        instruction => instruction,
    }
}

pub(in crate::wasm::bytecode) fn relocate_local(local: ValType, base: u32) -> ValType {
    match local {
        ValType::Ref(reference) if reference.heap_type == HeapType::Concrete(CONT) => {
            ValType::Ref(RefType {
                heap_type: HeapType::Concrete(base + 1),
                ..reference
            })
        }
        _ => local,
    }
}

pub(in crate::wasm::bytecode) fn spawn<R: Read + Seek>(
    thread_local: u32,
    entry: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let thread = linker.classes.load_builtin(Builtin::Thread);
    let foreground = linker.thread_globals().foreground;
    field(thread, DAEMON, thread_local, code);
    code.extend([
        W::I32Eqz,
        W::GlobalGet(foreground),
        W::I32Add,
        W::GlobalSet(foreground),
        W::LocalGet(thread_local),
        W::RefFunc(entry),
        W::ContNew(CONT),
        W::RefNull(NULL_REF),
        W::StructNew(ENTRY),
        W::Call(linker.thread_op(Operation::Enqueue)),
    ]);
}

fn enqueue(globals: Globals) -> Body {
    let mut code = vec![
        W::GlobalGet(globals.tail),
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::GlobalSet(globals.head),
        W::Else,
    ];
    store(ENTRY, 1, NEXT, W::LocalGet(0), &mut code);
    code.extend([W::End, W::LocalGet(0), W::GlobalSet(globals.tail), W::End]);
    Body::new([PAYLOAD], code)
}

fn tick(globals: Globals) -> Body {
    Body::new(
        [],
        vec![
            W::GlobalGet(globals.current),
            W::RefIsNull,
            W::GlobalGet(globals.head),
            W::RefIsNull,
            W::I32Or,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
            W::Suspend(PAUSE),
            W::End,
        ],
    )
}

fn drive<R: Read + Seek>(thread: u32, globals: Globals, linker: &mut Linker<R>) -> Body {
    let (node, prev, running, now, earliest, deadline, saved, next, mode) =
        (0, 1, 2, 3, 4, 5, 6, 7, 8);
    let mut code = vec![
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::GlobalGet(globals.foreground),
        W::I32Eqz,
        W::BrIf(1),
        W::I32Const(1),
        W::Call(linker.import(Import::SystemTime)),
        W::LocalSet(now),
        W::I64Const(MAX_NANOS),
        W::LocalSet(earliest),
        W::GlobalGet(globals.head),
        W::LocalSet(node),
        W::RefNull(NULL_REF),
        W::LocalSet(prev),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(node),
        W::RefIsNull,
        W::BrIf(1),
    ];
    field(ENTRY, OWNER, node, &mut code);
    code.push(W::LocalSet(running));
    field(thread, STATE, running, &mut code);
    code.extend([
        W::LocalTee(mode),
        W::I32Const(RUNNABLE),
        W::I32Eq,
        W::BrIf(1),
    ]);
    field(thread, DEADLINE, running, &mut code);
    code.extend([
        W::LocalTee(deadline),
        W::I64Eqz,
        W::If(BlockType::Empty),
        W::Else,
        W::LocalGet(deadline),
        W::LocalGet(now),
        W::I64LeS,
        W::BrIf(2),
        W::LocalGet(deadline),
        W::LocalGet(earliest),
        W::I64LtS,
        W::If(BlockType::Empty),
        W::LocalGet(deadline),
        W::LocalSet(earliest),
        W::End,
        W::End,
        W::LocalGet(mode),
        W::I32Const(BLOCKED),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    field(thread, WAIT_TARGET, running, &mut code);
    code.extend([
        W::Call(linker.monitor(monitor::Operation::Free)),
        W::BrIf(2),
        W::Else,
    ]);
    field(thread, INTERRUPTED, running, &mut code);
    code.extend([
        W::BrIf(2),
        W::End,
        W::LocalGet(mode),
        W::I32Const(JOINING),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    field(thread, WAIT_TARGET, running, &mut code);
    code.push(W::LocalSet(next));
    alive(thread, next, &mut code);
    code.extend([
        W::I32Eqz,
        W::BrIf(2),
        W::End,
        W::LocalGet(node),
        W::LocalSet(prev),
    ]);
    field(ENTRY, NEXT, node, &mut code);
    code.extend([W::LocalSet(node), W::Br(0), W::End, W::End]);

    code.extend([
        W::LocalGet(node),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(earliest),
        W::LocalGet(now),
        W::I64Sub,
        W::Call(linker.import(Import::ThreadPark)),
        W::Br(1),
        W::End,
    ]);
    field(ENTRY, NEXT, node, &mut code);
    code.extend([
        W::LocalSet(next),
        W::LocalGet(prev),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(next),
        W::GlobalSet(globals.head),
        W::Else,
    ]);
    store(ENTRY, prev, NEXT, W::LocalGet(next), &mut code);
    code.extend([
        W::End,
        W::LocalGet(next),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(prev),
        W::GlobalSet(globals.tail),
        W::End,
        W::LocalGet(running),
        W::GlobalSet(globals.current),
    ]);
    store(thread, running, STATE, W::I32Const(RUNNABLE), &mut code);
    store(
        thread,
        running,
        WAIT_TARGET,
        W::RefNull(NULL_REF),
        &mut code,
    );
    store(thread, running, DEADLINE, W::I64Const(0), &mut code);
    let continuation = ValType::Ref(RefType {
        nullable: true,
        heap_type: HeapType::Concrete(CONT),
    });
    code.push(W::Block(BlockType::Result(ValType::Ref(RefType {
        nullable: false,
        heap_type: HeapType::Concrete(CONT),
    }))));
    field(ENTRY, CONTINUATION, node, &mut code);
    code.extend([
        W::RefAsNonNull,
        W::Resume {
            cont_type_index: CONT,
            resume_table: Cow::Borrowed(&[Handle::OnLabel {
                tag: PAUSE,
                label: 0,
            }]),
        },
    ]);
    store(thread, running, STATE, W::I32Const(TERMINATED), &mut code);
    store(thread, running, TARGET, W::RefNull(NULL_REF), &mut code);
    code.extend([
        W::LocalGet(running),
        W::I32Const(1),
        W::Call(linker.thread_op(Operation::Notify)),
    ]);
    field(thread, DAEMON, running, &mut code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::GlobalGet(globals.foreground),
        W::I32Const(1),
        W::I32Sub,
        W::GlobalSet(globals.foreground),
        W::End,
        W::Br(1),
        W::End,
        W::LocalSet(saved),
    ]);
    store(ENTRY, node, CONTINUATION, W::LocalGet(saved), &mut code);
    store(ENTRY, node, NEXT, W::RefNull(NULL_REF), &mut code);
    code.extend([
        W::LocalGet(node),
        W::Call(linker.thread_op(Operation::Enqueue)),
        W::Br(0),
        W::End,
        W::End,
        W::RefNull(NULL_REF),
        W::GlobalSet(globals.current),
        W::RefNull(NULL_REF),
        W::GlobalSet(globals.head),
        W::RefNull(NULL_REF),
        W::GlobalSet(globals.tail),
        W::End,
    ]);
    Body::new(
        [
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            ValType::I64,
            ValType::I64,
            ValType::I64,
            continuation,
            PAYLOAD,
            ValType::I32,
        ],
        code,
    )
}

fn worker<R: Read + Seek>(thread: u32, globals: Globals, linker: &mut Linker<R>) -> Result<Body> {
    let mut code = Vec::new();
    let target = virtual_call(Builtin::Thread, "run", "()V", linker)?;
    exceptions::open_catch(&mut code);
    code.extend([W::GlobalGet(globals.current), W::Call(target), W::Return]);
    exceptions::close_catch(&mut code);
    code.extend([
        W::LocalSet(0),
        W::GlobalGet(globals.current),
        W::LocalSet(1),
    ]);
    field(thread, NAME, 1, &mut code);
    code.push(W::LocalSet(2));
    stack_trace::uncaught_thread(0, 2, linker, &mut code)?;
    code.push(W::End);
    Ok(Body::new([PAYLOAD; 3], code))
}

fn deadline<R: Read + Seek>(linker: &mut Linker<R>) -> Body {
    let mut code = vec![
        W::LocalGet(0),
        W::I64Const(0),
        W::I64LtS,
        W::LocalGet(1),
        W::I32Const(NANOS_PER_MILLI as i32),
        W::I32GeU,
        W::I32Or,
        W::If(BlockType::Empty),
    ];
    throw(Builtin::IllegalArgumentException, linker, &mut code);
    code.extend([
        W::End,
        W::LocalGet(0),
        W::LocalGet(1),
        W::I64ExtendI32U,
        W::I64Or,
        W::I64Eqz,
        W::If(BlockType::Empty),
        W::I64Const(0),
        W::Return,
        W::End,
        W::I32Const(1),
        W::Call(linker.import(Import::SystemTime)),
        W::LocalSet(2),
        W::I64Const(MAX_NANOS),
        W::LocalGet(2),
        W::I64Sub,
        W::LocalGet(1),
        W::I64ExtendI32U,
        W::I64Sub,
        W::I64Const(NANOS_PER_MILLI),
        W::I64DivS,
        W::LocalGet(0),
        W::I64LtS,
        W::If(BlockType::Empty),
        W::I64Const(MAX_NANOS),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::I64Const(NANOS_PER_MILLI),
        W::I64Mul,
        W::LocalGet(1),
        W::I64ExtendI32U,
        W::I64Add,
        W::LocalGet(2),
        W::I64Add,
        W::End,
    ]);
    Body::new([ValType::I64], code)
}

pub(super) fn join<R: Read + Seek>(
    thread: u32,
    args: u8,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let timeout = u32::from(args) + 1;
    let current = timeout + 1;
    code.extend([
        if args == 0 {
            W::I64Const(0)
        } else {
            W::LocalGet(1)
        },
        if args == 2 {
            W::LocalGet(2)
        } else {
            W::I32Const(0)
        },
        W::Call(linker.thread_op(Operation::Deadline)),
        W::LocalSet(timeout),
    ]);
    alive(thread, 0, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty), W::Return, W::End]);
    active_thread(current, linker, code);
    interrupt(thread, current, linker, code);
    store(thread, current, WAIT_TARGET, W::LocalGet(0), code);
    store(thread, current, DEADLINE, W::LocalGet(timeout), code);
    store(thread, current, STATE, W::I32Const(JOINING), code);
    code.push(W::Suspend(PAUSE));
    interrupt(thread, current, linker, code);
    vec![ValType::I64, PAYLOAD]
}

pub(super) fn sleep<R: Read + Seek>(
    thread: u32,
    nanos: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let timeout = 1 + u32::from(nanos);
    let current = timeout + 1;
    code.extend([
        W::LocalGet(0),
        if nanos {
            W::LocalGet(1)
        } else {
            W::I32Const(0)
        },
        W::Call(linker.thread_op(Operation::Deadline)),
        W::LocalSet(timeout),
    ]);
    let owner = linker.current_thread();
    code.extend([W::Call(owner), W::LocalSet(current)]);
    interrupt(thread, current, linker, code);
    let globals = linker.thread_globals();
    code.extend([
        W::GlobalGet(globals.current),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(timeout),
        W::I64Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(timeout),
        W::I32Const(1),
        W::Call(linker.import(Import::SystemTime)),
        W::I64Sub,
        W::Call(linker.import(Import::ThreadPark)),
        W::Return,
        W::End,
        W::LocalGet(timeout),
        W::I64Eqz,
        W::If(BlockType::Empty),
        W::Call(linker.thread_op(Operation::Tick)),
        W::Return,
        W::End,
    ]);
    store(thread, current, DEADLINE, W::LocalGet(timeout), code);
    store(thread, current, STATE, W::I32Const(SLEEPING), code);
    code.push(W::Suspend(PAUSE));
    interrupt(thread, current, linker, code);
    vec![ValType::I64, PAYLOAD]
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum ObjectMonitor {
    Wait(u8),
    Notify(bool),
}

impl ObjectMonitor {
    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Some(match (name, descriptor) {
            ("wait", "()V") => Self::Wait(0),
            ("wait", "(J)V") => Self::Wait(1),
            ("wait", "(JI)V") => Self::Wait(2),
            ("notify", "()V") => Self::Notify(false),
            ("notifyAll", "()V") => Self::Notify(true),
            _ => return None,
        })
    }

    pub fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Wait(args) => object_wait(args, linker, &mut code),
            Self::Notify(all) => {
                check_monitor(linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(i32::from(all)),
                    W::Call(linker.thread_op(Operation::Notify)),
                ]);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn object_wait<R: Read + Seek>(
    args: u8,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let thread = linker.classes.load_builtin(Builtin::Thread);
    let timeout = u32::from(args) + 1;
    let (current, depth) = (timeout + 1, timeout + 2);
    code.extend([
        if args == 0 {
            W::I64Const(0)
        } else {
            W::LocalGet(1)
        },
        if args == 2 {
            W::LocalGet(2)
        } else {
            W::I32Const(0)
        },
        W::Call(linker.thread_op(Operation::Deadline)),
        W::LocalSet(timeout),
    ]);
    check_monitor(linker, code);
    active_thread(current, linker, code);
    interrupt(thread, current, linker, code);
    code.extend([
        W::LocalGet(0),
        W::Call(linker.monitor(monitor::Operation::Release)),
        W::LocalSet(depth),
    ]);
    store(thread, current, WAIT_TARGET, W::LocalGet(0), code);
    store(thread, current, DEADLINE, W::LocalGet(timeout), code);
    store(thread, current, WAIT_INTERRUPTED, W::I32Const(0), code);
    store(thread, current, STATE, W::I32Const(WAITING), code);
    code.extend([
        W::Suspend(PAUSE),
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::Call(linker.monitor(monitor::Operation::Enter)),
        W::LocalGet(depth),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(depth),
        W::BrIf(0),
        W::End,
    ]);
    field(thread, WAIT_INTERRUPTED, current, code);
    code.push(W::If(BlockType::Empty));
    interrupt(thread, current, linker, code);
    code.push(W::End);
    vec![ValType::I64, PAYLOAD, ValType::I32]
}

fn check_monitor<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        W::Call(linker.monitor(monitor::Operation::Holds)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalMonitorStateException, linker, code);
    code.push(W::End);
}

fn notify(thread: u32, globals: Globals) -> Body {
    let (node, waiter) = (2, 3);
    let mut code = vec![
        W::GlobalGet(globals.head),
        W::LocalSet(node),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(node),
        W::RefIsNull,
        W::BrIf(1),
    ];
    field(ENTRY, OWNER, node, &mut code);
    code.push(W::LocalSet(waiter));
    field(thread, STATE, waiter, &mut code);
    code.extend([W::I32Const(WAITING), W::I32Eq, W::If(BlockType::Empty)]);
    field(thread, WAIT_TARGET, waiter, &mut code);
    code.extend([W::LocalGet(0), W::RefEq, W::If(BlockType::Empty)]);
    store(thread, waiter, STATE, W::I32Const(RUNNABLE), &mut code);
    code.extend([W::LocalGet(1), W::I32Eqz, W::BrIf(3), W::End, W::End]);
    field(ENTRY, NEXT, node, &mut code);
    code.extend([W::LocalSet(node), W::Br(0), W::End, W::End, W::End]);
    Body::new([PAYLOAD; 2], code)
}

fn active_thread<R: Read + Seek>(current: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let globals = linker.thread_globals();
    code.extend([
        W::GlobalGet(globals.current),
        W::LocalTee(current),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::UnsupportedOperationException, linker, code);
    code.push(W::End);
}

fn interrupt<R: Read + Seek>(
    thread: u32,
    current: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(thread, INTERRUPTED, current, code);
    code.push(W::If(BlockType::Empty));
    store(thread, current, INTERRUPTED, W::I32Const(0), code);
    throw(Builtin::InterruptedException, linker, code);
    code.push(W::End);
}
