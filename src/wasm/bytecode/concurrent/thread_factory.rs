//! Executors' default platform-thread factory.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{Instruction as W, ValType};

use crate::java::classfile::{MethodRef, PRIVATE, PUBLIC, STATIC};

use super::{Builtin, Class, Linker, PAYLOAD, Value};
use crate::wasm::bytecode::{
    concat,
    documents::{cast, field, virtual_call},
    link::CONSTRUCTOR,
    threads::group::NORMAL_PRIORITY,
};

const FACTORY: Builtin = Builtin::Concurrent(Class::DefaultThreadFactory);
const GROUP: u32 = 0;
const PREFIX: u32 = 1;
const SEQUENCE: u32 = 2;
const FACTORY_RETURN: &str = "()Ljava/util/concurrent/ThreadFactory;";
const THREAD_CONSTRUCTOR: &str =
    "(Ljava/lang/ThreadGroup;Ljava/lang/Runnable;Ljava/lang/String;J)V";
const THREAD_RETURN: &str = "(Ljava/lang/Runnable;)Ljava/lang/Thread;";

pub(super) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, ValType::I32];

#[derive(Clone, Copy)]
pub(super) enum Method {
    UtilityConstructor,
    Factory,
    Init,
    Thread,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Executors, "<init>", "()V") => Self::UtilityConstructor,
        (Class::Executors, "defaultThreadFactory", FACTORY_RETURN) => Self::Factory,
        (Class::DefaultThreadFactory, "<init>", "()V") => Self::Init,
        (Class::DefaultThreadFactory, "newThread", THREAD_RETURN) => Self::Thread,
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::UtilityConstructor => PRIVATE,
            Self::Factory => PUBLIC | STATIC,
            Self::Init => 0,
            Self::Thread => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::UtilityConstructor => Ok(Vec::new()),
            Self::Factory => {
                let (factory, init) = constructor(class, FACTORY, "()V", linker)?;
                code.extend([
                    W::Call(linker.initialize(factory)),
                    W::StructNewDefault(factory),
                    W::LocalTee(0),
                    W::Call(init),
                    W::LocalGet(0),
                ]);
                Ok(vec![PAYLOAD])
            }
            Self::Init => {
                let current = linker.current_thread();
                let group = virtual_call(
                    Builtin::Thread,
                    "getThreadGroup",
                    "()Ljava/lang/ThreadGroup;",
                    linker,
                )?;
                let decimal = decimal(class, linker)?;
                let pool = linker.global(Value::Int);
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::Call(current),
                    W::Call(group),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: GROUP,
                    },
                    W::GlobalGet(pool),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalTee(1),
                    W::GlobalSet(pool),
                    W::LocalGet(0),
                    cast(class),
                    W::Call(concat::word("pool-", linker)),
                    W::LocalGet(1),
                    W::Call(decimal),
                    W::Call(concat::word("-thread-", linker)),
                    W::Call(linker.concatenate_strings(3)),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: PREFIX,
                    },
                ]);
                Ok(vec![ValType::I32])
            }
            Self::Thread => {
                let (thread, init) =
                    constructor(class, Builtin::Thread, THREAD_CONSTRUCTOR, linker)?;
                let decimal = decimal(class, linker)?;
                let daemon = virtual_call(Builtin::Thread, "setDaemon", "(Z)V", linker)?;
                let priority = virtual_call(Builtin::Thread, "setPriority", "(I)V", linker)?;
                code.extend([W::LocalGet(0), cast(class)]);
                field(class, SEQUENCE, 0, code);
                code.extend([
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalTee(3),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: SEQUENCE,
                    },
                    W::Call(linker.initialize(thread)),
                    W::StructNewDefault(thread),
                    W::LocalTee(2),
                ]);
                field(class, GROUP, 0, code);
                code.push(W::LocalGet(1));
                field(class, PREFIX, 0, code);
                code.extend([
                    W::LocalGet(3),
                    W::Call(decimal),
                    W::Call(linker.concatenate_strings(2)),
                    W::I64Const(0),
                    W::Call(init),
                    W::LocalGet(2),
                    W::I32Const(0),
                    W::Call(daemon),
                    W::LocalGet(2),
                    W::I32Const(NORMAL_PRIORITY),
                    W::Call(priority),
                    W::LocalGet(2),
                ]);
                Ok(vec![PAYLOAD, ValType::I32])
            }
        }
    }
}

fn constructor<R: Read + Seek>(
    caller: u32,
    builtin: Builtin,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<(u32, u32)> {
    let class = linker.builtin_instance(builtin);
    let init = linker
        .construct(
            caller,
            &MethodRef {
                class: builtin.name().into(),
                name: CONSTRUCTOR.into(),
                descriptor: descriptor.into(),
            },
            class,
            class,
        )?
        .with_context(|| format!("{} constructor for the thread factory", builtin.name()))?;
    Ok((class, init))
}

fn decimal<R: Read + Seek>(caller: u32, linker: &mut Linker<R>) -> Result<u32> {
    linker.call(
        caller,
        &MethodRef {
            class: Builtin::String.name().into(),
            name: "valueOf".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        },
        false,
    )
}
