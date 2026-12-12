//! JVM-facing operations for the runtime's monotonic deadline queue.
use super::*;

fn schedule<R: Read + Seek>(kind: i32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    linker.future_support(stages::Support::Timer);
    linker.future_support(stages::Support::Tick);
    code.extend([
        W::I32Const(kind),
        W::Call(linker.import(Import::FutureSchedule)),
    ]);
}

pub(super) fn timeout<R: Read + Seek>(
    class: u32,
    value: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let delay = 1 + u32::from(value);
    let unit = linker.classes.load_builtin(Builtin::Concurrent(TimeUnit));
    nonnull(delay + 1, linker, code);
    code.extend(get(class, STATE, 0));
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
        if value {
            W::LocalGet(1)
        } else {
            W::RefNull(NULL_REF)
        },
    ]);
    time_unit::to_nanos(unit, delay + 1, delay, delay + 2, code);
    schedule(
        if value { TIMER_VALUE } else { TIMER_TIMEOUT },
        linker,
        code,
    );
    code.extend([W::End, W::LocalGet(0)]);
}

pub(super) fn factory<R: Read + Seek>(
    class: u32,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, linker, code);
    if explicit {
        nonnull(2, linker, code);
        code.push(W::LocalGet(2));
    } else {
        async_task::common(class, linker, code)?;
    }
    let unit = linker.classes.load_builtin(Builtin::Concurrent(TimeUnit));
    time_unit::to_nanos(unit, 1, 0, 2 + u32::from(explicit), code);
    code.push(W::StructNew(
        linker.builtin_instance(Builtin::Concurrent(DelayedExecutor)),
    ));
    Ok(())
}

pub(super) fn execute<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(0), cast(class), W::LocalGet(1)]);
    code.extend(get(class, 1, 0));
    schedule(TIMER_EXECUTE, linker, code);
}

// Use Java dispatch so that overrides, HTTP cleanup and dependent listeners
// follow the same paths as an explicit completion by application code.
pub(super) fn fire<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let executor = linker
        .classes
        .load_builtin(Builtin::Concurrent(DelayedExecutor));
    code.extend([
        W::LocalGet(0),
        W::I32Const(TIMER_EXECUTE),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(get(executor, 0, 1));
    code.extend([
        W::LocalGet(2),
        W::Call(stages::method(
            "java/util/concurrent/Executor",
            "execute",
            "(Ljava/lang/Runnable;)V",
            true,
            linker,
        )?),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::I32Const(TIMER_TIMEOUT),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::StructNewDefault(linker.exception(Builtin::TimeoutException)),
        W::Call(stages::method(
            Completable.name(),
            "completeExceptionally",
            "(Ljava/lang/Throwable;)Z",
            false,
            linker,
        )?),
        W::Drop,
        W::Else,
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(stages::method(
            Completable.name(),
            "complete",
            "(Ljava/lang/Object;)Z",
            false,
            linker,
        )?),
        W::Drop,
        W::End,
    ]);
    Ok(())
}
