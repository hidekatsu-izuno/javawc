//! RMI socket factories belong to the application instance. Looking up the
//! default factory must not connect, bind or replace the user-installed one.
use super::*;
use crate::java::classfile::SYNCHRONIZED;
use crate::wasm::bytecode::{collections::constructor, crypto::Class as Net};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Init,
    Default,
    GetFactory,
    SetFactory,
    GetHandler,
    SetHandler,
    Connect,
    Listen,
}

impl Op {
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Init | Self::Connect | Self::Listen => PUBLIC,
            _ => PUBLIC | STATIC | SYNCHRONIZED,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let slot = match self {
            Self::Init => return Ok(vec![]),
            Self::Connect | Self::Listen => {
                let (kind, descriptor, tmp) = match self {
                    Self::Connect => (Net::Socket, "(Ljava/lang/String;I)V", 3),
                    _ => (Net::ServerSocket, "(I)V", 2),
                };
                let (ty, init) = constructor(class, Builtin::Crypto(kind), descriptor, l)?;
                c.extend([W::StructNewDefault(ty), W::LocalTee(tmp)]);
                c.extend((1..tmp).map(W::LocalGet));
                c.extend([W::Call(init), W::LocalGet(tmp)]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Default => "defaultSocketFactory",
            Self::GetFactory | Self::SetFactory => "factory",
            Self::GetHandler | Self::SetHandler => "handler",
        };
        let global = l.object_constant(builtin(SocketFactory), slot).index;
        if matches!(self, Self::Default) {
            c.extend([
                W::GlobalGet(global),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::StructNewDefault(l.builtin_instance(builtin(TcpSockets))),
                W::GlobalSet(global),
                W::End,
            ]);
        }
        if matches!(self, Self::SetFactory) {
            c.extend([
                W::GlobalGet(global),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            exceptions::throw_new_with_message(
                l.exception(Builtin::Crypto(Net::SocketException)),
                W::Call(word("factory already defined", l)),
                c,
            );
            c.push(W::End);
        }
        if matches!(self, Self::SetHandler | Self::SetFactory) {
            c.extend([W::LocalGet(0), W::GlobalSet(global)]);
        } else {
            c.push(W::GlobalGet(global));
        }
        Ok(vec![])
    }
}
