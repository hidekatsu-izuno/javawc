//! Java HTTP proxy selectors and the request routing callback.

pub(super) mod default;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        Body, Signature, Value,
        classes::OBJECT,
        concat, crypto, enums,
        exceptions::{self, Builtin, PAYLOAD},
        instant::static_call,
        link::{Linker, NULL_REF},
    },
};

use super::{
    Class,
    Class::{
        ClientBuilder, DefaultProxySelector, FixedProxySelector, Proxy, ProxySelector, ProxyType,
        Uri,
    },
    emit::{assign, cast, get, instance, nonnull},
    upload::virtual_call,
};

pub(in crate::wasm::bytecode) const TYPES: &[&str] = &["DIRECT", "HTTP", "SOCKS"];
pub(super) const SELECT: &str = "(Ljava/net/URI;)Ljava/util/List;";
pub(super) const TYPE: &str = "()Ljava/net/Proxy$Type;";
pub(super) const ADDRESS: &str = "()Ljava/net/SocketAddress;";
const GET_DEFAULT: &str = default::GET;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    SelectorConstructor,
    ProxyConstructor,
    ProxyType,
    ProxyAddress,
    Equals,
    Hash,
    Text,
    TypeValues,
    TypeValueOf,
    FixedSelector,
    DefaultSelector(bool),
    Select,
    DefaultSelect,
    ConnectFailed { fixed: bool },
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ProxySelector | DefaultProxySelector, "<init>", "()V") => Self::SelectorConstructor,
        (Proxy, "<init>", "(Ljava/net/Proxy$Type;Ljava/net/SocketAddress;)V") => Self::ProxyConstructor,
        (Proxy, "type", TYPE) => Self::ProxyType,
        (Proxy, "address", ADDRESS) => Self::ProxyAddress,
        (Proxy, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (Proxy, "hashCode", "()I") => Self::Hash,
        (Proxy, "toString", "()Ljava/lang/String;") => Self::Text,
        (ProxyType, "values", "()[Ljava/net/Proxy$Type;") => Self::TypeValues,
        (ProxyType, "valueOf", "(Ljava/lang/String;)Ljava/net/Proxy$Type;") => Self::TypeValueOf,
        (ProxySelector, "of", "(Ljava/net/InetSocketAddress;)Ljava/net/ProxySelector;") => Self::FixedSelector,
        (ProxySelector, "getDefault", GET_DEFAULT) => Self::DefaultSelector(false),
        (ProxySelector, "setDefault", "(Ljava/net/ProxySelector;)V") => Self::DefaultSelector(true),
        (ProxySelector | FixedProxySelector, "select", SELECT) => Self::Select,
        (DefaultProxySelector, "select", SELECT) => Self::DefaultSelect,
        (ProxySelector | DefaultProxySelector, "connectFailed", "(Ljava/net/URI;Ljava/net/SocketAddress;Ljava/io/IOException;)V") => Self::ConnectFailed { fixed: false },
        (FixedProxySelector, "connectFailed", "(Ljava/net/URI;Ljava/net/SocketAddress;Ljava/io/IOException;)V") => Self::ConnectFailed { fixed: true },
    }

    pub(super) fn is_static(self) -> bool {
        matches!(
            self,
            Self::TypeValues | Self::TypeValueOf | Self::FixedSelector | Self::DefaultSelector(_)
        )
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::FixedSelector) {
            9
        } else {
            8
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::SelectorConstructor => {}
            Self::ProxyConstructor => {
                let direct = linker.object_constant(Builtin::Http(ProxyType), "DIRECT");
                let address = linker
                    .classes
                    .load_builtin(Builtin::Crypto(crypto::Class::InetSocketAddress));
                code.extend([
                    W::Call(linker.initialize(direct.owner)),
                    W::LocalGet(1),
                    W::GlobalGet(direct.index),
                    W::RefEq,
                    W::LocalGet(2),
                    W::RefTestNonNull(HeapType::Concrete(address)),
                    W::I32Eqz,
                    W::I32Or,
                    W::If(BlockType::Empty),
                ]);
                illegal("incompatible proxy type and address", linker, code);
                code.push(W::End);
                assign(class, 0, W::LocalGet(1), code);
                assign(class, 1, W::LocalGet(2), code);
            }
            Self::ProxyType => code.extend(get(class, 0, 0)),
            Self::ProxyAddress => code.extend(get(class, 1, 0)),
            Self::Equals | Self::Hash | Self::Text => {
                // Proxy subclasses can override type() and address().
                let kind = virtual_call(linker, Proxy.name(), "type", TYPE, false)?;
                let address = virtual_call(linker, Proxy.name(), "address", ADDRESS, false)?;
                match self {
                    Self::Equals => {
                        let equals = static_call(
                            class,
                            Builtin::Objects,
                            "equals",
                            "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                            linker,
                        )?;
                        code.extend([
                            W::LocalGet(1),
                            W::RefTestNonNull(HeapType::Concrete(class)),
                            W::I32Eqz,
                            W::If(BlockType::Empty),
                            W::I32Const(0),
                            W::Return,
                            W::End,
                            W::LocalGet(1),
                            W::Call(kind),
                            W::LocalGet(0),
                            W::Call(kind),
                            W::RefEq,
                            W::If(BlockType::Result(ValType::I32)),
                            W::LocalGet(0),
                            W::Call(address),
                            W::LocalGet(1),
                            W::Call(address),
                            W::Call(equals),
                            W::Else,
                            W::I32Const(0),
                            W::End,
                        ]);
                    }
                    Self::Hash => {
                        let hash =
                            virtual_call(linker, "java/lang/Object", "hashCode", "()I", false)?;
                        let nullable = static_call(
                            class,
                            Builtin::Objects,
                            "hashCode",
                            "(Ljava/lang/Object;)I",
                            linker,
                        )?;
                        code.extend([
                            W::LocalGet(0),
                            W::Call(kind),
                            W::Call(hash),
                            W::LocalGet(0),
                            W::Call(address),
                            W::Call(nullable),
                            W::I32Add,
                        ]);
                    }
                    Self::Text => {
                        let direct = linker.object_constant(Builtin::Http(ProxyType), "DIRECT");
                        let text = static_call(
                            class,
                            Builtin::String,
                            "valueOf",
                            "(Ljava/lang/Object;)Ljava/lang/String;",
                            linker,
                        )?;
                        code.extend([
                            W::LocalGet(0),
                            W::Call(kind),
                            W::Call(linker.initialize(direct.owner)),
                            W::GlobalGet(direct.index),
                            W::RefEq,
                            W::If(BlockType::Result(PAYLOAD)),
                            W::Call(concat::word("DIRECT", linker)),
                            W::Else,
                            W::LocalGet(0),
                            W::Call(kind),
                            W::Call(text),
                            W::Call(concat::word(" @ ", linker)),
                            W::LocalGet(0),
                            W::Call(address),
                            W::Call(text),
                            W::Call(linker.concatenate_strings(3)),
                            W::End,
                        ]);
                    }
                    _ => unreachable!(),
                }
            }
            Self::TypeValues => enums::values(Builtin::Http(ProxyType), linker, code)?,
            Self::TypeValueOf => enums::value_of(Builtin::Http(ProxyType), linker, code),
            Self::FixedSelector => {
                code.extend([
                    W::LocalGet(0),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                direct_proxy(linker, code);
                let http = linker.object_constant(Builtin::Http(ProxyType), "HTTP");
                code.extend([
                    W::Else,
                    W::Call(linker.initialize(http.owner)),
                    W::GlobalGet(http.index),
                    W::LocalGet(0),
                    W::StructNew(instance(Proxy, linker)),
                    W::End,
                ]);
                fixed_selector(class, linker, code)?;
            }
            Self::DefaultSelector(set) => default::state(set, linker, code),
            Self::DefaultSelect => return default::select(class, linker, code),
            Self::Select => {
                return select_fixed(class, linker, code);
            }
            Self::ConnectFailed { fixed } if !fixed || linker.classes.target_release() >= 22 => {
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::I32Or,
                    W::LocalGet(3),
                    W::RefIsNull,
                    W::I32Or,
                    W::If(BlockType::Empty),
                ]);
                illegal("Arguments can't be null.", linker, code);
                code.push(W::End);
            }
            Self::ConnectFailed { .. } => {}
        }
        Ok(Vec::new())
    }
}

