//! TCP selector registration and selected-key state in WasmGC.

mod action;
pub(super) mod key;
mod registration;

use super::super::{field, virtual_call};
use super::{Kind, builtin, fail_if, store};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, MethodRef, PROTECTED, PUBLIC, STATIC},
    wasm::{
        archive_runtime::Import,
        bytecode::{
            Body, collections,
            exceptions::{Builtin, PAYLOAD},
            filesystem::path::{Class, channel::Kind as ChannelKind},
            link::Linker,
            threads::{self, scheduler::Operation},
        },
    },
};

pub(super) use registration::{cancel_channel, require_unregistered};

pub(super) const CLOSED: u32 = 0;
pub(super) const PROVIDER: u32 = 1;
pub(super) const CANCELLED: u32 = 2;
const WAKEUP: u32 = 3;
pub(super) const KEYS: u32 = 4;
const KEY_VIEW: u32 = 5;
const SELECTED: u32 = 6;
const SELECTED_VIEW: u32 = 7;
pub(super) const IN_ACTION: u32 = 8;
pub(super) const FIELDS: &[ValType] = &[
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
];

const VIEW_SET: u32 = 0;
const SELECTOR_RESULT: &str = "()Ljava/nio/channels/Selector;";
const SET_RESULT: &str = "()Ljava/util/Set;";
const ITERATOR_RESULT: &str = "()Ljava/util/Iterator;";
const OBJECT_RESULT: &str = "()Ljava/lang/Object;";
const ELEMENT_OP: &str = "(Ljava/lang/Object;)Z";
const SET_WRAPPER: &str = "(Ljava/util/Set;)Ljava/util/Set;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Mode {
    Now,
    Forever,
    Timed,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum ViewOp {
    Size,
    Contains,
    Iterator,
    Remove,
    Clear,
    Add,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Open,
    Close,
    KeySet(u32),
    Wakeup,
    Select(Mode),
    Init,
    Action(Mode, bool),
    View(ViewOp),
    Key(key::Method),
    Registration(registration::Method),
}

