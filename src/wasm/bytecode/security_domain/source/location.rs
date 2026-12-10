//! URL scope checks for CodeSource.implies.

use super::*;
use crate::wasm::bytecode::{concat, exceptions, http};

const LEFT: u32 = 2;
const RIGHT: u32 = 3;
const PORT: u32 = 4;
const OFFSET: u32 = 5;
const READ: u32 = 6;
const LEFT_PART: u32 = 7;
const SIZE: u32 = 8;
const RIGHT_PART: u32 = 9;
const STRING: &str = "()Ljava/lang/String;";
const TEXT_TEST: &str = "(Ljava/lang/String;)Z";
const OBJECT_TEST: &str = "(Ljava/lang/Object;)Z";
const URL: Builtin = Builtin::Url;
const INET: Builtin = Builtin::Http(http::Class::InetAddress);

pub(super) fn reject_if_false(code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
}

fn accept_if_true(code: &mut Vec<W<'static>>) {
    code.extend([W::If(BlockType::Empty), W::I32Const(1), W::Return, W::End]);
}

fn get_pair<R: Read + Seek>(
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let getter = virtual_call(URL, name, STRING, linker)?;
    code.extend([
        W::LocalGet(LEFT),
        W::Call(getter),
        W::LocalSet(LEFT_PART),
        W::LocalGet(RIGHT),
        W::Call(getter),
        W::LocalSet(RIGHT_PART),
    ]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let equal_url = virtual_call(URL, "equals", OBJECT_TEST, linker)?;
    let equal_text = virtual_call(Builtin::String, "equals", OBJECT_TEST, linker)?;
    let equal_folded = virtual_call(Builtin::String, "equalsIgnoreCase", TEXT_TEST, linker)?;
    field(class, LOCATION, 0, code);
    code.extend([W::LocalTee(LEFT), W::RefIsNull]);
    accept_if_true(code);
    field(class, LOCATION, 1, code);
    code.extend([W::LocalTee(RIGHT), W::RefIsNull, W::I32Eqz]);
    reject_if_false(code);
    code.extend([W::LocalGet(LEFT), W::LocalGet(RIGHT), W::Call(equal_url)]);
    accept_if_true(code);

    get_pair("getProtocol", linker, code)?;
    code.extend([
        W::LocalGet(LEFT_PART),
        W::LocalGet(RIGHT_PART),
        W::Call(equal_folded),
    ]);
    reject_if_false(code);
    port(linker, code)?;
    get_pair("getFile", linker, code)?;
    file(equal_text, linker, code)?;
    reject_if_false(code);

    get_pair("getRef", linker, code)?;
    code.extend([
        W::LocalGet(LEFT_PART),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(LEFT_PART),
        W::LocalGet(RIGHT_PART),
        W::Call(equal_text),
    ]);
    reject_if_false(code);
    code.push(W::End);
    get_pair("getHost", linker, code)?;
    host(class, equal_folded, linker, code)?;
    Ok(vec![PAYLOAD])
}

fn port<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let declared = virtual_call(URL, "getPort", "()I", linker)?;
    let default = virtual_call(URL, "getDefaultPort", "()I", linker)?;
    code.extend([
        W::LocalGet(LEFT),
        W::Call(declared),
        W::LocalTee(PORT),
        W::I32Const(-1),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(PORT),
        W::LocalGet(RIGHT),
        W::Call(declared),
        W::LocalTee(PORT),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(RIGHT),
        W::Call(default),
        W::Else,
        W::LocalGet(PORT),
        W::End,
        W::I32Eq,
    ]);
    reject_if_false(code);
    code.push(W::End);
    Ok(())
}

