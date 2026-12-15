//! Java 21 and 25 structured concurrency. Each fork runs on a scheduler-managed virtual thread.
use super::*;
mod config;
pub(super) mod legacy;
pub(in crate::wasm::bytecode) use legacy::LEGACY_FIELDS;

fn scope_type<R: Read + Seek>(linker: &Linker<R>) -> Builtin {
    ty(if linker.classes.target_release() == 21 {
        Scope
    } else {
        ScopeImpl
    })
}
fn task_type<R: Read + Seek>(linker: &Linker<R>) -> Builtin {
    ty(if linker.classes.target_release() == 21 {
        LegacySubtask
    } else {
        SubtaskImpl
    })
}
use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{
    collections, concat,
    documents::{nonnull, virtual_call},
    sam, threads,
};
use wasm_encoder::ValType::I32;

const fn ty(kind: Class) -> Builtin {
    Builtin::Concurrent(kind)
}
pub(in crate::wasm::bytecode) const STATES: [&str; 3] = ["UNAVAILABLE", "SUCCESS", "FAILED"];
pub(super) const SCOPE_FIELDS: &[ValType] = &[
    PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I32, I32, I32, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I32,
    PAYLOAD, I32,
];
const OWNER: u32 = 0;
const BINDINGS: u32 = 1;
const JOINER: u32 = 2;
const HEAD: u32 = 3;
const PHASE: u32 = 4;
const STOPPED: u32 = 5;
const ACTIVE: u32 = 6;
const SIGNAL: u32 = 7;
const THREAD_FACTORY: u32 = 8;
const NAME: u32 = 9;
const TIMER: u32 = 10;
const EXPIRED: u32 = 11;
const PREVIOUS: u32 = 12;
const DETACHED: u32 = 13;
const LIST: Builtin = Builtin::Collections(collections::Class::ArrayList);

pub(super) const TASK_FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I32, I32];
const SCOPE: u32 = 0;
const WORK: u32 = 1;
const NEXT: u32 = 2;
const THREAD: u32 = 3;
const OUTPUT: u32 = 4;
const STATUS: u32 = 5;
const RUNNABLE: u32 = 6;

pub(super) const JOINER_FIELDS: &[ValType] = &[I32, PAYLOAD, I32, PAYLOAD, PAYLOAD];
const POLICY: u32 = 0;
const OUTCOME_FIELD: u32 = 1;
const COMPLETED: u32 = 2;
const FAIL_FAST: i32 = 0;
const AWAIT_ALL: i32 = 1;
const FIRST_SUCCESS: i32 = 2;
const COLLECT: i32 = 3;
const UNTIL: i32 = 4;
const SUBTASKS: u32 = 3;
const PREDICATE: u32 = 4;
const HOOK: &str = "(Ljava/util/concurrent/StructuredTaskScope$Subtask;)Z";
const FACTORY: &str = "()Ljava/util/concurrent/StructuredTaskScope$Joiner;";
const OBJECT_RESULT: &str = "()Ljava/lang/Object;";