impl Method {
    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| key::Method::operation(class, name, descriptor).map(Self::Key))
            .or_else(|| {
                registration::Method::operation(class, name, descriptor).map(Self::Registration)
            })
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(key::Method::operation_signatures(class))
            .chain(registration::Method::operation_signatures(class))
    }

    runtime_methods! {
        class, name, descriptor => Self;
        (Class::Channel(ChannelKind::Socket(Kind::Selector)), "<init>", "()V") => Self::Init,
        (Class::Channel(ChannelKind::Socket(Kind::Selector | Kind::NativeSelector)), "selectNow", "(Ljava/util/function/Consumer;)I") => Self::Action(Mode::Now, class == Class::Channel(ChannelKind::Socket(Kind::NativeSelector))),
        (Class::Channel(ChannelKind::Socket(Kind::Selector | Kind::NativeSelector)), "select", "(Ljava/util/function/Consumer;)I") => Self::Action(Mode::Forever, class == Class::Channel(ChannelKind::Socket(Kind::NativeSelector))),
        (Class::Channel(ChannelKind::Socket(Kind::Selector | Kind::NativeSelector)), "select", "(Ljava/util/function/Consumer;J)I") => Self::Action(Mode::Timed, class == Class::Channel(ChannelKind::Socket(Kind::NativeSelector))),
        (Class::Channel(ChannelKind::Socket(Kind::Selector)), "open", SELECTOR_RESULT) => Self::Open,
        (Class::Channel(ChannelKind::Socket(Kind::Selector)), "isOpen", "()Z") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Selector)), "close", "()V") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Selector)), "keys" | "selectedKeys", SET_RESULT) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Selector)), "selectNow" | "select", "()I") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Selector)), "select", "(J)I") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Selector)), "wakeup", SELECTOR_RESULT) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::NativeSelector)), "implCloseSelector", "()V") => Self::Close,
        (Class::Channel(ChannelKind::Socket(Kind::NativeSelector)), "keys", SET_RESULT) => Self::KeySet(KEY_VIEW),
        (Class::Channel(ChannelKind::Socket(Kind::NativeSelector)), "selectedKeys", SET_RESULT) => Self::KeySet(SELECTED_VIEW),
        (Class::Channel(ChannelKind::Socket(Kind::NativeSelector)), "selectNow", "()I") => Self::Select(Mode::Now),
        (Class::Channel(ChannelKind::Socket(Kind::NativeSelector)), "select", "()I") => Self::Select(Mode::Forever),
        (Class::Channel(ChannelKind::Socket(Kind::NativeSelector)), "select", "(J)I") => Self::Select(Mode::Timed),
        (Class::Channel(ChannelKind::Socket(Kind::NativeSelector)), "wakeup", SELECTOR_RESULT) => Self::Wakeup,
        (Class::Channel(ChannelKind::Socket(Kind::SelectedKeys)), "size", "()I") => Self::View(ViewOp::Size),
        (Class::Channel(ChannelKind::Socket(Kind::SelectedKeys)), "contains", ELEMENT_OP) => Self::View(ViewOp::Contains),
        (Class::Channel(ChannelKind::Socket(Kind::SelectedKeys)), "iterator", ITERATOR_RESULT) => Self::View(ViewOp::Iterator),
        (Class::Channel(ChannelKind::Socket(Kind::SelectedKeys)), "remove", ELEMENT_OP) => Self::View(ViewOp::Remove),
        (Class::Channel(ChannelKind::Socket(Kind::SelectedKeys)), "clear", "()V") => Self::View(ViewOp::Clear),
        (Class::Channel(ChannelKind::Socket(Kind::SelectedKeys)), "add", ELEMENT_OP) => Self::View(ViewOp::Add),
        (Class::Channel(ChannelKind::Socket(Kind::SelectedKeys)), "addAll", "(Ljava/util/Collection;)Z") => Self::View(ViewOp::Add),
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Init => PROTECTED,
            Self::Open => PUBLIC | STATIC,
            Self::Close => crate::java::classfile::PROTECTED,
            Self::Key(method) => method.access(),
            Self::Registration(method) => method.access(),
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        match self {
            Self::Key(method) => return method.emit(linker, code),
            Self::Registration(method) => return method.emit(linker, code),
            _ => {}
        }
        let class = linker.classes.load_builtin(builtin(Kind::NativeSelector));
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                vec![]
            }
            Self::Open => {
                super::provider::selector_provider(linker, &mut code)?;
                code.push(W::Call(virtual_call(
                    builtin(Kind::SelectorProvider),
                    "openSelector",
                    "()Ljava/nio/channels/spi/AbstractSelector;",
                    linker,
                )?));
                vec![]
            }
            Self::Close => {
                sweep(class, 1, 2, true, linker, &mut code)?;
                vec![PAYLOAD, PAYLOAD]
            }
            Self::Wakeup => {
                store(class, WAKEUP, W::I32Const(1), &mut code);
                code.push(W::LocalGet(0));
                vec![]
            }
            Self::KeySet(index) => {
                check_open(class, 0, linker, &mut code);
                field(class, index, 0, &mut code);
                vec![]
            }
            Self::Init => vec![],
            Self::Select(mode) => select(class, mode, false, linker, &mut code)?,
            Self::Action(mode, native) => {
                code.extend([W::LocalGet(1), W::RefIsNull]);
                fail_if(Builtin::NullPointerException, linker, &mut code);
                if native {
                    select(class, mode, true, linker, &mut code)?
                } else {
                    action::fallback(mode, linker, &mut code)?
                }
            }
            Self::View(op) => selected_view(op, linker, &mut code)?,
            Self::Key(_) | Self::Registration(_) => unreachable!("separate selector method"),
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn check_open<R: Read + Seek>(
    class: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, CLOSED, local, code);
    fail_if(builtin(Kind::ClosedSelector), linker, code);
}

