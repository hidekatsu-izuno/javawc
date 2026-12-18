//! File URI construction follows the File callbacks and the URI quoting rules.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;
use crate::wasm::archive_runtime::{Import, filesystem::text};
use crate::wasm::bytecode::{
    concat,
    documents::{nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD, TAG},
    http::Class::{Uri, UriSyntax},
    link::{Linker, NULL_REF},
    standard,
};

use super::{BOOLEAN, FILE, Layout, PATH, STRING, cast};

pub(super) fn to_file<R: Read + Seek>(
    layout: &Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const URI: u32 = 1;
    const DECODED: u32 = 2;
    let uri = Builtin::Http(Uri);
    let illegal = linker.exception(Builtin::IllegalArgumentException);
    let null = linker.exception(Builtin::NullPointerException);
    let null_detail = match linker.classes.target_release() {
        17 => Some("Cannot invoke \"java.net.URI.isAbsolute()\" because \"<parameter1>\" is null"),
        21.. => Some("Cannot invoke \"java.net.URI.isAbsolute()\" because \"uri\" is null"),
        _ => None,
    };
    code.extend([W::LocalGet(URI), W::RefIsNull, W::If(BlockType::Empty)]);
    if let Some(detail) = null_detail {
        exceptions::throw_new_with_message(null, W::Call(concat::word(detail, linker)), code);
    } else {
        code.extend(exceptions::throw_new(null));
    }
    code.push(W::End);

    for (method, invert, detail) in [
        ("isAbsolute", true, "URI is not absolute"),
        ("isOpaque", false, "URI is not hierarchical"),
    ] {
        code.extend([
            W::LocalGet(URI),
            W::Call(virtual_call(uri, method, BOOLEAN, linker)?),
        ]);
        if invert {
            code.push(W::I32Eqz);
        }
        reject_if(illegal, detail, linker, code);
    }
    code.extend([
        W::Call(concat::word("file", linker)),
        W::LocalGet(URI),
        W::Call(virtual_call(uri, "getScheme", STRING, linker)?),
        W::Call(virtual_call(
            Builtin::String,
            "equalsIgnoreCase",
            "(Ljava/lang/String;)Z",
            linker,
        )?),
        W::I32Eqz,
    ]);
    reject_if(illegal, "URI scheme is not \"file\"", linker, code);
    for (method, detail) in [
        ("getRawAuthority", "URI has an authority component"),
        ("getRawFragment", "URI has a fragment component"),
        ("getRawQuery", "URI has a query component"),
    ] {
        code.extend([
            W::LocalGet(URI),
            W::Call(virtual_call(uri, method, STRING, linker)?),
            W::RefIsNull,
            W::I32Eqz,
        ]);
        reject_if(illegal, detail, linker, code);
    }
    code.extend([
        W::LocalGet(URI),
        W::Call(virtual_call(uri, "getPath", STRING, linker)?),
        W::LocalTee(DECODED),
        W::Call(virtual_call(Builtin::String, "isEmpty", BOOLEAN, linker)?),
    ]);
    reject_if(illegal, "URI path component is empty", linker, code);
    code.extend([W::LocalGet(0), cast(layout.class)]);
    code.extend(standard::text(DECODED, layout.string, layout.chars));
    code.extend([
        W::RefNull(HeapType::Concrete(layout.chars)),
        W::I32Const(text::NORMALIZE),
        W::Call(linker.import(Import::FilePathText)),
        cast(layout.chars),
        W::StructNew(layout.string),
        W::StructSet {
            struct_type_index: layout.class,
            field_index: PATH,
        },
    ]);
    Ok(vec![PAYLOAD])
}

fn reject_if<R: Read + Seek>(
    illegal: u32,
    detail: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(illegal, W::Call(concat::word(detail, linker)), code);
    code.push(W::End);
}

