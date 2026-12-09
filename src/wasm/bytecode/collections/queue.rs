use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, PROTECTED, PUBLIC};
use crate::wasm::bytecode::{
    Body, concat,
    documents::nonnull,
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
};

use super::{Class, Class::*, HAS_NEXT, ITERATOR, NEXT, set::call};

const INSERT: &str = "(Ljava/lang/Object;)Z";
const BULK: &str = "(Ljava/util/Collection;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Constructor,
    Add,
    Head(&'static str),
    Clear,
    AddAll,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Queue, "add" | "offer", INSERT) => Self::Abstract,
        (Queue, "remove" | "poll" | "element" | "peek", NEXT) => Self::Abstract,
        (AbstractQueue, "<init>", "()V") => Self::Constructor,
        (AbstractQueue, "add", INSERT) => Self::Add,
        (AbstractQueue, "element", NEXT) => Self::Head("peek"),
        (AbstractQueue, "remove", NEXT) => Self::Head("poll"),
        (AbstractQueue, "clear", "()V") => Self::Clear,
        (AbstractQueue, "addAll", BULK) => Self::AddAll,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Constructor => PROTECTED,
            _ => PUBLIC,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Constructor => Vec::new(),
            Self::Add => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(call(linker, Queue, "offer", INSERT)?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::Call(concat::word("Queue full", linker)),
                    W::LocalSet(2),
                ]);
                code.extend(exceptions::new_throwable(
                    linker.exception(Builtin::IllegalStateException),
                    W::RefNull(NULL_REF),
                    W::LocalGet(2),
                    false,
                ));
                code.extend([W::Throw(exceptions::TAG), W::End, W::I32Const(1)]);
                vec![PAYLOAD]
            }
            Self::Head(method) => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(call(linker, Queue, method, NEXT)?),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NoSuchElementException),
                ));
                code.extend([W::End, W::LocalGet(1)]);
                vec![PAYLOAD]
            }
            Self::Clear => {
                code.extend([
                    W::Loop(BlockType::Empty),
                    W::LocalGet(0),
                    W::Call(call(linker, Queue, "poll", NEXT)?),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::BrIf(0),
                    W::End,
                ]);
                Vec::new()
            }
            Self::AddAll => add_all(linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn add_all<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const VALUES: u32 = 1;
    const TRAVERSAL: u32 = 2;
    const MODIFIED: u32 = 3;
    nonnull(VALUES, linker, code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(VALUES),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalArgumentException),
    ));
    code.extend([
        W::End,
        W::LocalGet(VALUES),
        W::Call(call(linker, Collection, "iterator", ITERATOR)?),
        W::LocalSet(TRAVERSAL),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(TRAVERSAL),
        W::Call(call(linker, Iterator, "hasNext", HAS_NEXT)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(TRAVERSAL),
        W::Call(call(linker, Iterator, "next", NEXT)?),
        W::Call(call(linker, Queue, "add", INSERT)?),
        W::LocalGet(MODIFIED),
        W::I32Or,
        W::LocalSet(MODIFIED),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(MODIFIED),
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}
