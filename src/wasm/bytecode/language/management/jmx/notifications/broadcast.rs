//! Snapshot iteration and identity-based listener registration.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        collections,
        concat::word,
        documents::{cast, field, virtual_call},
        exceptions::{self, Builtin, PAYLOAD, TAG},
        link::{Linker, NULL_REF},
        sam,
    },
};

use super::super::Class::*;
use super::{
    CALLBACK, FILTER, HANDLE, INFO_ARRAY, INIT_EXEC_INFO, Method, OBJECT, array_or_empty, builtin,
    copied_array, set,
};

const SUPPORT: Builtin = builtin(NotificationSupport);
const REGISTRATION: Builtin = builtin(NotificationEntry);
const MATCHER: Builtin = builtin(NotificationMatch);
const JOB: Builtin = builtin(NotificationJob);
const LIST: Builtin = Builtin::Collections(collections::Class::CopyOnWriteArrayList);
const ITERATOR: Builtin = Builtin::Collections(collections::Class::Iterator);
const EXECUTOR: Builtin = Builtin::Sam(sam::EXECUTOR);
const LIST_FIELD: u32 = 0;
const EXECUTOR_FIELD: u32 = 1;
const INFO_FIELD: u32 = 2;
const LISTENER_FIELD: u32 = 0;
const FILTER_FIELD: u32 = 1;
const HANDBACK_FIELD: u32 = 2;
const MATCH_ENTRY: u32 = 0;
const MATCH_MODE: u32 = 1;
const MATCH_ALL: i32 = 0;
const MATCH_FIRST: i32 = 1;
const MATCHED: i32 = 2;
const JOB_OWNER: u32 = 0;
const JOB_VALUE: u32 = 1;
const JOB_ENTRY: u32 = 2;

pub(super) fn emit<R: Read + Seek>(
    method: Method,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match method {
        Method::SupportInit { executor, info } => initialize(class, executor, info, linker, code),
        Method::SupportInfo => copied_array(class, INFO_FIELD, INFO_ARRAY, linker, code),
        Method::Add => add(class, linker, code),
        Method::Remove(exact) => remove(class, exact, linker, code),
        Method::Match => test(class, linker, code),
        Method::Send => send(class, linker, code),
        Method::Handle => {
            let invoke = virtual_call(
                builtin(NotificationListener),
                "handleNotification",
                CALLBACK,
                linker,
            )?;
            code.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(3),
                W::Call(invoke),
            ]);
            Ok(Vec::new())
        }
        Method::Deliver => deliver(class, linker, code),
        _ => unreachable!("notification value methods are emitted separately"),
    }
}

fn initialize<R: Read + Seek>(
    class: u32,
    executor: bool,
    info: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if !executor || !info {
        let init = constructor(SUPPORT, INIT_EXEC_INFO, class, class, linker)?;
        code.extend([
            W::LocalGet(0),
            if executor {
                W::LocalGet(1)
            } else {
                W::RefNull(NULL_REF)
            },
            if info {
                W::LocalGet(1)
            } else {
                W::RefNull(NULL_REF)
            },
            W::Call(init),
        ]);
        return Ok(Vec::new());
    }
    const LIST_LOCAL: u32 = 3;
    let list_class = linker.builtin_instance(LIST);
    let init = constructor(LIST, "()V", class, list_class, linker)?;
    code.extend([
        W::StructNewDefault(list_class),
        W::LocalTee(LIST_LOCAL),
        W::Call(init),
    ]);
    set(0, class, LIST_FIELD, W::LocalGet(LIST_LOCAL), code);
    set(0, class, EXECUTOR_FIELD, W::LocalGet(1), code);
    let ty = linker.classes.load(INFO_ARRAY)?;
    code.extend([W::LocalGet(0), cast(class)]);
    array_or_empty(2, ty, false, linker, code);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: INFO_FIELD,
    });
    Ok(vec![PAYLOAD])
}

fn constructor<R: Read + Seek>(
    owner: Builtin,
    descriptor: &str,
    caller: u32,
    allocation: u32,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let class = linker.classes.load_builtin(owner);
    linker
        .construct(
            caller,
            &MethodRef {
                class: owner.name().into(),
                name: "<init>".into(),
                descriptor: descriptor.into(),
            },
            class,
            allocation,
        )?
        .context("JMX listener constructor")
}

fn add<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    let message = word("Listener can't be null", linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(message),
        code,
    );
    code.push(W::End);
    field(class, LIST_FIELD, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::StructNew(linker.builtin_instance(REGISTRATION)),
        W::Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", linker)?),
        W::Drop,
    ]);
    Ok(Vec::new())
}

