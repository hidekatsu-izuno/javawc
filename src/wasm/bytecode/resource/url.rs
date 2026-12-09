use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::archive_runtime::{Import, web},
};

use super::super::{
    Body, Signature, Value, concat,
    documents::{field, virtual_call},
    exceptions::{self, Builtin, PAYLOAD, TAG},
    link::{Linker, NULL_REF},
};
use super::{ENTRY_JRT, Table, web_stream, web_text};

impl Table {
    pub fn url_by_address<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
    ) -> Result<(Signature, Body)> {
        const ADDRESS: u32 = 0;
        const LOW: u32 = 1;
        const HIGH: u32 = 2;
        const MID: u32 = 3;
        const SLOT: u32 = 4;
        const ENTRY: u32 = 5;
        const ORDER: u32 = 6;

        let mut code = Vec::new();
        self.entries.init(self.ints, &mut code);
        code.extend([
            W::I32Const(self.url_count),
            W::LocalSet(HIGH),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(LOW),
            W::LocalGet(HIGH),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(LOW),
            W::LocalGet(HIGH),
            W::I32Add,
            W::I32Const(1),
            W::I32ShrU,
            W::LocalTee(MID),
            W::I32Const(self.url_index),
            W::I32Add,
            W::LocalSet(SLOT),
        ]);
        self.int(self.entries, SLOT, 0, &mut code);
        code.extend([W::LocalSet(ENTRY), W::LocalGet(ADDRESS)]);
        self.url_address(ENTRY, true, &mut code);
        let compare = virtual_call(
            Builtin::String,
            "compareTo",
            "(Ljava/lang/String;)I",
            linker,
        )?;
        code.extend([
            W::Call(compare),
            W::LocalTee(ORDER),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(ENTRY),
        ]);
        indexed_url(linker, &mut code);
        code.extend([
            W::Return,
            W::End,
            W::LocalGet(ORDER),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
            W::LocalGet(MID),
            W::LocalSet(HIGH),
            W::Else,
            W::LocalGet(MID),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(LOW),
            W::End,
            W::Br(0),
            W::End,
            W::End,
            W::RefNull(NULL_REF),
            W::End,
        ]);
        Ok((
            Signature {
                params: vec![Value::Ref(self.string)],
                result: Some(Value::Ref(linker.classes.load_builtin(Builtin::Url))),
            },
            Body::new([ValType::I32; 6], code),
        ))
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum UrlMethod {
    OpenStream,
    OpenConnection,
    Connect,
    GetUrl,
    ContentType,
    ContentLength(bool),
    FullAddress,
    EntryPath,
    ToUri,
    Protocol,
    EmptyString,
    AbsentString,
    AbsentPort,
    Equals,
    HashCode,
}

impl UrlMethod {
    const OPERATIONS: &[(&str, &str, Self)] = &[
        ("openStream", "()Ljava/io/InputStream;", Self::OpenStream),
        (
            "openConnection",
            "()Ljava/net/URLConnection;",
            Self::OpenConnection,
        ),
        ("toExternalForm", "()Ljava/lang/String;", Self::FullAddress),
        ("toString", "()Ljava/lang/String;", Self::FullAddress),
        ("getFile", "()Ljava/lang/String;", Self::EntryPath),
        ("getPath", "()Ljava/lang/String;", Self::EntryPath),
        ("toURI", "()Ljava/net/URI;", Self::ToUri),
        ("getProtocol", "()Ljava/lang/String;", Self::Protocol),
        ("getHost", "()Ljava/lang/String;", Self::EmptyString),
        ("getAuthority", "()Ljava/lang/String;", Self::AbsentString),
        ("getQuery", "()Ljava/lang/String;", Self::AbsentString),
        ("getRef", "()Ljava/lang/String;", Self::AbsentString),
        ("getUserInfo", "()Ljava/lang/String;", Self::AbsentString),
        ("getPort", "()I", Self::AbsentPort),
        ("getDefaultPort", "()I", Self::AbsentPort),
        ("sameFile", "(Ljava/net/URL;)Z", Self::Equals),
        ("equals", "(Ljava/lang/Object;)Z", Self::Equals),
        ("hashCode", "()I", Self::HashCode),
    ];

    const CONNECTION: &[(&str, &str, Self)] = &[
        ("connect", "()V", Self::Connect),
        ("getURL", "()Ljava/net/URL;", Self::GetUrl),
        (
            "getInputStream",
            "()Ljava/io/InputStream;",
            Self::OpenStream,
        ),
        ("getContentType", "()Ljava/lang/String;", Self::ContentType),
        ("getContentLength", "()I", Self::ContentLength(false)),
        ("getContentLengthLong", "()J", Self::ContentLength(true)),
    ];

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::OPERATIONS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::OPERATIONS
            .iter()
            .find(|&&(method, signature, _)| (method, signature) == (name, descriptor))
            .map(|&(_, _, operation)| operation)
    }

    pub fn connection(name: &str, descriptor: &str) -> Option<Self> {
        Self::CONNECTION
            .iter()
            .find(|&&(method, signature, _)| (method, signature) == (name, descriptor))
            .map(|&(_, _, operation)| operation)
    }

    pub fn connection_signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::CONNECTION
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let connection = linker.classes.builtin(class) != Some(Builtin::Url);
        let url = linker.classes.load_builtin(Builtin::Url);
        let cast = W::RefCastNonNull(HeapType::Concrete(url));
        let entry = W::StructGet {
            struct_type_index: url,
            field_index: 0,
        };
        if !connection {
            match self {
                Self::FullAddress | Self::EntryPath | Self::Protocol => {
                    let slot = match self {
                        Self::FullAddress => 1,
                        Self::Protocol => 2,
                        _ => 3,
                    };
                    field(url, slot, 0, &mut code);
                    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                    field(url, slot, 0, &mut code);
                    code.extend([W::Return, W::End]);
                }
                Self::OpenStream | Self::OpenConnection => {
                    field(url, 1, 0, &mut code);
                    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                    let detail = concat::word("Code source URL has no stream handler", linker);
                    code.extend(exceptions::new_throwable(
                        linker.exception(Builtin::IOException),
                        W::RefNull(NULL_REF),
                        W::Call(detail),
                        true,
                    ));
                    code.extend([W::Throw(TAG), W::End]);
                }
                _ => {}
            }
        }
        let mut locals = Vec::new();
        match self {
            Self::OpenStream
            | Self::FullAddress
            | Self::EntryPath
            | Self::ContentLength(_)
            | Self::ContentType => {
                code.push(W::LocalGet(0));
                if connection {
                    code.extend(connection_url(class));
                }
                code.extend([cast, entry, W::LocalSet(1)]);
                locals.push(ValType::I32);
                let table = linker.resource_table()?;
                if linker.web_payload.is_some() {
                    code.extend([
                        W::LocalGet(1),
                        W::I32Const(0),
                        W::I32LtS,
                        W::If(BlockType::Empty),
                    ]);
                    match self {
                        Self::OpenStream => web_stream(1, 2, 3, true, linker, &mut code),
                        Self::ContentType => {
                            web_text(W::LocalGet(1), web::MIME_TYPE, None, 2, linker, &mut code)?
                        }
                        Self::ContentLength(wide) => {
                            code.extend([
                                W::LocalGet(1),
                                W::Call(linker.import(Import::ServletResourceRange)),
                                W::LocalSet(2),
                                W::I32Const(0),
                                W::I32LtS,
                                W::If(BlockType::Result(ValType::I32)),
                                W::I32Const(-1),
                                W::Else,
                                W::LocalGet(2),
                                W::End,
                            ]);
                            if wide {
                                code.push(W::I64ExtendI32S);
                            }
                        }
                        _ => web_text(
                            W::LocalGet(1),
                            if matches!(self, Self::FullAddress) {
                                web::ADDRESS
                            } else {
                                web::ENTRY_PATH
                            },
                            None,
                            2,
                            linker,
                            &mut code,
                        )?,
                    }
                    code.extend([W::Return, W::End]);
                }
                match self {
                    Self::OpenStream => {
                        locals.extend([ValType::I32; 2]);
                        table.open_stream(1, 2, &mut code);
                    }
                    Self::ContentLength(wide) => {
                        locals.push(ValType::I32);
                        table.entries.init(table.ints, &mut code);
                        table.int(table.entries, 1, 1, &mut code);
                        if wide {
                            code.push(W::I64ExtendI32S);
                        }
                    }
                    Self::ContentType => {
                        locals.push(PAYLOAD);
                        code.push(W::RefNull(NULL_REF));
                    }
                    _ => {
                        locals.push(PAYLOAD);
                        table.url_address(1, matches!(self, Self::FullAddress), &mut code);
                    }
                }
            }
            Self::ToUri => {
                let uri = Builtin::Http(super::super::http::Class::Uri);
                let target = linker.builtin_instance(uri);
                let constructor = linker
                    .construct(
                        class,
                        &MethodRef {
                            class: uri.name().into(),
                            name: "<init>".into(),
                            descriptor: "(Ljava/lang/String;)V".into(),
                        },
                        target,
                        target,
                    )?
                    .expect("URI constructor");
                let external = virtual_call(
                    Builtin::Url,
                    "toExternalForm",
                    "()Ljava/lang/String;",
                    linker,
                )?;
                code.extend([
                    W::StructNewDefault(target),
                    W::LocalTee(1),
                    W::LocalGet(0),
                    W::Call(external),
                    W::Call(constructor),
                    W::LocalGet(1),
                    W::RefCastNonNull(HeapType::Concrete(target)),
                    W::LocalGet(0),
                    W::StructSet {
                        struct_type_index: target,
                        field_index: 1,
                    },
                    W::LocalGet(1),
                ]);
                locals.push(PAYLOAD);
            }
            Self::OpenConnection => code.extend([
                W::LocalGet(0),
                W::StructNew(linker.builtin_instance(Builtin::ArchiveUrlConnection)),
            ]),
            Self::Connect => {}
            Self::GetUrl => {
                code.push(W::LocalGet(0));
                code.extend(connection_url(class));
            }
            Self::Protocol => {
                let table = linker.resource_table()?;
                locals.push(ValType::I32);
                field(url, 0, 0, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::I32Const(0),
                    W::I32GeS,
                    W::If(BlockType::Empty),
                ]);
                table.entries.init(table.ints, &mut code);
                table.int(table.entries, 1, ENTRY_JRT, &mut code);
                code.extend([
                    W::If(BlockType::Empty),
                    W::Call(concat::word("jrt", linker)),
                    W::Return,
                    W::End,
                    W::End,
                    W::Call(concat::word("jar", linker)),
                ]);
            }
            Self::EmptyString => code.push(W::Call(linker.string_literal(&[]).1)),
            Self::AbsentString => code.push(W::RefNull(NULL_REF)),
            Self::AbsentPort => code.push(W::I32Const(-1)),
            Self::HashCode => {
                field(url, 1, 0, &mut code);
                code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                let hash = virtual_call(Builtin::String, "hashCode", "()I", linker)?;
                field(url, 2, 0, &mut code);
                code.push(W::Call(hash));
                field(url, 3, 0, &mut code);
                code.extend([
                    W::Call(hash),
                    W::I32Add,
                    W::I32Const(1),
                    W::I32Sub,
                    W::Return,
                    W::End,
                ]);
                code.extend([W::LocalGet(0), cast, entry]);
            }
            Self::Equals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                field(url, 1, 0, &mut code);
                code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                let equals =
                    virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
                field(url, 1, 0, &mut code);
                field(url, 1, 1, &mut code);
                code.extend([W::Call(equals), W::Return, W::End]);
                field(url, 1, 1, &mut code);
                code.extend([
                    W::RefIsNull,
                    W::LocalGet(0),
                    cast.clone(),
                    entry.clone(),
                    W::LocalGet(1),
                    cast,
                    entry,
                    W::I32Eq,
                    W::I32And,
                ]);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(in crate::wasm::bytecode) fn indexed_url<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let url = linker.builtin_instance(Builtin::Url);
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(url),
    ]);
}

pub(in crate::wasm::bytecode) fn location_url<R: Read + Seek>(
    address: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let (protocol, path) = address.split_once(':').expect("code source protocol");
    let url = linker.builtin_instance(Builtin::Url);
    code.push(W::I32Const(-1));
    for text in [address, protocol, path] {
        let (_, literal) = linker.string_literal(&text.encode_utf16().collect::<Vec<_>>());
        code.push(W::Call(literal));
    }
    code.push(W::StructNew(url));
}

fn connection_url(class: u32) -> [W<'static>; 2] {
    [
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::StructGet {
            struct_type_index: class,
            field_index: 0,
        },
    ]
}
