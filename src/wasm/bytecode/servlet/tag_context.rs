//! Bridge application tag handlers to the generated page's live scopes.
//! The private sources map remains usable after removing an implicit name.
mod lifecycle;
pub(super) mod page_el;
use super::{
    Class,
    emit::{get, virtual_method},
};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        collections,
        concat::word,
        documents::{nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        instant::static_call,
        link::{Linker, NULL_REF},
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

const MAP: Builtin = Builtin::Collections(collections::Class::Map);
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const ATTR: &str = "(Ljava/lang/String;)Ljava/lang/Object;";
const NAMES: &str = "()Ljava/util/Enumeration;";
const SOURCES: [(&str, Class); 3] = [
    ("request", Class::Request),
    ("session", Class::Session),
    ("servletContext", Class::Context),
];

fn source<R: Read + Seek>(
    class: u32,
    key: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend(get(class, 1, 0));
    c.extend([
        W::Call(word(key, l)),
        W::Call(virtual_call(MAP, "get", GET, l)?),
    ]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let name = method.name.as_str();
    let desc = method.descriptor.as_str();
    let key = match name {
        "getRequest" => Some("request"),
        "getResponse" => Some("response"),
        "getSession" => Some("session"),
        "getServletContext" => Some("servletContext"),
        "getServletConfig" => Some("servletConfig"),
        "getPage" => Some("page"),
        "getException" => Some("exception"),
        "getOut" => Some("out"),
        _ => None,
    };
    if let Some(key) = key {
        source(class, key, l, c)?;
        return Ok(vec![]);
    }
    match name {
        "evaluatedExpression" => {
            c.extend([
                W::LocalGet(0),
                super::emit::cast(class),
                W::I32Const(1),
                super::emit::set(class, page_el::EVALUATED),
            ]);
            return Ok(vec![]);
        }
        "getELContext" => return page_el::context(class, l, c),
        "runClassic" | "runCaptured" => {
            return super::classic_tags::emit(class, name == "runCaptured", l, c);
        }
        "include" | "forward" => {
            return dispatch(class, name == "forward", desc.ends_with("Z)V"), l, c);
        }
        "pushBody" | "popBody" => {
            c.extend([W::LocalGet(0), W::LocalSet(2)]);
            source(class, "out", l, c)?;
            if name == "popBody" {
                let body = l.classes.load_builtin(Builtin::Servlet(Class::BodyContent));
                c.extend([
                    W::LocalTee(3),
                    W::RefTestNonNull(wasm_encoder::HeapType::Concrete(body)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    W::Return,
                    W::End,
                    W::LocalGet(3),
                ]);
                c.push(W::Call(virtual_method(
                    class,
                    Class::BodyContent,
                    "getEnclosingWriter",
                    "()Ljakarta/servlet/jsp/JspWriter;",
                    l,
                )?));
            } else {
                c.push(W::LocalSet(3));
                new_body(class, 3, 1, l, c)?;
            }
            c.push(W::LocalSet(4));
            bind_output(class, 4, l, c)?;
            c.push(W::LocalGet(4));
            return Ok(vec![PAYLOAD; if desc.starts_with("()") { 4 } else { 3 }]);
        }
        "getAttributeNamesInScope" => (),
        "findAttribute" | "getAttributesScope" => {
            nonnull(1, l, c);
            for scope in 1..=4 {
                if scope == 3 {
                    source(class, "session", l, c)?;
                    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                }
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(scope),
                    W::Call(virtual_method(
                        class,
                        Class::TagContext,
                        "getAttribute",
                        "(Ljava/lang/String;I)Ljava/lang/Object;",
                        l,
                    )?),
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    if name == "findAttribute" {
                        W::LocalGet(2)
                    } else {
                        W::I32Const(scope)
                    },
                    W::Return,
                    W::End,
                ]);
                if scope == 3 {
                    c.push(W::End);
                }
            }
            c.push(if name == "findAttribute" {
                W::RefNull(NULL_REF)
            } else {
                W::I32Const(0)
            });
            return Ok(vec![PAYLOAD]);
        }
        "setAttribute" | "getAttribute" | "removeAttribute" => nonnull(1, l, c),
        "handlePageException" => return lifecycle::handle_exception(class, l, c),
        "initialize" => return lifecycle::initialize(class, l, c),
        "release" => return lifecycle::release(class, l, c),
        _ => {
            exceptions::throw_new_with_message(
                l.exception(Builtin::UnsupportedOperationException),
                W::Call(word(name, l)),
                c,
            );
            return Ok(vec![]);
        }
    }
    let scoped = desc.contains("I)");
    let index = match name {
        "getAttributeNamesInScope" => 1,
        "setAttribute" => 3,
        _ => 2,
    };
    if name == "removeAttribute" && !scoped {
        let remove = virtual_method(class, Class::TagContext, name, "(Ljava/lang/String;I)V", l)?;
        for scope in 1..=4 {
            if scope == 3 {
                source(class, "session", l, c)?;
                c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
            }
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::I32Const(scope),
                W::Call(remove),
            ]);
            if scope == 3 {
                c.push(W::End);
            }
        }
        return Ok(vec![]);
    }
    if scoped {
        c.extend([
            W::LocalGet(index),
            W::I32Const(1),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
    }
    if name != "setAttribute" {
        c.extend(get(class, 0, 0));
    }
    match name {
        "getAttribute" => c.extend([W::LocalGet(1), W::Call(virtual_call(MAP, "get", GET, l)?)]),
        "getAttributeNamesInScope" => c.extend([
            W::Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", l)?),
            W::Call(static_call(
                class,
                Builtin::Collections(collections::Class::Collections),
                "enumeration",
                "(Ljava/util/Collection;)Ljava/util/Enumeration;",
                l,
            )?),
        ]),
        _ => {
            let remove = virtual_call(MAP, "remove", GET, l)?;
            if name == "setAttribute" {
                // A null value removes only the selected binding.
                c.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
                c.extend(get(class, 0, 0));
                c.extend([W::LocalGet(1), W::Call(remove), W::Drop, W::Else]);
                c.extend(get(class, 0, 0));
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(MAP, "put", lifecycle::PUT, l)?),
                    W::Drop,
                    W::End,
                ]);
            } else {
                c.extend([W::LocalGet(1), W::Call(remove), W::Drop]);
            }
        }
    }
    if !scoped {
        return Ok(vec![]);
    }
    c.extend([W::Return, W::End]);
    for (i, (key, api)) in SOURCES.into_iter().enumerate() {
        c.extend([
            W::LocalGet(index),
            W::I32Const(i as i32 + 2),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        source(class, key, l, c)?;
        if api == Class::Session {
            c.extend([
                W::LocalTee(index + 1),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            c.extend(exceptions::throw_new(
                l.exception(Builtin::IllegalStateException),
            ));
            c.extend([W::End, W::LocalGet(index + 1)]);
        }
        let (target, sig) = match name {
            "getAttributeNamesInScope" => ("getAttributeNames", NAMES),
            "setAttribute" => {
                c.extend([W::LocalGet(1), W::LocalGet(2)]);
                (name, "(Ljava/lang/String;Ljava/lang/Object;)V")
            }
            "getAttribute" => {
                c.push(W::LocalGet(1));
                (name, ATTR)
            }
            _ => {
                c.push(W::LocalGet(1));
                (name, "(Ljava/lang/String;)V")
            }
        };
        c.extend([
            W::Call(virtual_method(class, api, target, sig, l)?),
            W::Return,
            W::End,
        ]);
    }
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    Ok(vec![PAYLOAD])
}

// Explicit fragment writers temporarily replace the implicit out object.
// Keep the sources behind the read-only EL view and pageScope in sync.
fn bind_output<R: Read + Seek>(
    context: u32,
    writer: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let put = virtual_call(
        MAP,
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    for (slot, key) in [(1, "out"), (0, "jakarta.servlet.jsp.jspOut")] {
        c.extend(get(context, slot, 2));
        c.extend([
            W::Call(word(key, l)),
            W::LocalGet(writer),
            W::Call(put),
            W::Drop,
        ]);
    }
    Ok(())
}

pub(super) fn fragment<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let context = l.classes.load_builtin(Builtin::Servlet(Class::TagContext));
    // Both entry points reserve locals 2..5 for context, previous writer,
    // temporary page writer and exception. In capture, save argument 2 first.
    let capture = class == context;
    let out = virtual_method(
        class,
        Class::TagContext,
        "getOut",
        "()Ljakarta/servlet/jsp/JspWriter;",
        l,
    )?;
    if capture {
        c.extend([W::LocalGet(2), W::LocalSet(4), W::LocalGet(0)]);
    } else {
        c.extend(get(class, 0, 0));
    }
    c.extend([W::LocalTee(2), W::Call(out), W::LocalSet(3)]);
    let call = if capture {
        vec![
            W::LocalGet(1),
            W::Call(virtual_method(class, Class::SimpleTag, "doTag", "()V", l)?),
        ]
    } else {
        let render = virtual_method(
            class,
            Class::CompiledFragment,
            "render",
            "(Ljakarta/servlet/jsp/JspWriter;)V",
            l,
        )?;
        c.extend([W::LocalGet(1), W::LocalSet(4)]);
        vec![W::LocalGet(0), W::LocalGet(4), W::Call(render)]
    };
    c.extend([
        W::LocalGet(4),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::LocalSet(4),
        W::Else,
    ]);
    new_body(class, 3, 4, l, c)?;
    c.push(W::LocalSet(4));
    bind_output(context, 4, l, c)?;
    c.push(W::End);
    exceptions::open_catch(c);
    c.extend(call);
    restore_output(context, l, c)?;
    c.push(W::Return);
    exceptions::close_catch(c);
    c.push(W::LocalSet(5));
    restore_output(context, l, c)?;
    if !capture {
        let skip = l.exception(Builtin::Servlet(Class::SkipPageException));
        c.extend([
            W::LocalGet(5),
            W::RefTestNonNull(wasm_encoder::HeapType::Concrete(skip)),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        c.extend([
            W::LocalGet(5),
            W::Call(virtual_call(
                Builtin::Object,
                "toString",
                "()Ljava/lang/String;",
                l,
            )?),
            W::LocalSet(4),
        ]);
        c.extend(exceptions::new_throwable(
            l.exception(Builtin::Servlet(Class::JspException)),
            W::LocalGet(5),
            W::LocalGet(4),
            true,
        ));
        c.extend([W::Throw(exceptions::TAG), W::End]);
    }
    c.extend([W::LocalGet(5), W::Throw(exceptions::TAG)]);
    Ok(vec![PAYLOAD; if capture { 3 } else { 4 }])
}

fn restore_output<R: Read + Seek>(
    context: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(4),
        W::LocalGet(3),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    bind_output(context, 3, l, c)?;
    c.push(W::End);
    Ok(())
}

// Resolve through the live request so servlet wrappers and relative paths
// follow the same dispatch rules as the generated JSP actions.
fn dispatch<R: Read + Seek>(
    class: u32,
    forward: bool,
    flag: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let next = if flag { 3 } else { 2 };
    let mut locals = vec![];
    if flag {
        c.extend([W::LocalGet(2), W::If(BlockType::Empty)]);
    }
    if forward {
        locals.push(PAYLOAD);
        c.push(W::Block(BlockType::Empty));
        exceptions::open_catch(c);
    }
    source(class, "out", l, c)?;
    c.push(W::Call(virtual_method(
        class,
        Class::JspWriter,
        if forward { "clear" } else { "flush" },
        "()V",
        l,
    )?));
    if forward {
        c.push(W::Br(2));
        exceptions::close_catch(c);
        c.extend([
            W::LocalTee(next),
            W::RefTestNonNull(wasm_encoder::HeapType::Concrete(
                l.exception(Builtin::IOException),
            )),
            W::If(BlockType::Empty),
        ]);
        c.extend(exceptions::new_throwable(
            l.exception(Builtin::IllegalStateException),
            W::LocalGet(next),
            W::Call(word(
                "Error: Attempt to clear a buffer that's already been flushed",
                l,
            )),
            true,
        ));
        c.extend([
            W::Throw(exceptions::TAG),
            W::End,
            W::LocalGet(next),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
    }
    if flag {
        c.push(W::End);
    }
    source(class, "request", l, c)?;
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_method(
            class,
            Class::Request,
            "getRequestDispatcher",
            super::DISPATCHER,
            l,
        )?),
    ]);
    source(class, "request", l, c)?;
    if forward {
        source(class, "response", l, c)?;
    } else {
        let wrapper = l.builtin_instance(Builtin::Servlet(Class::PageIncludeResponse));
        let print = l.builtin_instance(Builtin::Writer(
            crate::wasm::bytecode::writers::Class::PrintWriter,
        ));
        let wrap = l
            .construct(
                class,
                &MethodRef {
                    class: Class::PageIncludeResponse.name().into(),
                    name: "<init>".into(),
                    descriptor:
                        "(Ljakarta/servlet/http/HttpServletResponse;Ljava/io/PrintWriter;)V".into(),
                },
                wrapper,
                wrapper,
            )?
            .expect("include response constructor");
        let init = l
            .construct(
                class,
                &MethodRef {
                    class: "java/io/PrintWriter".into(),
                    name: "<init>".into(),
                    descriptor: "(Ljava/io/Writer;)V".into(),
                },
                print,
                print,
            )?
            .expect("print writer constructor");
        locals.extend([PAYLOAD; 2]);
        c.extend([W::StructNewDefault(wrapper), W::LocalTee(next)]);
        source(class, "response", l, c)?;
        c.extend([W::StructNewDefault(print), W::LocalTee(next + 1)]);
        source(class, "out", l, c)?;
        c.extend([
            W::Call(init),
            W::LocalGet(next + 1),
            W::Call(wrap),
            W::LocalGet(next),
        ]);
    }
    c.push(W::Call(virtual_method(
        class,
        Class::Dispatcher,
        if forward { "forward" } else { "include" },
        super::SERVICE,
        l,
    )?));
    Ok(locals)
}

// Local 4 may hold the destination. Use local 5 for the new instance.
fn new_body<R: Read + Seek>(
    class: u32,
    outer: u32,
    destination: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let writer = l.builtin_instance(Builtin::Servlet(Class::PageBody));
    let init = l
        .construct(
            class,
            &MethodRef {
                class: Class::PageBody.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljakarta/servlet/jsp/JspWriter;Ljava/io/Writer;)V".into(),
            },
            writer,
            writer,
        )?
        .expect("body writer constructor");
    let temp = if destination == 4 { 5 } else { 4 };
    c.extend([
        W::StructNewDefault(writer),
        W::LocalTee(temp),
        W::LocalGet(outer),
        W::LocalGet(destination),
        W::Call(init),
        W::LocalGet(temp),
    ]);
    Ok(())
}
