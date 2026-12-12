//! Immutable scope configuration and a cancellable, scheduler-backed deadline.
use super::*;
use crate::wasm::bytecode::{classes::OBJECT, instant::static_call};

pub(super) fn with<R: Read + Seek>(
    class: u32,
    index: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    nonnull(1, linker, code);
    for field in 0..3 {
        if field == index {
            code.push(W::LocalGet(1));
        } else {
            code.extend(get(class, field, 0));
        }
    }
    code.push(W::StructNew(class));
}

pub(super) fn name<R: Read + Seek>(
    scope: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(scope, NAME, 0));
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(0),
        W::Call(static_call(
            OBJECT,
            Builtin::Objects,
            "toIdentityString",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            linker,
        )?),
        W::Else,
    ]);
    code.extend(get(scope, NAME, 0));
    code.push(W::End);
    Ok(())
}

pub(super) fn open<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CONFIG: u32 = 2;
    const INSTANCE: u32 = 3;
    let config = linker.builtin_instance(ty(ScopeConfigImpl));
    let scope = linker.builtin_instance(ty(ScopeImpl));
    nonnull(0, linker, code);
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::StructNewDefault(config),
        W::Call(virtual_call(
            Builtin::Sam(sam::FUNCTION),
            "apply",
            sam::FUNCTION.descriptor,
            linker,
        )?),
    ]);
    linker.checked_cast(config, CONFIG, code);
    code.push(W::LocalSet(CONFIG));
    nonnull(CONFIG, linker, code);
    Method::Open(true).emit(scope, linker, code)?;
    code.push(W::LocalSet(INSTANCE));
    for (from, to) in [(0, THREAD_FACTORY), (1, NAME)] {
        code.extend([W::LocalGet(INSTANCE), cast(scope)]);
        code.extend(get(config, from, CONFIG));
        code.push(set(scope, to));
    }
    code.extend(get(config, 2, CONFIG));
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(INSTANCE),
        cast(scope),
        W::LocalGet(INSTANCE),
    ]);
    let unit = ty(TimeUnit);
    let nanos = linker.object_constant(unit, "NANOSECONDS");
    code.extend([
        W::Call(linker.initialize(nanos.owner)),
        W::GlobalGet(nanos.index),
    ]);
    code.extend(get(config, 2, CONFIG));
    code.extend([
        W::Call(virtual_call(
            unit,
            "convert",
            "(Ljava/time/Duration;)J",
            linker,
        )?),
        W::Call(static_call(
            OBJECT,
            Builtin::System,
            "nanoTime",
            "()J",
            linker,
        )?),
        W::StructNew(linker.builtin_instance(ty(ScopeTimer))),
        W::Call(static_call(
            OBJECT,
            Builtin::Thread,
            "startVirtualThread",
            "(Ljava/lang/Runnable;)Ljava/lang/Thread;",
            linker,
        )?),
        set(scope, TIMER),
        W::End,
        W::LocalGet(INSTANCE),
    ]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn stop<R: Read + Seek>(
    scope: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(scope, TIMER, 0));
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(get(scope, TIMER, 0));
    threads::store(scope, 0, TIMER, W::RefNull(NULL_REF), code);
    code.extend([
        W::Call(virtual_call(Builtin::Thread, "interrupt", "()V", linker)?),
        W::End,
    ]);
    Ok(())
}

pub(super) fn expire<R: Read + Seek>(
    timer: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let scope = linker.classes.load_builtin(ty(ScopeImpl));
    let task = linker.classes.load_builtin(ty(SubtaskImpl));
    code.extend(get(timer, 0, 0));
    code.extend([
        W::LocalSet(1),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    code.extend(get(scope, TIMER, 1));
    code.extend([W::RefIsNull, W::If(BlockType::Empty), W::Return, W::End]);
    // Measure elapsed time from open, including the wait for the first scheduler turn.
    code.extend(get(timer, 1, 0));
    code.extend([W::I64Const(0), W::I64LeS, W::BrIf(1)]);
    code.extend(get(timer, 1, 0));
    code.push(W::Call(static_call(
        OBJECT,
        Builtin::System,
        "nanoTime",
        "()J",
        linker,
    )?));
    code.extend(get(timer, 2, 0));
    code.extend([
        W::I64Sub,
        W::I64Sub,
        W::LocalTee(3),
        W::I64Const(0),
        W::I64LeS,
        W::BrIf(1),
        W::LocalGet(3),
        W::Call(static_call(
            OBJECT,
            ty(LockSupport),
            "parkNanos",
            "(J)V",
            linker,
        )?),
        W::Br(0),
        W::End,
        W::End,
    ]);
    threads::store(scope, 1, TIMER, W::RefNull(NULL_REF), code);
    code.extend(get(scope, STOPPED, 1));
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    threads::store(scope, 1, EXPIRED, W::I32Const(1), code);
    cancel(scope, task, 1, 2, linker, code)?;
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I64])
}
