//! Selector registration, lookup and channel-side cancellation.

use super::super::super::check_open;
use super::super::{FD, REGISTRATIONS, cast_heap};
use super::{
    Kind, builtin, fail_if, field, iterate, key, new_set, next, set_method, store, virtual_call,
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, FINAL, MethodRef, PROTECTED, PUBLIC},
    wasm::bytecode::{
        Body,
        exceptions::PAYLOAD,
        filesystem::path::{Class, channel::Kind as ChannelKind},
        link::{Linker, NULL_REF},
    },
};

const KEY_FOR: &str = "(Ljava/nio/channels/Selector;)Ljava/nio/channels/SelectionKey;";
const REGISTER: &str =
    "(Ljava/nio/channels/Selector;ILjava/lang/Object;)Ljava/nio/channels/SelectionKey;";
const ABSTRACT_REGISTER: &str = "(Ljava/nio/channels/spi/AbstractSelectableChannel;ILjava/lang/Object;)Ljava/nio/channels/SelectionKey;";
const SIMPLE: &str = "(Ljava/nio/channels/Selector;I)Ljava/nio/channels/SelectionKey;";
const ATTACH: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const INTEREST_SET: &str = "(I)Ljava/nio/channels/SelectionKey;";
const ELEMENT_OP: &str = "(Ljava/lang/Object;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    KeyFor,
    Registered,
    Register,
    RegisterSimple,
    AbstractRegister,
    NativeRegister,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(ChannelKind::Socket(Kind::AbstractSelector)), "register", ABSTRACT_REGISTER) => Self::AbstractRegister,
        (Class::Channel(ChannelKind::Socket(Kind::NativeSelector)), "register", ABSTRACT_REGISTER) => Self::NativeRegister,
        (Class::Channel(ChannelKind::Socket(Kind::Selectable)), "isRegistered", "()Z") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Selectable)), "keyFor", KEY_FOR) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Selectable)), "register", REGISTER) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Selectable)), "register", SIMPLE) => Self::RegisterSimple,
        (Class::Channel(ChannelKind::Socket(Kind::AbstractSelectable)), "isRegistered", "()Z") => Self::Registered,
        (Class::Channel(ChannelKind::Socket(Kind::AbstractSelectable)), "keyFor", KEY_FOR) => Self::KeyFor,
        (Class::Channel(ChannelKind::Socket(Kind::AbstractSelectable)), "register", REGISTER) => Self::Register,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::AbstractRegister => PROTECTED | ABSTRACT,
            Self::NativeRegister => PROTECTED,
            _ => PUBLIC | FINAL,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let channel = linker
            .classes
            .load_builtin(builtin(Kind::AbstractSelectable));
        let locals = match self {
            Self::Abstract | Self::AbstractRegister => {
                code.push(W::Unreachable);
                vec![]
            }
            Self::KeyFor => lookup(channel, linker, &mut code)?,
            Self::Registered => {
                field(channel, REGISTRATIONS, 0, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                    W::LocalGet(1),
                    W::Call(set_method("isEmpty", "()Z", linker)?),
                    W::I32Eqz,
                    W::End,
                ]);
                vec![PAYLOAD]
            }
            Self::RegisterSimple => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::RefNull(NULL_REF),
                    W::Call(virtual_call(
                        builtin(Kind::Selectable),
                        "register",
                        REGISTER,
                        linker,
                    )?),
                ]);
                vec![]
            }
            Self::Register => register(channel, linker, &mut code)?,
            Self::NativeRegister => native_register(linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

// The selector owns its key set. The caller records the returned key on
// the channel only after registration has succeeded.
fn native_register<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CHANNEL: u32 = 1;
    const KEY: u32 = 4;
    let selector = linker.classes.load_builtin(builtin(Kind::NativeSelector));
    super::check_open(selector, 0, linker, code);
    let socket = linker.classes.load_builtin(builtin(Kind::Native));
    let server = linker.classes.load_builtin(builtin(Kind::NativeServer));
    code.extend([
        W::LocalGet(3), // attachment
        W::I32Const(0),
        W::LocalGet(0),
        W::LocalGet(CHANNEL),
        W::LocalGet(CHANNEL),
        W::RefTestNonNull(cast_heap(socket)),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    field(socket, FD, CHANNEL, code);
    code.extend([
        W::Else,
        W::LocalGet(CHANNEL),
        W::RefTestNonNull(cast_heap(server)),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    field(server, FD, CHANNEL, code);
    code.extend([W::Else, W::I32Const(0)]);
    for kind in [
        Kind::NativeDatagram,
        Kind::NativePipeSource,
        Kind::NativePipeSink,
    ] {
        let class = linker.classes.load_builtin(builtin(kind));
        code.extend([
            W::LocalGet(CHANNEL),
            W::RefTestNonNull(cast_heap(class)),
            W::I32Or,
        ]);
    }
    code.push(W::I32Eqz);
    fail_if(builtin(Kind::IllegalSelector), linker, code);
    code.extend([W::I32Const(-1), W::End]);
    code.extend([
        W::End,
        W::LocalGet(2), // interest ops
        W::I32Const(0),
        W::StructNew(linker.builtin_instance(builtin(Kind::NativeKey))),
        W::LocalSet(KEY),
    ]);
    field(selector, super::KEYS, 0, code);
    code.extend([
        W::LocalGet(KEY),
        W::Call(set_method("add", ELEMENT_OP, linker)?),
        W::Drop,
        W::LocalGet(KEY),
    ]);
    Ok(vec![PAYLOAD])
}

fn lookup<R: Read + Seek>(
    channel: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITERATOR: u32 = 2;
    const ITEM: u32 = 3;
    const SET: u32 = 4;
    field(channel, REGISTRATIONS, 0, code);
    code.extend([
        W::LocalTee(SET),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(SET),
    ]);
    iterate(ITERATOR, ITEM, linker, code)?;
    code.extend([
        W::LocalGet(ITEM),
        W::Call(virtual_call(
            builtin(Kind::SelectionKey),
            "selector",
            "()Ljava/nio/channels/Selector;",
            linker,
        )?),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(ITEM),
        W::Return,
        W::End,
    ]);
    next(code);
    code.push(W::RefNull(NULL_REF));
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD])
}

fn register<R: Read + Seek>(
    channel: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SELECTOR: u32 = 1;
    const INTERESTS: u32 = 2;
    const ATTACHMENT: u32 = 3;
    const FOR_CHANNEL: u32 = 4;
    const NEW_KEY: u32 = 5;

    code.push(W::LocalGet(0));
    key::check_ops(INTERESTS, linker, code)?;
    check_open(linker, code);
    field(channel, super::super::BLOCKING, 0, code);
    fail_if(builtin(Kind::IllegalBlocking), linker, code);
    super::super::super::nonnull(SELECTOR, linker, code);
    let selector = linker.classes.load_builtin(builtin(Kind::AbstractSelector));
    code.extend([
        W::LocalGet(SELECTOR),
        W::RefTestNonNull(cast_heap(selector)),
        W::I32Eqz,
    ]);
    fail_if(builtin(Kind::IllegalSelector), linker, code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(SELECTOR),
        W::Call(virtual_call(
            builtin(Kind::Selectable),
            "keyFor",
            KEY_FOR,
            linker,
        )?),
        W::LocalTee(NEW_KEY),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(NEW_KEY),
        W::LocalGet(ATTACHMENT),
        W::Call(virtual_call(
            builtin(Kind::SelectionKey),
            "attach",
            ATTACH,
            linker,
        )?),
        W::Drop,
        W::LocalGet(NEW_KEY),
        W::LocalGet(INTERESTS),
        W::Call(virtual_call(
            builtin(Kind::SelectionKey),
            "interestOps",
            INTEREST_SET,
            linker,
        )?),
        W::Drop,
        W::LocalGet(NEW_KEY),
        W::Return,
        W::End,
    ]);
    let register_call = linker
        .virtual_call(
            selector,
            &MethodRef {
                class: Kind::AbstractSelector.name().into(),
                name: "register".into(),
                descriptor: ABSTRACT_REGISTER.into(),
            },
            false,
        )?
        .0;
    code.extend([
        W::LocalGet(SELECTOR),
        W::LocalGet(0),
        W::LocalGet(INTERESTS),
        W::LocalGet(ATTACHMENT),
        W::Call(register_call),
        W::LocalSet(NEW_KEY),
    ]);
    field(channel, REGISTRATIONS, 0, code);
    code.extend([
        W::LocalTee(FOR_CHANNEL),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    new_set(channel, FOR_CHANNEL, linker, code)?;
    store(channel, REGISTRATIONS, W::LocalGet(FOR_CHANNEL), code);
    code.extend([
        W::End,
        W::LocalGet(NEW_KEY),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FOR_CHANNEL),
        W::LocalGet(NEW_KEY),
        W::Call(set_method("add", ELEMENT_OP, linker)?),
        W::Drop,
        W::End,
        W::LocalGet(NEW_KEY),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

pub(in crate::wasm::bytecode::filesystem::path::channel::socket) fn require_unregistered<
    R: Read + Seek,
>(
    channel: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const ITERATOR: u32 = 2;
    const ITEM: u32 = 3;
    code.extend([W::LocalGet(1), W::If(BlockType::Empty)]);
    channel_keys(channel, ITERATOR, ITEM, linker, code)?;
    code.extend([
        W::LocalGet(ITEM),
        W::Call(virtual_call(
            builtin(Kind::SelectionKey),
            "isValid",
            "()Z",
            linker,
        )?),
    ]);
    fail_if(builtin(Kind::IllegalBlocking), linker, code);
    next(code);
    code.extend([W::End, W::End]);
    Ok(())
}

pub(in crate::wasm::bytecode::filesystem::path::channel::socket) fn cancel_channel<
    R: Read + Seek,
>(
    channel: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const ITERATOR: u32 = 1;
    const ITEM: u32 = 2;
    channel_keys(channel, ITERATOR, ITEM, linker, code)?;
    code.extend([
        W::LocalGet(ITEM),
        W::Call(virtual_call(
            builtin(Kind::SelectionKey),
            "cancel",
            "()V",
            linker,
        )?),
    ]);
    next(code);
    code.push(W::End);
    Ok(())
}

fn channel_keys<R: Read + Seek>(
    channel: u32,
    iterator: u32,
    item: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(channel, REGISTRATIONS, 0, code);
    code.extend([
        W::LocalTee(iterator),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(iterator),
    ]);
    iterate(iterator, item, linker, code)
}
