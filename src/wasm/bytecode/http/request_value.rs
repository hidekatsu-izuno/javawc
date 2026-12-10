//! The inherited HttpRequest value contract and the built-in request's text.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::bytecode::{
    concat::word,
    documents::virtual_call,
    exceptions::{Builtin, PAYLOAD},
    link::Linker,
};

use super::Class;

const REQUEST: Builtin = Builtin::Http(Class::Request);
const COMPONENTS: [(&str, &str, Builtin); 3] = [
    ("method", "()Ljava/lang/String;", Builtin::String),
    ("uri", "()Ljava/net/URI;", Builtin::Http(Class::Uri)),
    (
        "headers",
        "()Ljava/net/http/HttpHeaders;",
        Builtin::Http(Class::Headers),
    ),
];

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    equal: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if equal {
        code.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    }
    for (index, (name, descriptor, component)) in COMPONENTS.into_iter().enumerate() {
        let get = virtual_call(REQUEST, name, descriptor, linker)?;
        if equal {
            code.extend([W::LocalGet(1), W::Call(get)]);
        }
        code.extend([W::LocalGet(0), W::Call(get)]);
        if equal {
            let equal = virtual_call(component, "equals", "(Ljava/lang/Object;)Z", linker)?;
            code.extend([
                W::Call(equal),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
        } else {
            code.push(W::Call(virtual_call(component, "hashCode", "()I", linker)?));
            if index > 0 {
                code.push(W::I32Add);
            }
        }
    }
    if equal {
        code.push(W::I32Const(1));
    }
    Ok(())
}

pub(super) fn text<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (name, descriptor, uri_class) = COMPONENTS[1];
    let uri = virtual_call(REQUEST, name, descriptor, linker)?;
    let to_string = virtual_call(uri_class, "toString", "()Ljava/lang/String;", linker)?;
    let (name, descriptor, _) = COMPONENTS[0];
    let method = virtual_call(REQUEST, name, descriptor, linker)?;
    code.extend([
        W::LocalGet(0),
        W::Call(uri),
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word("", linker)),
        W::Else,
        W::LocalGet(1),
        W::Call(to_string),
        W::End,
        W::Call(word(" ", linker)),
        W::LocalGet(0),
        W::Call(method),
        W::Call(linker.concatenate_strings(3)),
    ]);
    Ok(vec![PAYLOAD])
}
