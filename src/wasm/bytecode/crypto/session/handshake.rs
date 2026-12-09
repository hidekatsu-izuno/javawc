//! Preserve the Java identity of a handshake session as its state is published.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, RefType, ValType};

use super::super::{Class, EXTERN, Linker, PAYLOAD, cast, field, instance};
use crate::wasm::archive_runtime::{Import, crypto as jca, socket};

const NULL: W<'static> = W::RefNull(RefType::EQREF.heap_type);
pub(in crate::wasm::bytecode::crypto) const ENGINE_DRAFT: u32 = 14;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::crypto) enum Connection {
    Engine,
    Socket,
}

impl Connection {
    fn draft(self) -> u32 {
        match self {
            Self::Engine => ENGINE_DRAFT,
            Self::Socket => socket::HANDSHAKE_SESSION_FIELD,
        }
    }

    fn session(self) -> u32 {
        match self {
            Self::Engine => 4,
            Self::Socket => socket::SESSION_FIELD,
        }
    }

    fn observation(self) -> Import {
        match self {
            Self::Engine => Import::TlsEngineHandshakeSession,
            Self::Socket => Import::SocketHandshakeSession,
        }
    }

    pub(in crate::wasm::bytecode::crypto) fn getter<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let locals = Locals {
            stage: 1,
            handle: 2,
            view: 3,
        };
        self.observe(class, 0, locals, true, linker, code);
        code.extend([
            W::LocalGet(locals.stage),
            W::I32Const(jca::SESSION_PENDING),
            W::I32Ne,
            W::If(BlockType::Empty),
            NULL.clone(),
            W::Return,
            W::End,
        ]);
        field(class, self.draft(), 0, code);
        code.extend([
            W::LocalTee(locals.view),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        code.extend([W::LocalGet(locals.handle), W::RefAsNonNull]);
        super::templates(linker, code)?;
        code.extend([
            W::Call(linker.import(Import::TlsSessionView)),
            W::LocalSet(locals.view),
        ]);
        set(class, 0, self.draft(), W::LocalGet(locals.view), code);
        code.push(W::Else);
        locals.update(linker, code);
        code.extend([W::End, W::LocalGet(locals.view)]);
        Ok(vec![ValType::I32, EXTERN, PAYLOAD])
    }

    pub(in crate::wasm::bytecode::crypto) fn refresh<R: Read + Seek>(
        self,
        receiver: u32,
        locals: Locals,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        let class = instance(
            match self {
                Self::Engine => Class::SslEngine,
                Self::Socket => Class::SslSocket,
            },
            linker,
        );
        if matches!(self, Self::Socket) {
            code.extend([
                W::LocalGet(receiver),
                W::RefTestNonNull(wasm_encoder::HeapType::Concrete(class)),
                W::If(BlockType::Empty),
            ]);
        }
        field(class, self.draft(), receiver, code);
        code.extend([
            W::LocalTee(locals.view),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        self.observe(class, receiver, locals, false, linker, code);
        code.extend([
            W::LocalGet(locals.handle),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        locals.update(linker, code);
        code.extend([
            W::LocalGet(locals.stage),
            W::I32Const(jca::SESSION_ESTABLISHED),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        set(
            class,
            receiver,
            self.session(),
            W::LocalGet(locals.view),
            code,
        );
        set(class, receiver, self.draft(), NULL.clone(), code);
        if matches!(self, Self::Engine) {
            set(class, receiver, 5, W::I32Const(1), code);
        }
        code.extend([W::End, W::End, W::End]);
        if matches!(self, Self::Socket) {
            code.push(W::End);
        }
    }

    fn observe<R: Read + Seek>(
        self,
        class: u32,
        receiver: u32,
        locals: Locals,
        create: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        field(class, 0, receiver, code);
        code.extend([
            W::RefAsNonNull,
            W::I32Const(i32::from(create)),
            W::Call(linker.import(self.observation())),
            W::LocalSet(locals.handle),
            W::LocalSet(locals.stage),
        ]);
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::crypto) struct Locals {
    pub stage: u32,
    pub handle: u32,
    pub view: u32,
}

impl Locals {
    fn update<R: Read + Seek>(self, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(self.handle),
            W::RefAsNonNull,
            W::LocalGet(self.view),
            cast(instance(Class::SessionImpl, linker)),
            W::LocalGet(self.stage),
            W::Call(linker.import(Import::TlsUpdateHandshakeView)),
        ]);
    }
}

fn set(class: u32, receiver: u32, index: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(receiver),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: index,
        },
    ]);
}
