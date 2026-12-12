//! The process-wide Java selector and the selector captured by each HttpClient.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{Import, http_proxy},
        bytecode::{
            crypto,
            exceptions::{self, Builtin, PAYLOAD},
            link::{Linker, NULL_REF},
        },
    },
};

use super::{
    Class::{DefaultProxySelector, Proxy, ProxySelector, ProxyType},
    direct_proxy, get, illegal, instance, singleton,
};

pub(super) const GET: &str = "()Ljava/net/ProxySelector;";

pub(super) fn state<R: Read + Seek>(set: bool, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let (selector, initialized) = linker.proxy_default();
    if set {
        linker.publish_shared_object(0, code);
        let base = linker.classes.load_builtin(Builtin::Http(ProxySelector));
        code.extend([
            W::LocalGet(0),
            W::RefCastNullable(HeapType::Concrete(base)),
            W::GlobalSet(selector),
            W::I32Const(1),
            W::GlobalSet(initialized),
        ]);
    } else {
        code.extend([
            W::GlobalGet(initialized),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::StructNewDefault(instance(DefaultProxySelector, linker)),
            W::GlobalSet(selector),
            W::I32Const(1),
            W::GlobalSet(initialized),
            W::End,
            W::GlobalGet(selector),
        ]);
    }
}

pub(in crate::wasm::bytecode::http) fn effective_selector<R: Read + Seek>(
    class: u32,
    default_client: bool,
    builder_field: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let get_default = linker.call(
        class,
        &MethodRef {
            class: ProxySelector.name().into(),
            name: "getDefault".into(),
            descriptor: GET.into(),
        },
        false,
    )?;
    if !default_client {
        code.extend(get(class, builder_field, 0));
        code.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
    }
    code.push(W::Call(get_default));
    if !default_client {
        code.push(W::Else);
        code.extend(get(class, builder_field, 0));
        code.push(W::End);
    }
    Ok(())
}

pub(super) fn select<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const KIND: u32 = 2;
    const PORT: u32 = 3;
    const HOST: u32 = 4;
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    illegal("URI can't be null.", linker, code);
    code.push(W::End);
    super::super::uri::read_text(1, linker, code)?;
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::HttpDefaultProxy)),
        W::LocalSet(HOST),
        W::LocalSet(PORT),
        W::LocalTee(KIND),
        W::I32Const(http_proxy::ARGUMENT_ERROR),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(HOST),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::LocalSet(HOST),
    ]);
    let exception = linker.exception(Builtin::IllegalArgumentException);
    exceptions::throw_new_with_message(exception, W::LocalGet(HOST), code);
    code.extend([
        W::End,
        W::LocalGet(KIND),
        W::I32Const(http_proxy::DIRECT),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    direct_proxy(linker, code);
    let http = linker.object_constant(Builtin::Http(ProxyType), "HTTP");
    let socks = linker.object_constant(Builtin::Http(ProxyType), "SOCKS");
    let address = linker.builtin_instance(Builtin::Crypto(crypto::Class::InetSocketAddress));
    code.extend([
        W::Else,
        W::Call(linker.initialize(http.owner)),
        W::GlobalGet(socks.index),
        W::GlobalGet(http.index),
        W::LocalGet(KIND),
        W::I32Const(http_proxy::SOCKS),
        W::I32Eq,
        W::TypedSelect(PAYLOAD),
        W::LocalGet(HOST),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::LocalGet(PORT),
        W::RefNull(NULL_REF),
        W::StructNew(address),
        W::StructNew(instance(Proxy, linker)),
        W::End,
        W::Call(singleton(class, linker)?),
    ]);
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD])
}
