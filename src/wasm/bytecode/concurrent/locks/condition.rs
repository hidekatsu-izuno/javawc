//! Conditions release the lock, transfer a waiter, then restore its hold count.

use super::*;

const LOCK: u32 = 0;
const WAITERS: u32 = 1;
const TIMED_OUT: i32 = 1;
const INTERRUPTED: i32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::concurrent) enum Method {
    New,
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
        (Lock | ReentrantLock, "newCondition", CONDITION) => Self::New,
        (ReentrantLock, "hasWaiters", "(Ljava/util/concurrent/locks/Condition;)Z") => Self::Observe(Observation::HasWaiters),
        (ReentrantLock, "getWaitQueueLength", "(Ljava/util/concurrent/locks/Condition;)I") => Self::Observe(Observation::Count),
        (ReentrantLock, "getWaitingThreads", "(Ljava/util/concurrent/locks/Condition;)Ljava/util/Collection;") => Self::Observe(Observation::Threads),
        (Condition | LockCondition, "await", "()V") => Self::Await(Wait::Interruptibly),
        (Condition | LockCondition, "awaitUninterruptibly", "()V") => Self::Await(Wait::Uninterruptibly),
        (Condition | LockCondition, "awaitNanos", "(J)J") => Self::Await(Wait::Nanos),
        (Condition | LockCondition, "await", TIMED) => Self::Await(Wait::Timed),
        (Condition | LockCondition, "awaitUntil", "(Ljava/util/Date;)Z") => Self::Await(Wait::Until),
        (Condition | LockCondition, "signal" | "signalAll", "()V") => Self::Signal(name == "signalAll"),
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Await(_) | Self::Signal(_) => PUBLIC | FINAL,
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
        Ok(match self {
            Self::New => {
                let condition = linker.builtin_instance(Builtin::Concurrent(LockCondition));
                code.extend([
                    W::LocalGet(0),
                    W::RefNull(NULL_REF),
                    W::StructNew(condition),
                ]);
                Vec::new()
            }
            Self::Observe(observation) => observe(layout, observation, linker, code)?,
            Self::Await(wait) => wait.emit(layout, class, linker, code)?,
            Self::Signal(all) => signal(layout, class, all, linker, code),
        })
    }
}

fn observe<R: Read + Seek>(
    layout: Layout,
    observation: Observation,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let condition = linker.builtin_instance(Builtin::Concurrent(LockCondition));
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(condition)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    raise(Builtin::IllegalArgumentException, "not owner", linker, code);
    code.push(W::End);
    code.extend(get(condition, LOCK, 1));
    code.extend([W::LocalGet(0), W::RefEq, W::I32Eqz, W::If(BlockType::Empty)]);
    raise(Builtin::IllegalArgumentException, "Not owner", linker, code);
    code.extend([W::End, W::Call(linker.current_thread()), W::LocalSet(2)]);
    layout.require_owner(0, 2, linker, code);
    code.extend(get(condition, WAITERS, 1));
    if matches!(observation, Observation::Threads) {
        // Reuse the owner-check local for iteration after checking ownership.
        return queue_snapshot(layout, queue::HEAD, queue::NEXT, 2, linker, code);
    }
    queue_count(layout, 2, code);
    if matches!(observation, Observation::HasWaiters) {
        code.extend([W::I32Eqz, W::I32Eqz]);
    }
    Ok(vec![PAYLOAD])
}

fn signal<R: Read + Seek>(
    layout: Layout,
    condition: u32,
    all: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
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
    layout.require_owner(OWNER, CURRENT, linker, code);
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
    vec![PAYLOAD; 5]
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
        layout.require_owner(lock, current, linker, code);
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
        code.push(W::LocalSet(depth));
        store(layout.lock, DEPTH, lock, W::I32Const(0), code);
        layout.release_owner(lock, linker, code);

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
        code.extend(get(layout.lock, OWNER, lock));
        code.push(W::RefIsNull);
        code.extend(get(layout.queue, queue::HEAD, pending));
        code.extend([W::LocalGet(waiter), W::RefEq, W::I32And, W::BrIf(1)]);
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
        set_owner(layout.lock, lock, W::LocalGet(current), linker, code);
        store(layout.lock, DEPTH, lock, W::LocalGet(depth), code);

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
        locals.extend([ValType::I32; 2]);
        if timed {
            locals.extend([ValType::I64; 2]);
        }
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
