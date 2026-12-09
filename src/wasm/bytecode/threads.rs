//! Java platform thread objects and calls into the cooperative scheduler.

pub(super) mod scheduler;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{FINAL, PUBLIC, STATIC};

use self::scheduler::Operation;
use super::{
    Body, Value, concat,
    documents::{field, nonnull, throw, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
};

pub(super) const LOADER: u32 = 0;
pub(super) const NAME: u32 = 1;
pub(super) const TARGET: u32 = 2;
pub(super) const ID: u32 = 3;
pub(super) const DAEMON: u32 = 4;
pub(super) const STATE: u32 = 5;
pub(super) const INTERRUPTED: u32 = 6;
pub(super) const WAIT_TARGET: u32 = 7;
pub(super) const DEADLINE: u32 = 8;
pub(super) const WAIT_INTERRUPTED: u32 = 9;

pub(super) const NEW: i32 = 0;
pub(super) const RUNNABLE: i32 = 1;
pub(super) const SLEEPING: i32 = 2;
pub(super) const JOINING: i32 = 3;
pub(super) const BLOCKED: i32 = 4;
pub(super) const WAITING: i32 = 5;
pub(super) const TERMINATED: i32 = 6;

pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I64,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    ValType::I64,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init {
        name: Option<u32>,
        target: Option<u32>,
    },
    Run,
    Start,
    Alive,
    Get(u32),
    Name,
    Daemon,
    Id(bool),
    Interrupt,
    Interrupted(bool),
    Join(u8),
    Sleep(bool),
    Yield,
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = &[
        (
            "<init>",
            "()V",
            Self::Init {
                name: None,
                target: None,
            },
        ),
        (
            "<init>",
            "(Ljava/lang/String;)V",
            Self::Init {
                name: Some(1),
                target: None,
            },
        ),
        (
            "<init>",
            "(Ljava/lang/Runnable;)V",
            Self::Init {
                name: None,
                target: Some(1),
            },
        ),
        (
            "<init>",
            "(Ljava/lang/Runnable;Ljava/lang/String;)V",
            Self::Init {
                name: Some(2),
                target: Some(1),
            },
        ),
        ("run", "()V", Self::Run),
        ("start", "()V", Self::Start),
        ("isAlive", "()Z", Self::Alive),
        ("getName", "()Ljava/lang/String;", Self::Get(NAME)),
        ("setName", "(Ljava/lang/String;)V", Self::Name),
        ("isDaemon", "()Z", Self::Get(DAEMON)),
        ("setDaemon", "(Z)V", Self::Daemon),
        ("getId", "()J", Self::Id(false)),
        ("threadId", "()J", Self::Id(true)),
        ("interrupt", "()V", Self::Interrupt),
        ("isInterrupted", "()Z", Self::Interrupted(false)),
        ("interrupted", "()Z", Self::Interrupted(true)),
        ("join", "()V", Self::Join(0)),
        ("join", "(J)V", Self::Join(1)),
        ("join", "(JI)V", Self::Join(2)),
        ("sleep", "(J)V", Self::Sleep(false)),
        ("sleep", "(JI)V", Self::Sleep(true)),
        ("yield", "()V", Self::Yield),
    ];

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::METHODS
            .iter()
            .find_map(|&(n, d, method)| ((name, descriptor) == (n, d)).then_some(method))
    }

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::METHODS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn since(self) -> u16 {
        if matches!(self, Self::Id(true)) {
            19
        } else {
            8
        }
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Sleep(_) | Self::Yield | Self::Interrupted(true) => STATIC,
                Self::Alive
                | Self::Get(_)
                | Self::Name
                | Self::Daemon
                | Self::Id(true)
                | Self::Join(_) => FINAL,
                _ => 0,
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Init { name, target } => init(class, name, target, linker, &mut code)?,
            Self::Run => {
                let run = virtual_call(Builtin::Sam(super::sam::RUNNABLE), "run", "()V", linker)?;
                field(class, TARGET, 0, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::Call(run),
                ]);
                vec![PAYLOAD]
            }
            Self::Alive => {
                alive(class, 0, &mut code);
                Vec::new()
            }
            Self::Get(index) => {
                field(class, index, 0, &mut code);
                Vec::new()
            }
            Self::Id(_) => {
                field(class, ID, 0, &mut code);
                Vec::new()
            }
            Self::Name => {
                nonnull(1, linker, &mut code);
                store(class, 0, NAME, W::LocalGet(1), &mut code);
                Vec::new()
            }
            Self::Daemon => {
                alive(class, 0, &mut code);
                code.push(W::If(BlockType::Empty));
                throw(Builtin::IllegalThreadStateException, linker, &mut code);
                code.push(W::End);
                store(class, 0, DAEMON, W::LocalGet(1), &mut code);
                Vec::new()
            }
            Self::Start => {
                field(class, STATE, 0, &mut code);
                code.extend([W::I32Const(NEW), W::I32Ne, W::If(BlockType::Empty)]);
                throw(Builtin::IllegalThreadStateException, linker, &mut code);
                code.push(W::End);
                let globals = linker.thread_globals();
                code.extend([
                    W::GlobalGet(globals.current),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::UnsupportedOperationException, linker, &mut code);
                code.push(W::End);
                store(class, 0, STATE, W::I32Const(RUNNABLE), &mut code);
                let worker = linker.thread_op(Operation::Worker);
                scheduler::spawn(0, worker, linker, &mut code);
                Vec::new()
            }
            Self::Interrupt => {
                alive(class, 0, &mut code);
                // New threads on modern Java retain an interrupt made before start.
                if linker.classes.target_release() >= 11 {
                    field(class, STATE, 0, &mut code);
                    code.extend([W::I32Eqz, W::I32Or]);
                }
                code.push(W::If(BlockType::Empty));
                store(class, 0, INTERRUPTED, W::I32Const(1), &mut code);
                field(class, STATE, 0, &mut code);
                code.extend([W::I32Const(WAITING), W::I32Eq, W::If(BlockType::Empty)]);
                store(class, 0, WAIT_INTERRUPTED, W::I32Const(1), &mut code);
                store(class, 0, STATE, W::I32Const(RUNNABLE), &mut code);
                code.push(W::End);
                code.push(W::End);
                Vec::new()
            }
            Self::Interrupted(false) => {
                field(class, INTERRUPTED, 0, &mut code);
                Vec::new()
            }
            Self::Interrupted(true) => {
                let current = linker.current_thread();
                code.extend([W::Call(current), W::LocalSet(0)]);
                field(class, INTERRUPTED, 0, &mut code);
                store(class, 0, INTERRUPTED, W::I32Const(0), &mut code);
                vec![PAYLOAD]
            }
            Self::Join(args) => scheduler::join(class, args, linker, &mut code),
            Self::Sleep(nanos) => scheduler::sleep(class, nanos, linker, &mut code),
            Self::Yield => {
                code.push(W::Call(linker.thread_op(Operation::Tick)));
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn init<R: Read + Seek>(
    class: u32,
    name: Option<u32>,
    target: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if let Some(name) = name {
        nonnull(name, linker, code);
    }
    let parent = 1 + u32::from(name.is_some()) + u32::from(target.is_some());
    code.extend([W::Call(linker.current_thread()), W::LocalSet(parent)]);
    code.extend([W::LocalGet(0), cast(class)]);
    field(class, LOADER, parent, code);
    code.push(set(class, LOADER));
    code.extend([W::LocalGet(0), cast(class)]);
    field(class, DAEMON, parent, code);
    code.push(set(class, DAEMON));
    if let Some(target) = target {
        store(class, 0, TARGET, W::LocalGet(target), code);
    }
    let ids = linker.thread_globals().identifiers;
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::GlobalGet(ids),
        W::I64Const(1),
        W::I64Add,
        W::LocalTee(parent + 1),
        W::GlobalSet(ids),
        W::LocalGet(parent + 1),
        W::I64Const(1),
        W::I64Add,
        set(class, ID),
    ]);
    if let Some(name) = name {
        store(class, 0, NAME, W::LocalGet(name), code);
    } else {
        let names = linker.thread_globals().names;
        let decimal = linker.call(
            class,
            &crate::java::classfile::MethodRef {
                class: Builtin::String.name().into(),
                name: "valueOf".into(),
                descriptor: "(I)Ljava/lang/String;".into(),
            },
            false,
        )?;
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::Call(concat::word("Thread-", linker)),
            W::GlobalGet(names),
            W::Call(decimal),
            W::Call(linker.concatenate_strings(2)),
            set(class, NAME),
            W::GlobalGet(names),
            W::I32Const(1),
            W::I32Add,
            W::GlobalSet(names),
        ]);
    }
    Ok(vec![PAYLOAD, ValType::I64])
}

pub(super) fn main_fields(loader: u32, name: u32) -> [W<'static>; 10] {
    [
        W::Call(loader),
        W::Call(name),
        W::RefNull(NULL_REF),
        W::I64Const(1),
        W::I32Const(0),
        W::I32Const(RUNNABLE),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::I64Const(0),
        W::I32Const(0),
    ]
}

pub(super) fn alive(class: u32, local: u32, code: &mut Vec<W<'static>>) {
    field(class, STATE, local, code);
    code.extend([
        W::I32Const(1),
        W::I32Sub,
        W::I32Const(TERMINATED - 1),
        W::I32LtU,
    ]);
}

pub(super) fn store(
    class: u32,
    object: u32,
    index: u32,
    value: W<'static>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(object), cast(class), value, set(class, index)]);
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn set(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}
