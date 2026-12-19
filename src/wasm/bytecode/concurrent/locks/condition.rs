//! Conditions release the lock, transfer a waiter, then restore its hold count.

use super::*;

const LOCK: u32 = 0;
const WAITERS: u32 = 1;
const TIMED_OUT: i32 = 1;
const INTERRUPTED: i32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::concurrent) enum Method {
    New,
    Init,
    Owns,
    Inner(Observation),
    Sync(Observation),
    Observe(Observation),
    Await(Wait),
    Signal(bool),
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::concurrent) enum Observation {
    HasWaiters,
    Count,
    Threads,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode::concurrent) enum Wait {
    Interruptibly,
    Uninterruptibly,
    Nanos,
    Timed,
    Until,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (LockCondition, "<init>", "(Ljava/util/concurrent/locks/AbstractQueuedSynchronizer;)V") => Self::Init,
        (QueuedSynchronizer, "owns", "(Ljava/util/concurrent/locks/AbstractQueuedSynchronizer$ConditionObject;)Z") => Self::Owns,
        (QueuedSynchronizer, "hasWaiters", "(Ljava/util/concurrent/locks/AbstractQueuedSynchronizer$ConditionObject;)Z") => Self::Sync(Observation::HasWaiters),
        (LockCondition | LongCondition, "hasWaiters", "()Z") => Self::Inner(Observation::HasWaiters),
        (QueuedSynchronizer, "getWaitQueueLength", "(Ljava/util/concurrent/locks/AbstractQueuedSynchronizer$ConditionObject;)I") => Self::Sync(Observation::Count),
        (LockCondition | LongCondition, "getWaitQueueLength", "()I") => Self::Inner(Observation::Count),
        (QueuedSynchronizer, "getWaitingThreads", "(Ljava/util/concurrent/locks/AbstractQueuedSynchronizer$ConditionObject;)Ljava/util/Collection;") => Self::Sync(Observation::Threads),
        (LockCondition | LongCondition, "getWaitingThreads", "()Ljava/util/Collection;") => Self::Inner(Observation::Threads),
        (LongCondition, "<init>", "(Ljava/util/concurrent/locks/AbstractQueuedLongSynchronizer;)V") => Self::Init,
        (LongSynchronizer, "owns", "(Ljava/util/concurrent/locks/AbstractQueuedLongSynchronizer$ConditionObject;)Z") => Self::Owns,
        (LongSynchronizer, "hasWaiters", "(Ljava/util/concurrent/locks/AbstractQueuedLongSynchronizer$ConditionObject;)Z") => Self::Sync(Observation::HasWaiters),
        (LongSynchronizer, "getWaitQueueLength", "(Ljava/util/concurrent/locks/AbstractQueuedLongSynchronizer$ConditionObject;)I") => Self::Sync(Observation::Count),
        (LongSynchronizer, "getWaitingThreads", "(Ljava/util/concurrent/locks/AbstractQueuedLongSynchronizer$ConditionObject;)Ljava/util/Collection;") => Self::Sync(Observation::Threads),
        (Lock | ReentrantLock | WriteLock, "newCondition", CONDITION) => Self::New,
        (ReentrantLock | ReentrantReadWriteLock, "hasWaiters", "(Ljava/util/concurrent/locks/Condition;)Z") => Self::Observe(Observation::HasWaiters),
        (ReentrantLock | ReentrantReadWriteLock, "getWaitQueueLength", "(Ljava/util/concurrent/locks/Condition;)I") => Self::Observe(Observation::Count),
        (ReentrantLock | ReentrantReadWriteLock, "getWaitingThreads", "(Ljava/util/concurrent/locks/Condition;)Ljava/util/Collection;") => Self::Observe(Observation::Threads),
        (Condition | LockCondition | LongCondition, "await", "()V") => Self::Await(Wait::Interruptibly),
        (Condition | LockCondition | LongCondition, "awaitUninterruptibly", "()V") => Self::Await(Wait::Uninterruptibly),
        (Condition | LockCondition | LongCondition, "awaitNanos", "(J)J") => Self::Await(Wait::Nanos),
        (Condition | LockCondition | LongCondition, "await", TIMED) => Self::Await(Wait::Timed),
        (Condition | LockCondition | LongCondition, "awaitUntil", "(Ljava/util/Date;)Z") => Self::Await(Wait::Until),
        (Condition | LockCondition | LongCondition, "signal" | "signalAll", "()V") => Self::Signal(name == "signalAll"),
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Inner(_) => PROTECTED | FINAL,
            Self::Await(_) | Self::Signal(_) | Self::Owns | Self::Sync(_) => PUBLIC | FINAL,
            Self::Observe(Observation::Threads) => PROTECTED,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        layout: Layout,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let _ = layout;
        let kind = linker.classes.builtin(class);
        let long = kind == Some(Builtin::Concurrent(LongSynchronizer))
            || kind == Some(Builtin::Concurrent(LongCondition));
        let rw = matches!(
            kind,
            Some(Builtin::Concurrent(WriteLock | ReentrantReadWriteLock))
        );
        let rw_long = linker.classes.target_release() >= 25;
        let condition = linker.builtin_instance(Builtin::Concurrent(if long || (rw && rw_long) {
            LongCondition
        } else {
            LockCondition
        }));
        match self {
            Self::Init => {
                store(class, LOCK, 0, W::LocalGet(1), code);
                Ok(vec![])
            }
            Self::New => {
                if rw {
                    code.extend(get(class, 0, 0));
                } else {
                    code.push(W::LocalGet(0));
                }
                code.extend([W::RefNull(NULL_REF), W::StructNew(condition)]);
                Ok(vec![])
            }
            Self::Observe(_) | Self::Sync(_) | Self::Owns => {
                nonnull(1, linker, code);
                if matches!(self, Self::Observe(_)) {
                    code.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(condition)),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    raise(Builtin::IllegalArgumentException, "not owner", linker, code);
                    code.push(W::End);
                }
                code.extend(get(condition, LOCK, 1));
                code.extend([W::LocalGet(0), W::RefEq]);
                if matches!(self, Self::Owns) {
                    return Ok(vec![]);
                }
                code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                raise(Builtin::IllegalArgumentException, "Not owner", linker, code);
                code.push(W::End);
                let (Self::Observe(op) | Self::Sync(op)) = self else {
                    unreachable!()
                };
                snapshot(
                    Layout::for_type(class, linker),
                    condition,
                    1,
                    op,
                    linker,
                    code,
                )
            }
            _ => {
                // ReentrantLock and the write view expose the same public
                // ConditionObject type as user-defined queued synchronizers.
                for owner in [ReentrantLock, ReentrantReadWriteLock] {
                    if long != (owner == ReentrantReadWriteLock && rw_long) {
                        continue;
                    }
                    let layout = Layout::for_lock(Builtin::Concurrent(owner), linker);
                    code.extend(get(condition, LOCK, 0));
                    code.extend([
                        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(layout.lock)),
                        W::If(BlockType::Empty),
                    ]);
                    self.operation_body(layout, condition, linker, code)?;
                    code.extend([W::Return, W::End]);
                }
                let sync = if long {
                    LongSynchronizer
                } else {
                    QueuedSynchronizer
                };
                self.operation_body(
                    Layout::for_lock(Builtin::Concurrent(sync), linker),
                    condition,
                    linker,
                    code,
                )
            }
        }
    }
    fn operation_body<R: Read + Seek>(
        self,
        layout: Layout,
        condition: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Inner(op) => snapshot(layout, condition, 0, op, l, c),
            Self::Signal(all) => signal(layout, condition, all, l, c),
            Self::Await(wait) => wait.emit(layout, condition, l, c),
            _ => unreachable!(),
        }
    }
}

