//! Java authenticator callbacks for HTTP server authentication.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        Body, Signature, Value,
        classes::OBJECT,
        concat, crypto, enums,
        exceptions::{self, Builtin, PAYLOAD, TAG},
        link::{Linker, NULL_REF},
        monitor,
    },
};

use super::{
    Class::{self, Authenticator, PasswordAuthentication, RequestorType, Uri},
    emit::{assign, cast, get, nonnull},
    upload::virtual_call,
};

pub(in crate::wasm::bytecode) const TYPES: &[&str] = &["PROXY", "SERVER"];
pub(in crate::wasm::bytecode) const CACHE: u32 = 8;
const PASSWORD: &str = "()Ljava/net/PasswordAuthentication;";
pub(in crate::wasm::bytecode) const AUTHENTICATE: &str = "(Ljava/lang/String;Ljava/net/InetAddress;ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/net/URL;Ljava/net/Authenticator$RequestorType;)Ljava/net/PasswordAuthentication;";
const STRING: &str = "()Ljava/lang/String;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Constructor,
    Default(bool),
    Request(Request),
    Authenticate,
    Password,
    Context(u32),
    PasswordConstructor,
    Value(u32),
    TypeValues,
    TypeValueOf,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Request {
    Site,
    Host,
    Url,
    Explicit,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Authenticator, "<init>", "()V") => Self::Constructor,
        (Authenticator, "setDefault", "(Ljava/net/Authenticator;)V") => Self::Default(true),
        (Authenticator, "getDefault", "()Ljava/net/Authenticator;") => Self::Default(false),
        (Authenticator, "requestPasswordAuthentication", "(Ljava/net/InetAddress;ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/net/PasswordAuthentication;") => Self::Request(Request::Site),
        (Authenticator, "requestPasswordAuthentication", "(Ljava/lang/String;Ljava/net/InetAddress;ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/net/PasswordAuthentication;") => Self::Request(Request::Host),
        (Authenticator, "requestPasswordAuthentication", AUTHENTICATE) => Self::Request(Request::Url),
        (Authenticator, "requestPasswordAuthentication", "(Ljava/net/Authenticator;Ljava/lang/String;Ljava/net/InetAddress;ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/net/URL;Ljava/net/Authenticator$RequestorType;)Ljava/net/PasswordAuthentication;") => Self::Request(Request::Explicit),
        (Authenticator, "requestPasswordAuthenticationInstance", AUTHENTICATE) => Self::Authenticate,
        (Authenticator, "getPasswordAuthentication", PASSWORD) => Self::Password,
        (Authenticator, "getRequestingHost", STRING) => Self::Context(0),
        (Authenticator, "getRequestingSite", "()Ljava/net/InetAddress;") => Self::Context(1),
        (Authenticator, "getRequestingPort", "()I") => Self::Context(2),
        (Authenticator, "getRequestingProtocol", STRING) => Self::Context(3),
        (Authenticator, "getRequestingPrompt", STRING) => Self::Context(4),
        (Authenticator, "getRequestingScheme", STRING) => Self::Context(5),
        (Authenticator, "getRequestingURL", "()Ljava/net/URL;") => Self::Context(6),
        (Authenticator, "getRequestorType", "()Ljava/net/Authenticator$RequestorType;") => Self::Context(7),
        (PasswordAuthentication, "<init>", "(Ljava/lang/String;[C)V") => Self::PasswordConstructor,
        (PasswordAuthentication, "getUserName", STRING) => Self::Value(0),
        (PasswordAuthentication, "getPassword", "()[C") => Self::Value(1),
        (RequestorType, "values", "()[Ljava/net/Authenticator$RequestorType;") => Self::TypeValues,
        (RequestorType, "valueOf", "(Ljava/lang/String;)Ljava/net/Authenticator$RequestorType;") => Self::TypeValueOf,
    }

    pub(super) fn is_static(self) -> bool {
        matches!(
            self,
            Self::TypeValues | Self::TypeValueOf | Self::Default(_) | Self::Request(_)
        )
    }

    pub(super) fn since(self) -> u16 {
        if matches!(
            self,
            Self::Authenticate | Self::Default(false) | Self::Request(Request::Explicit)
        ) {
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
            Self::Constructor => {}
            Self::Default(set) => {
                let default = linker.authenticator_default();
                if set {
                    linker.publish_shared_object(0, code);
                    code.extend([
                        W::LocalGet(0),
                        W::RefCastNullable(HeapType::Concrete(class)),
                        W::GlobalSet(default),
                    ]);
                } else {
                    code.push(W::GlobalGet(default));
                }
            }
            Self::Request(request) => return request.emit(class, linker, code),
            Self::Authenticate => {
                return invoke(class, 0, (1..9).map(W::LocalGet), 9, linker, code);
            }
            Self::Password => code.push(W::RefNull(NULL_REF)),
            Self::Context(field) | Self::Value(field) => {
                // An authenticator override can run in a separate image that
                // never constructs the URL supplied by the requesting image.
                if matches!(self, Self::Context(6)) {
                    linker.builtin_instance(Builtin::Url);
                }
                code.extend(get(class, field, 0));
            }
            Self::PasswordConstructor => {
                nonnull(2, linker, code);
                let chars = linker.classes.load("[C")?;
                crypto::clone_array(chars, 2, 3, 4, false, code);
                assign(class, 0, W::LocalGet(1), code);
                assign(class, 1, W::LocalGet(3), code);
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
            Self::TypeValues => enums::values(Builtin::Http(RequestorType), linker, code)?,
            Self::TypeValueOf => enums::value_of(Builtin::Http(RequestorType), linker, code),
        }
        Ok(Vec::new())
    }
}