#[derive(Clone, Copy)]
pub(super) enum Method {
    Legacy(legacy::Method),
    Open(bool),
    Configured,
    Configure(u32),
    Timer,
    Name,
    Fork(bool),
    Join,
    Close,
    Cancelled,
    Run,
    State,
    Read(bool),
    Values,
    ValueOf,
    Factory(i32),
    OnFork,
    OnComplete,
    Result,
}
pub(super) fn legacy_signatures(
    class: Class,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    legacy::Method::operation_signatures(class)
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _desc => Self;
        (Scope, "open", "(Ljava/util/concurrent/StructuredTaskScope$Joiner;Ljava/util/function/Function;)Ljava/util/concurrent/StructuredTaskScope;") => Self::Configured,
        (ScopeConfig | ScopeConfigImpl, "withThreadFactory", "(Ljava/util/concurrent/ThreadFactory;)Ljava/util/concurrent/StructuredTaskScope$Configuration;") => Self::Configure(0),
        (ScopeConfig | ScopeConfigImpl, "withName", "(Ljava/lang/String;)Ljava/util/concurrent/StructuredTaskScope$Configuration;") => Self::Configure(1),
        (ScopeConfig | ScopeConfigImpl, "withTimeout", "(Ljava/time/Duration;)Ljava/util/concurrent/StructuredTaskScope$Configuration;") => Self::Configure(2),
        (ScopeTimer, "run", "()V") => Self::Timer,
        (ScopeImpl, "toString", "()Ljava/lang/String;") => Self::Name,
        (Scope, "open", "()Ljava/util/concurrent/StructuredTaskScope;") => Self::Open(false),
        (Scope, "open", "(Ljava/util/concurrent/StructuredTaskScope$Joiner;)Ljava/util/concurrent/StructuredTaskScope;") => Self::Open(true),
        (Scope | ScopeImpl, "fork", "(Ljava/util/concurrent/Callable;)Ljava/util/concurrent/StructuredTaskScope$Subtask;") => Self::Fork(false),
        (Scope | ScopeImpl, "fork", "(Ljava/lang/Runnable;)Ljava/util/concurrent/StructuredTaskScope$Subtask;") => Self::Fork(true),
        (Scope | ScopeImpl, "join", OBJECT_RESULT) => Self::Join,
        (Scope | ScopeImpl, "close", "()V") => Self::Close,
        (Scope | ScopeImpl, "isCancelled", "()Z") => Self::Cancelled,
        (LegacySubtask | SubtaskImpl, "run", "()V") => Self::Run,
        (Subtask | SubtaskImpl | LegacySubtask, "state", "()Ljava/util/concurrent/StructuredTaskScope$Subtask$State;") => Self::State,
        (Subtask | SubtaskImpl | LegacySubtask, "get", OBJECT_RESULT) => Self::Read(false),
        (Subtask | SubtaskImpl | LegacySubtask, "exception", "()Ljava/lang/Throwable;") => Self::Read(true),
        (SubtaskState, "values", "()[Ljava/util/concurrent/StructuredTaskScope$Subtask$State;") => Self::Values,
        (SubtaskState, "valueOf", "(Ljava/lang/String;)Ljava/util/concurrent/StructuredTaskScope$Subtask$State;") => Self::ValueOf,
        (Joiner, "awaitAllSuccessfulOrThrow", FACTORY) => Self::Factory(FAIL_FAST),
        (Joiner, "awaitAll", FACTORY) => Self::Factory(AWAIT_ALL),
        (Joiner, "anySuccessfulResultOrThrow", FACTORY) => Self::Factory(FIRST_SUCCESS),
        (Joiner, "allSuccessfulOrThrow", FACTORY) => Self::Factory(COLLECT),
        (Joiner, "allUntil", "(Ljava/util/function/Predicate;)Ljava/util/concurrent/StructuredTaskScope$Joiner;") => Self::Factory(UNTIL),
        (Joiner | JoinerImpl, "onFork", HOOK) => Self::OnFork,
        (Joiner | JoinerImpl, "onComplete", HOOK) => Self::OnComplete,
        (Joiner | JoinerImpl, "result", OBJECT_RESULT) => Self::Result,
    }
    pub(super) fn since(self) -> u16 {
        match self {
            Self::Legacy(_)
            | Self::Fork(false)
            | Self::Close
            | Self::Run
            | Self::State
            | Self::Read(_)
            | Self::Values
            | Self::ValueOf => 21,
            _ => 25,
        }
    }
    pub(super) fn flags(self, class: Class) -> u16 {
        if let Self::Legacy(method) = self {
            return method.flags(class);
        }
        PUBLIC
            | match self {
                Self::Open(_)
                | Self::Configured
                | Self::Factory(_)
                | Self::Values
                | Self::ValueOf => STATIC,
                Self::OnFork | Self::OnComplete => 0,
                _ if matches!(class, Scope | ScopeConfig | Subtask | Joiner) => ABSTRACT,
                _ => 0,
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Legacy(method) => return method.emit(class, linker, code),
            Self::Configured => return config::open(linker, code),
            Self::Configure(index) => config::with(class, index, linker, code),
            Self::Timer => return config::expire(class, linker, code),
            Self::Name => config::name(class, linker, code)?,
            Self::Open(explicit) => {
                if explicit {
                    nonnull(0, linker, code);
                }
                let thread = linker.classes.load_builtin(Builtin::Thread);
                let current = linker.current_thread();
                code.extend([
                    W::Call(current),
                    cast(thread),
                    W::Call(current),
                    W::Call(current),
                    cast(thread),
                    W::StructGet {
                        struct_type_index: thread,
                        field_index: threads::SCOPED_BINDINGS,
                    },
                ]);
                if explicit {
                    code.push(W::LocalGet(0));
                } else {
                    factory(FAIL_FAST, linker, code);
                }
                code.extend([
                    W::RefNull(NULL_REF),
                    W::I32Const(0),
                    W::I32Const(0),
                    W::I32Const(0),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::I32Const(0),
                    W::Call(current),
                    cast(thread),
                    W::StructGet {
                        struct_type_index: thread,
                        field_index: threads::SCOPES,
                    },
                    W::I32Const(0),
                    W::StructNew(linker.builtin_instance(ty(ScopeImpl))),
                    set(thread, threads::SCOPES),
                    W::Call(current),
                    cast(thread),
                    W::StructGet {
                        struct_type_index: thread,
                        field_index: threads::SCOPES,
                    },
                ]);
            }
            Self::Fork(runnable) => return fork(class, runnable, linker, code),
            Self::Join | Self::Close => {
                return finish(class, matches!(self, Self::Close), linker, code);
            }
            Self::Cancelled => code.extend(get(class, STOPPED, 0)),
            Self::Run => return run(class, linker, code),
            Self::Read(exception) if linker.classes.target_release() == 21 => {
                return legacy::read(class, exception, linker, code);
            }
            Self::Read(exception) => {
                let scope = linker.classes.load_builtin(scope_type(linker));
                code.extend(get(class, SCOPE, 0));
                code.push(W::LocalSet(1));
                code.extend(get(scope, OWNER, 1));
                code.extend([W::Call(linker.current_thread()), W::RefEq]);
                code.extend(get(scope, PHASE, 1));
                code.extend([W::I32Const(3), W::I32LtU, W::I32And]);
                reject(
                    Builtin::IllegalStateException,
                    "join not called",
                    linker,
                    code,
                );
                code.extend(get(class, STATUS, 0));
                code.extend([W::I32Const(if exception { 2 } else { 1 }), W::I32Ne]);
                reject(
                    Builtin::IllegalStateException,
                    if exception {
                        "Exception is unavailable or subtask did not complete with exception"
                    } else {
                        "Result is unavailable or subtask did not complete successfully"
                    },
                    linker,
                    code,
                );
                code.extend(get(class, OUTPUT, 0));
                return Ok(vec![PAYLOAD]);
            }
            Self::State => {
                let state = ty(SubtaskState);
                let id = linker.classes.load_builtin(state);
                code.push(W::Call(linker.initialize(id)));
                for (i, name) in STATES.iter().enumerate() {
                    code.extend(get(class, STATUS, 0));
                    code.extend([
                        W::I32Const(i as i32),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        W::GlobalGet(linker.object_constant(state, name).index),
                        W::Return,
                        W::End,
                    ]);
                }
                code.push(W::Unreachable);
            }
            Self::Values => enums::values(ty(SubtaskState), linker, code)?,
            Self::ValueOf => enums::value_of(ty(SubtaskState), linker, code),
            Self::Factory(policy @ (COLLECT | UNTIL)) => {
                if policy == UNTIL {
                    nonnull(0, linker, code);
                }
                let local = u32::from(policy == UNTIL);
                let list = linker.builtin_instance(LIST);
                let init = constructor(LIST, list, "()V", linker)?;
                code.extend([
                    W::StructNewDefault(list),
                    W::LocalTee(local),
                    W::Call(init),
                    W::I32Const(policy),
                    W::RefNull(NULL_REF),
                    W::I32Const(0),
                    W::LocalGet(local),
                    if policy == UNTIL {
                        W::LocalGet(0)
                    } else {
                        W::RefNull(NULL_REF)
                    },
                    W::StructNew(linker.builtin_instance(ty(JoinerImpl))),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Factory(policy) => factory(policy, linker, code),
            Self::OnFork => {
                nonnull(1, linker, code);
                if linker.classes.builtin(class) == Some(ty(JoinerImpl)) {
                    code.extend(get(class, SUBTASKS, 0));
                    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                    code.extend(get(class, SUBTASKS, 0));
                    code.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", linker)?),
                        W::Drop,
                        W::End,
                    ]);
                }
                code.push(W::I32Const(0));
            }
            Self::OnComplete if linker.classes.builtin(class) == Some(ty(Joiner)) => {
                nonnull(1, linker, code);
                code.push(W::I32Const(0));
            }
            Self::OnComplete => {
                let task = linker.classes.load_builtin(task_type(linker));
                code.extend(get(class, POLICY, 0));
                code.extend([
                    W::I32Const(AWAIT_ALL),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                code.extend(get(class, POLICY, 0));
                code.extend([W::I32Const(UNTIL), W::I32Eq, W::If(BlockType::Empty)]);
                code.extend(get(class, PREDICATE, 0));
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Sam(sam::PREDICATE),
                        "test",
                        "(Ljava/lang/Object;)Z",
                        linker,
                    )?),
                    W::Return,
                    W::End,
                ]);
                // Fail-fast stops on the first failure. First-success remembers
                // a failure only until a successful subtask replaces it.
                code.extend(get(class, POLICY, 0));
                code.extend([W::I32Const(FIRST_SUCCESS), W::I32Eq]);
                code.extend(get(task, STATUS, 1));
                code.extend([W::I32Const(1), W::I32Eq, W::I32Eq, W::LocalTee(2)]);
                code.extend(get(class, COMPLETED, 0));
                code.extend([
                    W::I32Eqz,
                    W::I32Or,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(class),
                ]);
                code.extend(get(task, OUTPUT, 1));
                code.push(set(class, OUTCOME_FIELD));
                code.extend([W::LocalGet(0), cast(class)]);
                code.extend(get(task, STATUS, 1));
                code.push(set(class, COMPLETED));
                code.extend([W::End, W::LocalGet(2)]);
                return Ok(vec![I32]);
            }
            Self::Result => {
                code.extend(get(class, COMPLETED, 0));
                code.extend([W::I32Const(2), W::I32Eq, W::If(BlockType::Empty)]);
                code.extend(get(class, OUTCOME_FIELD, 0));
                code.extend([W::Throw(TAG), W::End]);
                code.extend(get(class, SUBTASKS, 0));
                code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                code.extend(get(class, SUBTASKS, 0));
                code.extend([
                    W::Call(virtual_call(
                        LIST,
                        "stream",
                        "()Ljava/util/stream/Stream;",
                        linker,
                    )?),
                    W::Return,
                    W::End,
                ]);
                code.extend(get(class, POLICY, 0));
                code.extend([
                    W::I32Const(FIRST_SUCCESS),
                    W::I32Eq,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                code.extend(get(class, COMPLETED, 0));
                code.push(W::I32Eqz);
                reject(
                    Builtin::NoSuchElementException,
                    "No subtasks completed",
                    linker,
                    code,
                );
                code.extend(get(class, OUTCOME_FIELD, 0));
                code.extend([W::Else, W::RefNull(NULL_REF), W::End]);
            }
        }
        Ok(vec![])
    }
}

