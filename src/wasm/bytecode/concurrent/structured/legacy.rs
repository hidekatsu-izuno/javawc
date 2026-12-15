//! Java 21 preview scopes are extensible and may be joined more than once.
use super::*;
use crate::java::classfile::{BRIDGE, PROTECTED, SYNTHETIC};
use crate::wasm::bytecode::{classes::OBJECT, instant::static_call};

// The common prefix is shared by the thread scheduler and scope unwinding.
// The legacy policy keeps its first result/exception in JOINER and uses
// EXPIRED as a success bit so a null result remains distinguishable.
pub(in crate::wasm::bytecode) const LEGACY_FIELDS: &[ValType] = &[
    PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I32, I32, I32, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I32,
    PAYLOAD, I32, I32, I32,
];
const ROUND: u32 = 14;
const JOINED: u32 = 15;
pub(super) const NO_JOIN: &str = "Owner did not join after forking subtasks";
pub(super) const COMPLETE: &str = "(Ljava/util/concurrent/StructuredTaskScope$Subtask;)V";
const NAMED: &str = "(Ljava/lang/String;Ljava/util/concurrent/ThreadFactory;)V";
const JOIN: &str = "()Ljava/util/concurrent/StructuredTaskScope;";
const UNTIL: &str = "(Ljava/time/Instant;)Ljava/util/concurrent/StructuredTaskScope;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::concurrent) enum Method {
    Init(bool),
    Task,
    Join(bool, bool),
    Shutdown,
    Stopped,
    Check,
    Complete(Class),
    Exception,
    Outcome(bool, bool),
    Name,
    TaskName,
}
impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::concurrent) fn] class, _name, desc => Self;
        (Scope | ShutdownOnFailure | ShutdownOnSuccess,"<init>","()V" | NAMED)=>Self::Init(desc==NAMED),
        (Subtask | LegacySubtask,"task","()Ljava/util/concurrent/Callable;")=>Self::Task,
        (Scope | ShutdownOnFailure | ShutdownOnSuccess,"join",JOIN)=>Self::Join(false,class!=Scope),
        (Scope | ShutdownOnFailure | ShutdownOnSuccess,"joinUntil",UNTIL)=>Self::Join(true,class!=Scope),
        (ShutdownOnFailure,"join","()Ljava/util/concurrent/StructuredTaskScope$ShutdownOnFailure;")=>Self::Join(false,false),
        (ShutdownOnSuccess,"join","()Ljava/util/concurrent/StructuredTaskScope$ShutdownOnSuccess;")=>Self::Join(false,false),
        (ShutdownOnFailure,"joinUntil","(Ljava/time/Instant;)Ljava/util/concurrent/StructuredTaskScope$ShutdownOnFailure;")=>Self::Join(true,false),
        (ShutdownOnSuccess,"joinUntil","(Ljava/time/Instant;)Ljava/util/concurrent/StructuredTaskScope$ShutdownOnSuccess;")=>Self::Join(true,false),
        (Scope,"isShutdown","()Z")=>Self::Stopped,
        (Scope,"shutdown","()V")=>Self::Shutdown,
        (Scope,"ensureOwnerAndJoined","()V")=>Self::Check,
        (Scope | ShutdownOnFailure | ShutdownOnSuccess,"handleComplete",COMPLETE)=>Self::Complete(class),
        (LegacySubtask,"toString","()Ljava/lang/String;")=>Self::TaskName,
        (Scope,"toString","()Ljava/lang/String;")=>Self::Name,
        (ShutdownOnFailure,"exception","()Ljava/util/Optional;")=>Self::Exception,
        (ShutdownOnFailure,"throwIfFailed","()V" | "(Ljava/util/function/Function;)V")=>Self::Outcome(false,desc!="()V"),
        (ShutdownOnSuccess,"result",OBJECT_RESULT | "(Ljava/util/function/Function;)Ljava/lang/Object;")=>Self::Outcome(true,desc!=OBJECT_RESULT),
    }
    pub(super) fn flags(self, class: Class) -> u16 {
        match self {
            Self::Complete(_) => PROTECTED,
            Self::Check => PROTECTED | FINAL,
            Self::Stopped => PUBLIC | FINAL,
            Self::Join(_, true) => PUBLIC | BRIDGE | SYNTHETIC,
            Self::Task if class == Subtask => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init(named) => {
                if named {
                    code.extend([W::LocalGet(2), W::RefIsNull]);
                    reject(
                        Builtin::NullPointerException,
                        "'factory' is null",
                        linker,
                        code,
                    );
                    threads::store(class, 0, NAME, W::LocalGet(1), code);
                    threads::store(class, 0, THREAD_FACTORY, W::LocalGet(2), code);
                }
                let thread = linker.classes.load_builtin(Builtin::Thread);
                let current = linker.current_thread();
                threads::store(class, 0, OWNER, W::Call(current), code);
                for (target, source) in [
                    (BINDINGS, threads::SCOPED_BINDINGS),
                    (PREVIOUS, threads::SCOPES),
                ] {
                    code.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::Call(current),
                        cast(thread),
                        W::StructGet {
                            struct_type_index: thread,
                            field_index: source,
                        },
                        set(class, target),
                    ]);
                }
                code.extend([
                    W::Call(current),
                    cast(thread),
                    W::LocalGet(0),
                    set(thread, threads::SCOPES),
                ]);
            }
            Self::Task => code.extend(get(class, WORK, 0)),
            Self::Join(timed, _) => return join(class, timed, linker, code),
            Self::Stopped => code.extend(get(class, STOPPED, 0)),
            Self::Shutdown => {
                let task = linker.classes.load_builtin(ty(LegacySubtask));
                check_member(class, task, 1, linker, code);
                check_open(class, linker, code);
                cancel(class, task, 0, 1, linker, code)?;
                return Ok(vec![PAYLOAD]);
            }
            Self::TaskName => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(static_call(
                        OBJECT,
                        Builtin::Objects,
                        "toIdentityString",
                        "(Ljava/lang/Object;)Ljava/lang/String;",
                        linker,
                    )?),
                ]);
                for (state, label) in [(0, "[Unavailable]"), (1, "[Completed successfully]")] {
                    code.extend(get(class, STATUS, 0));
                    code.extend([
                        W::I32Const(state),
                        W::I32Eq,
                        W::If(BlockType::Result(PAYLOAD)),
                        W::Call(concat::word(label, linker)),
                        W::Else,
                    ]);
                }
                code.push(W::Call(concat::word("[Failed: ", linker)));
                code.extend(get(class, OUTPUT, 0));
                code.extend([
                    W::Call(virtual_call(
                        Builtin::Throwable,
                        "toString",
                        "()Ljava/lang/String;",
                        linker,
                    )?),
                    W::Call(concat::word("]", linker)),
                    W::Call(linker.concatenate_strings(3)),
                    W::End,
                    W::End,
                    W::Call(linker.concatenate_strings(2)),
                ]);
            }
            Self::Name => {
                config::name(class, linker, code)?;
                code.extend(get(class, STOPPED, 0));
                code.push(W::If(BlockType::Result(PAYLOAD)));
                code.extend(get(class, PHASE, 0));
                code.extend([
                    W::I32Const(4),
                    W::I32Eq,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(concat::word("/closed", linker)),
                    W::Else,
                    W::Call(concat::word("/shutdown", linker)),
                    W::End,
                    W::Else,
                    W::Call(concat::word("", linker)),
                    W::End,
                    W::Call(linker.concatenate_strings(2)),
                ]);
            }
            Self::Check => joined(class, linker, code),
            Self::Complete(kind) => return complete(class, kind, linker, code),
            Self::Exception => {
                joined(class, linker, code);
                code.extend(get(class, JOINER, 0));
                code.push(W::Call(static_call(
                    OBJECT,
                    Builtin::Http(http::Class::Optional),
                    "ofNullable",
                    "(Ljava/lang/Object;)Ljava/util/Optional;",
                    linker,
                )?));
            }
            Self::Outcome(success, mapper) => return outcome(class, success, mapper, linker, code),
        }
        Ok(vec![])
    }
}

