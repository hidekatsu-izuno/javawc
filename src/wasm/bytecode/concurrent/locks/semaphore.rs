//! Semaphore permits and fair admission through the shared synchronizer queue.

use super::*;

const SYNC: Builtin = Builtin::Concurrent(SemaphoreSync);
const AQS: Builtin = Builtin::Concurrent(QueuedSynchronizer);
const PERMIT_SYNC: u32 = 0;
const MULTI_TIMED: &str = "(IJLjava/util/concurrent/TimeUnit;)Z";
const TEXT: &str = "()Ljava/lang/String;";
pub(super) const FIELDS: &[ValType] = &[PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::concurrent) enum Method {
    Init(bool),
    InitSync,
    Acquire(Acquire, bool),
    TryAcquire(bool),
    Release(bool),
    Available,
    Reduce,
    Drain,
    Fair,
    Queue(&'static str, &'static str),
    Text,
    TryAcquireShared(bool),
    TryReleaseShared,
    ReduceSync,
    DrainSync,
    GetPermits,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Semaphore, "<init>", "(I)V" | "(IZ)V") => Self::Init(descriptor == "(IZ)V"),
        (Semaphore, "acquire" | "acquireUninterruptibly", "()V" | "(I)V") => Self::Acquire(if name == "acquire" { Acquire::Interruptibly } else { Acquire::Lock }, descriptor == "(I)V"),
        (Semaphore, "tryAcquire", "()Z" | "(I)Z") => Self::TryAcquire(descriptor == "(I)Z"),
        (Semaphore, "tryAcquire", TIMED | MULTI_TIMED) => Self::Acquire(Acquire::Timed, descriptor == MULTI_TIMED),
        (Semaphore, "release", "()V" | "(I)V") => Self::Release(descriptor == "(I)V"),
        (Semaphore, "availablePermits", "()I") => Self::Available,
        (Semaphore, "reducePermits", "(I)V") => Self::Reduce,
        (Semaphore, "drainPermits", "()I") => Self::Drain,
        (Semaphore, "isFair", "()Z") => Self::Fair,
        (Semaphore, "hasQueuedThreads", "()Z") => Self::Queue("hasQueuedThreads", "()Z"),
        (Semaphore, "getQueueLength", "()I") => Self::Queue("getQueueLength", "()I"),
        (Semaphore, "getQueuedThreads", COLLECTION) => Self::Queue("getQueuedThreads", COLLECTION),
        (Semaphore, "toString", TEXT) => Self::Text,
        (SemaphoreSync | SemaphoreFair | SemaphoreNonfair, "<init>", "(I)V") => Self::InitSync,
        (SemaphoreSync, "nonfairTryAcquireShared", "(I)I") => Self::TryAcquireShared(false),
        (SemaphoreFair | SemaphoreNonfair, "tryAcquireShared", "(I)I") => Self::TryAcquireShared(class == SemaphoreFair),
        (SemaphoreSync, "tryReleaseShared", "(I)Z") => Self::TryReleaseShared,
        (SemaphoreSync, "reducePermits", "(I)V") => Self::ReduceSync,
        (SemaphoreSync, "drainPermits", "()I") => Self::DrainSync,
        (SemaphoreSync, "getPermits", "()I") => Self::GetPermits,
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::InitSync => 0,
            Self::TryAcquireShared(_) => PROTECTED,
            Self::TryReleaseShared => PROTECTED | FINAL,
            Self::ReduceSync | Self::DrainSync | Self::GetPermits => FINAL,
            Self::Queue("getQueuedThreads", _) | Self::Reduce => PROTECTED,
            Self::Queue(_, _) => PUBLIC | FINAL,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let synchronizer = linker.classes.load_builtin(AQS);
        match self {
            Self::Init(choose_fair) => {
                let nonfair = linker.builtin_instance(Builtin::Concurrent(SemaphoreNonfair));
                code.extend([W::LocalGet(0), cast(class)]);
                if choose_fair {
                    let fair = linker.builtin_instance(Builtin::Concurrent(SemaphoreFair));
                    code.extend([W::LocalGet(2), W::If(BlockType::Result(PAYLOAD))]);
                    new_sync(fair, code);
                    code.push(W::Else);
                    new_sync(nonfair, code);
                    code.push(W::End);
                } else {
                    new_sync(nonfair, code);
                }
                code.push(set(class, PERMIT_SYNC));
            }
            Self::InitSync => store(synchronizer, DEPTH, 0, W::LocalGet(1), code),
            Self::Acquire(mode, multi) => {
                let (name, descriptor) = match mode {
                    Acquire::Lock => ("acquireShared", "(I)V"),
                    Acquire::Interruptibly => ("acquireSharedInterruptibly", "(I)V"),
                    Acquire::Timed => ("tryAcquireSharedNanos", "(IJ)Z"),
                    Acquire::Immediate => unreachable!(),
                };
                permits(class, multi, linker, code);
                if mode == Acquire::Timed {
                    let time = 1 + u32::from(multi);
                    nanos(time, time + 1, linker, code)?;
                }
                code.push(W::Call(sync_call(AQS, name, descriptor, linker)?));
            }
            Self::TryAcquire(multi) => {
                permits(class, multi, linker, code);
                code.extend([
                    W::Call(sync_call(SYNC, "nonfairTryAcquireShared", "(I)I", linker)?),
                    W::I32Const(0),
                    W::I32GeS,
                ]);
            }
            Self::Release(multi) => {
                permits(class, multi, linker, code);
                code.extend([
                    W::Call(sync_call(AQS, "releaseShared", "(I)Z", linker)?),
                    W::Drop,
                ]);
            }
            Self::Available | Self::Drain => {
                code.extend(get(class, PERMIT_SYNC, 0));
                let method = if matches!(self, Self::Available) {
                    "getPermits"
                } else {
                    "drainPermits"
                };
                code.push(W::Call(sync_call(SYNC, method, "()I", linker)?));
            }
            Self::Reduce => {
                permits(class, true, linker, code);
                code.push(W::Call(sync_call(SYNC, "reducePermits", "(I)V", linker)?));
            }
            Self::Fair => {
                let fair = linker
                    .classes
                    .load_builtin(Builtin::Concurrent(SemaphoreFair));
                code.extend(get(class, PERMIT_SYNC, 0));
                code.push(W::RefTestNonNull(wasm_encoder::HeapType::Concrete(fair)));
            }
            Self::Queue(name, descriptor) => {
                code.extend(get(class, PERMIT_SYNC, 0));
                code.push(W::Call(sync_call(AQS, name, descriptor, linker)?));
            }
            Self::Text => text(class, linker, code)?,
            Self::TryAcquireShared(fair) => {
                return acquire_shared(class, synchronizer, fair, linker, code);
            }
            Self::TryReleaseShared | Self::ReduceSync => {
                return adjust_permits(
                    synchronizer,
                    matches!(self, Self::TryReleaseShared),
                    linker,
                    code,
                );
            }
            Self::GetPermits => code.extend(get(synchronizer, DEPTH, 0)),
            Self::DrainSync => {
                code.extend(get(synchronizer, DEPTH, 0));
                store(synchronizer, DEPTH, 0, W::I32Const(0), code);
            }
        }
        Ok(vec![])
    }
}

