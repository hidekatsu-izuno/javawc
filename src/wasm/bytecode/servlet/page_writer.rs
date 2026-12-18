//! Page-local UTF-16 buffering. Draining this writer must not commit the
//! servlet response. Only an explicit flush also flushes the delegate.
use super::{
    Class,
    emit::{cast, get, set},
};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        concat::word,
        documents::{nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        instant::static_call,
        link::{Linker, NULL_REF},
        standard, writers,
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

mod buffered;

const WRITER: Builtin = Builtin::Writer(writers::Class::Writer);
const PAGE: Builtin = Builtin::Servlet(Class::PageWriter);
pub(super) const SIZE: u32 = writers::OUT;
pub(super) const AUTO: u32 = SIZE + 1;
const OUT: u32 = AUTO + 1;
const CHARS: u32 = OUT + 1;
const USED: u32 = CHARS + 1;
// 0: pristine, 1: empty buffer flushed, 2: delegate has received output.
const FLUSHED: u32 = USED + 1;
const RANGE: &str = "([CII)V";
const TEXT: &str = "(Ljava/lang/String;)V";

fn store(class: u32, slot: u32, value: W<'static>, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(0), cast(class), value, set(class, slot)]);
}

fn fail<R: Read + Seek>(message: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    exceptions::throw_new_with_message(
        l.exception(Builtin::IOException),
        W::Call(word(message, l)),
        c,
    );
}

fn open<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend(get(class, OUT, 0));
    c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    fail("Stream closed", l, c);
    c.push(W::End);
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let name = method.name.as_str();
    let desc = method.descriptor.as_str();
    let owner = if l.classes.builtin(class) == Some(Builtin::Servlet(Class::PageBody)) {
        if !matches!(name, "print" | "println" | "newLine") && !(name == "write" && desc != RANGE) {
            return buffered::emit(class, name, l, c);
        }
        Builtin::Servlet(Class::PageBody)
    } else {
        PAGE
    };
    match name {
        "<init>" => {
            writers::init_lock(class, 0, c);
            store(class, SIZE, W::LocalGet(1), c);
            store(class, AUTO, W::LocalGet(2), c);
            if desc != "(IZ)V" {
                nonnull(3, l, c);
                store(class, OUT, W::LocalGet(3), c);
            }
        }
        "getRemaining" => {
            c.extend(get(class, SIZE, 0));
            c.extend(get(class, USED, 0));
            c.push(W::I32Sub);
        }
        "clear" | "clearBuffer" => {
            c.extend(get(class, SIZE, 0));
            c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            if name == "clear" {
                // A direct writer may be cleared until its first write.
                c.extend(get(class, FLUSHED, 0));
                c.push(W::If(BlockType::Empty));
            }
            exceptions::throw_new_with_message(
                l.exception(Builtin::IllegalStateException),
                W::Call(word("Illegal to clear() when buffer size == 0", l)),
                c,
            );
            if name == "clear" {
                c.push(W::End);
            }
            c.push(W::End);
            if name == "clear" {
                c.extend(get(class, FLUSHED, 0));
                c.push(W::If(BlockType::Empty));
                fail(
                    "Error: Attempt to clear a buffer that's already been flushed",
                    l,
                    c,
                );
                c.push(W::End);
            }
            open(class, l, c);
            store(class, USED, W::I32Const(0), c);
        }
        "drain" => {
            open(class, l, c);
            c.extend(get(class, SIZE, 0));
            c.extend([W::I32Eqz, W::If(BlockType::Empty), W::Return, W::End]);
            c.extend(get(class, FLUSHED, 0));
            c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            store(class, FLUSHED, W::I32Const(1), c);
            c.push(W::End);
            c.extend(get(class, USED, 0));
            c.push(W::If(BlockType::Empty));
            c.extend(get(class, OUT, 0));
            c.extend(get(class, CHARS, 0));
            c.push(W::I32Const(0));
            c.extend(get(class, USED, 0));
            c.push(W::Call(virtual_call(WRITER, "write", RANGE, l)?));
            store(class, USED, W::I32Const(0), c);
            store(class, FLUSHED, W::I32Const(2), c);
            c.push(W::End);
        }
        "close" | "flush" => {
            if name == "close" {
                c.extend(get(class, OUT, 0));
                c.extend([W::RefIsNull, W::If(BlockType::Empty), W::Return, W::End]);
            }
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(PAGE, "drain", "()V", l)?),
            ]);
            c.extend(get(class, FLUSHED, 0));
            c.extend([W::I32Const(2), W::I32Eq, W::If(BlockType::Empty)]);
            c.extend(get(class, OUT, 0));
            c.push(W::Call(virtual_call(WRITER, name, "()V", l)?));
            c.push(W::End);
            if name == "close" {
                store(class, OUT, W::RefNull(NULL_REF), c);
                store(class, CHARS, W::RefNull(NULL_REF), c);
            }
        }
        "write" | "writeText" if desc == RANGE => return write(class, name == "write", l, c),
        "write" => {
            nonnull(1, l, c);
            let chars = l.classes.load("[C")?;
            c.push(W::LocalGet(0));
            c.extend(standard::text(1, l.runtime_string(), chars));
            if desc == TEXT {
                c.push(W::I32Const(0));
                c.extend(standard::text(1, l.runtime_string(), chars));
                c.push(W::ArrayLen);
            } else {
                c.extend([W::LocalGet(2), W::LocalGet(3)]);
            }
            let write = if owner == PAGE { "writeText" } else { "write" };
            c.push(W::Call(virtual_call(owner, write, RANGE, l)?));
        }
        "print" | "println" | "newLine" => {
            let write = virtual_call(owner, "write", TEXT, l)?;
            if desc == "([C)V" {
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::LocalGet(1),
                    cast(l.classes.load("[C")?),
                    W::ArrayLen,
                    W::Call(virtual_call(owner, "write", RANGE, l)?),
                ]);
            } else if desc != "()V" {
                let arg = if desc == TEXT {
                    "(Ljava/lang/Object;)V"
                } else {
                    desc
                };
                let value_of = format!("{}Ljava/lang/String;", &arg[..arg.len() - 1]);
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(static_call(
                        class,
                        Builtin::String,
                        "valueOf",
                        &value_of,
                        l,
                    )?),
                    W::Call(write),
                ]);
            }
            if name != "print" {
                c.extend([
                    W::LocalGet(0),
                    W::Call(static_call(
                        class,
                        Builtin::System,
                        "lineSeparator",
                        "()Ljava/lang/String;",
                        l,
                    )?),
                    W::Call(write),
                ]);
            }
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn write<R: Read + Seek>(
    class: u32,
    array: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CAP: u32 = 4;
    const COUNT: u32 = 5;
    const TAKE: u32 = 6;
    let chars = l.classes.load("[C")?;
    open(class, l, c);
    nonnull(1, l, c);
    writers::check_range(1, 2, 3, chars, l, c);
    c.extend([
        W::LocalGet(3),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    c.extend(get(class, SIZE, 0));
    c.push(W::LocalSet(CAP));
    // Jasper writes large char[] ranges directly after draining prior text.
    // String ranges instead fill successive buffers, preserving their tail.
    if array {
        c.extend([
            W::LocalGet(3),
            W::LocalGet(CAP),
            W::I32GeU,
            W::If(BlockType::Empty),
        ]);
        c.extend([W::LocalGet(CAP), W::If(BlockType::Empty)]);
        c.extend(get(class, AUTO, 0));
        c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        fail("Error: JSP Buffer overflow", l, c);
        c.extend([
            W::End,
            W::LocalGet(0),
            W::Call(virtual_call(PAGE, "drain", "()V", l)?),
            W::End,
        ]);
    } else {
        c.extend([W::LocalGet(CAP), W::I32Eqz, W::If(BlockType::Empty)]);
    }
    store(class, FLUSHED, W::I32Const(2), c);
    c.extend(get(class, OUT, 0));
    c.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(WRITER, "write", RANGE, l)?),
        W::Return,
        W::End,
    ]);
    // Grow on demand so a small response does not pay for an 8K char array.
    c.push(W::Loop(BlockType::Empty));
    c.extend(get(class, USED, 0));
    c.extend([
        W::LocalSet(COUNT),
        W::LocalGet(CAP),
        W::LocalGet(COUNT),
        W::I32Sub,
        W::LocalTee(TAKE),
        W::LocalGet(3),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::LocalSet(TAKE),
        W::End,
    ]);
    const OLD: u32 = 7;
    const NEEDED: u32 = 8;
    c.extend([
        W::LocalGet(COUNT),
        W::LocalGet(TAKE),
        W::I32Add,
        W::LocalSet(NEEDED),
    ]);
    c.extend(get(class, CHARS, 0));
    c.extend([
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
    ]);
    c.extend(get(class, CHARS, 0));
    c.extend([
        cast(chars),
        W::ArrayLen,
        W::End,
        W::LocalTee(OLD),
        W::LocalGet(NEEDED),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(OLD),
        W::I32Const(2),
        W::I32Mul,
        W::LocalTee(OLD),
        W::I32Const(128),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::I32Const(128),
        W::LocalSet(OLD),
        W::End,
        W::LocalGet(OLD),
        W::LocalGet(CAP),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(CAP),
        W::LocalSet(OLD),
        W::End,
        W::LocalGet(OLD),
        W::LocalGet(NEEDED),
        W::I32LtU,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(NEEDED),
        W::Else,
        W::LocalGet(OLD),
        W::End,
        W::ArrayNewDefault(chars),
        W::LocalSet(9),
        W::LocalGet(COUNT),
        W::If(BlockType::Empty),
        W::LocalGet(9),
        cast(chars),
        W::I32Const(0),
    ]);
    c.extend(get(class, CHARS, 0));
    c.extend([
        cast(chars),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::ArrayCopy {
            array_type_index_dst: chars,
            array_type_index_src: chars,
        },
        W::End,
        W::LocalGet(9),
        set(class, CHARS),
        W::End,
    ]);
    c.extend(get(class, CHARS, 0));
    c.extend([
        cast(chars),
        W::LocalGet(COUNT),
        W::LocalGet(1),
        cast(chars),
        W::LocalGet(2),
        W::LocalGet(TAKE),
        W::ArrayCopy {
            array_type_index_dst: chars,
            array_type_index_src: chars,
        },
    ]);
    store(class, USED, W::LocalGet(NEEDED), c);
    c.extend([
        W::LocalGet(NEEDED),
        W::LocalGet(CAP),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    c.extend(get(class, AUTO, 0));
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    fail("Error: JSP Buffer overflow", l, c);
    c.extend([
        W::End,
        W::LocalGet(0),
        W::Call(virtual_call(PAGE, "drain", "()V", l)?),
        W::End,
        W::LocalGet(2),
        W::LocalGet(TAKE),
        W::I32Add,
        W::LocalSet(2),
        W::LocalGet(3),
        W::LocalGet(TAKE),
        W::I32Sub,
        W::LocalTee(3),
        W::BrIf(0),
        W::End,
    ]);
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}

// Field zero is the inherited ServletResponseWrapper delegate. Route included
// text through the enclosing page so it shares the parent's capacity and order.
pub(super) fn include<R: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    match name {
        "<init>" => {
            store(class, 0, W::LocalGet(1), c);
            store(class, 1, W::LocalGet(2), c);
        }
        "getOutputStream" => c.extend(exceptions::throw_new(
            l.exception(Builtin::IllegalStateException),
        )),
        "flushBuffer" => {
            c.extend(get(class, 1, 0));
            c.push(W::Call(virtual_call(WRITER, "flush", "()V", l)?));
        }
        _ => unreachable!(),
    }
    Ok(())
}

