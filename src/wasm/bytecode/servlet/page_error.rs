//! JSP error dispatch uses RequestDispatcher, including wrappers, and must
//! not trigger the container's sendError mapping a second time.
use super::{
    Class, DISPATCHER, GET_STRING, SERVICE, SET_STRING, emit::virtual_method, error::SET_ATTRIBUTE,
};
use crate::wasm::bytecode::{
    boxing::Primitive,
    concat::word,
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD, TAG},
    link::Linker,
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

const GET: &str = "(Ljava/lang/String;)Ljava/lang/Object;";
const JSP_EXCEPTION: &str = "jakarta.servlet.jsp.jspException";
const EXCEPTION: &str = super::error::EXCEPTION_ATTRIBUTE;
const STATUS: &str = "jakarta.servlet.error.status_code";
const METHOD: &str = "jakarta.servlet.error.method";
const URI: &str = "jakarta.servlet.error.request_uri";
const SERVLET: &str = "jakarta.servlet.error.servlet_name";
const QUERY: &str = "jakarta.servlet.error.query_string";

#[derive(Clone, Copy)]
pub(super) enum Action {
    Forward,
    Exception,
    Data,
    ContextData,
    Enter,
}

impl Action {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let get = virtual_method(class, Class::Request, "getAttribute", GET, l)?;
        if matches!(self, Self::Forward) {
            return forward(class, get, l, c);
        }
        if matches!(self, Self::Data | Self::ContextData) {
            // getRequest() is overridable. Preserve the API's lookup order
            // and the cast immediately following each attribute read.
            let request = if matches!(self, Self::ContextData) {
                Some(virtual_method(
                    class,
                    Class::PageContext,
                    "getRequest",
                    "()Ljakarta/servlet/ServletRequest;",
                    l,
                )?)
            } else {
                None
            };
            let tmp = if request.is_some() { 1 } else { 2 };
            let read = |key: &str, ty: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
                if let Some(call) = request {
                    c.extend([W::LocalGet(0), W::Call(call)]);
                } else {
                    c.push(W::LocalGet(1));
                }
                c.extend([W::Call(word(key, l)), W::Call(get)]);
                let target = l.classes.load_builtin(ty);
                l.checked_cast(target, tmp, c);
            };
            let integer = Builtin::Wrapper(Primitive::Int);
            read(STATUS, integer, l, c);
            c.extend([
                W::LocalTee(tmp),
                W::RefIsNull,
                W::If(BlockType::Result(ValType::I32)),
                W::I32Const(0),
                W::Else,
                W::LocalGet(tmp),
                W::Call(virtual_call(integer, "intValue", "()I", l)?),
                W::End,
                W::LocalSet(tmp + 1),
            ]);
            read(EXCEPTION, Builtin::Throwable, l, c);
            c.push(W::LocalGet(tmp + 1));
            for key in [METHOD, URI, SERVLET, QUERY] {
                read(key, Builtin::String, l, c);
            }
            c.push(W::StructNew(
                l.builtin_instance(Builtin::Servlet(Class::JspErrorData)),
            ));
            return Ok(vec![PAYLOAD, ValType::I32]);
        }
        let value =
            |key: &str, l: &mut Linker<R>| [W::LocalGet(1), W::Call(word(key, l)), W::Call(get)];
        let exception = if matches!(self, Self::Enter) { 3 } else { 2 };
        c.extend(value(JSP_EXCEPTION, l));
        c.extend([
            W::LocalTee(exception),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        c.extend(value(EXCEPTION, l));
        c.extend([W::LocalSet(exception), W::End, W::LocalGet(exception)]);
        if matches!(self, Self::Enter) {
            c.extend([
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(2),
                W::I32Const(500),
                W::Call(virtual_method(
                    class,
                    Class::HttpResponse,
                    "setStatus",
                    "(I)V",
                    l,
                )?),
                W::End,
            ]);
        }
        Ok(vec![PAYLOAD])
    }
}

// locals 0..4: page, request, response, exception, target URL.
pub(super) fn forward<R: Read + Seek>(
    class: u32,
    get: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FAILURE: u32 = 5;
    const SAVED: u32 = 6;
    let set = virtual_method(class, Class::Request, "setAttribute", SET_ATTRIBUTE, l)?;
    let remove = virtual_method(class, Class::Request, "removeAttribute", SET_STRING, l)?;
    let keys = [
        JSP_EXCEPTION,
        EXCEPTION,
        STATUS,
        METHOD,
        URI,
        SERVLET,
        QUERY,
    ];
    for (i, key) in keys.iter().enumerate() {
        let attr = word(key, l);
        c.extend([
            W::LocalGet(1),
            W::Call(attr),
            W::Call(get),
            W::LocalSet(SAVED + i as u32),
        ]);
    }
    // A nested dispatch must leave the enclosing error page's attributes
    // intact, even if the selected page fails.
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    for key in keys {
        c.extend([W::LocalGet(1), W::Call(word(key, l))]);
        match key {
            JSP_EXCEPTION | EXCEPTION => c.push(W::LocalGet(3)),
            STATUS => c.extend([W::I32Const(500), W::Call(l.wrapper_factory(Primitive::Int))]),
            SERVLET if l.classes.builtin(class) == Some(Builtin::Servlet(Class::TagContext)) => c
                .extend([
                    W::LocalGet(0),
                    W::Call(virtual_method(
                        class,
                        Class::PageContext,
                        "getServletConfig",
                        "()Ljakarta/servlet/ServletConfig;",
                        l,
                    )?),
                    W::Call(virtual_method(
                        class,
                        Class::Config,
                        "getServletName",
                        GET_STRING,
                        l,
                    )?),
                ]),
            SERVLET => c.extend([
                W::LocalGet(0),
                W::Call(virtual_method(
                    class,
                    Class::Generic,
                    "getServletName",
                    GET_STRING,
                    l,
                )?),
            ]),
            _ => {
                let method = match key {
                    METHOD => "getMethod",
                    URI => "getRequestURI",
                    _ => "getQueryString",
                };
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_method(
                        class,
                        Class::HttpRequest,
                        method,
                        GET_STRING,
                        l,
                    )?),
                ]);
            }
        }
        c.push(W::Call(set));
    }
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_method(
            class,
            Class::Response,
            "isCommitted",
            "()Z",
            l,
        )?),
        W::If(BlockType::Empty),
    ]);
    let lookup = virtual_method(class, Class::Request, "getRequestDispatcher", DISPATCHER, l)?;
    for method in ["include", "forward"] {
        if method == "forward" {
            c.push(W::Else);
        }
        c.extend([
            W::LocalGet(1),
            W::LocalGet(4),
            W::Call(lookup),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(virtual_method(
                class,
                Class::Dispatcher,
                method,
                SERVICE,
                l,
            )?),
        ]);
    }
    c.extend([W::End, W::Br(2)]);
    exceptions::close_catch(c);
    c.extend([W::LocalSet(FAILURE), W::End]);
    for (i, key) in keys.iter().enumerate().rev() {
        let old = SAVED + i as u32;
        let attr = word(key, l);
        c.extend([
            W::LocalGet(old),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::Call(attr),
            W::Call(remove),
            W::Else,
            W::LocalGet(1),
            W::Call(attr),
            W::LocalGet(old),
            W::Call(set),
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(FAILURE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(TAG),
        W::End,
    ]);
    Ok(vec![PAYLOAD; 1 + keys.len()])
}
