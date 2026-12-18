//! Lifecycle shared by classic handlers selected through a TLD. The
//! generated fragment provides the page locals on every body iteration.
use super::{Class::*, emit::virtual_method};
use crate::wasm::bytecode::{
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

const RUN: &str = "(Ljakarta/servlet/jsp/tagext/Tag;Ljakarta/servlet/jsp/tagext/JspFragment;)V";
const POP: &str = "()Ljakarta/servlet/jsp/JspWriter;";

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    captured: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let pop = virtual_method(class, TagContext, "popBody", POP, l)?;
    if captured {
        let push = virtual_method(
            class,
            TagContext,
            "pushBody",
            "(Ljava/io/Writer;)Ljakarta/servlet/jsp/JspWriter;",
            l,
        )?;
        let run = virtual_method(class, TagContext, "runClassic", RUN, l)?;
        c.extend([W::LocalGet(0), W::LocalGet(1), W::Call(push), W::Drop]);
        exceptions::open_catch(c);
        c.extend([
            W::LocalGet(0),
            W::LocalGet(2),
            W::LocalGet(3),
            W::Call(run),
            W::LocalGet(0),
            W::Call(pop),
            W::Drop,
            W::Return,
        ]);
        exceptions::close_catch(c);
        c.extend([
            W::LocalSet(4),
            W::LocalGet(0),
            W::Call(pop),
            W::Drop,
            W::LocalGet(4),
            W::Throw(exceptions::TAG),
        ]);
        return Ok(vec![PAYLOAD]);
    }
    const START: u32 = 3;
    const REPEAT: u32 = 4;
    const FINALLY: u32 = 5;
    const WRITER: u32 = 6;
    const FAILURE: u32 = 7;
    const SKIP: u32 = 8;
    let instance = virtual_call(Builtin::Class, "isInstance", "(Ljava/lang/Object;)Z", l)?;
    for (api, slot) in [(IterationTag, REPEAT), (TryCatchFinally, FINALLY)] {
        let ty = l.classes.load_builtin(Builtin::Servlet(api));
        c.extend([
            W::Call(l.class_mirror(ty).1),
            W::LocalGet(1),
            W::Call(instance),
            W::LocalSet(slot),
        ]);
    }
    let restore = [
        W::LocalGet(WRITER),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(pop),
        W::Drop,
        W::RefNull(NULL_REF),
        W::LocalSet(WRITER),
        W::End,
    ];
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_method(class, Tag, "doStartTag", "()I", l)?),
        W::LocalTee(START),
        W::I32Eqz,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(START),
        W::I32Const(2),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    let body = l.classes.load_builtin(Builtin::Servlet(BodyTag));
    c.extend([
        W::Call(l.class_mirror(body).1),
        W::LocalGet(1),
        W::Call(instance),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let error = l.builtin_instance(Builtin::Servlet(JspException));
    c.extend(exceptions::throw_new(error));
    c.extend([
        W::End,
        W::LocalGet(1),
        W::LocalGet(0),
        W::Call(virtual_method(
            class,
            TagContext,
            "pushBody",
            "()Ljakarta/servlet/jsp/tagext/BodyContent;",
            l,
        )?),
        W::LocalTee(WRITER),
        W::Call(virtual_method(
            class,
            BodyTag,
            "setBodyContent",
            "(Ljakarta/servlet/jsp/tagext/BodyContent;)V",
            l,
        )?),
        W::LocalGet(1),
        W::Call(virtual_method(class, BodyTag, "doInitBody", "()V", l)?),
        W::End,
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::RefNull(NULL_REF),
        W::Call(virtual_method(
            class,
            JspFragment,
            "invoke",
            "(Ljava/io/Writer;)V",
            l,
        )?),
        W::LocalGet(REPEAT),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_method(
            class,
            IterationTag,
            "doAfterBody",
            "()I",
            l,
        )?),
        W::I32Const(2),
        W::I32Eq,
        W::BrIf(1),
        W::End,
        W::End,
    ]);
    c.extend(restore.clone());
    c.extend([
        W::End,
        W::LocalGet(1),
        W::Call(virtual_method(class, Tag, "doEndTag", "()I", l)?),
        W::I32Const(5),
        W::I32Eq,
        W::LocalSet(SKIP),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalSet(FAILURE));
    c.extend(restore);
    c.extend([W::LocalGet(FINALLY), W::If(BlockType::Empty)]);
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(1),
        W::LocalGet(FAILURE),
        W::Call(virtual_method(
            class,
            TryCatchFinally,
            "doCatch",
            "(Ljava/lang/Throwable;)V",
            l,
        )?),
        W::RefNull(NULL_REF),
        W::LocalSet(FAILURE),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalSet(FAILURE),
        W::End,
        W::End,
        W::LocalGet(FINALLY),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_method(
            class,
            TryCatchFinally,
            "doFinally",
            "()V",
            l,
        )?),
        W::End,
        W::LocalGet(1),
        W::Call(virtual_method(class, Tag, "release", "()V", l)?),
        W::LocalGet(FAILURE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(SKIP),
        W::If(BlockType::Empty),
    ]);
    c.extend(exceptions::throw_new(
        l.builtin_instance(Builtin::Servlet(SkipPageException)),
    ));
    c.push(W::End);
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}