fn select_fixed<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    select_argument(1, "URI can't be null", linker, code);
    let scheme = virtual_call(
        linker,
        Uri.name(),
        "getScheme",
        "()Ljava/lang/String;",
        false,
    )?;
    code.extend([W::LocalGet(1), W::Call(scheme), W::LocalSet(2)]);
    select_argument(2, "protocol can't be null", linker, code);
    let equals = virtual_call(
        linker,
        "java/lang/String",
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        false,
    )?;
    for scheme in ["http", "https"] {
        code.extend([
            W::LocalGet(2),
            W::Call(concat::word(scheme, linker)),
            W::Call(equals),
        ]);
    }
    code.extend([W::I32Or, W::If(BlockType::Result(PAYLOAD))]);
    code.extend(get(class, 0, 0));
    code.push(W::Else);
    direct_proxy(linker, code);
    code.extend([W::Call(singleton(class, linker)?), W::End]);
    Ok(vec![PAYLOAD])
}

fn select_argument<R: Read + Seek>(
    local: u32,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if linker.classes.target_release() < 22 {
        nonnull(local, linker, code);
        return;
    }
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    illegal(message, linker, code);
    code.push(W::End);
}

fn illegal<R: Read + Seek>(message: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let exception = linker.exception(Builtin::IllegalArgumentException);
    exceptions::throw_new_with_message(exception, W::Call(concat::word(message, linker)), code);
}

