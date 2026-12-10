//! Lifecycle of the Flow subscriber adapters returned by BodySubscribers.

use wasm_encoder::ValType;

use crate::{java::classfile::MethodRef, wasm::bytecode::sam};

use super::*;

const REQUEST: &str = "(J)V";
const PLATFORM: &str = "()Ljava/lang/Thread$Builder$OfPlatform;";
const PLATFORM_FLAG: &str = "(Z)Ljava/lang/Thread$Builder$OfPlatform;";
const BUILDER_START: &str = "(Ljava/lang/Runnable;)Ljava/lang/Thread;";

const SUBSCRIPTION: u32 = 3;
const DISCARD_SUBSCRIPTION: u32 = 2;

pub(super) fn subscribe<R: Read + Seek>(
    class: u32,
    forwarding: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let subscription = if forwarding {
        SUBSCRIPTION
    } else {
        DISCARD_SUBSCRIPTION
    };
    let cancel = upstream(linker, "cancel", COMPLETE)?;
    nonnull(1, linker, code);
    code.extend(get(class, 0, subscription));
    if forwarding {
        code.extend([W::RefIsNull, W::I32Eqz]);
    }
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(cancel),
        W::Return,
        W::End,
        W::LocalGet(0),
        cast(class),
        if forwarding {
            W::LocalGet(1)
        } else {
            W::I32Const(1)
        },
        W::StructSet {
            struct_type_index: class,
            field_index: subscription,
        },
    ]);
    if forwarding {
        code.extend(get(class, 0, DOWNSTREAM));
        code.extend([
            W::LocalGet(1),
            W::Call(downstream(linker, "onSubscribe", SUBSCRIBE)?),
        ]);
    } else {
        code.extend([
            W::LocalGet(1),
            W::I64Const(i64::MAX),
            W::Call(upstream(linker, "request", REQUEST)?),
        ]);
    }
    Ok(())
}

pub(super) fn next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FAILURE: u32 = 2;
    nonnull(1, linker, code);
    exceptions::open_catch(code);
    code.extend(get(class, 0, DOWNSTREAM));
    code.extend([
        W::LocalGet(1),
        W::Call(downstream(linker, "onNext", NEXT)?),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(FAILURE));
    code.extend(get(class, 0, SUBSCRIPTION));
    code.push(W::Call(upstream(linker, "cancel", COMPLETE)?));
    let (error, _) = linker.special_call(
        class,
        &MethodRef {
            class: ForwardingSubscriber.name().into(),
            name: "onError".into(),
            descriptor: ERROR.into(),
        },
        false,
    )?;
    code.extend([W::LocalGet(0), W::LocalGet(FAILURE), W::Call(error)]);
    Ok(vec![PAYLOAD])
}

pub(super) fn complete_body<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CALLBACK_FAILURE: u32 = 1;
    const SCHEDULE_FAILURE: u32 = 2;
    let on_complete = downstream(linker, "onComplete", COMPLETE)?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend(get(class, 0, DOWNSTREAM));
    code.extend([W::Call(on_complete), W::Br(2)]);
    exceptions::close_catch(code);
    code.extend([W::LocalSet(CALLBACK_FAILURE), W::End]);

    // Finishing is independent of whether the downstream completion callback threw.
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    schedule_finisher(class, linker, code)?;
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.push(W::LocalSet(SCHEDULE_FAILURE));
    finish(class, W::LocalGet(SCHEDULE_FAILURE), true, linker, code)?;
    code.push(W::End);

    code.extend([
        W::LocalGet(CALLBACK_FAILURE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CALLBACK_FAILURE),
        W::Throw(TAG),
        W::End,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn schedule_finisher<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let task = instance(ForwardingFinisher, linker);
    if linker.classes.target_release() >= 25 {
        let platform = linker.call(
            class,
            &MethodRef {
                class: Builtin::Thread.name().into(),
                name: "ofPlatform".into(),
                descriptor: PLATFORM.into(),
            },
            false,
        )?;
        let builder = "java/lang/Thread$Builder$OfPlatform";
        let daemon = virtual_call(linker, builder, "daemon", PLATFORM_FLAG, true)?;
        let inherit = virtual_call(
            linker,
            builder,
            "inheritInheritableThreadLocals",
            PLATFORM_FLAG,
            true,
        )?;
        let start = virtual_call(
            linker,
            "java/lang/Thread$Builder",
            "start",
            BUILDER_START,
            true,
        )?;
        code.extend([
            W::Call(platform),
            W::I32Const(1),
            W::Call(daemon),
            W::I32Const(0),
            W::Call(inherit),
            W::LocalGet(0),
            W::StructNew(task),
            W::Call(start),
            W::Drop,
        ]);
    } else {
        let run = virtual_call(
            linker,
            Builtin::Sam(sam::RUNNABLE).name(),
            "run",
            COMPLETE,
            true,
        )?;
        code.extend([W::LocalGet(0), W::StructNew(task), W::Call(run)]);
    }
    Ok(())
}

pub(super) fn run_finisher<R: Read + Seek>(
    task: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OWNER: u32 = 1;
    const VALUE: u32 = 2;
    let owner = instance(ForwardingSubscriber, linker);
    let apply = virtual_call(
        linker,
        "java/util/function/Function",
        "apply",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        true,
    )?;
    code.extend(get(task, 0, 0));
    code.push(W::LocalSet(OWNER));
    if linker.classes.target_release() >= 25 {
        code.extend(get(owner, OWNER, FUTURE));
        let body = future(linker);
        code.extend([
            cast(body),
            W::StructGet {
                struct_type_index: body,
                field_index: STATE,
            },
            W::I32Const(PENDING),
            W::I32Ne,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
    }
    exceptions::open_catch(code);
    code.extend(get(owner, OWNER, FINISHER));
    code.extend([
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(VALUE),
    ]);
    code.extend(get(owner, OWNER, DOWNSTREAM));
    code.extend([W::Call(apply), W::End, W::LocalSet(VALUE)]);
    code.extend(get(owner, OWNER, FUTURE));
    code.extend([
        W::LocalGet(VALUE),
        W::Call(complete(false, linker)?),
        W::Drop,
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(VALUE));
    code.extend(get(owner, OWNER, FUTURE));
    code.extend([
        W::LocalGet(VALUE),
        W::Call(complete(true, linker)?),
        W::Drop,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn upstream<R: Read + Seek>(linker: &mut Linker<R>, name: &str, descriptor: &str) -> Result<u32> {
    virtual_call(linker, FlowSubscription.name(), name, descriptor, true)
}
