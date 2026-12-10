//! InetSocketAddress values and checked unresolved construction.

use super::*;
use crate::wasm::bytecode::{
    concat::word,
    exceptions::{self, TAG, throw_new_with_message},
    http,
    instant::static_call,
    link::NULL_REF,
    standard::string_ranges::throw_index_message,
};

const HOST: u32 = 0;
const PORT: u32 = 1;
pub(super) const INET_ADDRESS: u32 = 2;
const INET: Builtin = Builtin::Http(http::Class::InetAddress);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Source {
    Wildcard,
    Host,
    Inet,
}

pub(super) fn construct<R: Read + Seek>(
    source: Source,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let port = if matches!(source, Source::Wildcard) {
        1
    } else {
        2
    };
    check_port(port, linker, code)?;
    let value = port + 1;
    let locals = match source {
        Source::Wildcard => {
            any_local(class, linker, code)?;
            code.push(W::LocalSet(value));
            vec![PAYLOAD]
        }
        Source::Host => {
            check_host(1, linker, code);
            set_field(class, HOST, [W::LocalGet(1)], code);
            let resolve = static_call(
                class,
                INET,
                "getByName",
                "(Ljava/lang/String;)Ljava/net/InetAddress;",
                linker,
            )?;
            let unknown = linker
                .classes
                .load_builtin(Builtin::Crypto(UnknownHostException));
            code.push(W::Block(BlockType::Empty));
            exceptions::open_catch(code);
            code.extend([
                W::LocalGet(1),
                W::Call(resolve),
                W::LocalSet(value),
                W::Br(2),
            ]);
            exceptions::close_catch(code);
            code.extend([
                W::LocalTee(value + 1),
                W::RefTestNonNull(HeapType::Concrete(unknown)),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(value + 1),
                W::Throw(TAG),
                W::End,
                W::End,
            ]);
            vec![PAYLOAD, PAYLOAD]
        }
        Source::Inet => {
            let numeric = virtual_call(INET, "getHostAddress", STRING, linker)?;
            code.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
            ]);
            any_local(class, linker, code)?;
            code.extend([W::Else, W::LocalGet(1), W::End, W::LocalSet(value)]);
            code.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            set_field(class, HOST, [W::LocalGet(1), W::Call(numeric)], code);
            code.push(W::End);
            vec![PAYLOAD]
        }
    };
    set_field(class, PORT, [W::LocalGet(port)], code);
    set_field(class, INET_ADDRESS, [W::LocalGet(value)], code);
    Ok(locals)
}

pub(super) fn unresolved<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    check_port(1, linker, code)?;
    check_host(0, linker, code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefNull(NULL_REF),
        W::StructNew(instance(InetSocketAddress, linker)),
    ]);
    Ok(())
}

pub(super) fn host<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let inet = linker.classes.load_builtin(INET);
    let numeric = virtual_call(INET, "getHostAddress", STRING, linker)?;
    field(class, INET_ADDRESS, 0, code);
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(class, HOST, 0, code);
    code.push(W::Else);
    field(
        inet,
        crate::wasm::archive_runtime::http_layout::INET_ADDRESS_NAME,
        1,
        code,
    );
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(1),
        W::Call(numeric),
        W::Else,
        W::LocalGet(2),
        W::End,
        W::End,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn any_local<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let bytes = linker.classes.load("[B")?;
    let method = static_call(
        class,
        INET,
        "getByAddress",
        "([B)Ljava/net/InetAddress;",
        linker,
    )?;
    code.extend([W::I32Const(4), W::ArrayNewDefault(bytes), W::Call(method)]);
    Ok(())
}

fn check_host<R: Read + Seek>(host: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(host), W::RefIsNull, W::If(BlockType::Empty)]);
    throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(word("hostname can't be null", linker)),
        code,
    );
    code.push(W::End);
}

pub(super) fn check_port<R: Read + Seek>(
    port: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(port),
        W::I32Const(65535),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    throw_index_message(
        Builtin::IllegalArgumentException,
        [string, chars],
        &[("port out of range:", port)],
        linker,
        code,
    );
    code.push(W::End);
    Ok(())
}