fn remove<R: Read + Seek>(
    class: u32,
    exact: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, LIST_FIELD, 0, code);
    code.extend([
        W::LocalGet(1),
        if exact {
            W::LocalGet(2)
        } else {
            W::RefNull(NULL_REF)
        },
        if exact {
            W::LocalGet(3)
        } else {
            W::RefNull(NULL_REF)
        },
        W::StructNew(linker.builtin_instance(REGISTRATION)),
        W::I32Const(if exact { MATCH_FIRST } else { MATCH_ALL }),
        W::StructNew(linker.builtin_instance(MATCHER)),
        W::Call(virtual_call(
            LIST,
            "removeIf",
            "(Ljava/util/function/Predicate;)Z",
            linker,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let message = word(
        if exact {
            "Listener not registered (with this filter and handback)"
        } else {
            "Listener not registered"
        },
        linker,
    );
    exceptions::throw_new_with_message(
        linker.exception(builtin(ListenerNotFound)),
        W::Call(message),
        code,
    );
    code.push(W::End);
    Ok(Vec::new())
}

fn test<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const EXPECTED: u32 = 2;
    const MODE: u32 = 3;
    let entry = linker.classes.load_builtin(REGISTRATION);
    field(class, MATCH_MODE, 0, code);
    code.extend([
        W::LocalTee(MODE),
        W::I32Const(MATCHED),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    field(class, MATCH_ENTRY, 0, code);
    code.push(W::LocalSet(EXPECTED));
    field(entry, LISTENER_FIELD, 1, code);
    field(entry, LISTENER_FIELD, EXPECTED, code);
    code.extend([
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(MODE),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    for slot in [FILTER_FIELD, HANDBACK_FIELD] {
        field(entry, slot, 1, code);
        field(entry, slot, EXPECTED, code);
        code.extend([
            W::RefEq,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    }
    set(0, class, MATCH_MODE, W::I32Const(MATCHED), code);
    code.push(W::I32Const(1));
    Ok(vec![PAYLOAD, ValType::I32])
}

fn send<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITER: u32 = 2;
    const ENTRY: u32 = 3;
    const ENABLED: u32 = 4;
    const FAILURE: u32 = 5;
    const JOB_LOCAL: u32 = 6;
    const RECEIVER: u32 = 7;
    let entry = linker.classes.load_builtin(REGISTRATION);
    let job = linker.builtin_instance(JOB);
    let (deliver, _) = linker.special_call(
        job,
        &MethodRef {
            class: JOB.name().into(),
            name: "run".into(),
            descriptor: "()V".into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    field(class, LIST_FIELD, 0, code);
    code.extend([
        W::Call(virtual_call(
            LIST,
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?),
        W::LocalSet(ITER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(virtual_call(ITERATOR, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(virtual_call(ITERATOR, "next", OBJECT, linker)?),
        W::LocalSet(ENTRY),
        W::I32Const(0),
        W::LocalSet(ENABLED),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    field(entry, FILTER_FIELD, ENTRY, code);
    code.extend([
        W::LocalTee(RECEIVER),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(RECEIVER),
        W::LocalGet(1),
        W::Call(virtual_call(
            builtin(NotificationFilter),
            "isNotificationEnabled",
            FILTER,
            linker,
        )?),
        W::End,
        W::LocalSet(ENABLED),
        W::Br(2),
    ]);
    finish_callback(FAILURE, linker, code);
    code.extend([
        W::LocalGet(ENABLED),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(ENTRY),
        W::StructNew(job),
        W::LocalSet(JOB_LOCAL),
    ]);
    field(class, EXECUTOR_FIELD, 0, code);
    code.extend([
        W::LocalTee(RECEIVER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(JOB_LOCAL),
        W::Call(deliver),
        W::Else,
        W::LocalGet(RECEIVER),
        W::LocalGet(JOB_LOCAL),
        W::Call(virtual_call(
            EXECUTOR,
            "execute",
            "(Ljava/lang/Runnable;)V",
            linker,
        )?),
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn deliver<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ENTRY: u32 = 1;
    const FAILURE: u32 = 2;
    let support = linker.classes.load_builtin(SUPPORT);
    let entry = linker.classes.load_builtin(REGISTRATION);
    let handle = linker
        .virtual_call(
            support,
            &MethodRef {
                class: SUPPORT.name().into(),
                name: "handleNotification".into(),
                descriptor: HANDLE.into(),
            },
            false,
        )?
        .0;
    field(class, JOB_ENTRY, 0, code);
    code.extend([W::LocalSet(ENTRY), W::Block(BlockType::Empty)]);
    exceptions::open_catch(code);
    field(class, JOB_OWNER, 0, code);
    field(entry, LISTENER_FIELD, ENTRY, code);
    field(class, JOB_VALUE, 0, code);
    field(entry, HANDBACK_FIELD, ENTRY, code);
    code.extend([W::Call(handle), W::Br(2)]);
    finish_callback(FAILURE, linker, code);
    Ok(vec![PAYLOAD; 2])
}

fn finish_callback<R: Read + Seek>(
    failure: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    exceptions::close_catch(code);
    code.push(W::LocalTee(failure));
    let exception = linker.classes.load_builtin(Builtin::Exception);
    linker.type_test(exception, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(failure),
        W::Throw(TAG),
        W::End,
        W::End,
    ]);
}