pub(super) fn from_file<R: Read + Seek>(
    layout: &Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ABSOLUTE_FILE: u32 = 1;
    const ABSOLUTE_PATH: u32 = 2;
    const DIRECTORY: u32 = 3;
    const RESULT: u32 = 4;
    let absolute = virtual_call(Builtin::File, "getAbsoluteFile", FILE, linker)?;
    let path = virtual_call(Builtin::File, "getPath", STRING, linker)?;
    let directory = virtual_call(Builtin::File, "isDirectory", BOOLEAN, linker)?;
    let uri = linker.builtin_instance(Builtin::Http(Uri));
    let constructor = linker
        .construct(
            layout.class,
            &MethodRef {
                class: "java/net/URI".into(),
                name: "<init>".into(),
                descriptor:
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V"
                        .into(),
            },
            uri,
            uri,
        )?
        .context("missing URI host constructor")?;
    let syntax = linker.catch_type(Some(Builtin::Http(UriSyntax).name()))?;
    let error = linker.exception(Builtin::Error);
    let to_string = linker.object_to_string()?;

    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(0),
        W::Call(absolute),
        W::LocalTee(ABSOLUTE_FILE),
        W::Call(path),
        W::LocalSet(ABSOLUTE_PATH),
        W::LocalGet(ABSOLUTE_FILE),
        W::Call(directory),
        W::LocalSet(DIRECTORY),
    ]);
    nonnull(ABSOLUTE_PATH, linker, code);
    code.extend([
        W::StructNewDefault(uri),
        W::LocalTee(RESULT),
        W::Call(concat::word("file", linker)),
        W::RefNull(NULL_REF),
    ]);
    code.extend(standard::text(ABSOLUTE_PATH, layout.string, layout.chars));
    code.extend([
        W::RefNull(HeapType::Concrete(layout.chars)),
        W::I32Const(text::URI_DIRECTORY_PATH),
        W::I32Const(text::URI_PATH),
        W::LocalGet(DIRECTORY),
        W::Select,
        W::Call(linker.import(Import::FilePathText)),
        cast(layout.chars),
        W::StructNew(layout.string),
        W::RefNull(NULL_REF),
        W::Call(constructor),
        W::LocalGet(RESULT),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(ABSOLUTE_FILE),
        W::RefTestNonNull(HeapType::Concrete(syntax)),
        W::If(BlockType::Empty),
        W::LocalGet(ABSOLUTE_FILE),
        W::Call(to_string),
        W::LocalSet(ABSOLUTE_PATH),
    ]);
    code.extend(exceptions::new_throwable(
        error,
        W::LocalGet(ABSOLUTE_FILE),
        W::LocalGet(ABSOLUTE_PATH),
        true,
    ));
    code.extend([
        W::Throw(TAG),
        W::End,
        W::LocalGet(ABSOLUTE_FILE),
        W::Throw(TAG),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

/// File.toURL preserves the raw path, including spaces and URL delimiters.
pub(super) fn to_url<R: Read + Seek>(
    layout: &Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PATH_LOCAL: u32 = 1;
    const RESULT: u32 = 2;
    let malformed = linker.exception(Builtin::MalformedURLException);
    code.extend(layout.path(0));
    code.extend([
        W::I32Const(0),
        W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", linker)?),
        W::I32Const(0),
        W::I32GeS,
    ]);
    reject_if(malformed, "Invalid file path", linker, code);
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::File,
            "getAbsolutePath",
            STRING,
            linker,
        )?),
        W::LocalSet(PATH_LOCAL),
        W::LocalGet(0),
        W::Call(virtual_call(Builtin::File, "isDirectory", BOOLEAN, linker)?),
        W::LocalSet(3),
    ]);
    nonnull(PATH_LOCAL, linker, code);
    let slash = concat::word("/", linker);
    for (predicate, prefix) in [("startsWith", true), ("endsWith", false)] {
        code.extend([
            W::LocalGet(PATH_LOCAL),
            W::Call(slash),
            W::Call(virtual_call(
                Builtin::String,
                predicate,
                "(Ljava/lang/String;)Z",
                linker,
            )?),
            W::I32Eqz,
        ]);
        if !prefix {
            code.extend([W::LocalGet(3), W::I32And]);
        }
        code.push(W::If(BlockType::Empty));
        if prefix {
            code.extend([W::Call(slash), W::LocalGet(PATH_LOCAL)]);
        } else {
            code.extend([W::LocalGet(PATH_LOCAL), W::Call(slash)]);
        }
        code.extend([
            W::Call(linker.concatenate_strings(2)),
            W::LocalSet(PATH_LOCAL),
            W::End,
        ]);
    }
    let url = linker.builtin_instance(Builtin::Url);
    let constructor = linker
        .construct(
            layout.class,
            &MethodRef {
                class: "java/net/URL".into(),
                name: "<init>".into(),
                descriptor: "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V".into(),
            },
            url,
            url,
        )?
        .context("missing URL constructor")?;
    code.extend([
        W::StructNewDefault(url),
        W::LocalTee(RESULT),
        W::Call(concat::word("file", linker)),
        W::Call(concat::word("", linker)),
        W::LocalGet(PATH_LOCAL),
        W::Call(constructor),
        W::LocalGet(RESULT),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}