pub(super) fn check_open<R: Read + Seek>(scope: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend(get(scope, PHASE, 0));
    c.extend([W::I32Const(4), W::I32Eq]);
    reject(Builtin::IllegalStateException, "Task scope is closed", l, c);
}

fn joined<R: Read + Seek>(scope: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    check_owner(scope, true, l, c);
    c.extend(get(scope, ROUND, 0));
    c.extend(get(scope, JOINED, 0));
    c.push(W::I32GtS);
    reject(Builtin::IllegalStateException, NO_JOIN, l, c);
}

pub(super) fn check_member<R: Read + Seek>(
    scope: u32,
    task: u32,
    cursor: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let current = l.current_thread();
    c.push(W::Block(BlockType::Empty));
    c.extend(get(scope, OWNER, 0));
    c.extend([W::Call(current), W::RefEq, W::BrIf(0)]);
    // A nested scope's worker is also contained in the tree of its
    // owner's parent scope. Walk those owners before checking direct
    // membership (also needed for factories that wrap the runnable).
    let thread = l.classes.load_builtin(Builtin::Thread);
    let base = l.classes.load_builtin(ty(Scope));
    c.extend([
        W::Call(current),
        W::LocalSet(cursor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    c.extend(get(thread, threads::TARGET, cursor));
    c.extend([
        W::LocalTee(cursor),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(task)),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    c.extend(get(task, SCOPE, cursor));
    c.extend([W::LocalTee(cursor), W::LocalGet(0), W::RefEq, W::BrIf(2)]);
    c.extend(get(base, OWNER, cursor));
    c.extend([W::LocalSet(cursor), W::Br(0), W::End, W::End]);
    c.extend(get(scope, HEAD, 0));
    c.extend([
        W::LocalSet(cursor),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::RefIsNull,
    ]);
    reject(
        Builtin::WrongThread,
        "Current thread not owner or thread in the tree",
        l,
        c,
    );
    c.extend(get(task, THREAD, cursor));
    c.extend([W::Call(current), W::RefEq, W::BrIf(1)]);
    c.extend(get(task, NEXT, cursor));
    c.extend([W::LocalSet(cursor), W::Br(0), W::End, W::End]);
}

// Legacy tasks use the runnable flag slot for their fork round. Only
// owner-initiated forks contribute to the owner's join obligation.
pub(super) fn round<R: Read + Seek>(scope: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend(get(scope, OWNER, 0));
    c.extend([
        W::Call(l.current_thread()),
        W::RefEq,
        W::If(BlockType::Result(I32)),
    ]);
    c.extend(get(scope, ROUND, 0));
    c.extend(get(scope, ROUND, 0));
    c.extend(get(scope, JOINED, 0));
    c.extend([W::I32Eq, W::I32Add, W::Else, W::I32Const(-1), W::End]);
}
pub(super) fn started(scope: u32, task: u32, c: &mut Vec<W<'static>>) {
    c.extend(get(task, RUNNABLE, 2));
    c.extend(get(scope, ROUND, 0));
    c.extend([
        W::I32GtS,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(scope),
    ]);
    c.extend(get(task, RUNNABLE, 2));
    c.push(set(scope, ROUND));
    threads::store(scope, 0, PHASE, W::I32Const(1), c);
    c.push(W::End);
}
pub(super) fn finish_round(scope: u32, c: &mut Vec<W<'static>>) {
    // A close without a join still publishes the final round before throwing.
    c.extend([
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(scope),
    ]);
    c.extend(get(scope, ROUND, 0));
    c.extend([set(scope, JOINED), W::End]);
}

pub(super) fn read<R: Read + Seek>(
    task: u32,
    exception: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let scope = l.classes.load_builtin(ty(Scope));
    c.extend(get(task, SCOPE, 0));
    c.push(W::LocalSet(1));
    c.extend(get(scope, OWNER, 1));
    c.extend([W::Call(l.current_thread()), W::RefEq]);
    c.extend(get(task, RUNNABLE, 0));
    c.extend(get(scope, JOINED, 1));
    c.extend([W::I32GtS, W::I32And]);
    reject(Builtin::IllegalStateException, NO_JOIN, l, c);
    c.extend(get(task, STATUS, 0));
    c.extend([W::I32Const(if exception { 2 } else { 1 }), W::I32Ne]);
    reject(
        Builtin::IllegalStateException,
        if exception {
            "Subtask not completed or did not complete with exception"
        } else {
            "Subtask not completed or did not complete successfully"
        },
        l,
        c,
    );
    c.extend(get(task, OUTPUT, 0));
    Ok(vec![PAYLOAD])
}

fn join<R: Read + Seek>(
    scope: u32,
    timed: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let latch = ty(CountDownLatch);
    let id = l.builtin_instance(latch);
    let slot = if timed { 2 } else { 1 };
    if timed {
        nonnull(1, l, c);
    }
    check_owner(scope, true, l, c);
    check_open(scope, l, c);
    threads::store(scope, 0, PHASE, W::I32Const(2), c);
    c.extend(get(scope, STOPPED, 0));
    c.push(W::I32Eqz);
    c.extend(get(scope, ACTIVE, 0));
    c.extend([
        W::I32Eqz,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::StructNewDefault(id),
        W::LocalTee(slot),
        W::I32Const(1),
        W::Call(constructor(latch, id, "(I)V", l)?),
    ]);
    threads::store(scope, 0, SIGNAL, W::LocalGet(slot), c);
    c.push(W::LocalGet(slot));
    if timed {
        let unit = ty(TimeUnit);
        let nanos = l.object_constant(unit, "NANOSECONDS");
        c.extend([
            W::Call(l.initialize(nanos.owner)),
            W::GlobalGet(nanos.index),
            W::Call(static_call(
                OBJECT,
                Builtin::Instant,
                "now",
                "()Ljava/time/Instant;",
                l,
            )?),
            W::LocalGet(1),
            W::Call(static_call(
                OBJECT,
                Builtin::Http(http::Class::Duration),
                "between",
                "(Ljava/time/temporal/Temporal;Ljava/time/temporal/Temporal;)Ljava/time/Duration;",
                l,
            )?),
            W::Call(virtual_call(unit, "convert", "(Ljava/time/Duration;)J", l)?),
            W::GlobalGet(nanos.index),
            W::Call(virtual_call(
                latch,
                "await",
                "(JLjava/util/concurrent/TimeUnit;)Z",
                l,
            )?),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        c.extend(exceptions::throw_new(
            l.exception(Builtin::TimeoutException),
        ));
        c.push(W::End);
    } else {
        c.push(W::Call(virtual_call(latch, "await", "()V", l)?));
    }
    c.extend([W::End, W::LocalGet(0), cast(scope)]);
    c.extend(get(scope, ROUND, 0));
    c.push(set(scope, JOINED));
    threads::store(scope, 0, PHASE, W::I32Const(3), c);
    c.push(W::LocalGet(0));
    Ok(vec![PAYLOAD])
}

fn complete<R: Read + Seek>(
    scope: u32,
    kind: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let task = l.classes.load_builtin(ty(LegacySubtask));
    nonnull(1, l, c);
    c.extend(get(task, STATUS, 1));
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.push(W::End);
    if kind == Scope {
        return Ok(vec![]);
    }
    c.extend(get(task, STATUS, 1));
    c.extend([W::I32Const(1), W::I32Eq, W::If(BlockType::Empty)]);
    if kind == ShutdownOnSuccess {
        threads::store(scope, 0, EXPIRED, W::I32Const(1), c);
        c.extend([W::LocalGet(0), cast(scope)]);
        c.extend(get(task, OUTPUT, 1));
        c.push(set(scope, JOINER));
        cancel(scope, task, 0, 2, l, c)?;
    }
    c.push(W::Else);
    c.extend(get(scope, JOINER, 0));
    c.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(scope),
    ]);
    c.extend(get(task, OUTPUT, 1));
    c.push(set(scope, JOINER));
    if kind == ShutdownOnFailure {
        cancel(scope, task, 0, 2, l, c)?;
    }
    c.extend([W::End, W::End]);
    Ok(vec![PAYLOAD])
}

fn outcome<R: Read + Seek>(
    scope: u32,
    success: bool,
    mapper: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if mapper && success {
        nonnull(1, l, c);
    }
    joined(scope, l, c);
    if mapper && !success {
        nonnull(1, l, c);
    }
    if success {
        c.extend(get(scope, EXPIRED, 0));
        c.push(W::If(BlockType::Empty));
        c.extend(get(scope, JOINER, 0));
        c.extend([W::Return, W::End]);
    }
    let error = if mapper { 2 } else { 1 };
    c.extend(get(scope, JOINER, 0));
    c.extend([W::LocalTee(error), W::RefIsNull, W::If(BlockType::Empty)]);
    if success {
        exceptions::throw_new_with_message(
            l.exception(Builtin::IllegalStateException),
            W::Call(concat::word("No completed subtasks", l)),
            c,
        );
    } else {
        c.push(W::Return);
    }
    c.push(W::End);
    if mapper {
        c.extend([
            W::LocalGet(1),
            W::LocalGet(error),
            W::Call(virtual_call(
                Builtin::Sam(sam::FUNCTION),
                "apply",
                sam::FUNCTION.descriptor,
                l,
            )?),
            W::LocalTee(error),
            W::RefIsNull,
        ]);
        reject(Builtin::NullPointerException, "esf returned null", l, c);
        let ty = l.classes.load_builtin(Builtin::Throwable);
        c.push(W::LocalGet(error));
        l.checked_cast(ty, error, c);
    } else {
        let execution = l.exception(Builtin::ExecutionException);
        exceptions::wrap_cause(execution, error, l, c)?;
    }
    c.push(W::Throw(TAG));
    Ok(vec![PAYLOAD])
}
