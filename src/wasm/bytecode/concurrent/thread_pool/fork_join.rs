//! Fork/join pool lifecycle and submissions on the guest executor scheduler.
use super::scheduled::{REPEAT, SCHEDULE_CALLABLE, SCHEDULE_RUNNABLE};
use super::*;
use crate::java::classfile::ABSTRACT;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{Value, exceptions, instant::static_call, link::NULL_REF, threads},
};

const DELEGATE: u32 = 0;
const PARALLELISM: u32 = 1;
const WORKER_FACTORY: u32 = 2;
const EXCEPTION_HANDLER: u32 = 3;
const ASYNC: u32 = 4;
const COMMON: u32 = 5;
const NEXT_INDEX: u32 = 6;
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
];
const THREAD_POOL: u32 = threads::FIELDS.len() as u32;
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
    Future(&'static str, &'static str, u32),
    Join,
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
        (Class::Pool(ForkPool), "execute", EXECUTE) => Self::Forward("execute",EXECUTE,1),
        (Class::Pool(ForkPool), "shutdown", "()V") => Self::Shutdown(false),
        (Class::Pool(ForkPool), "shutdownNow", "()Ljava/util/List;") => Self::Shutdown(true),
        (Class::Pool(ForkPool), "close", "()V") => Self::Close,
        (Class::Pool(ForkPool), "isShutdown", "()Z") => Self::Forward("isShutdown","()Z",0),
        (Class::Pool(ForkPool), "isTerminating", "()Z") => Self::Forward("isTerminating","()Z",0),
        (Class::Pool(ForkPool), "isTerminated", "()Z") => Self::Forward("isTerminated","()Z",0),
        (Class::Pool(ForkPool), "awaitTermination", WAIT) => Self::Await,
        (Class::Pool(ForkPool), "submit", RUN) => Self::Submit("(Ljava/lang/Runnable;)Ljava/util/concurrent/Future;",1),
        (Class::Pool(ForkPool), "submit", RUN_RESULT) => Self::Submit("(Ljava/lang/Runnable;Ljava/lang/Object;)Ljava/util/concurrent/Future;",2),
        (Class::Pool(ForkPool), "submit", CALL) => Self::Submit("(Ljava/util/concurrent/Callable;)Ljava/util/concurrent/Future;",1),
        (Class::Pool(ForkPool), "schedule", SCHEDULE_RUNNABLE) => Self::Schedule("schedule",SCHEDULE_RUNNABLE,3),
        (Class::Pool(ForkPool), "schedule", SCHEDULE_CALLABLE) => Self::Schedule("schedule",SCHEDULE_CALLABLE,3),
        (Class::Pool(ForkPool), "scheduleAtFixedRate", REPEAT) => Self::Schedule("scheduleAtFixedRate",REPEAT,4),
        (Class::Pool(ForkPool), "scheduleWithFixedDelay", REPEAT) => Self::Schedule("scheduleWithFixedDelay",REPEAT,4),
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
        (Class::Pool(ForkTask), "join", GET) => Self::Join,
    }
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Create(..) | Self::CommonSize => PUBLIC | STATIC,
            Self::WorkerInit => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }
    pub(super) fn since(self) -> u16 {
        match self {
            Self::Schedule(..) => 25,
            Self::Close => 19,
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
            Self::Submit(desc, args) => {
                forward(
                    class,
                    super::super::executor::EXECUTOR_SERVICE,
                    "submit",
                    desc,
                    args,
                    linker,
                    code,
                )?;
                code.push(W::StructNew(
                    linker.builtin_instance(builtin(SubmittedTask)),
                ));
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
            Self::Join => {
                exceptions::open_catch(code);
                forward(
                    class,
                    Builtin::Concurrent(Class::Future),
                    "get",
                    GET,
                    0,
                    linker,
                    code,
                )?;
                code.push(W::Return);
                exceptions::close_catch(code);
                let execution = linker.exception(Builtin::ExecutionException);
                code.extend([
                    W::LocalTee(1),
                    W::RefTestNonNull(wasm_encoder::HeapType::Concrete(execution)),
                    W::If(BlockType::Empty),
                ]);
                field(execution, exceptions::CAUSE_FIELD, 1, code);
                code.extend([
                    W::Throw(exceptions::TAG),
                    W::End,
                    W::LocalGet(1),
                    W::Throw(exceptions::TAG),
                ]);
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(Vec::new())
    }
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
    let global = common.then(|| {
        linker.builtin_global("java/util/concurrent/ForkJoinPool/common", Value::Ref(pool))
    });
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
