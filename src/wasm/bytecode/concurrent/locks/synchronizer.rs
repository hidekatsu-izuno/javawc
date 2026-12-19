//! AbstractQueuedSynchronizer state and overridable acquisition/release hooks.

use super::*;
use crate::wasm::bytecode::boxing::Primitive;

const LONG: Builtin = Builtin::Concurrent(LongSynchronizer);
const THREAD: &str = "()Ljava/lang/Thread;";
const SET_THREAD: &str = "(Ljava/lang/Thread;)V";
const TEST_STATE: &str = "(I)Z";

pub(in crate::wasm::bytecode) const OWNER_FIELDS: &[ValType] = &[PAYLOAD];
pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::concurrent) enum Method {
    Init,
    LongInit,
    Owner(bool),
    State(bool),
    CompareState,
    Unsupported,
    Acquire(bool, Acquire),
    Release(bool),
    HasQueued(bool),
    FirstQueued,
    IsQueued,
    Predecessor,
    QueueLength,
    Queued(Option<bool>),
    Text,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (OwnableSynchronizer | QueuedSynchronizer, "<init>", "()V") => Self::Init,
        (OwnableSynchronizer, "getExclusiveOwnerThread", THREAD) => Self::Owner(false),
        (OwnableSynchronizer, "setExclusiveOwnerThread", SET_THREAD) => Self::Owner(true),
        (QueuedSynchronizer, "getState", "()I") => Self::State(false),
        (QueuedSynchronizer, "setState", "(I)V") => Self::State(true),
        (QueuedSynchronizer, "compareAndSetState", "(II)Z") => Self::CompareState,
        (QueuedSynchronizer, "tryAcquire" | "tryRelease" | "tryReleaseShared", TEST_STATE) => Self::Unsupported,
        (QueuedSynchronizer, "tryAcquireShared", "(I)I") => Self::Unsupported,
        (QueuedSynchronizer, "isHeldExclusively", "()Z") => Self::Unsupported,
        (QueuedSynchronizer, "acquire" | "acquireShared", "(I)V") => Self::Acquire(name == "acquireShared", Acquire::Lock),
        (QueuedSynchronizer, "acquireInterruptibly" | "acquireSharedInterruptibly", "(I)V") => Self::Acquire(name == "acquireSharedInterruptibly", Acquire::Interruptibly),
        (QueuedSynchronizer, "tryAcquireNanos" | "tryAcquireSharedNanos", "(IJ)Z") => Self::Acquire(name == "tryAcquireSharedNanos", Acquire::Timed),
        (QueuedSynchronizer, "release" | "releaseShared", TEST_STATE) => Self::Release(name == "releaseShared"),
        (LongSynchronizer, "<init>", "()V") => Self::LongInit,
        (LongSynchronizer, "getState", "()J") => Self::State(false),
        (LongSynchronizer, "setState", "(J)V") => Self::State(true),
        (LongSynchronizer, "compareAndSetState", "(JJ)Z") => Self::CompareState,
        (LongSynchronizer, "tryAcquire" | "tryRelease" | "tryReleaseShared", "(J)Z") => Self::Unsupported,
        (LongSynchronizer, "tryAcquireShared", "(J)J") => Self::Unsupported,
        (LongSynchronizer, "isHeldExclusively", "()Z") => Self::Unsupported,
        (LongSynchronizer, "acquire" | "acquireShared", "(J)V") => Self::Acquire(name == "acquireShared", Acquire::Lock),
        (LongSynchronizer, "acquireInterruptibly" | "acquireSharedInterruptibly", "(J)V") => Self::Acquire(name == "acquireSharedInterruptibly", Acquire::Interruptibly),
        (LongSynchronizer, "tryAcquireNanos" | "tryAcquireSharedNanos", "(JJ)Z") => Self::Acquire(name == "tryAcquireSharedNanos", Acquire::Timed),
        (LongSynchronizer, "release" | "releaseShared", "(J)Z") => Self::Release(name == "releaseShared"),
        (QueuedSynchronizer | LongSynchronizer, "hasQueuedThreads" | "hasContended", "()Z") => Self::HasQueued(name == "hasContended"),
        (QueuedSynchronizer | LongSynchronizer, "getFirstQueuedThread", THREAD) => Self::FirstQueued,
        (QueuedSynchronizer | LongSynchronizer, "isQueued", "(Ljava/lang/Thread;)Z") => Self::IsQueued,
        (QueuedSynchronizer | LongSynchronizer, "hasQueuedPredecessors", "()Z") => Self::Predecessor,
        (QueuedSynchronizer | LongSynchronizer, "getQueueLength", "()I") => Self::QueueLength,
        (QueuedSynchronizer | LongSynchronizer, "getQueuedThreads", COLLECTION) => Self::Queued(None),
        (QueuedSynchronizer | LongSynchronizer, "getExclusiveQueuedThreads", COLLECTION) => Self::Queued(Some(false)),
        (QueuedSynchronizer | LongSynchronizer, "getSharedQueuedThreads", COLLECTION) => Self::Queued(Some(true)),
        (QueuedSynchronizer | LongSynchronizer, "toString", "()Ljava/lang/String;") => Self::Text,
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Init | Self::Unsupported => PROTECTED,
            Self::Owner(_) | Self::State(_) | Self::CompareState => PROTECTED | FINAL,
            Self::LongInit | Self::Text => PUBLIC,
            _ => PUBLIC | FINAL,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let long = linker.classes.builtin(class) == Some(LONG);
        let layout = Layout::for_type(class, linker);
        Ok(match self {
            Self::Init | Self::LongInit => Vec::new(),
            Self::Owner(false) => {
                code.extend(get(class, OWNER, 0));
                Vec::new()
            }
            Self::Owner(true) => {
                set_owner(class, 0, W::LocalGet(1), linker, code);
                Vec::new()
            }
            Self::State(false) => {
                code.extend(get(class, DEPTH, 0));
                Vec::new()
            }
            Self::State(true) => {
                store(class, DEPTH, 0, W::LocalGet(1), code);
                Vec::new()
            }
            Self::CompareState => {
                code.extend(get(class, DEPTH, 0));
                code.extend([
                    W::LocalGet(1),
                    if long { W::I64Eq } else { W::I32Eq },
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                store(class, DEPTH, 0, W::LocalGet(2), code);
                code.extend([W::I32Const(1), W::Else, W::I32Const(0), W::End]);
                Vec::new()
            }
            Self::Unsupported => {
                throw(Builtin::UnsupportedOperationException, linker, code);
                Vec::new()
            }
            Self::Acquire(shared, mode) => acquire_sync(layout, shared, mode, linker, code)?,
            Self::Release(shared) => {
                let name = if shared {
                    "tryReleaseShared"
                } else {
                    "tryRelease"
                };
                let callback = sync_call(
                    layout.lock,
                    name,
                    if long { "(J)Z" } else { TEST_STATE },
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(callback),
                    W::LocalTee(2),
                    W::If(BlockType::Empty),
                ]);
                code.extend(get(layout.lock, WAITERS, 0));
                code.extend([
                    W::Call(linker.lock_queue(QueueOp::WakeFirst)),
                    W::End,
                    W::LocalGet(2),
                ]);
                vec![ValType::I32]
            }
            Self::HasQueued(true) => {
                code.extend(get(layout.lock, WAITERS, 0));
                code.extend([W::RefIsNull, W::I32Eqz]);
                Vec::new()
            }
            Self::HasQueued(false) | Self::QueueLength => {
                code.extend(get(layout.lock, WAITERS, 0));
                queue_count(layout, 1, code);
                if matches!(self, Self::HasQueued(false)) {
                    code.extend([W::I32Eqz, W::I32Eqz]);
                }
                vec![PAYLOAD]
            }
            Self::FirstQueued | Self::Predecessor => {
                first_thread(layout, 1, code);
                if matches!(self, Self::Predecessor) {
                    code.extend([
                        W::LocalTee(1),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::LocalGet(1),
                        W::Call(linker.current_thread()),
                        W::RefEq,
                        W::I32Eqz,
                        W::I32And,
                    ]);
                }
                vec![PAYLOAD]
            }
            Self::IsQueued => has_queued(layout, linker, code),
            Self::Queued(mode) => {
                code.extend(get(layout.lock, WAITERS, 0));
                queue_snapshot_mode(layout, queue::TAIL, queue::PREVIOUS, 1, mode, linker, code)?
            }
            Self::Text => text_with_state(layout, linker, code)?,
        })
    }
}