pub(super) fn open_for_provider<R: Read + Seek>(
    provider: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.classes.load_builtin(builtin(Kind::NativeSelector));
    let keys = 1;
    let selected = 2;
    new_set(class, keys, linker, code)?;
    new_set(class, selected, linker, code)?;
    let view = linker.builtin_instance(builtin(Kind::SelectedKeys));
    let wrapper = MethodRef {
        class: "java/util/Collections".into(),
        name: "unmodifiableSet".into(),
        descriptor: SET_WRAPPER.into(),
    };
    linker.reflect_allocate(class)?;
    code.extend([
        W::I32Const(0),
        W::LocalGet(provider),
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::I32Const(0),
        W::LocalGet(keys),
        W::LocalGet(keys),
        W::Call(linker.call(class, &wrapper, false)?),
        W::LocalGet(selected),
        W::LocalGet(selected),
        W::StructNew(view),
        W::I32Const(0),
        W::StructNew(class),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

pub(super) fn new_set<R: Read + Seek>(
    owner: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (class, init) = collections::constructor(
        owner,
        Builtin::Collections(collections::Class::HashSet),
        "()V",
        linker,
    )?;
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(local),
        W::Call(init),
    ]);
    Ok(())
}

fn selected_view<R: Read + Seek>(
    op: ViewOp,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (method, descriptor, arg) = match op {
        ViewOp::Size => ("size", "()I", false),
        ViewOp::Contains => ("contains", ELEMENT_OP, true),
        ViewOp::Iterator => ("iterator", ITERATOR_RESULT, false),
        ViewOp::Remove => ("remove", ELEMENT_OP, true),
        ViewOp::Clear => ("clear", "()V", false),
        ViewOp::Add => {
            super::super::throw(Builtin::UnsupportedOperationException, linker, code);
            return Ok(vec![]);
        }
    };
    let view = linker.classes.load_builtin(builtin(Kind::SelectedKeys));
    field(view, VIEW_SET, 0, code);
    if arg {
        code.push(W::LocalGet(1));
    }
    code.push(W::Call(set_method(method, descriptor, linker)?));
    Ok(vec![])
}

pub(super) fn set_method<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    virtual_call(
        Builtin::Collections(collections::Class::Set),
        name,
        descriptor,
        linker,
    )
}

fn iterator_method<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    virtual_call(
        Builtin::Collections(collections::Class::Iterator),
        name,
        descriptor,
        linker,
    )
}

pub(super) fn iterate<R: Read + Seek>(
    iterator: u32,
    key: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::Call(set_method("iterator", ITERATOR_RESULT, linker)?),
        W::LocalSet(iterator),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(iterator),
        W::Call(iterator_method("hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(iterator),
        W::Call(iterator_method("next", OBJECT_RESULT, linker)?),
        W::LocalSet(key),
    ]);
    Ok(())
}

pub(super) fn next(code: &mut Vec<W<'static>>) {
    code.extend([W::Br(0), W::End, W::End]);
}

pub(super) fn put(
    class: u32,
    index: u32,
    receiver: u32,
    value: W<'static>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(receiver),
        super::super::cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: index,
        },
    ]);
}

fn sweep<R: Read + Seek>(
    class: u32,
    iterator: u32,
    item: u32,
    all: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let key_class = linker.classes.load_builtin(builtin(Kind::NativeKey));
    let selectable = linker
        .classes
        .load_builtin(builtin(Kind::AbstractSelectable));
    field(class, KEYS, 0, code);
    iterate(iterator, item, linker, code)?;
    if all {
        put(key_class, key::INVALID, item, W::I32Const(1), code);
    } else {
        field(key_class, key::INVALID, item, code);
        code.push(W::If(BlockType::Empty));
    }
    code.extend([
        W::LocalGet(iterator),
        W::Call(iterator_method("remove", "()V", linker)?),
    ]);
    field(class, SELECTED, 0, code);
    let remove = set_method("remove", ELEMENT_OP, linker)?;
    code.extend([W::LocalGet(item), W::Call(remove), W::Drop]);
    field(key_class, key::CHANNEL, item, code);
    code.extend([
        super::super::cast(selectable),
        W::StructGet {
            struct_type_index: selectable,
            field_index: super::REGISTRATIONS,
        },
        W::LocalGet(item),
        W::Call(remove),
        W::Drop,
    ]);
    if !all {
        code.push(W::End);
    }
    next(code);
    Ok(())
}

