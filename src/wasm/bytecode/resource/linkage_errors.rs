//! Bootstrap exception construction for failed symbolic references.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W};

use crate::java::classfile::MethodRef;

use super::super::{
    Body, Signature, Value, concat, declarations, documents,
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    reflection::Kind,
    stack_trace,
};

pub(in crate::wasm::bytecode) fn construct<R: Read + Seek>(
    name: &str,
    has_message: bool,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const MESSAGE: u32 = 0;
    const CAUSE: u32 = 1;
    const INSTANCE: u32 = 2;

    // The host recreates a cached resolution error and its cause in a
    // separate Wasm module. Capture the current Java caller on each replay,
    // even though this module never reads the stack trace itself.
    linker.enable_stack_traces()?;
    let chars = linker.classes.load("[C")?;
    let throwable = linker.exception(Builtin::Throwable);
    let signature = Signature {
        params: vec![Value::Ref(chars), Value::Ref(throwable)],
        result: Some(Value::Ref(throwable)),
    };
    let known = Builtin::by_name(name)
        .filter(|builtin| builtin.available(linker.classes.target_release()))
        .map(|builtin| linker.classes.load_builtin(builtin))
        .filter(|&class| linker.class_scope(Some(class)).0 == 0);
    let descriptor = if has_message {
        "(Ljava/lang/String;)V"
    } else {
        "()V"
    };
    let init_cause = documents::virtual_call(
        Builtin::Throwable,
        "initCause",
        "(Ljava/lang/Throwable;)Ljava/lang/Throwable;",
        linker,
    )?;

    let mut code = Vec::new();
    exceptions::open_catch(&mut code);
    if let Some(class) = known
        && let Some(builtin) = linker.classes.builtin(class)
        && declarations::members(builtin, Kind::Constructor, linker.classes.target_release())
            .into_iter()
            .any(|(_, constructor)| constructor.descriptor == descriptor)
    {
        let constructor = linker
            .construct(
                class,
                &MethodRef {
                    class: name.to_owned(),
                    name: "<init>".into(),
                    descriptor: descriptor.into(),
                },
                class,
                class,
            )?
            .context("missing builtin exception constructor")?;
        let class = linker.allocate(class, name)?;
        code.extend([
            W::Call(linker.initialize(class)),
            linker.new_object(class),
            W::LocalTee(INSTANCE),
        ]);
        if has_message {
            code.extend([
                W::LocalGet(MESSAGE),
                W::RefCastNonNull(HeapType::Concrete(chars)),
                W::StructNew(linker.runtime_string()),
            ]);
        }
        code.extend([W::Call(constructor), W::LocalGet(INSTANCE)]);
    } else {
        let (error, detail) = if known.is_none() {
            (Builtin::NoClassDefFoundError, name.to_owned())
        } else {
            let class = name.replace('/', ".");
            let param = if has_message { "java.lang.String" } else { "" };
            (
                Builtin::NoSuchMethodError,
                format!("{class}: method 'void <init>({param})' not found"),
            )
        };
        let detail = concat::word(&detail, linker);
        code.extend(exceptions::new_throwable(
            linker.exception(error),
            W::RefNull(NULL_REF),
            W::Call(detail),
            false,
        ));
        code.push(W::Call(linker.stack_capture(stack_trace::Capture::Ensure)));
    }
    code.extend([
        W::LocalSet(INSTANCE),
        W::LocalGet(CAUSE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(INSTANCE),
        W::LocalGet(CAUSE),
        W::Call(init_cause),
        W::Drop,
        W::End,
        W::LocalGet(INSTANCE),
        W::Return,
    ]);
    exceptions::close_catch(&mut code);
    code.push(W::End);
    Ok((signature, Body::new([PAYLOAD], code)))
}
