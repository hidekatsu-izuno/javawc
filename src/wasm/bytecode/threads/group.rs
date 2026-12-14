//! Platform thread group hierarchy and membership.

mod tree;

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{FINAL, MethodRef, PUBLIC};

use super::{
    super::{
        arrays::Helper as ArrayHelper,
        collections, concat,
        documents::{cast, field, nonnull, throw, virtual_call},
        exceptions::Builtin,
        link::{CONSTRUCTOR, Linker, NULL_REF},
        references, stack_trace,
    },
    GROUP, scheduler,
};

pub(super) const MIN_PRIORITY: i32 = 1;
pub(super) const MAX_PRIORITY: i32 = 10;
pub(in crate::wasm::bytecode) const NORMAL_PRIORITY: i32 = 5;
const NAME: u32 = 0;
pub(super) const PARENT: u32 = 1;
pub(super) const PRIORITY: u32 = 2;
const DAEMON: u32 = 3;
const CHILDREN: u32 = 4;
const DESTROYED: u32 = 6;
pub(in crate::wasm::bytecode) const BEAN_INFO_CACHE: u32 = 5;

pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[
    super::PAYLOAD,
    super::PAYLOAD,
    ValType::I32,
    ValType::I32,
    super::PAYLOAD,
    super::PAYLOAD,
    ValType::I32,
];

