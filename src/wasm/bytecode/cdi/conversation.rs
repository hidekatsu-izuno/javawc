//! The proxy is stateless. Each operation resolves the active HTTP exchange.
use super::*;
use crate::wasm::{
    archive_runtime::{Import, conversation as op},
    bytecode::{arrays::ARRAY_HEAP, standard},
};
use std::borrow::Cow;

pub(super) const METHODS: &[(&str, &str)] = &[
    ("begin", "()V"),
    ("begin", "(Ljava/lang/String;)V"),
    ("end", "()V"),
    ("getId", "()Ljava/lang/String;"),
    ("getTimeout", "()J"),
    ("setTimeout", "(J)V"),
    ("isTransient", "()Z"),
];

pub(in crate::wasm::bytecode) fn guard<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    // Branch to the exception handler for the result of the single acquisition.
    c.extend([
        W::Block(E),
        W::Block(E),
        W::Block(E),
        W::Block(E),
        W::Call(l.import(Import::ServletConversationStatus)),
        W::BrTable(Cow::Borrowed(&[3, 0, 1, 2]), 0),
        W::End,
    ]);
    throw(Builtin::ContextNotActiveException, l, c);
    c.push(W::End);
    throw(Builtin::NonexistentConversationException, l, c);
    c.push(W::End);
    throw(Builtin::BusyConversationException, l, c);
    c.push(W::End);
}

pub(super) fn emit<R: Read + Seek>(
    name: &str,
    d: &str,
    l: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let c = &mut code;
    guard(l, c);
    let mut locals = vec![];
    match name {
        "begin" => {
            c.push(W::Call(l.bean_session()));
            if d == "()V" {
                c.push(W::RefNull(ARRAY_HEAP));
            } else {
                nonnull(1, l, c);
                let chars = l.classes.load("[C")?;
                c.extend(standard::text(1, l.runtime_string(), chars));
            }
            let status = if d == "()V" { 1 } else { 2 };
            locals.push(I);
            c.extend([
                W::Call(l.import(Import::ServletConversationBegin)),
                W::LocalTee(status),
                W::I32Eqz,
                W::If(E),
            ]);
            throw(Builtin::IllegalStateException, l, c);
            c.extend([
                W::End,
                W::LocalGet(status),
                W::I32Const(0),
                W::I32LtS,
                W::If(E),
            ]);
            throw(Builtin::IllegalArgumentException, l, c);
            c.push(W::End);
        }
        "getId" => {
            locals.push(PAYLOAD);
            let chars = l.classes.load("[C")?;
            c.extend([
                W::ArrayNewFixed {
                    array_type_index: chars,
                    array_size: 0,
                },
                W::Call(l.import(Import::ServletConversationId)),
                W::LocalTee(1),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::RefNull(super::super::link::NULL_REF),
                W::Else,
                W::LocalGet(1),
                W::StructNew(l.runtime_string()),
                W::End,
            ]);
        }
        _ => {
            let op = match name {
                "isTransient" => op::TRANSIENT,
                "end" => op::END,
                "getTimeout" => op::TIMEOUT,
                "setTimeout" => op::SET_TIMEOUT,
                _ => unreachable!(),
            };
            c.extend([
                W::I32Const(op),
                if name == "setTimeout" {
                    W::LocalGet(1)
                } else {
                    W::I64Const(0)
                },
                W::Call(l.import(Import::ServletConversationState)),
            ]);
            match name {
                "isTransient" => c.push(W::I32WrapI64),
                "end" => {
                    c.extend([W::I64Eqz, W::If(E)]);
                    throw(Builtin::IllegalStateException, l, c);
                    c.push(W::End);
                }
                "setTimeout" => c.push(W::Drop),
                _ => {}
            }
        }
    }
    c.push(W::End);
    Ok(Body::new(locals, code))
}