fn singleton<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    linker.call(
        class,
        &MethodRef {
            class: "java/util/Collections".into(),
            name: "singletonList".into(),
            descriptor: "(Ljava/lang/Object;)Ljava/util/List;".into(),
        },
        false,
    )
}

fn direct_proxy<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let proxy = linker.object_constant(Builtin::Http(Proxy), "NO_PROXY");
    code.extend([
        W::Call(linker.initialize(proxy.owner)),
        W::GlobalGet(proxy.index),
    ]);
}

fn fixed_selector<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::Call(singleton(class, linker)?),
        W::StructNew(instance(FixedProxySelector, linker)),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn constant<R: Read + Seek>(
    class: Class,
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    match class {
        Proxy => {
            let kind = linker.object_constant(Builtin::Http(ProxyType), "DIRECT");
            code.extend([
                W::Call(linker.initialize(kind.owner)),
                W::GlobalGet(kind.index),
                W::RefNull(NULL_REF),
                W::StructNew(instance(Proxy, linker)),
            ]);
        }
        ClientBuilder => {
            direct_proxy(linker, code);
            fixed_selector(owner, linker, code)?;
        }
        _ => unreachable!("proxy constant"),
    }
    Ok(())
}

pub(super) fn callback<R: Read + Seek>(linker: &mut Linker<R>) -> Result<(Signature, Body)> {
    const SELECTED: u32 = 2;
    const PROXY: u32 = 3;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let uri = linker.call(
        0,
        &MethodRef {
            class: Uri.name().into(),
            name: "create".into(),
            descriptor: "(Ljava/lang/String;)Ljava/net/URI;".into(),
        },
        false,
    )?;
    let select = virtual_call(linker, ProxySelector.name(), "select", SELECT, false)?;
    let empty = virtual_call(linker, "java/util/List", "isEmpty", "()Z", true)?;
    let first = virtual_call(
        linker,
        "java/util/List",
        "get",
        "(I)Ljava/lang/Object;",
        true,
    )?;
    let kind = virtual_call(linker, Proxy.name(), "type", TYPE, false)?;
    let address = virtual_call(linker, Proxy.name(), "address", ADDRESS, false)?;
    let proxy = instance(Proxy, linker);
    let inet = linker
        .classes
        .load_builtin(Builtin::Crypto(crypto::Class::InetSocketAddress));
    let http = linker.object_constant(Builtin::Http(ProxyType), "HTTP");
    let mut code = vec![
        W::LocalGet(0),
        W::LocalGet(1),
        cast(chars),
        W::StructNew(string),
        W::Call(uri),
        W::Call(select),
        W::LocalSet(SELECTED),
    ];
    nonnull(SELECTED, linker, &mut code);
    code.extend([
        W::LocalGet(SELECTED),
        W::Call(empty),
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(SELECTED),
        W::I32Const(0),
        W::Call(first),
    ]);
    linker.checked_cast(proxy, PROXY, &mut code);
    code.push(W::LocalSet(PROXY));
    nonnull(PROXY, linker, &mut code);
    code.extend([
        W::LocalGet(PROXY),
        W::Call(kind),
        W::Call(linker.initialize(http.owner)),
        W::GlobalGet(http.index),
        W::RefEq,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(PROXY),
        W::Call(address),
    ]);
    linker.checked_cast(inet, SELECTED, &mut code);
    code.extend([W::Else, W::RefNull(NULL_REF), W::End, W::End]);
    Ok((
        Signature {
            params: vec![Value::Ref(OBJECT); 2],
            result: Some(Value::Ref(OBJECT)),
        },
        Body::new([PAYLOAD; 2], code),
    ))
}