const LIST: Builtin = Builtin::Collections(collections::Class::ArrayList);
const WEAK: Builtin = Builtin::Reference(references::Class::Weak);
const REFERENCE: Builtin = Builtin::Reference(references::Class::Reference);
const GROUP_RETURN: &str = "()Ljava/lang/ThreadGroup;";
const THREAD_ARRAY: &str = "([Ljava/lang/Thread;)I";
const THREAD_ARRAY_RECURSIVE: &str = "([Ljava/lang/Thread;Z)I";
const UNCAUGHT: &str = "(Ljava/lang/Thread;Ljava/lang/Throwable;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Get(u32),
    Daemon,
    SetPriority,
    ParentOf,
    Count,
    Enumerate(bool),
    GroupCount,
    Groups(bool),
    Interrupt,
    CheckAccess,
    Destroyed,
    Destroy,
    List,
    Text,
    Uncaught,
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = &[
        (CONSTRUCTOR, "(Ljava/lang/String;)V", Self::Init(false)),
        (
            CONSTRUCTOR,
            "(Ljava/lang/ThreadGroup;Ljava/lang/String;)V",
            Self::Init(true),
        ),
        ("getName", "()Ljava/lang/String;", Self::Get(NAME)),
        ("getParent", GROUP_RETURN, Self::Get(PARENT)),
        ("getMaxPriority", "()I", Self::Get(PRIORITY)),
        ("isDaemon", "()Z", Self::Get(DAEMON)),
        ("setDaemon", "(Z)V", Self::Daemon),
        ("setMaxPriority", "(I)V", Self::SetPriority),
        ("parentOf", "(Ljava/lang/ThreadGroup;)Z", Self::ParentOf),
        ("activeCount", "()I", Self::Count),
        ("enumerate", THREAD_ARRAY, Self::Enumerate(false)),
        ("enumerate", THREAD_ARRAY_RECURSIVE, Self::Enumerate(true)),
        ("activeGroupCount", "()I", Self::GroupCount),
        (
            "enumerate",
            "([Ljava/lang/ThreadGroup;)I",
            Self::Groups(false),
        ),
        (
            "enumerate",
            "([Ljava/lang/ThreadGroup;Z)I",
            Self::Groups(true),
        ),
        ("interrupt", "()V", Self::Interrupt),
        ("checkAccess", "()V", Self::CheckAccess),
        ("isDestroyed", "()Z", Self::Destroyed),
        ("destroy", "()V", Self::Destroy),
        ("list", "()V", Self::List),
        ("uncaughtException", UNCAUGHT, Self::Uncaught),
        ("toString", "()Ljava/lang/String;", Self::Text),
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

    pub fn access(self) -> u16 {
        PUBLIC
            | if matches!(
                self,
                Self::Get(_)
                    | Self::Daemon
                    | Self::SetPriority
                    | Self::ParentOf
                    | Self::Interrupt
                    | Self::CheckAccess
                    | Self::Destroy
            ) {
                FINAL
            } else {
                0
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        Ok(match self {
            Self::Init(explicit) => initialize(class, explicit, linker, code)?,
            Self::Get(slot) => {
                field(class, slot, 0, code);
                Vec::new()
            }
            Self::Daemon => {
                super::store(class, 0, DAEMON, W::LocalGet(1), code);
                Vec::new()
            }
            Self::SetPriority => set_priority(class, linker, code)?,
            Self::ParentOf => {
                parent_of(class, 0, 1, W::I32Const(1), code);
                Vec::new()
            }
            Self::Count | Self::Enumerate(_) | Self::Interrupt => {
                members(self, class, linker, code)?
            }
            Self::Groups(false) => {
                let recursive = virtual_call(
                    Builtin::ThreadGroup,
                    "enumerate",
                    "([Ljava/lang/ThreadGroup;Z)I",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::Call(recursive),
                ]);
                vec![]
            }
            Self::Destroyed => {
                field(class, DESTROYED, 0, code);
                vec![]
            }
            // Explicit destruction was retired in JDK 19. No SecurityManager
            // is installed for the headless runtime.
            Self::CheckAccess => vec![],
            Self::Destroy if linker.classes.target_release() >= 21 => vec![],
            Self::GroupCount | Self::Groups(true) | Self::List | Self::Destroy => {
                tree::emit(self, class, linker, code)?
            }
            Self::Text => {
                let object_class =
                    virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
                let name = virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
                let decimal = linker.call(
                    class,
                    &MethodRef {
                        class: Builtin::String.name().into(),
                        name: "valueOf".into(),
                        descriptor: "(I)Ljava/lang/String;".into(),
                    },
                    false,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(object_class),
                    W::Call(name),
                    W::Call(concat::word("[name=", linker)),
                ]);
                field(class, NAME, 0, code);
                code.push(W::Call(concat::word(",maxpri=", linker)));
                field(class, PRIORITY, 0, code);
                code.extend([
                    W::Call(decimal),
                    W::Call(concat::word("]", linker)),
                    W::Call(linker.concatenate_strings(6)),
                ]);
                Vec::new()
            }
            Self::Uncaught => {
                let handler =
                    virtual_call(Builtin::ThreadGroup, "uncaughtException", UNCAUGHT, linker)?;
                field(class, PARENT, 0, code);
                code.extend([
                    W::LocalTee(3),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(handler),
                    W::Return,
                    W::End,
                ]);
                let handler = virtual_call(
                    Builtin::Sam(super::super::sam::UNCAUGHT_EXCEPTION_HANDLER),
                    "uncaughtException",
                    UNCAUGHT,
                    linker,
                )?;
                code.extend([
                    W::GlobalGet(linker.thread_globals().default_handler),
                    W::LocalTee(3),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(handler),
                    W::Return,
                    W::End,
                ]);
                let thread_death = linker.classes.load_builtin(Builtin::ThreadDeath);
                code.extend([
                    W::LocalGet(2),
                    W::RefTestNonNull(wasm_encoder::HeapType::Concrete(thread_death)),
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                nonnull(1, linker, code);
                let thread = linker.classes.load_builtin(Builtin::Thread);
                field(thread, super::NAME, 1, code);
                code.push(W::LocalSet(3));
                stack_trace::uncaught_thread(2, 3, linker, code)?;
                vec![super::PAYLOAD]
            }
        })
    }
}

pub(in crate::wasm::bytecode) fn root_fields(name: u32, parent: W<'static>) -> [W<'static>; 7] {
    [
        W::Call(name),
        parent,
        W::I32Const(MAX_PRIORITY),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(0),
    ]
}

pub(super) fn check_live<R: Read + Seek>(
    class: u32,
    group: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if linker.classes.target_release() < 21 {
        field(class, DESTROYED, group, code);
        code.push(W::If(BlockType::Empty));
        throw(Builtin::IllegalThreadStateException, linker, code);
        code.push(W::End);
    }
}

fn constructor<R: Read + Seek>(
    class: u32,
    builtin: Builtin,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<(u32, u32)> {
    let owner = linker.builtin_instance(builtin);
    let init = linker
        .construct(
            class,
            &MethodRef {
                class: builtin.name().into(),
                name: CONSTRUCTOR.into(),
                descriptor: descriptor.into(),
            },
            owner,
            owner,
        )?
        .with_context(|| format!("{} constructor for ThreadGroup", builtin.name()))?;
    Ok((owner, init))
}

fn initialize<R: Read + Seek>(
    class: u32,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (name, parent, children, child) = if explicit { (2, 1, 3, 4) } else { (1, 2, 3, 4) };
    if explicit {
        nonnull(parent, linker, code);
    } else {
        let thread = linker.classes.load_builtin(Builtin::Thread);
        code.extend([W::Call(linker.current_thread()), W::LocalSet(parent)]);
        field(thread, GROUP, parent, code);
        code.push(W::LocalSet(parent));
    }
    check_live(class, parent, linker, code);
    super::store(class, 0, NAME, W::LocalGet(name), code);
    super::store(class, 0, PARENT, W::LocalGet(parent), code);
    for slot in [PRIORITY, DAEMON] {
        code.extend([W::LocalGet(0), cast(class)]);
        field(class, slot, parent, code);
        code.push(super::set(class, slot));
    }
    let (list, init) = constructor(class, LIST, "()V", linker)?;
    field(class, CHILDREN, parent, code);
    code.extend([
        W::LocalTee(children),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(list),
        W::LocalTee(children),
        W::Call(init),
    ]);
    super::store(class, parent, CHILDREN, W::LocalGet(children), code);
    code.extend([W::End, W::LocalGet(children)]);
    if linker.classes.target_release() >= 21 {
        let (weak, init) = constructor(class, WEAK, "(Ljava/lang/Object;)V", linker)?;
        code.extend([
            W::StructNewDefault(weak),
            W::LocalTee(child),
            W::LocalGet(0),
            W::Call(init),
            W::LocalGet(child),
        ]);
    } else {
        code.push(W::LocalGet(0));
    }
    let add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([W::Call(add), W::Drop]);
    Ok(vec![super::PAYLOAD; if explicit { 2 } else { 3 }])
}

pub(super) fn valid_priority(local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(MIN_PRIORITY),
        W::I32Sub,
        W::I32Const(MAX_PRIORITY - MIN_PRIORITY),
        W::I32LeU,
    ]);
}

