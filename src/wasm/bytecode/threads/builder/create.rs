use super::*;
use crate::{java::classfile::MethodRef, wasm::bytecode::instant::static_call};

pub(super) fn unstarted<R: Read + Seek>(
    class: u32,
    vthread: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const THREAD: u32 = 2;
    const LABEL: u32 = 3;
    const SERIAL: u32 = 4;

    nonnull(1, linker, code);
    let base = linker.classes.load_builtin(Builtin::Thread);
    let ty = linker.builtin_instance(if vthread {
        builtin(VirtualThread)
    } else {
        Builtin::Thread
    });
    let init = linker
        .construct(
            class,
            &MethodRef {
                class: Builtin::Thread.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/lang/ThreadGroup;Ljava/lang/Runnable;Ljava/lang/String;JZ)V"
                    .into(),
            },
            base,
            ty,
        )?
        .expect("Thread constructor");
    field(class, NAME, 0, code);
    code.extend([W::LocalTee(LABEL), W::RefIsNull, W::If(BlockType::Empty)]);
    if vthread {
        code.push(W::Call(concat::word("", linker)));
    } else {
        super::super::next_name(base, linker, code)?;
    }
    code.extend([W::LocalSet(LABEL), W::Else]);
    field(class, COUNTER, 0, code);
    code.extend([
        W::LocalTee(SERIAL),
        W::I64Const(0),
        W::I64GeS,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(SERIAL),
        W::I64Const(1),
        W::I64Add,
        set(class, COUNTER),
        W::LocalGet(LABEL),
        W::LocalGet(SERIAL),
        W::Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            "(J)Ljava/lang/String;",
            linker,
        )?),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(LABEL),
        W::End,
        W::End,
        W::StructNewDefault(ty),
        W::LocalTee(THREAD),
    ]);
    if vthread {
        code.push(W::Call(linker.virtual_thread_group()));
    } else {
        field(class, GROUP, 0, code);
    }
    code.extend([W::LocalGet(1), W::LocalGet(LABEL)]);
    if vthread {
        code.push(W::I64Const(0));
    } else {
        field(class, STACK_SIZE, 0, code);
    }
    field(class, NO_INHERIT, 0, code);
    code.extend([W::I32Eqz, W::Call(init)]);
    code.extend([W::LocalGet(THREAD), cast(base)]);
    field(class, HANDLER, 0, code);
    code.push(set(base, super::super::HANDLER));
    if vthread {
        store(base, THREAD, super::super::DAEMON, W::I32Const(1), code);
        store(
            base,
            THREAD,
            super::super::PRIORITY,
            W::I32Const(group::NORMAL_PRIORITY),
            code,
        );
    } else {
        field(class, DAEMON, 0, code);
        code.push(W::If(BlockType::Empty));
        code.extend([W::LocalGet(THREAD), cast(base)]);
        field(class, DAEMON, 0, code);
        code.extend([
            W::I32Const(1),
            W::I32Sub,
            set(base, super::super::DAEMON),
            W::End,
        ]);
        field(class, PRIORITY, 0, code);
        code.push(W::If(BlockType::Empty));
        code.push(W::LocalGet(THREAD));
        field(class, PRIORITY, 0, code);
        code.extend([
            W::Call(virtual_call(
                Builtin::Thread,
                "setPriority",
                "(I)V",
                linker,
            )?),
            W::End,
        ]);
    }
    code.push(W::LocalGet(THREAD));
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I64])
}