fn file<R: Read + Seek>(
    equal: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = Builtin::String;
    let ends = virtual_call(string, "endsWith", TEXT_TEST, linker)?;
    let starts = virtual_call(string, "startsWith", TEXT_TEST, linker)?;
    let len = virtual_call(string, "length", "()I", linker)?;
    let last_slash = virtual_call(string, "lastIndexOf", "(I)I", linker)?;
    let prefix = virtual_call(string, "substring", "(II)Ljava/lang/String;", linker)?;
    let append = virtual_call(
        string,
        "concat",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    let recursive = concat::word("/-", linker);
    let children = concat::word("/*", linker);
    let slash = concat::word("/", linker);
    code.extend([
        W::LocalGet(LEFT_PART),
        W::Call(len),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(SIZE),
        W::LocalGet(LEFT_PART),
        W::Call(recursive),
        W::Call(ends),
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(RIGHT_PART),
        W::LocalGet(LEFT_PART),
        W::I32Const(0),
        W::LocalGet(SIZE),
        W::Call(prefix),
        W::Call(starts),
        W::Else,
        W::LocalGet(LEFT_PART),
        W::Call(children),
        W::Call(ends),
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(RIGHT_PART),
        W::I32Const(i32::from(b'/')),
        W::Call(last_slash),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(OFFSET),
        W::LocalGet(SIZE),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(RIGHT_PART),
        W::I32Const(0),
        W::LocalGet(OFFSET),
        W::Call(prefix),
        W::LocalGet(LEFT_PART),
        W::I32Const(0),
        W::LocalGet(SIZE),
        W::Call(prefix),
        W::Call(equal),
        W::Else,
        W::I32Const(0),
        W::End,
        W::Else,
        W::LocalGet(RIGHT_PART),
        W::LocalGet(LEFT_PART),
        W::Call(equal),
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(RIGHT_PART),
        W::LocalGet(LEFT_PART),
        W::Call(slash),
        W::Call(append),
        W::Call(equal),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}

fn host<R: Read + Seek>(
    caller: u32,
    equal_folded: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([W::LocalGet(LEFT_PART), W::RefIsNull]);
    accept_if_true(code);
    code.extend([W::LocalGet(RIGHT_PART), W::RefIsNull, W::I32Eqz]);
    reject_if_false(code);
    let string = Builtin::String;
    let empty = virtual_call(string, "isEmpty", "()Z", linker)?;
    let local = concat::word("localhost", linker);
    for part in [LEFT_PART, RIGHT_PART] {
        code.extend([
            W::LocalGet(part),
            W::Call(empty),
            W::If(BlockType::Empty),
            W::Call(local),
            W::LocalSet(part),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(LEFT_PART),
        W::LocalGet(RIGHT_PART),
        W::Call(equal_folded),
    ]);
    accept_if_true(code);
    let any = concat::word("*", linker);
    code.extend([W::LocalGet(LEFT_PART), W::Call(any), W::Call(equal_folded)]);
    accept_if_true(code);
    let starts = virtual_call(string, "startsWith", TEXT_TEST, linker)?;
    let len = virtual_call(string, "length", "()I", linker)?;
    let region = virtual_call(string, "regionMatches", "(ZILjava/lang/String;II)Z", linker)?;
    code.extend([
        W::LocalGet(LEFT_PART),
        W::Call(concat::word("*.", linker)),
        W::Call(starts),
        W::If(BlockType::Empty),
        W::LocalGet(LEFT_PART),
        W::Call(len),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(SIZE),
        W::LocalGet(RIGHT_PART),
        W::I32Const(1),
        W::LocalGet(RIGHT_PART),
        W::Call(len),
        W::LocalGet(SIZE),
        W::I32Sub,
        W::LocalGet(LEFT_PART),
        W::I32Const(1),
        W::LocalGet(SIZE),
        W::Call(region),
        W::Return,
        W::End,
        W::LocalGet(RIGHT_PART),
        W::Call(any),
        W::Call(starts),
        W::I32Eqz,
    ]);
    reject_if_false(code);
    shared_address(caller, linker, code)
}

fn shared_address<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[Ljava/net/InetAddress;")?;
    let resolve = static_call(
        caller,
        INET,
        "getAllByName",
        "(Ljava/lang/String;)[Ljava/net/InetAddress;",
        linker,
    )?;
    let compare = virtual_call(INET, "equals", OBJECT_TEST, linker)?;
    let unknown = linker
        .classes
        .load_builtin(Builtin::Crypto(crypto::Class::UnknownHostException));
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    for part in [LEFT_PART, RIGHT_PART] {
        code.extend([W::LocalGet(part), W::Call(resolve), W::LocalSet(part)]);
    }
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(LEFT),
        W::RefTestNonNull(HeapType::Concrete(unknown)),
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(LEFT),
        W::Throw(exceptions::TAG),
        W::End,
        W::I32Const(0),
        W::LocalSet(OFFSET),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(OFFSET),
        W::LocalGet(LEFT_PART),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::I32Const(0),
        W::LocalSet(READ),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(READ),
        W::LocalGet(RIGHT_PART),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(LEFT_PART),
        cast(array),
        W::LocalGet(OFFSET),
        W::ArrayGet(array),
        W::LocalGet(RIGHT_PART),
        cast(array),
        W::LocalGet(READ),
        W::ArrayGet(array),
        W::Call(compare),
    ]);
    accept_if_true(code);
    code.extend([
        W::LocalGet(READ),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(READ),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(OFFSET),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(OFFSET),
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(0),
    ]);
    Ok(())
}