pub(super) fn clamp(
    group_type: u32,
    group: u32,
    requested: u32,
    limit: u32,
    code: &mut Vec<W<'static>>,
) {
    field(group_type, PRIORITY, group, code);
    code.extend([
        W::LocalSet(limit),
        W::LocalGet(requested),
        W::LocalGet(limit),
        W::LocalGet(requested),
        W::LocalGet(limit),
        W::I32LtS,
        W::Select,
    ]);
}

fn set_priority<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (parent, limit, children, child, index) = (2, 3, 4, 5, 6);
    valid_priority(1, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty), W::Return, W::End]);
    code.extend([W::LocalGet(0), cast(class)]);
    field(class, PARENT, 0, code);
    code.extend([
        W::LocalTee(parent),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(1),
        W::Else,
    ]);
    clamp(class, parent, 1, limit, code);
    code.extend([W::End, super::set(class, PRIORITY)]);
    let set = virtual_call(Builtin::ThreadGroup, "setMaxPriority", "(I)V", linker)?;
    // The platform's main group is created before the user-group constructor is needed.
    code.extend([
        W::LocalGet(parent),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(linker.main_thread_group()),
        W::LocalGet(1),
        W::Call(set),
        W::End,
    ]);
    field(class, CHILDREN, 0, code);
    code.extend([
        W::LocalTee(children),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    let size = virtual_call(LIST, "size", "()I", linker)?;
    let get = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", linker)?;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(children),
        W::Call(size),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(children),
        W::LocalGet(index),
        W::Call(get),
    ]);
    if linker.classes.target_release() >= 21 {
        let referent = virtual_call(REFERENCE, "get", "()Ljava/lang/Object;", linker)?;
        code.push(W::Call(referent));
    }
    code.extend([
        W::LocalTee(child),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(child),
        W::LocalGet(1),
        W::Call(set),
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![
        super::PAYLOAD,
        ValType::I32,
        super::PAYLOAD,
        super::PAYLOAD,
        ValType::I32,
    ])
}

