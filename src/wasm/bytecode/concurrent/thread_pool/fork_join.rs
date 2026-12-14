//! Fork/join pool lifecycle and submissions on the guest executor scheduler.
use super::scheduled::{REPEAT, SCHEDULE_CALLABLE, SCHEDULE_RUNNABLE};
use super::*;
use crate::java::classfile::ABSTRACT;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{exceptions, instant::static_call, link::NULL_REF, threads},
};

const DELEGATE: u32 = 0;
pub(super) const TASK_TAG: u32 = 1;
pub(super) const INTERRUPTIBLE: u32 = 2;
const PARALLELISM: u32 = 1;
const WORKER_FACTORY: u32 = 2;
const EXCEPTION_HANDLER: u32 = 3;
pub(super) const ASYNC: u32 = 4;
const COMMON: u32 = 5;
const NEXT_INDEX: u32 = 6;
pub(super) const HEAD: u32 = 7;
pub(super) const TAIL: u32 = 8;
pub(super) const QUIESCING: u32 = 9;
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
];
pub(super) const THREAD_POOL: u32 = threads::FIELDS.len() as u32;
const INDEX: u32 = THREAD_POOL + 1;
const FULL: &str = "(ILjava/util/concurrent/ForkJoinPool$ForkJoinWorkerThreadFactory;Ljava/lang/Thread$UncaughtExceptionHandler;Z)V";
const FACTORY_NAME: &str = "defaultForkJoinWorkerThreadFactory";
const POOL_TYPE: &str = "()Ljava/util/concurrent/ForkJoinPool;";
const NEW_WORKER: &str =
    "(Ljava/util/concurrent/ForkJoinPool;)Ljava/util/concurrent/ForkJoinWorkerThread;";
const WORKER_INIT: &str = "(Ljava/util/concurrent/ForkJoinPool;)V";
const RUN: &str = "(Ljava/lang/Runnable;)Ljava/util/concurrent/ForkJoinTask;";
const RUN_RESULT: &str =
    "(Ljava/lang/Runnable;Ljava/lang/Object;)Ljava/util/concurrent/ForkJoinTask;";
