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

// A resolved endpoint compares only the address bytes and port. Comparing
// unresolved names must never cause a lookup, even for a numeric host.
pub(super) fn equals<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let names = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        linker,
    )?;
    let addresses = virtual_call(INET, "equals", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    field(class, PORT, 0, code);
    field(class, PORT, 1, code);
    code.extend([
        W::I32Ne,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    field(class, INET_ADDRESS, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Result(ValType::I32))]);
    field(class, INET_ADDRESS, 1, code);
    code.extend([W::RefIsNull, W::If(BlockType::Result(ValType::I32))]);
    field(class, HOST, 0, code);
    field(class, HOST, 1, code);
    code.extend([W::Call(names), W::Else, W::I32Const(0), W::End, W::Else]);
    field(class, INET_ADDRESS, 0, code);
    field(class, INET_ADDRESS, 1, code);
    code.extend([W::Call(addresses), W::End]);
    Ok(())
}

pub(super) fn hash<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, INET_ADDRESS, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Result(ValType::I32))]);
    field(class, HOST, 0, code);
    // Earlier releases use the default locale, observable for Turkish I.
    let descriptor = if linker.classes.target_release() >= 21 {
        let root = linker.object_constant(
            Builtin::Collections(crate::wasm::bytecode::collections::Class::Locale),
            "ROOT",
        );
        code.extend([
            W::Call(linker.initialize(root.owner)),
            W::GlobalGet(root.index),
        ]);
        "(Ljava/util/Locale;)Ljava/lang/String;"
    } else {
        STRING
    };
    code.extend([
        W::Call(virtual_call(
            Builtin::String,
            "toLowerCase",
            descriptor,
            linker,
        )?),
        W::Call(virtual_call(Builtin::String, "hashCode", "()I", linker)?),
        W::Else,
    ]);
    field(class, INET_ADDRESS, 0, code);
    code.extend([
        W::Call(virtual_call(INET, "hashCode", "()I", linker)?),
        W::End,
    ]);
    field(class, PORT, 0, code);
    code.push(W::I32Add);
    Ok(())
}

pub(super) fn text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let integer = static_call(
        class,
        Builtin::Wrapper(crate::wasm::bytecode::boxing::Primitive::Int),
        "toString",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let render = virtual_call(INET, "toString", STRING, linker)?;
    let modern = linker.classes.target_release() >= 17;
    field(class, INET_ADDRESS, 0, code);
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(class, HOST, 0, code);
    if modern {
        code.extend([
            W::Call(word("/<unresolved>", linker)),
            W::Call(linker.concatenate_strings(2)),
        ]);
    }
    code.extend([W::Else, W::LocalGet(1), W::Call(render)]);
    if modern {
        // Preserve the cached hostname and scope suffix in Inet6Address.toString().
        let ipv6 = linker
            .classes
            .load_builtin(Builtin::Http(http::Class::Inet6Address));
        let slash = virtual_call(Builtin::String, "lastIndexOf", "(I)I", linker)?;
        let prefix = virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            linker,
        )?;
        let suffix = virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            linker,
        )?;
        code.extend([
            W::LocalSet(2),
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(ipv6)),
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(2),
            W::I32Const(47),
            W::Call(slash),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(3),
            W::LocalGet(2),
            W::I32Const(0),
            W::LocalGet(3),
            W::Call(prefix),
            W::Call(word("[", linker)),
            W::LocalGet(2),
            W::LocalGet(3),
            W::Call(suffix),
            W::Call(word("]", linker)),
            W::Call(linker.concatenate_strings(4)),
            W::Else,
            W::LocalGet(2),
            W::End,
        ]);
    }
    code.extend([W::End, W::Call(word(":", linker))]);
    field(class, PORT, 0, code);
    code.extend([W::Call(integer), W::Call(linker.concatenate_strings(3))]);
    Ok(if modern {
        vec![PAYLOAD, PAYLOAD, ValType::I32]
    } else {
        vec![PAYLOAD]
    })
}