fn parent_of(
    class: u32,
    ancestor: u32,
    group: u32,
    recursive: W<'static>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::Block(BlockType::Result(ValType::I32)),
        W::Loop(BlockType::Empty),
        W::LocalGet(group),
        W::LocalGet(ancestor),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Br(2),
        W::End,
        W::LocalGet(group),
        W::RefIsNull,
        recursive,
        W::I32Eqz,
        W::I32Or,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Br(2),
        W::End,
    ]);
    field(class, PARENT, group, code);
    code.extend([W::LocalSet(group), W::Br(0), W::End, W::Unreachable, W::End]);
}

fn members<R: Read + Seek>(
    method: Method,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = matches!(method, Method::Enumerate(_));
    let explicit_recursive = matches!(method, Method::Enumerate(true));
    let node = 1 + u32::from(array) + u32::from(explicit_recursive);
    let (candidate, group, count, capacity) = (node + 1, node + 2, node + 3, node + 4);
    let thread = linker.classes.load_builtin(Builtin::Thread);
    let array_type = if array {
        nonnull(1, linker, code);
        linker.classes.load("[Ljava/lang/Thread;")?;
        let ty = linker
            .classes
            .reference_array()
            .expect("reference array storage");
        code.extend([W::LocalGet(1), cast(ty), W::ArrayLen, W::LocalSet(capacity)]);
        Some(ty)
    } else {
        None
    };
    let current = linker.current_thread();
    scheduler::first_group_member(linker, node, code);
    code.extend([
        W::Call(current),
        W::LocalSet(candidate),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    if array {
        code.extend([
            W::LocalGet(count),
            W::LocalGet(capacity),
            W::I32GeU,
            W::BrIf(1),
        ]);
    }
    super::platform_alive(thread, candidate, linker, code);
    code.push(W::If(BlockType::Empty));
    field(thread, GROUP, candidate, code);
    code.push(W::LocalSet(group));
    parent_of(
        class,
        0,
        group,
        if explicit_recursive {
            W::LocalGet(2)
        } else {
            W::I32Const(1)
        },
        code,
    );
    code.push(W::If(BlockType::Empty));
    if let Some(ty) = array_type {
        code.extend([
            W::LocalGet(1),
            cast(ty),
            W::LocalGet(candidate),
            W::Call(linker.array_helper(ArrayHelper::Store)),
            W::LocalGet(1),
            cast(ty),
            W::LocalGet(count),
            W::LocalGet(candidate),
            W::ArraySet(ty),
        ]);
    }
    if matches!(method, Method::Interrupt) {
        let interrupt = virtual_call(Builtin::Thread, "interrupt", "()V", linker)?;
        code.extend([W::LocalGet(candidate), W::Call(interrupt)]);
    } else {
        code.extend([
            W::LocalGet(count),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(count),
        ]);
    }
    code.extend([W::End, W::End, W::LocalGet(node), W::RefIsNull, W::BrIf(1)]);
    scheduler::next_group_member(node, candidate, code);
    code.extend([W::Br(0), W::End, W::End]);
    if !matches!(method, Method::Interrupt) {
        code.push(W::LocalGet(count));
    }
    Ok(vec![
        super::PAYLOAD,
        super::PAYLOAD,
        super::PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}
