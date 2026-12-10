//! Guest selection-key identity, interest, ready operations and attachment.

use super::{Kind, builtin, fail_if, field, store};
use crate::{
    java::classfile::{ABSTRACT, FINAL, PUBLIC},
    wasm::bytecode::{
        Body,
        exceptions::PAYLOAD,
        filesystem::path::{Class, channel::Kind as ChannelKind},
        link::Linker,
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{Instruction as W, ValType};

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
    Abstract,
    Attach,
    Attachment,
    Valid,
    Cancel,
    Reference(u32),
    Interests(bool),
    Ready,
    ReadyTest(i32),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "attach", "(Ljava/lang/Object;)Ljava/lang/Object;") => Self::Attach,
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "attachment", OBJECT) => Self::Attachment,
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "channel", CHANNEL_TYPE) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "selector", OWNER_TYPE) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "interestOps" | "readyOps", "()I") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::SelectionKey)), "interestOps", INTEREST_SET) => Self::Abstract,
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

    pub(super) fn access(self) -> u16 {
        match self {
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
            Self::Cancel => store(validity, INVALID, W::I32Const(1), &mut code),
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
