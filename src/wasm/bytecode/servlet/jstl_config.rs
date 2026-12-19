//! JSTL configuration lives in suffixed servlet attributes. Direct access
//! through the servlet objects and access through PageContext must agree.
use super::{Class, Class::*, Op};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        concat::word,
        documents::{nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        instant::static_call,
        link::{Linker, NULL_REF},
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

const GET_PAGE: &str = "(Ljakarta/servlet/jsp/PageContext;Ljava/lang/String;I)Ljava/lang/Object;";
const GET_SESSION: &str =
    "(Ljakarta/servlet/http/HttpSession;Ljava/lang/String;)Ljava/lang/Object;";
const CONFIG: Builtin = Builtin::Servlet(JstlConfig);
const PAGE: Builtin = Builtin::Servlet(PageContext);

runtime_methods! {
    [pub(super) fn] class, name, descriptor => Op;
    (JstlConfig, "<init>", "()V") => Op::Noop,
    (JstlConfig, "find", "(Ljakarta/servlet/jsp/PageContext;Ljava/lang/String;)Ljava/lang/Object;") => Op::JstlConfig,
    (JstlConfig, "get", GET_PAGE | GET_SESSION |
        "(Ljakarta/servlet/ServletRequest;Ljava/lang/String;)Ljava/lang/Object;" |
        "(Ljakarta/servlet/ServletContext;Ljava/lang/String;)Ljava/lang/Object;") => Op::JstlConfig,
    (JstlConfig, "set", "(Ljakarta/servlet/jsp/PageContext;Ljava/lang/String;Ljava/lang/Object;I)V" |
        "(Ljakarta/servlet/ServletRequest;Ljava/lang/String;Ljava/lang/Object;)V" |
        "(Ljakarta/servlet/http/HttpSession;Ljava/lang/String;Ljava/lang/Object;)V" |
        "(Ljakarta/servlet/ServletContext;Ljava/lang/String;Ljava/lang/Object;)V") => Op::JstlConfig,
    (JstlConfig, "remove", "(Ljakarta/servlet/jsp/PageContext;Ljava/lang/String;I)V" |
        "(Ljakarta/servlet/ServletRequest;Ljava/lang/String;)V" |
        "(Ljakarta/servlet/http/HttpSession;Ljava/lang/String;)V" |
        "(Ljakarta/servlet/ServletContext;Ljava/lang/String;)V") => Op::JstlConfig,
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if method.name == "find" {
        let get = static_call(class, CONFIG, "get", GET_PAGE, l)?;
        nonnull(0, l, c);
        for scope in 1..=4 {
            if scope == 3 {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        PAGE,
                        "getSession",
                        "()Ljakarta/servlet/http/HttpSession;",
                        l,
                    )?),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
            }
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::I32Const(scope),
                W::Call(get),
                W::LocalTee(2),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(2),
                W::Return,
                W::End,
            ]);
            if scope == 3 {
                c.push(W::End);
            }
        }
        // Context init parameters use the original, unsuffixed key.
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                PAGE,
                "getServletContext",
                "()Ljakarta/servlet/ServletContext;",
                l,
            )?),
            W::LocalSet(2),
        ]);
        nonnull(2, l, c);
        c.extend([
            W::LocalGet(2),
            W::LocalGet(1),
            W::Call(virtual_call(
                Builtin::Servlet(Context),
                "getInitParameter",
                "(Ljava/lang/String;)Ljava/lang/String;",
                l,
            )?),
        ]);
        return Ok(vec![PAYLOAD]);
    }

    let name = method.name.as_str();
    let desc = method.descriptor.as_str();
    if desc.starts_with("(Ljakarta/servlet/jsp/PageContext;") {
        let index = if name == "set" { 3 } else { 2 };
        for (scope, suffix) in [
            (1, ".page"),
            (2, ".request"),
            (3, ".session"),
            (4, ".application"),
        ] {
            c.extend([
                W::LocalGet(index),
                W::I32Const(scope),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            nonnull(0, l, c);
            if scope == 3 && name == "get" {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        PAGE,
                        "getSession",
                        "()Ljakarta/servlet/http/HttpSession;",
                        l,
                    )?),
                    W::LocalGet(1),
                    W::Call(static_call(class, CONFIG, "get", GET_SESSION, l)?),
                ]);
            } else {
                attribute(JspContext, suffix, name, l, c)?;
            }
            c.extend([W::Return, W::End]);
        }
        exceptions::throw_new_with_message(
            l.exception(Builtin::IllegalArgumentException),
            W::Call(word("unknown scope", l)),
            c,
        );
    } else if desc == GET_SESSION {
        // No session, or invalidation racing with a read, counts as absent.
        c.extend([
            W::LocalGet(0),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
        exceptions::open_catch(c);
        attribute(Session, ".session", name, l, c)?;
        c.push(W::Return);
        exceptions::close_catch(c);
        c.extend([
            W::LocalTee(2),
            W::RefTestNonNull(HeapType::Concrete(
                l.exception(Builtin::IllegalStateException),
            )),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::Throw(exceptions::TAG),
            W::End,
            W::RefNull(NULL_REF),
        ]);
        return Ok(vec![PAYLOAD]);
    } else {
        nonnull(0, l, c);
        let (owner, suffix) = if desc.starts_with("(Ljakarta/servlet/ServletRequest;") {
            (Request, ".request")
        } else if desc.starts_with("(Ljakarta/servlet/http/HttpSession;") {
            (Session, ".session")
        } else {
            (Context, ".application")
        };
        attribute(owner, suffix, name, l, c)?;
    }
    Ok(vec![])
}

fn attribute<R: Read + Seek>(
    owner: Class,
    suffix: &'static str,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let page = owner == JspContext;
    let (method, desc) = match (name, page) {
        ("get", true) => ("getAttribute", "(Ljava/lang/String;I)Ljava/lang/Object;"),
        ("get", false) => ("getAttribute", "(Ljava/lang/String;)Ljava/lang/Object;"),
        ("set", true) => ("setAttribute", "(Ljava/lang/String;Ljava/lang/Object;I)V"),
        ("set", false) => ("setAttribute", "(Ljava/lang/String;Ljava/lang/Object;)V"),
        ("remove", true) => ("removeAttribute", "(Ljava/lang/String;I)V"),
        ("remove", false) => ("removeAttribute", "(Ljava/lang/String;)V"),
        _ => unreachable!(),
    };
    c.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word("null", l)),
        W::Else,
        W::LocalGet(1),
        W::End,
        W::Call(word(suffix, l)),
        W::Call(l.concatenate_strings(2)),
    ]);
    if name == "set" {
        c.push(W::LocalGet(2));
    }
    if page {
        c.push(W::LocalGet(if name == "set" { 3 } else { 2 }));
    }
    c.push(W::Call(virtual_call(
        Builtin::Servlet(owner),
        method,
        desc,
        l,
    )?));
    Ok(())
}
