//! Default HttpServlet GET and HEAD preconditions.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::bytecode::{
    concat,
    exceptions::{self, Builtin, PAYLOAD, TAG},
    link::Linker,
};

use super::{Class, emit::virtual_method};

pub(super) const GET_LAST_MODIFIED: &str = "(Ljakarta/servlet/http/HttpServletRequest;)J";
pub(super) const LOCALS: [ValType; 3] = [ValType::I64, ValType::I64, PAYLOAD];

const REQUEST: u32 = 1;
const RESPONSE: u32 = 2;
const LAST_MODIFIED: u32 = 4;
const MODIFIED_SINCE: u32 = 5;
const FAILURE: u32 = 6;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    head: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let last_modified = virtual_method(
        class,
        Class::Http,
        "getLastModified",
        GET_LAST_MODIFIED,
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(REQUEST),
        W::Call(last_modified),
        W::LocalSet(LAST_MODIFIED),
    ]);
    if !head {
        code.extend([
            W::LocalGet(LAST_MODIFIED),
            W::I64Const(-1),
            W::I64Ne,
            W::If(BlockType::Empty),
        ]);
        modified_since(class, linker, code)?;
        let status = virtual_method(class, Class::HttpResponse, "setStatus", "(I)V", linker)?;
        code.extend([
            W::LocalGet(MODIFIED_SINCE),
            W::LocalGet(LAST_MODIFIED),
            W::I64Const(1000),
            W::I64DivS,
            W::I64Const(1000),
            W::I64Mul,
            W::I64GeS,
            W::If(BlockType::Empty),
            W::LocalGet(RESPONSE),
            W::I32Const(304),
            W::Call(status),
            W::Return,
            W::End,
        ]);
    }
    maybe_set_last_modified(class, linker, code)?;
    if !head {
        code.push(W::End);
    }
    Ok(())
}

fn modified_since<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let header = virtual_method(
        class,
        Class::HttpRequest,
        "getDateHeader",
        "(Ljava/lang/String;)J",
        linker,
    )?;
    let name = concat::word("If-Modified-Since", linker);
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(REQUEST),
        W::Call(name),
        W::Call(header),
        W::LocalSet(MODIFIED_SINCE),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    let invalid = linker.exception(Builtin::IllegalArgumentException);
    code.extend([
        W::LocalTee(FAILURE),
        W::RefTestNonNull(HeapType::Concrete(invalid)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(TAG),
        W::End,
        W::I64Const(-1),
        W::LocalSet(MODIFIED_SINCE),
        W::End,
    ]);
    Ok(())
}

fn maybe_set_last_modified<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let contains = virtual_method(
        class,
        Class::HttpResponse,
        "containsHeader",
        "(Ljava/lang/String;)Z",
        linker,
    )?;
    let set = virtual_method(
        class,
        Class::HttpResponse,
        "setDateHeader",
        "(Ljava/lang/String;J)V",
        linker,
    )?;
    let name = concat::word("Last-Modified", linker);
    code.extend([
        W::LocalGet(RESPONSE),
        W::Call(name),
        W::Call(contains),
        W::I32Eqz,
        W::LocalGet(LAST_MODIFIED),
        W::I64Const(0),
        W::I64GeS,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(RESPONSE),
        W::Call(name),
        W::LocalGet(LAST_MODIFIED),
        W::Call(set),
        W::End,
    ]);
    Ok(())
}
