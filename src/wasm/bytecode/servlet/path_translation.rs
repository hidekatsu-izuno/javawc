//! Translate the path info of the currently dispatched request.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::bytecode::{
    exceptions::PAYLOAD,
    link::{Linker, NULL_REF},
};

use super::{CONTEXT, Class, GET_STRING, QUERY_STRING, emit::virtual_method};

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CONTEXT_LOCAL: u32 = 1;
    const PATH_LOCAL: u32 = 2;

    let context = virtual_method(class, Class::Request, "getServletContext", CONTEXT, linker)?;
    let path_info = virtual_method(class, Class::HttpRequest, "getPathInfo", GET_STRING, linker)?;
    let real_path = virtual_method(class, Class::Context, "getRealPath", QUERY_STRING, linker)?;

    for (method, local) in [(context, CONTEXT_LOCAL), (path_info, PATH_LOCAL)] {
        code.extend([
            W::LocalGet(0),
            W::Call(method),
            W::LocalTee(local),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(CONTEXT_LOCAL),
        W::LocalGet(PATH_LOCAL),
        W::Call(real_path),
    ]);
    Ok(vec![PAYLOAD; 2])
}