const CALL: &str = "(Ljava/util/concurrent/Callable;)Ljava/util/concurrent/ForkJoinTask;";
const GET: &str = "()Ljava/lang/Object;";
const TIMED_GET: &str = "(JLjava/util/concurrent/TimeUnit;)Ljava/lang/Object;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::concurrent) enum Method {
    Init(u32),
    Create(bool, bool),
    CommonSize,
    CurrentPool(bool),
    ManagedBlock,
    Read(u32),
    Abstract,
    Worker,
    WorkerInit,
    Adapt,
    Forward(&'static str, &'static str, u32),
    Schedule(&'static str, &'static str, u32),
    Shutdown(bool),
    Await,
    Close,
    Submit(&'static str, u32),
    Execute,
    Future(&'static str, &'static str, u32),
    Join(bool),
    TimedJoin(bool),
    Surplus,
    Tag(u32),
    Exception,
    Completed(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Pool(ForkPool), "<init>", "()V") => Self::Init(0),
        (Class::Pool(ForkPool), "<init>", "(I)V") => Self::Init(1),
        (Class::Pool(ForkPool), "<init>", FULL) => Self::Init(4),
        (Class::Pool(ForkPool), "commonPool", POOL_TYPE) => Self::Create(true,false),
        (Class::Pool(ForkPool), "getCommonPoolParallelism", "()I") => Self::CommonSize,
        (Class::Executors, "newWorkStealingPool", NEW_CACHED | NEW_FIXED) => Self::Create(false,descriptor==NEW_FIXED),
        (Class::Pool(ForkPool), "getFactory", "()Ljava/util/concurrent/ForkJoinPool$ForkJoinWorkerThreadFactory;") => Self::Read(WORKER_FACTORY),
        (Class::Pool(ForkPool), "getUncaughtExceptionHandler", "()Ljava/lang/Thread$UncaughtExceptionHandler;") => Self::Read(EXCEPTION_HANDLER),
        (Class::Pool(ForkPool), "getAsyncMode", "()Z") => Self::Read(ASYNC),
        (Class::Pool(ForkPool), "getParallelism", "()I") => Self::Read(PARALLELISM),
        (Class::Pool(ForkPool), "getPoolSize", "()I") => Self::Forward("getPoolSize","()I",0),
        (Class::Pool(ForkPool), "getActiveThreadCount" | "getRunningThreadCount", "()I") => Self::Forward("getActiveCount","()I",0),
        (Class::Pool(ForkPool), "execute", EXECUTE) => Self::Execute,
        (Class::Pool(ForkPool), "shutdown", "()V") => Self::Shutdown(false),
        (Class::Pool(ForkPool), "shutdownNow", "()Ljava/util/List;") => Self::Shutdown(true),
        (Class::Pool(ForkPool), "close", "()V") => Self::Close,
        (Class::Pool(ForkPool), "isShutdown", "()Z") => Self::Forward("isShutdown","()Z",0),
        (Class::Pool(ForkPool), "isTerminating", "()Z") => Self::Forward("isTerminating","()Z",0),
        (Class::Pool(ForkPool), "isTerminated", "()Z") => Self::Forward("isTerminated","()Z",0),
        (Class::Pool(ForkPool), "awaitTermination", WAIT) => Self::Await,
        (Class::Pool(ForkPool), "submit", RUN) => Self::Submit(RUN,1),
        (Class::Pool(ForkPool), "submit", RUN_RESULT) => Self::Submit(RUN_RESULT,2),
        (Class::Pool(ForkPool), "submit", CALL) => Self::Submit(CALL,1),
        (Class::Pool(ForkPool), "schedule", SCHEDULE_RUNNABLE) => Self::Schedule("schedule",SCHEDULE_RUNNABLE,3),
        (Class::Pool(ForkPool), "schedule", SCHEDULE_CALLABLE) => Self::Schedule("schedule",SCHEDULE_CALLABLE,3),
        (Class::Pool(ForkPool), "scheduleAtFixedRate", REPEAT) => Self::Schedule("scheduleAtFixedRate",REPEAT,4),
        (Class::Pool(ForkPool), "scheduleWithFixedDelay", REPEAT) => Self::Schedule("scheduleWithFixedDelay",REPEAT,4),
        (Class::Pool(ManagedBlocker), "isReleasable" | "block", "()Z") => Self::Abstract,
        (Class::Pool(ForkPool), "managedBlock", "(Ljava/util/concurrent/ForkJoinPool$ManagedBlocker;)V") => Self::ManagedBlock,
        (Class::Pool(ForkTask), "getPool", POOL_TYPE) => Self::CurrentPool(false),
        (Class::Pool(ForkTask), "inForkJoinPool", "()Z") => Self::CurrentPool(true),
        (Class::Pool(ForkFactory), "newThread", NEW_WORKER) => Self::Abstract,
        (Class::Pool(DefaultForkFactory), "newThread", NEW_WORKER) => Self::Worker,
        (Class::Pool(ForkThread), "<init>", WORKER_INIT) => Self::WorkerInit,
        (Class::Pool(ForkThread), "getPool", POOL_TYPE) => Self::Read(THREAD_POOL),
        (Class::Pool(ForkThread), "getPoolIndex", "()I") => Self::Read(INDEX),
        (Class::Pool(ForkAdapter), "newThread", "(Ljava/lang/Runnable;)Ljava/lang/Thread;") => Self::Adapt,
        (Class::Pool(ForkTask), "get", GET) => Self::Future("get",GET,0),
        (Class::Pool(ForkTask), "get", TIMED_GET) => Self::Future("get",TIMED_GET,2),
        (Class::Pool(ForkTask), "isDone", "()Z") => Self::Future("isDone","()Z",0),
        (Class::Pool(ForkTask), "isCancelled", "()Z") => Self::Future("isCancelled","()Z",0),
        (Class::Pool(ForkTask), "cancel", "(Z)Z") => Self::Future("cancel","(Z)Z",1),
        (Class::Pool(ForkTask), "join", GET) => Self::Join(false),
        (Class::Pool(ForkTask), "quietlyJoin", "()V") => Self::Join(true),
        (Class::Pool(ForkTask), "quietlyJoin" | "quietlyJoinUninterruptibly", WAIT) => Self::TimedJoin(name == "quietlyJoin"),
        (Class::Pool(ForkTask), "getSurplusQueuedTaskCount", "()I") => Self::Surplus,
        (Class::Pool(ForkTask), "isCompletedNormally" | "isCompletedAbnormally", "()Z") => Self::Completed(name == "isCompletedNormally"),
        (Class::Pool(ForkTask), "getException", "()Ljava/lang/Throwable;") => Self::Exception,
        (Class::Pool(ForkTask), "getForkJoinTaskTag", "()S") => Self::Tag(0),
        (Class::Pool(ForkTask), "setForkJoinTaskTag", "(S)S") => Self::Tag(1),
        (Class::Pool(ForkTask), "compareAndSetForkJoinTaskTag", "(SS)Z") => Self::Tag(2),
    }
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Create(..)
            | Self::CommonSize
            | Self::CurrentPool(_)
            | Self::ManagedBlock
            | Self::Surplus => PUBLIC | STATIC,
            Self::Join(_)
            | Self::TimedJoin(_)
            | Self::Completed(_)
            | Self::Exception
            | Self::Tag(_)
            | Self::Future("get" | "isDone" | "isCancelled", _, _) => {
                PUBLIC | crate::java::classfile::FINAL
            }
            Self::WorkerInit => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }
    pub(super) fn since(self) -> u16 {
        match self {
            Self::Schedule(..) => 25,
            Self::Close | Self::TimedJoin(_) => 19,
            _ => 8,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => unreachable!(),
            Self::Init(n) => return init_pool(class, n, linker, code),
            Self::Create(common, explicit) => return create(class, common, explicit, linker, code),
            Self::CurrentPool(test) => {
                let worker = linker.classes.load_builtin(builtin(ForkThread));
                code.extend([
                    W::Call(linker.current_thread()),
                    W::LocalTee(0),
                    W::RefTestNonNull(wasm_encoder::HeapType::Concrete(worker)),
                ]);
                if !test {
                    code.push(W::If(BlockType::Result(PAYLOAD)));
                    field(worker, THREAD_POOL, 0, code);
                    code.extend([W::Else, W::RefNull(NULL_REF), W::End]);
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::ManagedBlock => return managed_block(class, linker, code),
            Self::CommonSize => {
                code.push(W::Call(static_call(
                    class,
                    FORK_POOL,
                    "commonPool",
                    POOL_TYPE,
                    linker,
                )?));
                code.push(cast(class));
                code.push(W::StructGet {
                    struct_type_index: class,
                    field_index: PARALLELISM,
                });
            }
            Self::Read(index) => field(class, index, 0, code),
            Self::Worker => {
                let (worker, init) = construct(class, builtin(ForkThread), WORKER_INIT, linker)?;
                code.extend([
                    W::StructNewDefault(worker),
                    W::LocalTee(2),
                    W::LocalGet(1),
                    W::Call(init),
                    W::LocalGet(2),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::WorkerInit => init_worker(class, linker, code)?,
            Self::Adapt => {
                let pool = linker.classes.load_builtin(FORK_POOL);
                let thread = linker.classes.load_builtin(Builtin::Thread);
                field(class, 0, 0, code);
                code.push(W::LocalSet(2));
                field(pool, WORKER_FACTORY, 2, code);
                code.extend([
                    W::LocalGet(2),
                    W::Call(virtual_call(FORK_FACTORY, "newThread", NEW_WORKER, linker)?),
                    W::LocalTee(3),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                ]);
                store(thread, 3, threads::TARGET, W::LocalGet(1), code);
                field(pool, EXCEPTION_HANDLER, 2, code);
                code.extend([
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                ]);
                field(pool, EXCEPTION_HANDLER, 2, code);
                code.extend([
                    W::Call(virtual_call(
                        Builtin::Thread,
                        "setUncaughtExceptionHandler",
                        "(Ljava/lang/Thread$UncaughtExceptionHandler;)V",
                        linker,
                    )?),
                    W::End,
                    W::LocalGet(3),
                ]);
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Shutdown(now) => {
                field(class, COMMON, 0, code);
                code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                if now {
                    forward(
                        class,
                        builtin(Pool),
                        "shutdownNow",
                        "()Ljava/util/List;",
                        0,
                        linker,
                        code,
                    )?;
                    code.push(W::Drop);
                    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
                    field(class, HEAD, 0, code);
                    code.extend([W::RefIsNull, W::BrIf(1)]);
                    field(class, HEAD, 0, code);
                    code.extend([W::Call(linker.unlink_fork()), W::Br(0), W::End, W::End]);
                } else {
                    forward(class, builtin(Pool), "shutdown", "()V", 0, linker, code)?;
                }
                code.push(W::End);
                if now {
                    code.push(W::Call(static_call(
                        class,
                        Builtin::Collections(Collections::Collections),
                        "emptyList",
                        "()Ljava/util/List;",
                        linker,
                    )?));
                }
            }
            Self::Close => {
                field(class, COMMON, 0, code);
                code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                forward(
                    class,
                    super::super::executor::EXECUTOR_SERVICE,
                    "close",
                    "()V",
                    0,
                    linker,
                    code,
                )?;
                code.push(W::End);
            }
            Self::Await => {
                nonnull(2, linker, code);
                field(class, COMMON, 0, code);
                code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
                forward(
                    class,
                    builtin(Pool),
                    "awaitTermination",
                    WAIT,
                    2,
                    linker,
                    code,
                )?;
            }
            Self::Forward(name, desc, args) => {
                forward(class, builtin(Pool), name, desc, args, linker, code)?
            }
            Self::Schedule(name, desc, args) => forward(
                class,
                builtin(ScheduledPool),
                name,
                desc,
                args,
                linker,
                code,
            )?,
            Self::Execute => {
                // A plain Runnable is tracked as a task but still reports
                // uncaught exceptions to the worker's handler.
                let task = builtin(ForkTask);
                let target = linker.classes.load_builtin(task);
                let submitted = linker.classes.load_builtin(builtin(SubmittedTask));
                code.push(W::LocalGet(1));
                linker.type_test(target, code);
                code.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(static_call(class, task, "adapt", RUN, linker)?),
                    W::LocalSet(1),
                ]);
                store(
                    submitted,
                    1,
                    fork_task::REPORT_FAILURE,
                    W::I32Const(1),
                    code,
                );
                code.extend([
                    W::End,
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        FORK_POOL,
                        "execute",
                        "(Ljava/util/concurrent/ForkJoinTask;)V",
                        linker,
                    )?),
                ]);
            }
            Self::Submit(desc, args) => {
                let task = builtin(ForkTask);
                let adapt = static_call(class, task, "adapt", desc, linker)?;
                code.push(W::LocalGet(0));
                // A Runnable that is already a fork/join task retains its identity.
                if desc == RUN {
                    code.push(W::LocalGet(1));
                    let target = linker.classes.load_builtin(task);
                    linker.type_test(target, code);
                    code.extend([W::If(BlockType::Result(PAYLOAD)), W::LocalGet(1), W::Else]);
                }
                if linker.classes.target_release() >= 25 {
                    let worker = static_call(class, task, "inForkJoinPool", "()Z", linker)?;
                    let interruptible =
                        static_call(class, task, "adaptInterruptible", desc, linker)?;
                    code.extend([W::Call(worker), W::If(BlockType::Result(PAYLOAD))]);
                    code.extend((1..=args).map(W::LocalGet));
                    code.extend([W::Call(adapt), W::Else]);
                    code.extend((1..=args).map(W::LocalGet));
                    code.extend([W::Call(interruptible), W::End]);
                } else {
                    code.extend((1..=args).map(W::LocalGet));
                    code.push(W::Call(adapt));
                }
                if desc == RUN {
                    code.push(W::End);
                }
                code.push(W::Call(virtual_call(
                    FORK_POOL,
                    "submit",
                    "(Ljava/util/concurrent/ForkJoinTask;)Ljava/util/concurrent/ForkJoinTask;",
                    linker,
                )?));
            }
            Self::Tag(arity) => {
                field(class, TASK_TAG, 0, code);
                if arity == 2 {
                    code.extend([
                        W::LocalGet(1),
                        W::I32Ne,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                        W::I32Const(1),
                    ]);
                }
                if arity > 0 {
                    code.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(arity),
                        W::I32Extend16S,
                        W::StructSet {
                            struct_type_index: class,
                            field_index: TASK_TAG,
                        },
                    ]);
                }
            }
            Self::Future("get", desc, args) => return task_get(class, desc, args, linker, code),
            Self::Future("cancel", desc, _) => {
                // Ordinary fork/join cancellation never interrupts the worker and
                // remains successful on subsequent calls to an already cancelled task.
                let future = Builtin::Concurrent(Class::Future);
                field(class, DELEGATE, 0, code);
                field(class, INTERRUPTIBLE, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::I32And,
                    W::Call(virtual_call(future, "cancel", desc, linker)?),
                    W::Drop,
                ]);
                forward(class, future, "isCancelled", "()Z", 0, linker, code)?;
            }
            Self::Future(name, desc, args) => forward(
                class,
                Builtin::Concurrent(Class::Future),
                name,
                desc,
                args,
                linker,
                code,
            )?,
            Self::Join(quiet) => return join(quiet, linker, code),
            Self::TimedJoin(interruptible) => {
                return timed_join(class, interruptible, linker, code);
            }
            Self::Surplus => return surplus(class, linker, code),
            Self::Exception | Self::Completed(_) => {
                let task = builtin(ForkTask);
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(task, "isDone", "()Z", linker)?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.push(if matches!(self, Self::Exception) {
                    W::RefNull(NULL_REF)
                } else {
                    W::I32Const(0)
                });
                code.extend([W::Return, W::End]);
                if let Self::Completed(normal) = self {
                    code.extend([
                        W::LocalGet(0),
                        W::Call(virtual_call(
                            task,
                            "getException",
                            "()Ljava/lang/Throwable;",
                            linker,
                        )?),
                        W::RefIsNull,
                    ]);
                    if !normal {
                        code.push(W::I32Eqz);
                    }
                } else {
                    exceptions::open_catch(code);
                    code.extend([
                        W::LocalGet(0),
                        W::Call(virtual_call(task, "get", GET, linker)?),
                        W::Drop,
                        W::RefNull(NULL_REF),
                        W::Return,
                    ]);
                    exceptions::close_catch(code);
                    unwrap_execution(1, linker, code);
                    code.push(W::LocalGet(1));
                    return Ok(vec![PAYLOAD]);
                }
            }
        }
        Ok(Vec::new())
    }
}