// BodyContent and PageWriter are siblings. Both append fields after autoFlush.
pub(super) const ENCLOSING: u32 = AUTO + 1;

pub(super) fn body<R: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match name {
        "<init>" => {
            writers::init_lock(class, 0, c);
            store(class, SIZE, W::I32Const(-2), c);
            store(class, AUTO, W::I32Const(0), c);
            store(class, ENCLOSING, W::LocalGet(1), c);
        }
        "flush" => fail("Illegal to flush within a custom tag", l, c),
        "clearBody" => {
            let clear = virtual_call(Builtin::Servlet(Class::JspWriter), "clear", "()V", l)?;
            exceptions::open_catch(c);
            c.extend([W::LocalGet(0), W::Call(clear), W::Return]);
            exceptions::close_catch(c);
            c.extend([
                W::LocalTee(1),
                W::RefTestNonNull(wasm_encoder::HeapType::Concrete(
                    l.exception(Builtin::IOException),
                )),
                W::If(BlockType::Empty),
            ]);
            exceptions::throw_new_with_message(
                l.exception(Builtin::Error),
                W::Call(word("internal error!;", l)),
                c,
            );
            c.extend([W::End, W::LocalGet(1), W::Throw(exceptions::TAG)]);
            return Ok(vec![PAYLOAD]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