fn first_thread(layout: Layout, scratch: u32, code: &mut Vec<W<'static>>) {
    code.extend(get(layout.lock, WAITERS, 0));
    code.extend([
        W::LocalTee(scratch),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    code.extend(get(layout.queue, queue::HEAD, scratch));
    code.extend([
        W::LocalTee(scratch),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    code.extend(get(layout.waiter, queue::THREAD, scratch));
    code.extend([W::End, W::End]);
}

fn acquire_sync<R: Read + Seek>(
    layout: Layout,
    shared: bool,
    mode: Acquire,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let timed = mode == Acquire::Timed;
    let current = if timed { 3 } else { 2 };
    let wait = Wait {
        lock: 0,
        current,
        queue: current + 1,
        waiter: current + 2,
        deadline: current + 4,
        now: current + 5,
    };
    let failure = current + 3;
    let long = linker.classes.builtin(layout.lock) == Some(LONG);
    let callback = if shared {
        sync_call(
            layout.lock,
            "tryAcquireShared",
            if long { "(J)J" } else { "(I)I" },
            linker,
        )?
    } else {
        sync_call(
            layout.lock,
            "tryAcquire",
            if long { "(J)Z" } else { TEST_STATE },
            linker,
        )?
    };
    let mut locals = vec![PAYLOAD; 4];
    if timed {
        locals.extend([ValType::I64; 2]);
        code.extend([W::LocalGet(2), W::LocalSet(wait.deadline)]);
    }
    acquire_with(
        layout,
        mode,
        shared,
        wait,
        linker,
        code,
        |eligibility, linker, code| {
            if let Eligibility::Head { queue, waiter } = eligibility {
                code.extend(get(layout.queue, queue::HEAD, queue));
                code.extend([
                    W::LocalGet(waiter),
                    W::RefEq,
                    W::If(BlockType::Result(ValType::I32)),
                    W::Block(BlockType::Result(ValType::I32)),
                ]);
                exceptions::open_catch(code);
                invoke_acquire(callback, shared, long, code);
                code.push(W::Br(2));
                exceptions::close_catch(code);
                code.push(W::LocalSet(failure));
                cancel_wait(layout, 0, queue, waiter, linker, code);
                code.extend([
                    W::LocalGet(failure),
                    W::Throw(exceptions::TAG),
                    W::End,
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            } else {
                invoke_acquire(callback, shared, long, code);
            }
            Ok(())
        },
    )?;
    Ok(locals)
}

pub(super) fn sync_call<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    Ok(linker
        .virtual_call(
            class,
            &MethodRef {
                class: linker.classes.name(class).into(),
                name: name.into(),
                descriptor: descriptor.into(),
            },
            false,
        )?
        .0)
}

fn invoke_acquire(callback: u32, shared: bool, long: bool, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(callback)]);
    if shared && long {
        code.extend([W::I64Const(0), W::I64GeS]);
    } else if shared {
        code.extend([W::I32Const(0), W::I32GeS]);
    }
}

fn text_with_state<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (display, _) = linker.special_call(
        layout.lock,
        &MethodRef {
            class: Builtin::Object.name().into(),
            name: "toString".into(),
            descriptor: "()Ljava/lang/String;".into(),
        },
        false,
    )?;
    let long = linker.classes.builtin(layout.lock) == Some(LONG);
    let number = linker.call(
        layout.lock,
        &MethodRef {
            class: Builtin::Wrapper(if long {
                Primitive::Long
            } else {
                Primitive::Int
            })
            .name()
            .into(),
            name: "toString".into(),
            descriptor: if long {
                "(J)Ljava/lang/String;"
            } else {
                "(I)Ljava/lang/String;"
            }
            .into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(display),
        W::Call(concat::word("[State = ", linker)),
    ]);
    code.extend(get(layout.lock, DEPTH, 0));
    code.extend([W::Call(number), W::Call(concat::word(", ", linker))]);
    code.extend(get(layout.lock, WAITERS, 0));
    queue_count(layout, 1, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("empty queue]", linker)),
        W::Else,
        W::Call(concat::word("nonempty queue]", linker)),
        W::End,
        W::Call(linker.concatenate_strings(5)),
    ]);
    Ok(vec![PAYLOAD])
}