// Permit another worker to service submissions while a guest worker blocks.
// Use a delta on both entry and exit so overlapping blockers restore the
// correct capacity even when they return in a different order.
fn compensate<R: Read + Seek>(
    grow: bool,
    base: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let executor = builtin(Pool);
    let get = virtual_call(executor, "getCorePoolSize", "()I", linker)?;
    let core = virtual_call(executor, "setCorePoolSize", "(I)V", linker)?;
    let maximum = virtual_call(executor, "setMaximumPoolSize", "(I)V", linker)?;
    code.extend([
        W::LocalGet(base),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(base),
        W::Call(get),
        W::I32Const(if grow { 1 } else { -1 }),
        W::I32Add,
        W::LocalSet(base + 1),
    ]);
    let resize = |method| [W::LocalGet(base), W::LocalGet(base + 1), W::Call(method)];
    // The Java 25 delegate is a scheduled executor with an unbounded maximum.
    let fixed = linker.classes.target_release() < 25;
    if grow && fixed {
        code.extend(resize(maximum));
    }
    code.extend(resize(core));
    if !grow && fixed {
        code.extend(resize(maximum));
    }
    code.push(W::End);
    Ok(())
}

fn managed_block<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let blocker = builtin(ManagedBlocker);
    let ready = virtual_call(blocker, "isReleasable", "()Z", linker)?;
    let block = virtual_call(blocker, "block", "()Z", linker)?;
    nonnull(0, linker, code);
    code.extend([
        W::LocalGet(0),
        W::Call(ready),
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    compensated(class, 1, linker, code, |_, code| {
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(0),
            W::Call(block),
            W::BrIf(1),
            W::LocalGet(0),
            W::Call(ready),
            W::I32Eqz,
            W::BrIf(0),
            W::End,
            W::End,
        ]);
        Ok(())
    })?;
    Ok(COMPENSATION.to_vec())
}

