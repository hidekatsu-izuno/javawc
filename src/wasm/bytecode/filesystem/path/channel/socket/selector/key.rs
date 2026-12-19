//! Guest selection-key identity, interest, ready operations and attachment.

use super::{CANCELLED, Kind, builtin, cast_heap, fail_if, field, new_set, put, set_method, store, virtual_call};
use crate::{
    java::classfile::{ABSTRACT, FINAL, PROTECTED, PUBLIC},
    wasm::bytecode::{
        Body,
        exceptions::PAYLOAD,
        filesystem::path::{Class, channel::Kind as ChannelKind},
        link::Linker,
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

pub(super) const ATTACHMENT: u32 = 0;
pub(super) const INVALID: u32 = 1;
pub(super) const OWNER: u32 = 2;
pub(super) const CHANNEL: u32 = 3;
pub(super) const HANDLE: u32 = 4;
pub(super) const INTEREST: u32 = 5;
pub(super) const READY: u32 = 6;
pub(in crate::wasm::bytecode::filesystem::path::channel::socket) const FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, ValType::I32, ValType::I32, ValType::I32];

const CHANNEL_TYPE: &str = "()Ljava/nio/channels/SelectableChannel;";
const OWNER_TYPE: &str = "()Ljava/nio/channels/Selector;";
const INTEREST_SET: &str = "(I)Ljava/nio/channels/SelectionKey;";
const OBJECT: &str = "()Ljava/lang/Object;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Abstract,
    Attach,
    Attachment,
    Valid,
    Cancel,
    Reference(u32),
    Interests(bool),
    InterestOp(bool),
    Ready,
    ReadyTest(i32),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey | Kind::AbstractKey)), "<init>", "()V") => Self::Init,
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "attach", "(Ljava/lang/Object;)Ljava/lang/Object;") => Self::Attach,
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "attachment", OBJECT) => Self::Attachment,
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "channel", CHANNEL_TYPE) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "selector", OWNER_TYPE) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "interestOps" | "readyOps", "()I") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "interestOps", INTEREST_SET) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "interestOpsAnd" | "interestOpsOr", "(I)I") => Self::InterestOp(name == "interestOpsOr"),
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "isValid", "()Z") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "cancel", "()V") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "isReadable", "()Z") => Self::ReadyTest(1),
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "isWritable", "()Z") => Self::ReadyTest(4),
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "isConnectable", "()Z") => Self::ReadyTest(8),
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "isAcceptable", "()Z") => Self::ReadyTest(16),
        (Class::Channel(ChannelKind::Socket(Kind::AbstractKey)), "isValid", "()Z") => Self::Valid,
        (Class::Channel(ChannelKind::Socket(Kind::AbstractKey)), "cancel", "()V") => Self::Cancel,
        (Class::Channel(ChannelKind::Socket(Kind::NativeKey)), "channel", CHANNEL_TYPE) => Self::Reference(CHANNEL),
        (Class::Channel(ChannelKind::Socket(Kind::NativeKey)), "selector", OWNER_TYPE) => Self::Reference(OWNER),
        (Class::Channel(ChannelKind::Socket(Kind::NativeKey)), "interestOps", "()I") => Self::Interests(false),
        (Class::Channel(ChannelKind::Socket(Kind::NativeKey)), "interestOps", INTEREST_SET) => Self::Interests(true),
        (Class::Channel(ChannelKind::Socket(Kind::NativeKey)), "readyOps", "()I") => Self::Ready,
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::InterestOp(_)) {
            11
        } else {
            8
        }
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Init => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Attach | Self::Attachment | Self::Valid | Self::Cancel | Self::ReadyTest(_) => {
                PUBLIC | FINAL
            }
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let class = linker.classes.load_builtin(builtin(Kind::NativeKey));
        let base = linker.classes.load_builtin(builtin(Kind::SelectionKey));
        let validity = linker.classes.load_builtin(builtin(Kind::AbstractKey));
        let mut locals = vec![];
        match self {
            Self::Init => {}
            Self::Abstract => code.push(W::Unreachable),
            Self::Attach => {
                field(base, ATTACHMENT, 0, &mut code);
                code.push(W::LocalSet(2));
                store(base, ATTACHMENT, W::LocalGet(1), &mut code);
                code.push(W::LocalGet(2));
                locals.push(PAYLOAD);
            }
            Self::Attachment => field(base, ATTACHMENT, 0, &mut code),
            Self::Valid => {
                field(validity, INVALID, 0, &mut code);
                code.push(W::I32Eqz);
            }
            Self::Cancel => {
                const SEL: u32 = 1;
                const SET: u32 = 2;
                let abstract_sel = linker.classes.load_builtin(builtin(Kind::AbstractSelector));
                field(validity, INVALID, 0, &mut code);
                code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                store(validity, INVALID, W::I32Const(1), &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        builtin(Kind::SelectionKey),
                        "selector",
                        OWNER_TYPE,
                        linker,
                    )?),
                    W::LocalTee(SEL),
                    W::RefTestNonNull(cast_heap(abstract_sel)),
                    W::If(BlockType::Empty),
                ]);
                field(abstract_sel, CANCELLED, SEL, &mut code);
                code.extend([W::LocalTee(SET), W::RefIsNull, W::If(BlockType::Empty)]);
                new_set(abstract_sel, SET, linker, &mut code)?;
                put(abstract_sel, CANCELLED, SEL, W::LocalGet(SET), &mut code);
                code.extend([
                    W::End,
                    W::LocalGet(SET),
                    W::LocalGet(0),
                    W::Call(set_method("add", "(Ljava/lang/Object;)Z", linker)?),
                    W::Drop,
                    W::End,
                    W::End,
                ]);
                locals.extend([PAYLOAD, PAYLOAD]);
            }
            Self::Reference(index) => field(class, index, 0, &mut code),
            Self::Interests(update) => {
                field(class, INVALID, 0, &mut code);
                fail_if(builtin(Kind::CancelledKey), linker, &mut code);
                if update {
                    field(class, CHANNEL, 0, &mut code);
                    check_ops(1, linker, &mut code)?;
                    store(class, INTEREST, W::LocalGet(1), &mut code);
                    code.push(W::LocalGet(0));
                } else {
                    field(class, INTEREST, 0, &mut code);
                }
            }
            Self::InterestOp(or) => {
                let get_ops =
                    virtual_call(builtin(Kind::SelectionKey), "interestOps", "()I", linker)?;
                let set_ops = virtual_call(
                    builtin(Kind::SelectionKey),
                    "interestOps",
                    INTEREST_SET,
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(get_ops),
                    W::LocalTee(2),
                    W::LocalGet(1),
                    if or { W::I32Or } else { W::I32And },
                    W::LocalSet(3),
                    W::LocalGet(0),
                    W::LocalGet(3),
                    W::Call(set_ops),
                    W::Drop,
                    W::LocalGet(2),
                ]);
                locals.extend([ValType::I32, ValType::I32]);
            }
            Self::Ready => {
                field(class, INVALID, 0, &mut code);
                fail_if(builtin(Kind::CancelledKey), linker, &mut code);
                field(class, READY, 0, &mut code);
            }
            Self::ReadyTest(mask) => {
                let ready =
                    super::virtual_call(builtin(Kind::SelectionKey), "readyOps", "()I", linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(ready),
                    W::I32Const(mask),
                    W::I32And,
                    W::I32Eqz,
                    W::I32Eqz,
                ]);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

// The channel reference is already on the operand stack.
pub(super) fn check_ops<R: Read + Seek>(
    interests: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let valid = super::virtual_call(builtin(Kind::Selectable), "validOps", "()I", linker)?;
    code.extend([
        W::Call(valid),
        W::I32Const(-1),
        W::I32Xor,
        W::LocalGet(interests),
        W::I32And,
    ]);
    fail_if(super::Builtin::IllegalArgumentException, linker, code);
    Ok(())
}