impl Request {
    fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let receiver = match self {
            Self::Site => 5,
            Self::Host => 6,
            Self::Url => 8,
            Self::Explicit => 9,
        };
        let default = linker.authenticator_default();
        if matches!(self, Self::Explicit) {
            code.extend([
                W::LocalGet(0),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::GlobalGet(default),
                W::Else,
                W::LocalGet(0),
                W::End,
            ]);
        } else {
            code.push(W::GlobalGet(default));
        }
        code.extend([
            W::LocalTee(receiver),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
        if matches!(self, Self::Explicit) {
            let target = virtual_call(
                linker,
                Authenticator.name(),
                "requestPasswordAuthenticationInstance",
                AUTHENTICATE,
                false,
            )?;
            code.push(W::LocalGet(receiver));
            code.extend((1..9).map(W::LocalGet));
            code.push(W::Call(target));
            return Ok(vec![PAYLOAD]);
        }
        let host = !matches!(self, Self::Site);
        let url = matches!(self, Self::Url);
        let fields = [
            if host {
                W::LocalGet(0)
            } else {
                W::RefNull(NULL_REF)
            },
            W::LocalGet(u32::from(host)),
            W::LocalGet(u32::from(host) + 1),
            W::LocalGet(u32::from(host) + 2),
            W::LocalGet(u32::from(host) + 3),
            W::LocalGet(u32::from(host) + 4),
            if url {
                W::LocalGet(6)
            } else {
                W::RefNull(NULL_REF)
            },
            if url {
                W::LocalGet(7)
            } else {
                let server = linker.object_constant(Builtin::Http(RequestorType), "SERVER");
                code.push(W::Call(linker.initialize(server.owner)));
                W::GlobalGet(server.index)
            },
        ];
        let mut locals = vec![PAYLOAD];
        locals.extend(invoke(class, receiver, fields, receiver + 1, linker, code)?);
        Ok(locals)
    }
}

fn invoke<R: Read + Seek>(
    class: u32,
    receiver: u32,
    fields: impl IntoIterator<Item = W<'static>>,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let password = linker
        .virtual_call(
            class,
            &MethodRef {
                class: Authenticator.name().into(),
                name: "getPasswordAuthentication".into(),
                descriptor: PASSWORD.into(),
            },
            false,
        )?
        .0;
    let enter = linker.monitor(monitor::Operation::Enter);
    let exit = linker.monitor(monitor::Operation::Exit);
    let result = scratch + 1;
    code.extend([
        W::LocalGet(receiver),
        W::Call(enter),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    for (index, value) in fields.into_iter().enumerate() {
        code.extend([
            W::LocalGet(receiver),
            cast(class),
            value,
            W::StructSet {
                struct_type_index: class,
                field_index: index as u32,
            },
        ]);
    }
    code.extend([
        W::LocalGet(receiver),
        W::Call(password),
        W::LocalSet(result),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(scratch),
        W::LocalGet(receiver),
        W::Call(exit),
        W::LocalGet(scratch),
        W::Throw(TAG),
        W::End,
        W::LocalGet(receiver),
        W::Call(exit),
        W::LocalGet(result),
    ]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn callback<R: Read + Seek>(
    proxy: bool,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let uri_local = if proxy { 5 } else { 4 };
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
    let requestor = linker.object_constant(
        Builtin::Http(RequestorType),
        if proxy { "PROXY" } else { "SERVER" },
    );
    let mut code = vec![
        W::LocalGet(1),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(uri_local),
    ];
    if !proxy {
        code.extend([W::LocalGet(3), W::If(BlockType::Empty)]);
        let exception = linker.exception(Builtin::IOException);
        exceptions::throw_new_with_message(exception, W::LocalGet(uri_local), &mut code);
        code.push(W::End);
    }
    let wrap = linker.classes.target_release() >= 25;
    if wrap {
        exceptions::open_catch(&mut code);
    }
    code.extend([
        W::LocalGet(uri_local),
        W::Call(uri),
        W::LocalSet(uri_local),
        W::LocalGet(0),
    ]);
    let get = |name, desc, code: &mut Vec<_>, linker: &mut Linker<R>| -> Result<()> {
        code.extend([
            W::LocalGet(uri_local),
            W::Call(virtual_call(linker, Uri.name(), name, desc, false)?),
        ]);
        Ok(())
    };
    if proxy {
        code.extend([
            W::LocalGet(3),
            cast(chars),
            W::StructNew(string),
            W::RefNull(NULL_REF),
            W::LocalGet(4),
            W::Call(concat::word("http", linker)),
        ]);
    } else {
        get("getHost", STRING, &mut code, linker)?;
        code.push(W::RefNull(NULL_REF));
        get("getPort", "()I", &mut code, linker)?;
        get("getScheme", STRING, &mut code, linker)?;
    }
    code.extend([
        W::LocalGet(2),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(2),
        cast(chars),
        W::StructNew(string),
        W::End,
        W::Call(concat::word("basic", linker)),
    ]);
    let url = linker.builtin_instance(Builtin::Url);
    code.push(W::I32Const(-1));
    let uri_type = linker.classes.load_builtin(Builtin::Http(Uri));
    code.extend(super::emit::get(uri_type, 0, uri_local));
    get("getScheme", STRING, &mut code, linker)?;
    get("getRawPath", STRING, &mut code, linker)?;
    code.extend([W::RefNull(NULL_REF), W::StructNew(url)]);
    code.extend([
        W::Call(linker.initialize(requestor.owner)),
        W::GlobalGet(requestor.index),
        W::Call(virtual_call(
            linker,
            Authenticator.name(),
            "requestPasswordAuthenticationInstance",
            AUTHENTICATE,
            false,
        )?),
    ]);
    if wrap {
        code.push(W::Return);
        super::cookies::response_filter_failure(uri_local, linker, &mut code)?;
    }
    code.push(W::End);
    let mut params = vec![Value::Ref(OBJECT); if proxy { 4 } else { 3 }];
    params.push(Value::Int);
    Ok((
        Signature {
            params,
            result: Some(Value::Ref(OBJECT)),
        },
        Body::new([PAYLOAD], code),
    ))
}