pub(in crate::wasm::bytecode::concurrent) const COMPENSATION: &[ValType] =
    &[PAYLOAD, ValType::I32, PAYLOAD];

// A blocking body must fall through with an empty stack. Normal and exceptional
// exits share cleanup so a timeout or interrupt cannot strand an extra worker.
pub(in crate::wasm::bytecode::concurrent) fn compensated<R: Read + Seek>(
    class: u32,
    base: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
    body: impl FnOnce(&mut Linker<R>, &mut Vec<W<'static>>) -> Result<()>,
) -> Result<()> {
    let current = static_call(class, builtin(ForkTask), "getPool", POOL_TYPE, linker)?;
    let pool = linker.classes.load_builtin(FORK_POOL);
    let failure = base + 2;
    code.extend([
        W::Call(current),
        W::LocalTee(base),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(pool, DELEGATE, base, code);
    code.extend([
        W::LocalSet(base),
        W::End,
        W::RefNull(NULL_REF),
        W::LocalSet(failure),
    ]);
    compensate(true, base, linker, code)?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    body(linker, code)?;
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.extend([W::LocalSet(failure), W::End]);
    compensate(false, base, linker, code)?;
    code.extend([
        W::LocalGet(failure),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(failure),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(())
}

fn task_get<R: Read + Seek>(
    class: u32,
    desc: &'static str,
    args: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let future = Builtin::Concurrent(Class::Future);
    forward(class, future, "isDone", "()Z", 0, linker, code)?;
    if args == 2 {
        nonnull(2, linker, code);
        code.extend([W::LocalGet(1), W::I64Const(0), W::I64LeS, W::I32Or]);
    }
    code.push(W::If(BlockType::Empty));
    forward(class, future, "get", desc, args, linker, code)?;
    code.extend([W::Drop, W::Else]);
    compensated(class, args + 1, linker, code, |linker, code| {
        forward(class, future, "get", desc, args, linker, code)?;
        code.push(W::Drop);
        Ok(())
    })?;
    // Completion and result are independent: complete(value) can replace
    // a successful task's raw result even after the completion notification.
    code.extend([
        W::End,
        W::LocalGet(0),
        W::Call(virtual_call(
            builtin(ForkTask),
            "getRawResult",
            GET,
            linker,
        )?),
    ]);
    Ok(COMPENSATION.to_vec())
}

fn unwrap_execution<R: Read + Seek>(
    error: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let execution = linker.exception(Builtin::ExecutionException);
    code.extend([
        W::LocalTee(error),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(execution)),
        W::If(BlockType::Empty),
    ]);
    field(execution, exceptions::CAUSE_FIELD, error, code);
    code.extend([W::LocalSet(error), W::End]);
}

fn join<R: Read + Seek>(
    quiet: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let getter = virtual_call(builtin(ForkTask), "get", GET, linker)?;
    let interrupted = linker.exception(Builtin::InterruptedException);
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    exceptions::open_catch(code);
    code.extend([W::LocalGet(0), W::Call(getter), W::LocalSet(1), W::Br(3)]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(2),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(interrupted)),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::LocalSet(3),
        W::RefNull(NULL_REF),
        W::LocalSet(2),
        W::Br(1),
        W::End,
        W::End,
        W::End,
    ]);
    code.extend([
        W::LocalGet(3),
        W::If(BlockType::Empty),
        W::Call(linker.current_thread()),
        W::Call(virtual_call(Builtin::Thread, "interrupt", "()V", linker)?),
        W::End,
    ]);
    if !quiet {
        code.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(2),
        ]);
        unwrap_execution(2, linker, code);
        code.extend([
            W::LocalGet(2),
            W::Throw(exceptions::TAG),
            W::End,
            W::LocalGet(1),
        ]);
    }
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

fn forward<R: Read + Seek>(
    class: u32,
    target: Builtin,
    name: &str,
    descriptor: &str,
    args: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, DELEGATE, 0, code);
    code.extend((1..=args).map(W::LocalGet));
    code.push(W::Call(virtual_call(target, name, descriptor, linker)?));
    Ok(())
}

