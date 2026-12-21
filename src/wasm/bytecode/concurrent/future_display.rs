//! Future diagnostics read the current state without awaiting its completion.
use super::{Class, future_task, get};
use crate::java::classfile::MethodRef;
use crate::wasm::{
    archive_runtime::future::*,
    bytecode::{
        concat,
        documents::virtual_call,
        exceptions::{Builtin, PAYLOAD},
        link::Linker,
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W};

// Local 1 is the cursor, local 2 is initially zero.
pub(super) fn count<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let node = linker.builtin_instance(Builtin::Concurrent(Class::Listener));
    code.extend(get(class, LISTENERS, 0));
    code.extend([
        W::LocalSet(1),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(2),
    ]);
    code.extend(get(node, NEXT, 1));
    code.extend([W::LocalSet(1), W::Br(0), W::End, W::End]);
}

pub(super) fn text<R: Read + Seek>(
    class: u32,
    task: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let display = MethodRef {
        class: Builtin::Object.name().into(),
        name: "toString".into(),
        descriptor: "()Ljava/lang/String;".into(),
    };
    let (identity, _) = linker.special_call(class, &display, false)?;
    let state = if task { future_task::STATE } else { STATE };
    code.extend([W::LocalGet(0), W::Call(identity)]);
    code.extend(get(class, state, 0));
    code.extend([W::I32Eqz, W::If(BlockType::Result(PAYLOAD))]);
    if task {
        code.extend(get(class, future_task::CALLABLE, 0));
        code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
        code.extend(get(class, future_task::RUNNABLE, 0));
        code.extend([
            W::LocalSet(1),
            W::End,
            W::Call(concat::word("[Not completed, task = ", linker)),
        ]);
        concat::object_string(1, linker, code)?;
        code.extend([
            W::Call(concat::word("]", linker)),
            W::Call(linker.concatenate_strings(3)),
        ]);
    } else {
        count(class, linker, code);
        let value = MethodRef {
            class: Builtin::String.name().into(),
            name: "valueOf".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        };
        code.extend([
            W::LocalGet(2),
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(concat::word("[Not completed, ", linker)),
            W::LocalGet(2),
            W::Call(linker.call(class, &value, false)?),
            W::Call(concat::word(" dependents]", linker)),
            W::Call(linker.concatenate_strings(3)),
            W::Else,
            W::Call(concat::word("[Not completed]", linker)),
            W::End,
        ]);
    }
    code.push(W::Else);
    code.extend(get(class, state, 0));
    code.extend([
        W::I32Const(SUCCESS),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("[Completed normally]", linker)),
        W::Else,
    ]);
    if task {
        code.extend(get(class, state, 0));
        code.extend([
            W::I32Const(CANCELLED),
            W::I32Eq,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(concat::word("[Cancelled]", linker)),
            W::Else,
        ]);
    }
    code.push(W::Call(concat::word("[Completed exceptionally: ", linker)));
    if task {
        code.extend(get(class, future_task::OUTCOME, 0));
        code.push(W::Call(linker.object_to_string()?));
    } else {
        code.extend(get(class, OUTCOME, 0));
        code.extend([
            W::Call(virtual_call(
                Builtin::Object,
                "getClass",
                "()Ljava/lang/Class;",
                linker,
            )?),
            W::Call(virtual_call(
                Builtin::Class,
                "getName",
                "()Ljava/lang/String;",
                linker,
            )?),
        ]);
    }
    code.extend([
        W::Call(concat::word("]", linker)),
        W::Call(linker.concatenate_strings(3)),
    ]);
    if task {
        code.push(W::End);
    }
    code.extend([W::End, W::End, W::Call(linker.concatenate_strings(2))]);
    Ok(())
}
