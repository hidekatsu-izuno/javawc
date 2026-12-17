//! HttpServlet method negotiation using linked servlet class declarations.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::bytecode::{
    Body, Signature, Value,
    classes::Classes,
    concat::word,
    documents::virtual_call,
    exceptions::{Builtin, PAYLOAD},
    link::Linker,
};

use super::{Class, GET_STRING, SET_HEADER, emit::virtual_method};

const VERBS: [(&str, &str); 5] = [
    ("doGet", "GET, HEAD"),
    ("doPatch", "PATCH"),
    ("doPost", "POST"),
    ("doPut", "PUT"),
    ("doDelete", "DELETE"),
];

pub(in crate::wasm::bytecode) struct Allow {
    base: u32,
    string: u32,
    headers: [u32; 1 << VERBS.len()],
}

impl Allow {
    pub(in crate::wasm::bytecode) fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Self {
        let base = linker.classes.load_builtin(Builtin::Servlet(Class::Http));
        let string = linker.runtime_string();
        let headers = std::array::from_fn(|mask| {
            let header = VERBS
                .iter()
                .enumerate()
                .filter(|(bit, _)| mask & (1 << bit) != 0)
                .map(|(_, (_, verb))| *verb)
                .chain(["OPTIONS"])
                .collect::<Vec<_>>()
                .join(", ");
            word(&header, linker)
        });
        Self {
            base,
            string,
            headers,
        }
    }

    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        &self,
        classes: &Classes<R>,
    ) -> (Signature, Body) {
        let declared = |class| {
            // The JSP base implements GET and POST in the runtime. It has
            // no application classfile to scan for HTTP method overrides.
            if classes.builtin(class) == Some(Builtin::Servlet(Class::JspBase)) {
                return VERBS
                    .iter()
                    .enumerate()
                    .fold(0, |mask, (bit, (method, _))| {
                        if matches!(*method, "doGet" | "doPost") {
                            mask | (1 << bit)
                        } else {
                            mask
                        }
                    });
            }
            classes.file(class).map_or(0, |file| {
                file.methods.iter().fold(0, |mask, method| {
                    match VERBS.iter().position(|(name, _)| *name == method.name) {
                        Some(bit) => mask | (1 << bit),
                        None => mask,
                    }
                })
            })
        };
        let mut cases: Vec<_> = (0..classes.count())
            .filter(|&class| {
                class != self.base && classes.is_subclass(class, self.base) && declared(class) != 0
            })
            .map(|class| {
                let ancestry = classes
                    .ancestors(class)
                    .take_while(|&parent| parent != self.base);
                let (depth, mask) = ancestry.fold((0, 0), |(depth, mask), parent| {
                    (depth + 1, mask | declared(parent))
                });
                (depth, class, mask)
            })
            .collect();
        cases.sort_unstable_by(|left, right| right.cmp(left));
        let mut code = Vec::new();
        for (_, class, mask) in cases {
            code.extend([
                W::LocalGet(0),
                W::RefTestNonNull(HeapType::Concrete(class)),
                W::If(BlockType::Empty),
                W::Call(self.headers[mask]),
                W::Return,
                W::End,
            ]);
        }
        code.extend([W::Call(self.headers[0]), W::End]);
        (
            Signature {
                params: vec![Value::Ref(self.base)],
                result: Some(Value::Ref(self.string)),
            },
            Body::new([], code),
        )
    }
}

pub(super) fn options<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let set = virtual_method(class, Class::HttpResponse, "setHeader", SET_HEADER, linker)?;
    let allow = word("Allow", linker);
    let value = linker.servlet_allow();
    code.extend([
        W::LocalGet(2),
        W::Call(allow),
        W::LocalGet(0),
        W::Call(value),
        W::Call(set),
    ]);
    Ok(())
}

pub(super) fn not_allowed<R: Read + Seek>(
    class: u32,
    handler: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let protocol = virtual_method(class, Class::Request, "getProtocol", GET_STRING, linker)?;
    let empty = virtual_call(Builtin::String, "isEmpty", "()Z", linker)?;
    let ends_with = virtual_call(Builtin::String, "endsWith", "(Ljava/lang/String;)Z", linker)?;
    let has_header = virtual_method(
        class,
        Class::HttpResponse,
        "containsHeader",
        "(Ljava/lang/String;)Z",
        linker,
    )?;
    let send = virtual_method(
        class,
        Class::HttpResponse,
        "sendError",
        "(ILjava/lang/String;)V",
        linker,
    )?;
    let allow = word("Allow", linker);
    let verb = handler
        .strip_prefix("do")
        .expect("HttpServlet handler")
        .to_ascii_uppercase();
    let message = word(
        &format!("HTTP method {verb} is not supported by this URL"),
        linker,
    );
    const PROTOCOL: u32 = 3;
    code.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(protocol),
        W::LocalTee(PROTOCOL),
        W::Call(empty),
    ]);
    for suffix in ["0.9", "1.0"] {
        code.extend([
            W::LocalGet(PROTOCOL),
            W::Call(word(suffix, linker)),
            W::Call(ends_with),
            W::I32Or,
        ]);
    }
    code.extend([
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(400),
        W::Else,
        W::LocalGet(2),
        W::Call(allow),
        W::Call(has_header),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    options(class, linker, code)?;
    code.extend([
        W::End,
        W::I32Const(405),
        W::End,
        W::Call(message),
        W::Call(send),
    ]);
    Ok(vec![PAYLOAD])
}

pub(super) fn unknown<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let send = virtual_method(
        class,
        Class::HttpResponse,
        "sendError",
        "(ILjava/lang/String;)V",
        linker,
    )?;
    let concat = virtual_call(
        Builtin::String,
        "concat",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    let verb = 3;
    code.extend([
        W::LocalGet(2),
        W::I32Const(501),
        W::Call(word("Method [", linker)),
        W::LocalGet(verb),
        W::Call(concat),
        W::Call(word(
            "] is not implemented by this Servlet for this URI",
            linker,
        )),
        W::Call(concat),
        W::Call(send),
    ]);
    Ok(())
}