fn permits<R: Read + Seek>(
    class: u32,
    multi: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if multi {
        code.extend([
            W::LocalGet(1),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IllegalArgumentException, linker, code);
        code.push(W::End);
    }
    code.extend(get(class, PERMIT_SYNC, 0));
    code.push(if multi {
        W::LocalGet(1)
    } else {
        W::I32Const(1)
    });
}

fn new_sync(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::LocalGet(1),
        W::StructNew(class),
    ]);
}

fn sync_call<R: Read + Seek>(
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let caller = linker.classes.load_builtin(SYNC);
    let method = MethodRef {
        class: owner.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(caller, &method, false)?.0)
}

fn acquire_shared<R: Read + Seek>(
    class: u32,
    synchronizer: u32,
    fair: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if fair {
        let target = MethodRef {
            class: AQS.name().into(),
            name: "hasQueuedPredecessors".into(),
            descriptor: "()Z".into(),
        };
        code.extend([
            W::LocalGet(0),
            W::Call(linker.virtual_call(class, &target, false)?.0),
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::Return,
            W::End,
        ]);
    }
    code.extend(get(synchronizer, DEPTH, 0));
    code.extend([
        W::LocalGet(1),
        W::I32Sub,
        W::LocalTee(2),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
    ]);
    store(synchronizer, DEPTH, 0, W::LocalGet(2), code);
    code.extend([W::End, W::LocalGet(2)]);
    Ok(vec![ValType::I32])
}

fn adjust_permits<R: Read + Seek>(
    synchronizer: u32,
    release: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend(get(synchronizer, DEPTH, 0));
    code.extend([
        W::LocalTee(2),
        W::LocalGet(1),
        if release { W::I32Add } else { W::I32Sub },
        W::LocalTee(3),
        W::LocalGet(2),
        if release { W::I32LtS } else { W::I32GtS },
        W::If(BlockType::Empty),
    ]);
    let message = if release {
        "Maximum permit count exceeded"
    } else {
        "Permit count underflow"
    };
    raise(Builtin::Error, message, linker, code);
    code.push(W::End);
    store(synchronizer, DEPTH, 0, W::LocalGet(3), code);
    if release {
        code.push(W::I32Const(1));
    }
    Ok(vec![ValType::I32; 2])
}

fn text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (base, _) = linker.special_call(
        class,
        &MethodRef {
            class: "java/lang/Object".into(),
            name: "toString".into(),
            descriptor: TEXT.into(),
        },
        false,
    )?;
    let number = linker.call(
        class,
        &MethodRef {
            class: "java/lang/String".into(),
            name: "valueOf".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(base),
        W::Call(concat::word("[Permits = ", linker)),
    ]);
    code.extend(get(class, PERMIT_SYNC, 0));
    code.extend([
        W::Call(sync_call(SYNC, "getPermits", "()I", linker)?),
        W::Call(number),
        W::Call(concat::word("]", linker)),
        W::Call(linker.concatenate_strings(4)),
    ]);
    Ok(())
}