fn sync<R: Read + Seek>(layout: Layout, l: &Linker<R>) -> bool {
    matches!(
        l.classes.builtin(layout.lock),
        Some(Builtin::Concurrent(LongSynchronizer | QueuedSynchronizer))
    )
}
fn check_owner<R: Read + Seek>(
    layout: Layout,
    lock: u32,
    current: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if sync(layout, l) {
        let held = synchronizer::sync_call(layout.lock, "isHeldExclusively", "()Z", l)?;
        c.extend([
            W::LocalGet(lock),
            W::Call(held),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IllegalMonitorStateException, l, c);
        c.push(W::End);
    } else {
        layout.require_owner(lock, current, l, c);
    }
    Ok(())
}
fn snapshot<R: Read + Seek>(
    layout: Layout,
    condition: u32,
    receiver: u32,
    op: Observation,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if receiver == 0 {
        c.extend(get(condition, LOCK, 0));
        c.push(W::LocalSet(1));
    }
    c.extend([W::Call(l.current_thread()), W::LocalSet(2)]);
    check_owner(layout, 1 - receiver, 2, l, c)?;
    c.extend(get(condition, WAITERS, receiver));
    let mut locals = vec![PAYLOAD; (1 - receiver) as usize];
    if matches!(op, Observation::Threads) {
        locals.extend(queue_snapshot(layout, queue::HEAD, queue::NEXT, 2, l, c)?);
    } else {
        queue_count(layout, 2, c);
        if matches!(op, Observation::HasWaiters) {
            c.extend([W::I32Eqz, W::I32Eqz]);
        }
        locals.push(PAYLOAD);
    }
    Ok(locals)
}

fn signal<R: Read + Seek>(
    layout: Layout,
    condition: u32,
    all: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OWNER: u32 = 1;
    const CURRENT: u32 = 2;
    const WAITING: u32 = 3;
    const PENDING: u32 = 4;
    const NODE: u32 = 5;

    code.extend(get(condition, LOCK, 0));
    code.extend([
        W::LocalSet(OWNER),
        W::Call(linker.current_thread()),
        W::LocalSet(CURRENT),
    ]);
    check_owner(layout, OWNER, CURRENT, linker, code)?;
    code.extend(get(condition, WAITERS, 0));
    code.extend([
        W::LocalTee(WAITING),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    code.extend(get(layout.queue, queue::HEAD, WAITING));
    code.extend([
        W::LocalTee(NODE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    layout.ensure_queue(layout.lock, super::WAITERS, OWNER, PENDING, code);
    if all {
        code.push(W::Loop(BlockType::Empty));
    }
    transfer(NODE, PENDING, linker, code);
    if all {
        code.extend(get(layout.queue, queue::HEAD, WAITING));
        code.extend([
            W::LocalTee(NODE),
            W::RefIsNull,
            W::I32Eqz,
            W::BrIf(0),
            W::End,
        ]);
    }
    Ok(vec![PAYLOAD; 5])
}

impl Wait {
    fn emit<R: Read + Seek>(
        self,
        layout: Layout,
        condition: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let timed = matches!(self, Self::Timed | Self::Nanos | Self::Until);
        let interruptible = self != Self::Uninterruptibly;
        let lock = match self {
            Self::Interruptibly | Self::Uninterruptibly => 1,
            Self::Nanos | Self::Until => 2,
            Self::Timed => 3,
        };
        let current = lock + 1;
        let conditions = lock + 2;
        let pending = lock + 3;
        let waiter = lock + 4;
        let depth = lock + 5;
        let outcome = lock + 6;
        let deadline = lock + 7;
        let now = lock + 8;

        if timed {
            self.deadline(deadline, now, linker, code)?;
        }
        code.extend(get(condition, LOCK, 0));
        code.extend([
            W::LocalSet(lock),
            W::Call(linker.current_thread()),
            W::LocalSet(current),
        ]);
        if interruptible {
            interrupt(layout, lock, current, None, linker, code);
        }
        check_owner(layout, lock, current, linker, code)?;
        let custom = sync(layout, linker);
        let long =
            linker.classes.builtin(layout.lock) == Some(Builtin::Concurrent(LongSynchronizer));
        let rw = linker.classes.builtin(layout.lock)
            == Some(Builtin::Concurrent(ReentrantReadWriteLock));
        let read_depth = if timed { lock + 9 } else { lock + 7 };
        let desc = if long { "(J)Z" } else { "(I)Z" };
        require_scheduler(linker, code);
        layout.ensure_queue(condition, WAITERS, 0, conditions, code);
        layout.ensure_queue(layout.lock, super::WAITERS, lock, pending, code);
        layout.new_waiter(current, false, code);
        code.extend([
            W::LocalSet(waiter),
            W::LocalGet(conditions),
            W::LocalGet(waiter),
            W::Call(linker.lock_queue(QueueOp::Append)),
        ]);
        code.extend(get(layout.lock, DEPTH, lock));
        if !long {
            code.push(W::I64ExtendI32S);
        }
        code.push(W::LocalSet(depth));
        if custom {
            let release = synchronizer::sync_call(layout.lock, "release", desc, linker)?;
            code.extend([W::LocalGet(lock), W::LocalGet(depth)]);
            if !long {
                code.push(W::I32WrapI64);
            }
            code.extend([
                W::Call(release),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(waiter),
                W::Call(linker.lock_queue(QueueOp::Detach)),
            ]);
            throw(Builtin::IllegalMonitorStateException, linker, code);
            code.push(W::End);
        } else {
            if rw {
                code.extend(get(layout.lock, read_write::READ_TOTAL, lock));
                code.push(W::LocalSet(read_depth));
                store(
                    layout.lock,
                    read_write::READ_TOTAL,
                    lock,
                    W::I32Const(0),
                    code,
                );
            }
            store(layout.lock, DEPTH, lock, W::I32Const(0), code);
            layout.release_owner(lock, linker, code);
        }

        // Only a still-enqueued condition waiter can cancel its condition wait.
        // A signal has already transferred the node to the lock's queue.
        code.extend([
            W::Block(BlockType::Empty),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
        ]);
        code.extend(get(layout.waiter, queue::QUEUE, waiter));
        code.extend([W::LocalGet(conditions), W::RefEq, W::I32Eqz, W::BrIf(2)]);
        if interruptible {
            code.extend(get(layout.thread, threads::INTERRUPTED, current));
            code.extend([
                W::If(BlockType::Empty),
                W::I32Const(INTERRUPTED),
                W::LocalSet(outcome),
                W::Br(2),
                W::End,
            ]);
        }
        if timed {
            clock(true, linker, code);
            code.extend([
                W::LocalGet(deadline),
                W::I64GeS,
                W::If(BlockType::Empty),
                W::I32Const(TIMED_OUT),
                W::LocalSet(outcome),
                W::Br(2),
                W::End,
            ]);
        }
        park(
            if timed {
                W::LocalGet(deadline)
            } else {
                W::I64Const(0)
            },
            interruptible,
            linker,
            code,
        );
        code.extend([W::Br(0), W::End, W::End]);
        transfer(waiter, pending, linker, code);
        code.push(W::End);

        // Reacquisition is uninterruptible and restores the full reentrant depth.
        code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
        code.extend(get(layout.queue, queue::HEAD, pending));
        code.extend([W::LocalGet(waiter), W::RefEq, W::If(BlockType::Empty)]);
        if custom {
            let acquire = synchronizer::sync_call(layout.lock, "tryAcquire", desc, linker)?;
            code.extend([W::LocalGet(lock), W::LocalGet(depth)]);
            if !long {
                code.push(W::I32WrapI64);
            }
            code.push(W::Call(acquire));
        } else {
            code.extend(get(layout.lock, OWNER, lock));
            code.push(W::RefIsNull);
            if rw {
                code.extend(get(layout.lock, read_write::READ_TOTAL, lock));
                code.extend([W::I32Eqz, W::I32And]);
            }
        }
        code.extend([W::BrIf(2), W::End]);
        store(
            layout.thread,
            threads::WAITING_SYNCHRONIZER,
            current,
            W::LocalGet(lock),
            code,
        );
        park(W::I64Const(0), false, linker, code);
        code.extend([W::Br(0), W::End, W::End]);
        store(
            layout.thread,
            threads::WAITING_SYNCHRONIZER,
            current,
            W::RefNull(NULL_REF),
            code,
        );
        code.extend([
            W::LocalGet(waiter),
            W::Call(linker.lock_queue(QueueOp::Detach)),
        ]);
        if !custom {
            set_owner(layout.lock, lock, W::LocalGet(current), linker, code);
            code.extend([
                W::LocalGet(lock),
                cast(layout.lock),
                W::LocalGet(depth),
                W::I32WrapI64,
                set(layout.lock, DEPTH),
            ]);
            if rw {
                store(
                    layout.lock,
                    read_write::READ_TOTAL,
                    lock,
                    W::LocalGet(read_depth),
                    code,
                );
            }
        }

        if interruptible {
            code.extend([
                W::LocalGet(outcome),
                W::I32Const(INTERRUPTED),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            store(
                layout.thread,
                threads::INTERRUPTED,
                current,
                W::I32Const(0),
                code,
            );
            throw(Builtin::InterruptedException, linker, code);
            code.push(W::End);
        }
        match self {
            Self::Timed | Self::Until => code.extend([W::LocalGet(outcome), W::I32Eqz]),
            Self::Nanos => {
                code.push(W::LocalGet(deadline));
                clock(true, linker, code);
                code.push(W::I64Sub);
            }
            _ => {}
        }
        let mut locals = vec![PAYLOAD; 5];
        locals.extend([ValType::I64, ValType::I32]);
        if timed {
            locals.extend([ValType::I64; 2]);
        }
        locals.push(ValType::I32);
        Ok(locals)
    }

    fn deadline<R: Read + Seek>(
        self,
        deadline: u32,
        now: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        match self {
            Self::Nanos => code.push(W::LocalGet(1)),
            Self::Timed => nanos(1, 2, linker, code)?,
            Self::Until => {
                let get_time = virtual_call(Builtin::Date, "getTime", "()J", linker)?;
                code.extend([W::LocalGet(1), W::Call(get_time), W::LocalSet(deadline)]);
                const MILLIS_TO_NANOS: i64 = 1_000_000;
                clock(false, linker, code);
                code.extend([
                    W::LocalSet(now),
                    W::LocalGet(deadline),
                    W::LocalGet(now),
                    W::I64LeS,
                    W::If(BlockType::Result(ValType::I64)),
                    W::I64Const(0),
                    W::Else,
                    W::LocalGet(deadline),
                    W::LocalGet(now),
                    W::I64Sub,
                    W::LocalTee(deadline),
                    W::I64Const(i64::MAX / MILLIS_TO_NANOS),
                    W::I64GtU,
                    W::If(BlockType::Result(ValType::I64)),
                    W::I64Const(i64::MAX),
                    W::Else,
                    W::LocalGet(deadline),
                    W::I64Const(MILLIS_TO_NANOS),
                    W::I64Mul,
                    W::End,
                    W::End,
                ]);
            }
            _ => unreachable!("untimed condition"),
        }
        code.extend([
            W::LocalTee(deadline),
            W::I64Const(0),
            W::LocalGet(deadline),
            W::I64Const(0),
            W::I64GtS,
            W::Select,
            W::LocalSet(deadline),
        ]);
        set_deadline(deadline, now, linker, code);
        Ok(())
    }
}

fn transfer<R: Read + Seek>(
    waiter: u32,
    pending: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(waiter),
        W::Call(linker.lock_queue(QueueOp::Detach)),
        W::LocalGet(pending),
        W::LocalGet(waiter),
        W::Call(linker.lock_queue(QueueOp::Append)),
    ]);
}