fn factory<R: Read + Seek>(policy: i32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Const(policy),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(ty(JoinerImpl))),
    ]);
}
fn reject<R: Read + Seek>(
    kind: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        linker.exception(kind),
        W::Call(concat::word(message, linker)),
        code,
    );
    code.push(W::End);
}
fn check_owner<R: Read + Seek>(
    class: u32,
    close: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(get(class, OWNER, 0));
    code.extend([W::Call(linker.current_thread()), W::RefEq, W::I32Eqz]);
    reject(
        Builtin::WrongThread,
        "Current thread not owner",
        linker,
        code,
    );
    if !close {
        code.extend(get(class, PHASE, 0));
        code.extend([W::I32Const(1), W::I32GtU]);
        reject(
            Builtin::IllegalStateException,
            "Already joined or scope is closed",
            linker,
            code,
        );
    }
}

fn fork<R: Read + Seek>(
    scope: u32,
    runnable: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let task = linker.builtin_instance(task_type(linker));
    let thread = linker.classes.load_builtin(Builtin::Thread);
    let legacy = linker.classes.target_release() == 21;
    if legacy {
        code.extend([W::LocalGet(1), W::RefIsNull]);
        reject(
            Builtin::NullPointerException,
            "'task' is null",
            linker,
            code,
        );
        legacy::check_open(scope, linker, code);
        legacy::check_member(scope, task, 3, linker, code);
    } else {
        nonnull(1, linker, code);
        check_owner(scope, false, linker, code);
    }
    code.extend([W::LocalGet(0), W::LocalGet(1)]);
    code.extend(get(scope, HEAD, 0));
    code.extend([W::RefNull(NULL_REF), W::RefNull(NULL_REF), W::I32Const(0)]);
    if legacy {
        legacy::round(scope, linker, code);
    } else {
        code.push(W::I32Const(i32::from(runnable)));
    }
    code.extend([W::StructNew(task), W::LocalSet(2)]);
    if !legacy {
        code.extend(get(scope, JOINER, 0));
        code.extend([
            W::LocalGet(2),
            W::Call(virtual_call(ty(Joiner), "onFork", HOOK, linker)?),
            W::If(BlockType::Empty),
        ]);
        cancel(scope, task, 0, 3, linker, code)?;
        code.push(W::End);
    }
    code.extend(get(scope, STOPPED, 0));
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    let builder = linker.call(
        super::super::classes::OBJECT,
        &MethodRef {
            class: "java/lang/Thread".into(),
            name: "ofVirtual".into(),
            descriptor: "()Ljava/lang/Thread$Builder$OfVirtual;".into(),
        },
        false,
    )?;
    let unstarted = virtual_call(
        Builtin::ThreadBuilder(threads::builder::Class::Builder),
        "unstarted",
        "(Ljava/lang/Runnable;)Ljava/lang/Thread;",
        linker,
    )?;
    code.extend(get(scope, THREAD_FACTORY, 0));
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(builder),
        W::LocalGet(2),
        W::Call(unstarted),
        W::Else,
    ]);
    code.extend(get(scope, THREAD_FACTORY, 0));
    code.extend([
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Sam(sam::THREAD_FACTORY),
            "newThread",
            sam::THREAD_FACTORY.descriptor,
            linker,
        )?),
        W::End,
        W::LocalTee(3),
        W::RefIsNull,
    ]);
    reject(
        Builtin::RejectedExecutionException,
        "Rejected by thread factory",
        linker,
        code,
    );
    // The factory runs before the underlying thread group checks for shutdown
    // or a change in scoped bindings.
    code.extend(get(scope, DETACHED, 0));
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(get(scope, BINDINGS, 0));
    code.extend([
        W::Call(linker.current_thread()),
        cast(thread),
        W::StructGet {
            struct_type_index: thread,
            field_index: threads::SCOPED_BINDINGS,
        },
        W::RefEq,
        W::I32Eqz,
    ]);
    reject(
        Builtin::StructureViolation,
        "Scoped value bindings have changed",
        linker,
        code,
    );
    threads::store(task, 2, THREAD, W::LocalGet(3), code);
    threads::store(scope, 0, HEAD, W::LocalGet(2), code);
    code.extend([W::LocalGet(3), cast(thread)]);
    code.extend(get(scope, BINDINGS, 0));
    code.push(set(thread, threads::SCOPED_BINDINGS));
    // Structured children inherit the parent subject along with scoped values.
    code.extend([
        W::LocalGet(3),
        cast(thread),
        W::Call(linker.current_thread()),
        cast(thread),
        W::StructGet {
            struct_type_index: thread,
            field_index: threads::SUBJECT,
        },
        set(thread, threads::SUBJECT),
    ]);
    adjust_active(scope, 0, 1, code);
    code.extend([
        W::LocalGet(3),
        W::Call(virtual_call(Builtin::Thread, "start", "()V", linker)?),
    ]);
    if legacy {
        legacy::started(scope, task, code);
    }
    code.extend([W::End, W::End]);
    if !legacy {
        threads::store(scope, 0, PHASE, W::I32Const(1), code);
    }
    code.push(W::LocalGet(2));
    Ok(vec![PAYLOAD; 2])
}

