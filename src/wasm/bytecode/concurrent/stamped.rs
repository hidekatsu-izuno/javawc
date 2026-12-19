//! Versioned, non-owner lock for cooperatively scheduled Java threads.
//! A write invalidates all prior stamps. Reader overflow remains in COUNT
//! and is saturated only in the low seven bits returned to the caller.
use super::{Class, Class::*, future_task};
use crate::java::classfile::{MethodRef, PUBLIC, STATIC};
use crate::wasm::bytecode::{
    boxing::Primitive,
    concat,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{self, Builtin, PAYLOAD, TAG},
    instant::static_call,
    link::Linker,
};
use W::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const LOCK: Builtin = Builtin::Concurrent(StampedLock);
const MONITOR: u32 = 0;
const VERSION: u32 = 1;
const COUNT: u32 = 2;
const READ: u32 = 3;
const WRITE: u32 = 4;
const BOTH: u32 = 5;
const E: BlockType = BlockType::Empty;
const J: BlockType = BlockType::Result(ValType::I64);
const R: BlockType = BlockType::Result(PAYLOAD);
use crate::wasm::bytecode::Code;
const TIMED: &str = "(JLjava/util/concurrent/TimeUnit;)J";
const VIEW: &str = "()Ljava/util/concurrent/locks/Lock;";
const TIMED_VIEW: &str = "(JLjava/util/concurrent/TimeUnit;)Z";

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mode {
    Blocking,
    Interruptible,
    Timed,
    Immediate,
}
#[derive(Clone, Copy)]
pub(super) enum Method {
    Init,
    Acquire(bool, Mode),
    Optimistic,
    Validate,
    Unlock(Option<bool>, bool),
    Convert(Option<bool>),
    Test(&'static str),
    Held(bool),
    Count,
    Text,
    View(u32),
    Delegate(&'static str),
    ViewLock(bool),
}

impl Method {
    runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Self;
    (StampedLock,"<init>","()V")=>Self::Init,
    (StampedLock,"readLock"|"writeLock","()J")=>Self::Acquire(name=="writeLock",Mode::Blocking),
    (StampedLock,"readLockInterruptibly"|"writeLockInterruptibly","()J")=>Self::Acquire(name=="writeLockInterruptibly",Mode::Interruptible),
    (StampedLock,"tryReadLock"|"tryWriteLock","()J")=>Self::Acquire(name=="tryWriteLock",Mode::Immediate),
    (StampedLock,"tryReadLock"|"tryWriteLock",TIMED)=>Self::Acquire(name=="tryWriteLock",Mode::Timed),
    (StampedLock,"tryOptimisticRead","()J")=>Self::Optimistic,
    (StampedLock,"validate","(J)Z")=>Self::Validate,
    (StampedLock,"unlock","(J)V")=>Self::Unlock(None,false),
    (StampedLock,"unlockRead"|"unlockWrite","(J)V")=>Self::Unlock(Some(name=="unlockWrite"),false),
    (StampedLock,"tryUnlockRead"|"tryUnlockWrite","()Z")=>Self::Unlock(Some(name=="tryUnlockWrite"),true),
    (StampedLock,"tryConvertToOptimisticRead","(J)J")=>Self::Convert(None),
    (StampedLock,"tryConvertToReadLock"|"tryConvertToWriteLock","(J)J")=>Self::Convert(Some(name=="tryConvertToWriteLock")),
    (StampedLock,"isReadLocked"|"isWriteLocked","()Z")=>Self::Held(name=="isWriteLocked"),
    (StampedLock,"isWriteLockStamp","(J)Z")=>Self::Test("write"),
    (StampedLock,"isReadLockStamp","(J)Z")=>Self::Test("read"),
    (StampedLock,"isLockStamp","(J)Z")=>Self::Test("lock"),
    (StampedLock,"isOptimisticReadStamp","(J)Z")=>Self::Test("optimistic"),
    (StampedLock,"getReadLockCount","()I")=>Self::Count,
    (StampedLock,"toString","()Ljava/lang/String;")=>Self::Text,
    (StampedLock,"asReadLock"|"asWriteLock",VIEW)=>Self::View(if name=="asReadLock"{READ}else{WRITE}),
    (StampedLock,"asReadWriteLock","()Ljava/util/concurrent/locks/ReadWriteLock;")=>Self::View(BOTH),
    (StampedBoth,"readLock"|"writeLock",VIEW)=>Self::ViewLock(name=="writeLock"),
    (StampedRead|StampedWrite,"lock","()V")=>Self::Delegate("lock"),
    (StampedRead|StampedWrite,"lockInterruptibly","()V")=>Self::Delegate("interrupt"),
    (StampedRead|StampedWrite,"tryLock","()Z")=>Self::Delegate("try"),
    (StampedRead|StampedWrite,"tryLock",TIMED_VIEW)=>Self::Delegate("timed"),
    (StampedRead|StampedWrite,"unlock","()V")=>Self::Delegate("unlock"),
    (StampedRead|StampedWrite,"newCondition","()Ljava/util/concurrent/locks/Condition;")=>Self::Delegate("condition"),
    }
    pub(super) fn flags(self) -> u16 {
        if matches!(self, Self::Test(_)) {
            PUBLIC | STATIC
        } else {
            PUBLIC
        }
    }
    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Test(_)) { 10 } else { 8 }
    }
    pub(super) fn monitor(self) -> Option<u32> {
        match self {
            Self::Acquire(..) | Self::Unlock(..) | Self::Convert(_) => Some(MONITOR),
            _ => None,
        }
    }
    pub(super) fn emit<Rd: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<Rd>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {
                let obj = l.builtin_instance(Builtin::Object);
                set(id, MONITOR, [StructNewDefault(obj)], c);
                set(id, VERSION, [I64Const(256)], c);
            }
            Self::Acquire(write, mode) => return acquire(id, write, mode, l, c),
            Self::Optimistic => {
                held(id, true, c);
                c.push(If(J));
                c.extend([I64Const(0), Else]);
                field(id, VERSION, 0, c);
                c.push(End);
            }
            Self::Validate => valid(id, c),
            Self::Held(write) => held(id, write, c),
            Self::Count => field(id, COUNT, 0, c),
            Self::Test(which) => test(which, 0, c),
            Self::Unlock(kind, attempt) => {
                if !attempt {
                    valid(id, c);
                    c.extend([I32Eqz, If(E)]);
                    throw(Builtin::IllegalMonitorStateException, l, c);
                    c.push(End);
                }
                for write in [true, false] {
                    if kind.is_some_and(|v| v != write) {
                        continue;
                    }
                    held(id, write, c);
                    if !attempt {
                        test(if write { "write" } else { "read" }, 1, c);
                        c.push(I32And);
                    }
                    c.push(If(E));
                    release(id, write, l, c)?;
                    if attempt {
                        c.push(I32Const(1));
                    }
                    c.extend([Return, End]);
                }
                if attempt {
                    c.push(I32Const(0));
                } else {
                    throw(Builtin::IllegalMonitorStateException, l, c);
                }
            }
            Self::Convert(target) => convert(id, target, l, c)?,
            Self::Text => {
                let (display, _) = l.special_call(
                    id,
                    &MethodRef {
                        class: "java/lang/Object".into(),
                        name: "toString".into(),
                        descriptor: "()Ljava/lang/String;".into(),
                    },
                    false,
                )?;
                c.extend([LocalGet(0), Call(display)]);
                held(id, true, c);
                c.extend([If(R), Call(concat::word("[Write-locked]", l)), Else]);
                held(id, false, c);
                c.extend([If(R), Call(concat::word("[Read-locks:", l))]);
                field(id, COUNT, 0, c);
                c.extend([
                    Call(static_call(
                        id,
                        Builtin::Wrapper(Primitive::Int),
                        "toString",
                        "(I)Ljava/lang/String;",
                        l,
                    )?),
                    Call(concat::word("]", l)),
                    Call(l.concatenate_strings(3)),
                    Else,
                    Call(concat::word("[Unlocked]", l)),
                    End,
                    End,
                    Call(l.concatenate_strings(2)),
                ]);
            }
            Self::View(slot) => {
                let view = l.builtin_instance(Builtin::Concurrent(match slot {
                    READ => StampedRead,
                    WRITE => StampedWrite,
                    _ => StampedBoth,
                }));
                field(id, slot, 0, c);
                c.extend([RefIsNull, If(E)]);
                set(id, slot, [LocalGet(0), StructNew(view)], c);
                c.push(End);
                field(id, slot, 0, c);
            }
            Self::ViewLock(write) => {
                field(id, 0, 0, c);
                c.push(Call(virtual_call(
                    LOCK,
                    if write { "asWriteLock" } else { "asReadLock" },
                    VIEW,
                    l,
                )?));
            }
            Self::Delegate(op) => {
                if op == "condition" {
                    throw(Builtin::UnsupportedOperationException, l, c);
                    return Ok(vec![]);
                }
                let write = l.classes.builtin(id) == Some(Builtin::Concurrent(StampedWrite));
                let (read_name, write_name, desc) = match op {
                    "unlock" => ("tryUnlockRead", "tryUnlockWrite", "()Z"),
                    "interrupt" => ("readLockInterruptibly", "writeLockInterruptibly", "()J"),
                    "try" => ("tryReadLock", "tryWriteLock", "()J"),
                    "timed" => ("tryReadLock", "tryWriteLock", TIMED),
                    _ => ("readLock", "writeLock", "()J"),
                };
                field(id, 0, 0, c);
                if op == "timed" {
                    c.extend([LocalGet(1), LocalGet(2)]);
                }
                c.push(Call(virtual_call(
                    LOCK,
                    if write { write_name } else { read_name },
                    desc,
                    l,
                )?));
                match op {
                    "unlock" => {
                        c.extend([I32Eqz, If(E)]);
                        throw(Builtin::IllegalMonitorStateException, l, c);
                        c.push(End);
                    }
                    "try" | "timed" => c.extend([I64Eqz, I32Eqz]),
                    _ => c.push(Drop),
                }
            }
        }
        Ok(vec![])
    }
}
fn set(id: u32, slot: u32, value: impl IntoIterator<Item = W<'static>>, c: &mut Code) {
    c.extend([LocalGet(0), cast(id)]);
    c.extend(value);
    c.push(StructSet {
        struct_type_index: id,
        field_index: slot,
    });
}
fn held(id: u32, write: bool, c: &mut Code) {
    if write {
        field(id, VERSION, 0, c);
        c.extend([I64Const(128), I64And, I64Eqz, I32Eqz]);
    } else {
        field(id, COUNT, 0, c);
        c.extend([I32Const(0), I32GtS]);
    }
}
fn test(which: &str, index: u32, c: &mut Code) {
    c.extend([
        LocalGet(index),
        I64Const(if which == "read" { 127 } else { 255 }),
        I64And,
    ]);
    match which {
        "write" => c.extend([I64Const(128), I64Eq]),
        "optimistic" => c.extend([I64Eqz, LocalGet(index), I64Eqz, I32Eqz, I32And]),
        _ => c.extend([I64Eqz, I32Eqz]),
    }
}
fn valid(id: u32, c: &mut Code) {
    field(id, VERSION, 0, c);
    c.extend([LocalGet(1), I64Const(-128), I64And, I64Eq]);
}
fn update(id: u32, slot: u32, delta: i32, c: &mut Code) {
    c.extend([LocalGet(0), cast(id)]);
    field(id, slot, 0, c);
    if slot == VERSION {
        c.extend([I64Const(128), I64Add]);
    } else {
        c.extend([I32Const(delta), I32Add]);
    }
    c.push(StructSet {
        struct_type_index: id,
        field_index: slot,
    });
}
fn grant(id: u32, write: bool, c: &mut Code) {
    update(id, if write { VERSION } else { COUNT }, 1, c);
    field(id, VERSION, 0, c);
    if !write {
        field(id, COUNT, 0, c);
        c.push(I32Const(126));
        field(id, COUNT, 0, c);
        c.extend([I32Const(126), I32LtU, Select, I64ExtendI32U, I64Or]);
    }
}
fn release<Rd: Read + Seek>(id: u32, write: bool, l: &mut Linker<Rd>, c: &mut Code) -> Result<()> {
    update(id, if write { VERSION } else { COUNT }, -1, c);
    if !write {
        field(id, COUNT, 0, c);
        c.extend([I32Eqz, If(E)]);
    }
    field(id, MONITOR, 0, c);
    c.push(Call(virtual_call(Builtin::Object, "notifyAll", "()V", l)?));
    if !write {
        c.push(End);
    }
    Ok(())
}
fn convert<Rd: Read + Seek>(
    id: u32,
    target: Option<bool>,
    l: &mut Linker<Rd>,
    c: &mut Code,
) -> Result<()> {
    valid(id, c);
    c.extend([I32Eqz, If(E), I64Const(0), Return, End]);
    held(id, true, c);
    c.push(If(E));
    c.extend([LocalGet(1)]);
    field(id, VERSION, 0, c);
    c.extend([I64Ne, If(E), I64Const(0), Return, End]);
    if target == Some(true) {
        c.extend([LocalGet(1), Return]);
    } else {
        release(id, true, l, c)?;
        if target == Some(false) {
            grant(id, false, c);
        } else {
            field(id, VERSION, 0, c);
        }
        c.push(Return);
    }
    c.push(End);
    test("read", 1, c);
    c.push(If(J));
    held(id, false, c);
    c.extend([I32Eqz, If(E), I64Const(0), Return, End]);
    match target {
        Some(true) => {
            field(id, COUNT, 0, c);
            c.extend([I32Const(1), I32Ne, If(E), I64Const(0), Return, End]);
            set(id, COUNT, [I32Const(0)], c);
            grant(id, true, c);
        }
        Some(false) => c.push(LocalGet(1)),
        None => {
            release(id, false, l, c)?;
            field(id, VERSION, 0, c);
        }
    }
    c.push(Else);
    if let Some(write) = target {
        if write {
            held(id, false, c);
            c.extend([If(E), I64Const(0), Return, End]);
        }
        grant(id, write, c);
    } else {
        c.push(LocalGet(1));
    }
    c.push(End);
    Ok(())
}
fn acquire<Rd: Read + Seek>(
    id: u32,
    write: bool,
    mode: Mode,
    l: &mut Linker<Rd>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let timed = mode == Mode::Timed;
    let mut locals = Vec::new();
    if timed {
        nonnull(2, l, c);
        c.extend([
            LocalGet(2),
            LocalGet(1),
            Call(virtual_call(
                Builtin::Concurrent(TimeUnit),
                "toNanos",
                "(J)J",
                l,
            )?),
            LocalSet(1),
        ]);
        future_task::clock(l, c);
        c.push(LocalSet(3));
        locals.extend([ValType::I64; 2]);
    }
    if timed || mode == Mode::Interruptible {
        c.extend([
            Call(static_call(id, Builtin::Thread, "interrupted", "()Z", l)?),
            If(E),
        ]);
        throw(Builtin::InterruptedException, l, c);
        c.push(End);
    }
    let restore = if mode == Mode::Blocking {
        locals.extend([ValType::I32, PAYLOAD]);
        Some((
            l.current_thread(),
            virtual_call(Builtin::Thread, "interrupt", "()V", l)?,
        ))
    } else {
        None
    };
    c.push(Loop(E));
    held(id, true, c);
    if write {
        held(id, false, c);
        c.push(I32Or);
    }
    c.extend([I32Eqz, If(E)]);
    grant(id, write, c);
    if let Some((current, interrupt)) = restore {
        c.extend([LocalGet(1), If(E), Call(current), Call(interrupt), End]);
    }
    c.extend([Return, End]);
    match mode {
        Mode::Immediate => c.extend([I64Const(0), Return]),
        Mode::Timed => {
            c.extend([
                LocalGet(1),
                I64Const(0),
                I64LeS,
                If(E),
                I64Const(0),
                Return,
                End,
                LocalGet(1),
            ]);
            future_task::clock(l, c);
            c.extend([
                LocalGet(3),
                I64Sub,
                I64Sub,
                LocalTee(4),
                I64Const(0),
                I64LeS,
                If(E),
                I64Const(0),
                Return,
                End,
            ]);
            field(id, MONITOR, 0, c);
            c.extend([
                LocalGet(4),
                I64Const(1000000),
                I64DivU,
                LocalGet(4),
                I64Const(1000000),
                I64RemU,
                I32WrapI64,
                Call(virtual_call(Builtin::Object, "wait", "(JI)V", l)?),
            ]);
        }
        _ => {
            if restore.is_some() {
                c.push(Block(E));
                exceptions::open_catch(c);
            }
            field(id, MONITOR, 0, c);
            c.push(Call(virtual_call(Builtin::Object, "wait", "()V", l)?));
            if restore.is_some() {
                c.push(Br(2));
                exceptions::close_catch(c);
                c.extend([
                    LocalTee(2),
                    RefTestNonNull(wasm_encoder::HeapType::Concrete(
                        l.exception(Builtin::InterruptedException),
                    )),
                    I32Eqz,
                    If(E),
                    LocalGet(2),
                    Throw(TAG),
                    End,
                    I32Const(1),
                    LocalSet(1),
                    End,
                ]);
            }
        }
    }
    c.extend([Br(0), End, Unreachable]);
    Ok(locals)
}