fn create<R: Read + Seek>(
    caller: u32,
    common: bool,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (pool, init) = construct(caller, FORK_POOL, FULL, linker)?;
    let result = u32::from(explicit);
    let global = common.then(|| linker.common_fork_pool(pool));
    if let Some(g) = global {
        code.extend([
            W::GlobalGet(g),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::GlobalGet(g),
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::Call(linker.initialize(pool)),
        W::StructNewDefault(pool),
        W::LocalTee(result),
    ]);
    if explicit {
        code.push(W::LocalGet(0));
    } else {
        code.push(W::Call(linker.import(Import::AvailableProcessors)));
        if common {
            code.extend([
                W::I32Const(1),
                W::I32Sub,
                W::LocalTee(result + 1),
                W::I32Const(1),
                W::LocalGet(result + 1),
                W::I32Const(1),
                W::I32GtS,
                W::Select,
            ]);
        }
    }
    code.extend([
        W::GlobalGet(linker.object_constant(FORK_POOL, FACTORY_NAME).index),
        W::RefNull(NULL_REF),
        W::I32Const(i32::from(!common)),
        W::Call(init),
    ]);
    if let Some(g) = global {
        store(pool, result, COMMON, W::I32Const(1), code);
        code.extend([W::LocalGet(result), W::GlobalSet(g)]);
    }
    code.push(W::LocalGet(result));
    Ok(vec![PAYLOAD, ValType::I32])
}

fn init_pool<R: Read + Seek>(
    class: u32,
    n: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if n == 0 {
        code.extend([
            W::Call(linker.import(Import::AvailableProcessors)),
            W::LocalSet(1),
        ]);
    }
    code.extend([
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Sub,
        W::I32Const(32767),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, linker, code);
    code.push(W::End);
    store(class, 0, PARALLELISM, W::LocalGet(1), code);
    if n == 4 {
        nonnull(2, linker, code);
        store(class, 0, WORKER_FACTORY, W::LocalGet(2), code);
        store(class, 0, EXCEPTION_HANDLER, W::LocalGet(3), code);
        store(class, 0, ASYNC, W::LocalGet(4), code);
    } else {
        code.push(W::Call(linker.initialize(class)));
        store(
            class,
            0,
            WORKER_FACTORY,
            W::GlobalGet(linker.object_constant(FORK_POOL, FACTORY_NAME).index),
            code,
        );
    }
    let (method, signature) = if linker.classes.target_release() >= 25 {
        (
            "newScheduledThreadPool",
            "(ILjava/util/concurrent/ThreadFactory;)Ljava/util/concurrent/ScheduledExecutorService;",
        )
    } else {
        ("newFixedThreadPool", NEW_FIXED_FACTORY)
    };
    let factory = static_call(
        class,
        Builtin::Concurrent(Class::Executors),
        method,
        signature,
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        W::LocalGet(0),
        W::StructNew(linker.builtin_instance(builtin(ForkAdapter))),
        W::Call(factory),
        W::StructSet {
            struct_type_index: class,
            field_index: DELEGATE,
        },
    ]);
    Ok(if n == 0 {
        vec![ValType::I32]
    } else {
        Vec::new()
    })
}

fn init_worker<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let pool = linker.classes.load_builtin(FORK_POOL);
    let thread = linker.classes.load_builtin(Builtin::Thread);
    nonnull(1, linker, code);
    let init = linker
        .construct(
            class,
            &MethodRef {
                class: Builtin::Thread.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            thread,
            class,
        )?
        .expect("thread constructor");
    code.extend([W::LocalGet(0), W::Call(init)]);
    store(thread, 0, threads::DAEMON, W::I32Const(1), code);
    store(class, 0, THREAD_POOL, W::LocalGet(1), code);
    code.extend([W::LocalGet(0), cast(class)]);
    field(pool, NEXT_INDEX, 1, code);
    code.extend([
        W::StructSet {
            struct_type_index: class,
            field_index: INDEX,
        },
        W::LocalGet(1),
        cast(pool),
    ]);
    field(pool, NEXT_INDEX, 1, code);
    code.extend([
        W::I32Const(1),
        W::I32Add,
        W::StructSet {
            struct_type_index: pool,
            field_index: NEXT_INDEX,
        },
    ]);
    Ok(())
}

// Reserve more tasks for stealing when a smaller fraction of the pool is active.
fn surplus<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let pool = linker.classes.load_builtin(FORK_POOL);
    let delegate = linker.classes.load_builtin(builtin(Pool));
    code.extend([
        W::Call(static_call(
            class,
            builtin(ForkTask),
            "getPool",
            POOL_TYPE,
            linker,
        )?),
        W::LocalTee(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::Call(static_call(
            class,
            builtin(ForkTask),
            "getQueuedTaskCount",
            "()I",
            linker,
        )?),
    ]);
    field(pool, PARALLELISM, 0, code);
    code.push(W::LocalSet(1));
    field(pool, DELEGATE, 0, code);
    code.extend([
        cast(delegate),
        W::StructGet {
            struct_type_index: delegate,
            field_index: ACTIVE,
        },
    ]);
    field(pool, QUIESCING, 0, code);
    code.extend([
        W::I32Sub,
        W::LocalSet(2),
        W::Block(BlockType::Result(ValType::I32)),
    ]);
    for (shift, reserve) in [(1, 0), (2, 1), (3, 2), (4, 4)] {
        code.extend([
            W::I32Const(reserve),
            W::LocalGet(2),
            W::LocalGet(1),
            W::I32Const(shift),
            W::I32ShrU,
            W::I32GtS,
            W::BrIf(0),
            W::Drop,
        ]);
    }
    code.extend([W::I32Const(8), W::End, W::I32Sub]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}

// A quiet join observes completion without calling an overridable getRawResult.
// Retry interrupted waits against the original deadline, restoring interruption
// only after the delegate has stopped waiting.
fn timed_join<R: Read + Seek>(
    class: u32,
    interruptible: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::concurrent::future_task::clock;
    const ERROR: u32 = 6;
    const RESTORE: u32 = 7;
    const START: u32 = 8;
    const DURATION: u32 = 9;
    const RESULT: u32 = 10;
    let future = Builtin::Concurrent(Class::Future);
    nonnull(2, linker, code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(virtual_call(UNIT, "toNanos", "(J)J", linker)?),
        W::LocalSet(DURATION),
    ]);
    let done = |linker: &mut Linker<R>, code: &mut Vec<W<'static>>| -> Result<()> {
        forward(class, future, "isDone", "()Z", 0, linker, code)?;
        code.extend([W::If(BlockType::Empty), W::I32Const(1), W::Return, W::End]);
        Ok(())
    };
    // JDK 21 tests interruption first. JDK 25 favors a completed task.
    let completion_first = linker.classes.target_release() >= 25;
    if completion_first {
        done(linker, code)?;
    }
    if interruptible {
        code.extend([
            W::Call(static_call(
                class,
                Builtin::Thread,
                "interrupted",
                "()Z",
                linker,
            )?),
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::InterruptedException, linker, code);
        code.push(W::End);
    }
    if !completion_first {
        done(linker, code)?;
    }
    code.extend([
        W::LocalGet(DURATION),
        W::I64Const(0),
        W::I64LeS,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    clock(linker, code);
    code.push(W::LocalSet(START));
    let nanos = linker.object_constant(UNIT, "NANOSECONDS");
    code.extend([
        W::Call(linker.initialize(nanos.owner)),
        W::GlobalGet(nanos.index),
        W::LocalSet(2),
    ]);
    compensated(class, 3, linker, code, |linker, code| {
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(DURATION),
        ]);
        clock(linker, code);
        code.extend([W::LocalGet(START), W::I64Sub, W::I64Sub, W::LocalSet(1)]);
        exceptions::open_catch(code);
        forward(class, future, "get", TIMED_GET, 2, linker, code)?;
        code.extend([W::Drop, W::I32Const(1), W::LocalSet(RESULT), W::Br(3)]);
        exceptions::close_catch(code);
        code.push(W::LocalSet(ERROR));
        let test = |ty, linker: &mut Linker<R>, code: &mut Vec<W<'static>>| {
            let id = linker.exception(ty);
            code.extend([
                W::LocalGet(ERROR),
                W::RefTestNonNull(wasm_encoder::HeapType::Concrete(id)),
            ]);
        };
        if !interruptible {
            test(Builtin::InterruptedException, linker, code);
            code.extend([
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::LocalSet(RESTORE),
                W::Br(1),
                W::End,
            ]);
        }
        test(Builtin::TimeoutException, linker, code);
        code.push(W::BrIf(1));
        test(Builtin::ExecutionException, linker, code);
        test(Builtin::CancellationException, linker, code);
        code.extend([
            W::I32Or,
            W::LocalTee(RESULT),
            W::BrIf(1),
            W::LocalGet(ERROR),
            W::Throw(exceptions::TAG),
            W::End,
            W::End,
        ]);
        Ok(())
    })?;
    if !interruptible {
        code.push(W::LocalGet(RESTORE));
        if linker.classes.target_release() == 21 {
            // JDK 21 restores the interrupt on completion but not timeout.
            code.extend([W::LocalGet(RESULT), W::I32And]);
        }
        code.extend([
            W::If(BlockType::Empty),
            W::Call(linker.current_thread()),
            W::Call(virtual_call(Builtin::Thread, "interrupt", "()V", linker)?),
            W::End,
        ]);
    }
    code.push(W::LocalGet(RESULT));
    let mut locals = COMPENSATION.to_vec();
    locals.extend([
        PAYLOAD,
        ValType::I32,
        ValType::I64,
        ValType::I64,
        ValType::I32,
    ]);
    Ok(locals)
}