fn cancel<R: Read + Seek>(
    scope: u32,
    task: u32,
    owner: u32,
    cursor: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(scope, STOPPED, owner));
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    threads::store(scope, owner, STOPPED, W::I32Const(1), code);
    code.extend(get(scope, HEAD, owner));
    code.extend([
        W::LocalSet(cursor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    code.extend(get(task, THREAD, cursor));
    code.extend([
        W::Call(linker.current_thread()),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(get(task, THREAD, cursor));
    code.extend([
        W::Call(virtual_call(Builtin::Thread, "interrupt", "()V", linker)?),
        W::End,
    ]);
    code.extend(get(task, NEXT, cursor));
    code.extend([W::LocalSet(cursor), W::Br(0), W::End, W::End]);
    signal(scope, owner, linker, code)?;
    code.push(W::End);
    Ok(())
}

fn run<R: Read + Seek>(
    task: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let scope = linker.classes.load_builtin(scope_type(linker));
    code.extend(get(task, SCOPE, 0));
    code.extend([W::LocalSet(1), W::Block(BlockType::Empty)]);
    exceptions::open_catch(code);
    if linker.classes.target_release() == 21 {
        code.push(W::I32Const(0));
    } else {
        code.extend(get(task, RUNNABLE, 0));
    }
    code.push(W::If(BlockType::Result(PAYLOAD)));
    code.extend(get(task, WORK, 0));
    code.extend([
        W::Call(virtual_call(
            Builtin::Sam(sam::RUNNABLE),
            "run",
            "()V",
            linker,
        )?),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    code.extend(get(task, WORK, 0));
    code.extend([
        W::Call(virtual_call(
            Builtin::Sam(sam::CALLABLE),
            "call",
            OBJECT_RESULT,
            linker,
        )?),
        W::End,
        W::LocalSet(2),
        W::I32Const(1),
        W::LocalSet(3),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([W::LocalSet(2), W::I32Const(2), W::LocalSet(3), W::End]);
    code.extend(get(scope, STOPPED, 1));
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    threads::store(task, 0, OUTPUT, W::LocalGet(2), code);
    threads::store(task, 0, STATUS, W::LocalGet(3), code);
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    if linker.classes.target_release() == 21 {
        code.extend([
            W::LocalGet(1),
            W::LocalGet(0),
            W::Call(
                linker
                    .virtual_call(
                        scope,
                        &MethodRef {
                            class: ty(Scope).name().into(),
                            name: "handleComplete".into(),
                            descriptor: legacy::COMPLETE.into(),
                        },
                        false,
                    )?
                    .0,
            ),
            W::Br(2),
        ]);
    } else {
        code.extend(get(scope, JOINER, 1));
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(ty(Joiner), "onComplete", HOOK, linker)?),
            W::If(BlockType::Empty),
        ]);
        cancel(scope, task, 1, 2, linker, code)?;
        code.extend([W::End, W::Br(2)]);
    }
    exceptions::close_catch(code);
    code.extend([W::LocalSet(4), W::End]);
    adjust_active(scope, 1, -1, code);
    code.extend(get(scope, ACTIVE, 1));
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    signal(scope, 1, linker, code)?;
    code.extend([
        W::End,
        W::LocalGet(4),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::Throw(TAG),
        W::End,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, I32, PAYLOAD])
}

// Phases: open, forked, join started, join completed, closed.
fn finish<R: Read + Seek>(
    scope: u32,
    close: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let task = linker.classes.load_builtin(task_type(linker));
    check_owner(scope, close, linker, code);
    if !close {
        // Cancellation releases join immediately. Only close waits for stragglers.
        threads::store(scope, 0, PHASE, W::I32Const(2), code);
        code.extend(get(scope, STOPPED, 0));
        code.push(W::I32Eqz);
        code.extend(get(scope, ACTIVE, 0));
        code.extend([W::I32Eqz, W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
        let latch = ty(CountDownLatch);
        let id = linker.builtin_instance(latch);
        let init = constructor(latch, id, "(I)V", linker)?;
        code.extend([
            W::StructNewDefault(id),
            W::LocalTee(1),
            W::I32Const(1),
            W::Call(init),
        ]);
        threads::store(scope, 0, SIGNAL, W::LocalGet(1), code);
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_call(latch, "await", "()V", linker)?),
            W::End,
        ]);
        config::stop(scope, linker, code)?;
        code.extend(get(scope, EXPIRED, 0));
        code.push(W::If(BlockType::Empty));
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ScopeTimeout),
        ));
        code.push(W::End);
        threads::store(scope, 0, PHASE, W::I32Const(3), code);
        exceptions::open_catch(code);
        code.extend(get(scope, JOINER, 0));
        code.extend([
            W::Call(virtual_call(ty(Joiner), "result", OBJECT_RESULT, linker)?),
            W::Return,
        ]);
        exceptions::close_catch(code);
        code.push(W::LocalSet(1));
        let failed = linker.exception(Builtin::ScopeFailed);
        exceptions::wrap_cause(failed, 1, linker, code)?;
        code.push(W::Throw(TAG));
        return Ok(vec![PAYLOAD]);
    }

    code.extend(get(scope, PHASE, 0));
    code.extend([
        W::LocalTee(2),
        W::I32Const(4),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(2),
        W::I32Const(3),
        W::I32LtU,
        W::If(BlockType::Empty),
    ]);
    if linker.classes.target_release() >= 25 {
        config::stop(scope, linker, code)?;
    }
    cancel(scope, task, 0, 1, linker, code)?;
    code.push(W::End);
    code.extend([
        W::LocalGet(0),
        W::Call(linker.drain_task_scopes()),
        W::LocalSet(3),
    ]);
    if linker.classes.target_release() == 21 {
        threads::store(scope, 0, STOPPED, W::I32Const(1), code);
        legacy::finish_round(scope, code);
    }
    threads::store(scope, 0, PHASE, W::I32Const(4), code);
    threads::store(scope, 0, HEAD, W::RefNull(NULL_REF), code);
    code.extend([W::LocalGet(3), W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::StructureViolation),
    ));
    code.extend([W::End, W::LocalGet(2), W::I32Const(1), W::I32Eq]);
    reject(
        Builtin::IllegalStateException,
        if linker.classes.target_release() == 21 {
            legacy::NO_JOIN
        } else {
            "Owner did not join after forking"
        },
        linker,
        code,
    );
    Ok(vec![PAYLOAD, I32, I32])
}