fn select<R: Read + Seek>(
    class: u32,
    mode: Mode,
    action: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let timeout = 1 + u32::from(action);
    let first = timeout + u32::from(matches!(mode, Mode::Timed));
    let end_time = first;
    let iterator = first + 1;
    let item = first + 2;
    let count = first + 3;
    let ready = first + 4;
    let signaled = first + 5;
    let channel = first + 6;
    let pending = first + 7;
    if matches!(mode, Mode::Timed) {
        code.extend([W::LocalGet(timeout), W::I64Const(0), W::I64LtS]);
        fail_if(Builtin::IllegalArgumentException, linker, code);
        code.extend([
            W::LocalGet(timeout),
            W::I32Const(0),
            W::Call(linker.thread_op(Operation::Deadline)),
            W::LocalSet(end_time),
        ]);
    }
    check_open(class, 0, linker, code);
    field(class, IN_ACTION, 0, code);
    fail_if(Builtin::IllegalStateException, linker, code);
    if action {
        new_set(class, pending, linker, code)?;
    }
    code.push(W::Loop(BlockType::Empty));
    sweep(class, iterator, item, false, linker, code)?;
    code.extend([
        W::I32Const(0),
        W::LocalSet(count),
        W::I32Const(0),
        W::LocalSet(signaled),
    ]);
    let key_class = linker.classes.load_builtin(builtin(Kind::NativeKey));
    field(class, KEYS, 0, code);
    iterate(iterator, item, linker, code)?;
    field(key_class, key::HANDLE, item, code);
    code.extend([
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    field(key_class, key::CHANNEL, item, code);
    code.push(W::LocalSet(channel));
    field(key_class, key::INTEREST, item, code);
    code.push(W::LocalSet(ready));
    super::pipe::ready_ops(channel, ready, linker, code);
    code.push(W::Else);
    field(key_class, key::HANDLE, item, code);
    field(key_class, key::INTEREST, item, code);
    code.extend([
        W::Call(linker.import(Import::NioSelectorReady)),
        W::End,
        W::LocalTee(ready),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::LocalSet(signaled),
    ]);
    if action {
        // Action selection leaves the caller-visible selected set untouched.
        code.push(W::LocalGet(pending));
    } else {
        field(class, SELECTED, 0, code);
    }
    code.extend([
        W::LocalGet(item),
        W::Call(set_method("add", ELEMENT_OP, linker)?),
        W::If(BlockType::Empty),
    ]);
    put(key_class, key::READY, item, W::LocalGet(ready), code);
    increment(count, code);
    code.push(W::Else);
    field(key_class, key::READY, item, code);
    code.extend([W::LocalGet(ready), W::I32Or, W::LocalTee(ready)]);
    field(key_class, key::READY, item, code);
    code.extend([W::I32Ne, W::If(BlockType::Empty)]);
    put(key_class, key::READY, item, W::LocalGet(ready), code);
    increment(count, code);
    code.extend([W::End, W::End, W::End]);
    next(code);
    field(class, WAKEUP, 0, code);
    store(class, WAKEUP, W::I32Const(0), code);
    code.extend([
        W::LocalGet(signaled),
        W::I32Or,
        W::I32Const(i32::from(matches!(mode, Mode::Now))),
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    if action {
        action::deliver(class, pending, iterator, item, linker, code)?;
    }
    code.extend([W::LocalGet(count), W::Return, W::End]);
    if matches!(mode, Mode::Timed) {
        code.extend([
            W::LocalGet(end_time),
            W::I64Eqz,
            W::I32Eqz,
            W::LocalGet(end_time),
            W::I32Const(1),
            W::Call(linker.import(Import::SystemTime)),
            W::I64LeS,
            W::I32And,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    }
    let thread = linker.classes.load_builtin(Builtin::Thread);
    code.extend([
        W::Call(linker.current_thread()),
        super::super::cast(thread),
        W::StructGet {
            struct_type_index: thread,
            field_index: threads::INTERRUPTED,
        },
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::Call(linker.thread_op(Operation::Tick)),
        W::I64Const(100_000),
        W::Call(linker.import(Import::ThreadPark)),
    ]);
    field(class, CLOSED, 0, code);
    code.extend([
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::Br(0),
        W::End,
        W::Unreachable,
    ]);
    let mut locals = vec![
        ValType::I64,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ];
    if action {
        locals.push(PAYLOAD);
    }
    Ok(locals)
}

fn increment(local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(local),
    ]);
}