// A null target unwinds only scopes created within the current ScopedValue binding.
// Forced closure waits for children, but leaves join and explicit close available.
pub(in crate::wasm::bytecode) fn drain<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const TARGET: u32 = 0;
    const OWNER_THREAD: u32 = 2;
    const TOP: u32 = 5;
    const VIOLATION: u32 = 6;
    const CURRENT_BINDINGS: u32 = 7;
    let frame = linker.classes.load("[Ljava/lang/Object;")?;
    let scope = linker.classes.load_builtin(scope_type(linker));
    let thread = linker.classes.load_builtin(Builtin::Thread);
    let outside_binding = |local, code: &mut Vec<W<'static>>| {
        code.push(W::LocalGet(CURRENT_BINDINGS));
        code.extend(get(scope, BINDINGS, local));
        code.extend([
            W::RefEq,
            W::I32Eqz,
            W::LocalGet(CURRENT_BINDINGS),
            W::RefIsNull,
            W::I32Eqz,
            W::I32And,
        ]);
    };
    let mut code = vec![W::Call(linker.current_thread()), W::LocalSet(OWNER_THREAD)];
    // Unlike fork, unwinding compares dynamic scope boundaries. Restoring
    // an empty snapshot does not move the scope into another container.
    code.extend(get(thread, threads::SCOPED_BINDINGS, OWNER_THREAD));
    code.extend([
        W::LocalTee(CURRENT_BINDINGS),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CURRENT_BINDINGS),
        cast(frame),
        W::I32Const(0),
        W::ArrayGet(frame),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::LocalSet(CURRENT_BINDINGS),
        W::End,
        W::End,
        W::LocalGet(TARGET),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(get(scope, DETACHED, TARGET));
    code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
    wait_for_children(scope, TARGET, linker, &mut code)?;
    outside_binding(TARGET, &mut code);
    code.extend([
        W::LocalSet(VIOLATION),
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    code.extend(get(thread, threads::SCOPES, OWNER_THREAD));
    code.extend([
        W::LocalTee(TOP),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(TARGET),
        W::RefIsNull,
    ]);
    outside_binding(TOP, &mut code);
    code.extend([
        W::I32And,
        W::BrIf(1),
        W::LocalGet(OWNER_THREAD),
        cast(thread),
    ]);
    code.extend(get(scope, PREVIOUS, TOP));
    code.push(set(thread, threads::SCOPES));
    threads::store(scope, TOP, PREVIOUS, W::RefNull(NULL_REF), &mut code);
    threads::store(scope, TOP, DETACHED, W::I32Const(1), &mut code);
    code.extend([
        W::LocalGet(TOP),
        W::LocalGet(TARGET),
        W::RefEq,
        W::BrIf(1),
        W::I32Const(1),
        W::LocalSet(VIOLATION),
    ]);
    wait_for_children(scope, TOP, linker, &mut code)?;
    threads::store(scope, TOP, HEAD, W::RefNull(NULL_REF), &mut code);
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(3),
        W::If(BlockType::Empty),
        W::LocalGet(OWNER_THREAD),
        W::Call(virtual_call(Builtin::Thread, "interrupt", "()V", linker)?),
        W::End,
        W::LocalGet(VIOLATION),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(scope)],
            result: Some(Value::Int),
        },
        Body::new(
            [PAYLOAD, PAYLOAD, I32, PAYLOAD, PAYLOAD, I32, PAYLOAD],
            code,
        ),
    ))
}

fn wait_for_children<R: Read + Seek>(
    scope: u32,
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let task = linker.classes.load_builtin(task_type(linker));
    code.extend(get(scope, HEAD, owner));
    code.extend([
        W::LocalSet(1),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend(get(task, THREAD, 1));
    code.push(W::Call(virtual_call(
        Builtin::Thread,
        "join",
        "()V",
        linker,
    )?));
    code.push(W::Br(2));
    exceptions::close_catch(code);
    let interrupted = linker.classes.load_builtin(Builtin::InterruptedException);
    code.extend([
        W::LocalTee(4),
        W::RefTestNonNull(HeapType::Concrete(interrupted)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::Throw(TAG),
        W::End,
        W::I32Const(1),
        W::LocalSet(3),
        W::Br(1),
        W::End,
    ]);
    code.extend(get(task, NEXT, 1));
    code.extend([W::LocalSet(1), W::Br(0), W::End, W::End]);
    Ok(())
}

fn constructor<R: Read + Seek>(
    owner: Builtin,
    class: u32,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    Ok(linker
        .construct(
            class,
            &MethodRef {
                class: owner.name().into(),
                name: "<init>".into(),
                descriptor: descriptor.into(),
            },
            class,
            class,
        )?
        .expect("runtime constructor"))
}
fn adjust_active(scope: u32, owner: u32, delta: i32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(owner), cast(scope)]);
    code.extend(get(scope, ACTIVE, owner));
    code.extend([W::I32Const(delta), W::I32Add, set(scope, ACTIVE)]);
}
fn signal<R: Read + Seek>(
    scope: u32,
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(scope, SIGNAL, owner));
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(get(scope, SIGNAL, owner));
    code.extend([
        W::Call(virtual_call(
            ty(CountDownLatch),
            "countDown",
            "()V",
            linker,
        )?),
        W::End,
    ]);
    Ok(())
}
