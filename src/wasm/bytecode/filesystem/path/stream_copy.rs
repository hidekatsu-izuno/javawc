//! Streaming copies through the path's file system provider.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{PUBLIC, STATIC, VARARGS},
    wasm::bytecode::{
        Body, concat,
        documents::{nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD, TAG, io},
        link::Linker,
    },
};

use super::{Class, cast, contents::Cleanup, input};

const FILES: Builtin = Builtin::NioPath(Class::Files);
pub(super) const TO_PATH: &str =
    "(Ljava/io/InputStream;Ljava/nio/file/Path;[Ljava/nio/file/CopyOption;)J";
const FROM_PATH: &str = "(Ljava/nio/file/Path;Ljava/io/OutputStream;)J";
pub(super) const OPEN_OPTIONS: &str = "[Ljava/nio/file/OpenOption;";
pub(super) const OPEN_INPUT: &str =
    "(Ljava/nio/file/Path;[Ljava/nio/file/OpenOption;)Ljava/io/InputStream;";
const OPEN_OUTPUT: &str = "(Ljava/nio/file/Path;[Ljava/nio/file/OpenOption;)Ljava/io/OutputStream;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    ToPath,
    FromPath,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Files, "copy", TO_PATH) => Self::ToPath,
        (Class::Files, "copy", FROM_PATH) => Self::FromPath,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | STATIC
            | if matches!(self, Self::ToPath) {
                VARARGS
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let (owned, source, sink, class) = match self {
            Self::ToPath => (3, 0, 3, Builtin::OutputStream),
            Self::FromPath => (2, 2, 1, Builtin::InputStream),
        };
        let (failure, suppressed, total) = (owned + 1, owned + 2, owned + 3);
        let cleanup = Cleanup::new(owned, failure, suppressed, class, linker)?;
        let mut locals = vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I64];
        match self {
            Self::ToPath => {
                nonnull(0, linker, &mut code);
                locals.extend(open_output(owned, failure, linker, &mut code)?);
            }
            Self::FromPath => {
                nonnull(1, linker, &mut code);
                let options = linker.classes.load(OPEN_OPTIONS)?;
                let open = input::call(FILES, "newInputStream", OPEN_INPUT, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(0),
                    W::ArrayNewDefault(options),
                    W::Call(open),
                    W::LocalSet(owned),
                ]);
            }
        }

        Cleanup::begin(&mut code);
        if linker.classes.target_release() == 8 {
            let buffer = owned + locals.len() as u32;
            legacy_transfer(source, sink, total, buffer, linker, &mut code)?;
            locals.extend([PAYLOAD, ValType::I32]);
        } else {
            let transfer = virtual_call(
                Builtin::InputStream,
                "transferTo",
                "(Ljava/io/OutputStream;)J",
                linker,
            )?;
            code.extend([
                W::LocalGet(source),
                W::LocalGet(sink),
                W::Call(transfer),
                W::LocalSet(total),
            ]);
        }
        cleanup.end(&mut code);
        code.extend([W::LocalGet(total), W::End]);
        Ok(Body::new(locals, code))
    }
}

fn open_output<R: Read + Seek>(
    owned: u32,
    failure: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TARGET: u32 = 1;
    const OPTIONS: u32 = 2;
    const OPTION: u32 = 7;
    const INDEX: u32 = 8;
    const REPLACE: u32 = 9;
    const DELETE_DENIED: u32 = 10;
    let mut locals = vec![PAYLOAD, ValType::I32, ValType::I32];
    copy_options(OPTIONS, OPTION, INDEX, REPLACE, linker, code)?;

    let delete = input::call(FILES, "deleteIfExists", "(Ljava/nio/file/Path;)Z", linker)?;
    let legacy_security = linker.classes.target_release() < 24;
    if legacy_security {
        locals.push(PAYLOAD);
    }
    code.extend([W::LocalGet(REPLACE), W::If(BlockType::Empty)]);
    if legacy_security {
        code.push(W::Block(BlockType::Empty));
        exceptions::open_catch(code);
    }
    code.extend([W::LocalGet(TARGET), W::Call(delete), W::Drop]);
    if legacy_security {
        let security = linker.classes.load_builtin(Builtin::SecurityException);
        code.push(W::Br(2));
        exceptions::close_catch(code);
        code.extend([
            W::LocalTee(DELETE_DENIED),
            W::RefTestNonNull(HeapType::Concrete(security)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(DELETE_DENIED),
            W::Throw(TAG),
            W::End,
            W::End,
        ]);
    }
    code.push(W::End);

    let open = input::call(FILES, "newOutputStream", OPEN_OUTPUT, linker)?;
    let array = linker.classes.load(OPEN_OPTIONS)?;
    if legacy_security {
        code.push(W::Block(BlockType::Empty));
        exceptions::open_catch(code);
    }
    code.push(W::LocalGet(TARGET));
    for name in ["CREATE_NEW", "WRITE"] {
        let option = linker.object_constant(Builtin::NioPath(Class::StandardOpenOption), name);
        code.extend([
            W::Call(linker.initialize(option.owner)),
            W::GlobalGet(option.index),
        ]);
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 2,
        },
        W::Call(open),
        W::LocalSet(owned),
    ]);
    if legacy_security {
        let exists = linker
            .classes
            .load_builtin(Builtin::IoException(io::Class::AlreadyExists));
        code.push(W::Br(2));
        exceptions::close_catch(code);
        code.extend([
            W::LocalTee(failure),
            W::RefTestNonNull(HeapType::Concrete(exists)),
            W::LocalGet(DELETE_DENIED),
            W::RefIsNull,
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(DELETE_DENIED),
            W::Throw(TAG),
            W::End,
            W::LocalGet(failure),
            W::Throw(TAG),
            W::End,
        ]);
    }
    Ok(locals)
}

fn copy_options<R: Read + Seek>(
    options: u32,
    option: u32,
    index: u32,
    replace: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[Ljava/nio/file/CopyOption;")?;
    let replace_existing = linker.object_constant(
        Builtin::NioPath(Class::StandardCopyOption),
        "REPLACE_EXISTING",
    );
    if linker.classes.target_release() >= 17 {
        code.extend([W::LocalGet(options), W::RefIsNull, W::If(BlockType::Empty)]);
        let message = concat::word(
            "Cannot read the array length because \"<local4>\" is null",
            linker,
        );
        exceptions::throw_new_with_message(
            linker.exception(Builtin::NullPointerException),
            W::Call(message),
            code,
        );
        code.push(W::End);
    } else {
        nonnull(options, linker, code);
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(options),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(options),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalTee(option),
        W::Call(linker.initialize(replace_existing.owner)),
        W::GlobalGet(replace_existing.index),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::LocalSet(replace),
        W::Else,
        W::LocalGet(option),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    let message = concat::word("options contains 'null'", linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(message),
        code,
    );
    code.push(W::End);
    concat::object_string(option, linker, code)?;
    code.extend([
        W::Call(concat::word(" not supported", linker)),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(option),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::UnsupportedOperationException),
        W::LocalGet(option),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn legacy_transfer<R: Read + Seek>(
    source: u32,
    sink: u32,
    total: u32,
    buffer: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let count = buffer + 1;
    let bytes = linker.classes.load("[B")?;
    let read = virtual_call(Builtin::InputStream, "read", "([B)I", linker)?;
    let write = virtual_call(Builtin::OutputStream, "write", "([BII)V", linker)?;
    code.extend([
        W::I32Const(8192),
        W::ArrayNewDefault(bytes),
        W::LocalSet(buffer),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(source),
        W::LocalGet(buffer),
        W::Call(read),
        W::LocalTee(count),
        W::I32Const(0),
        W::I32LeS,
        W::BrIf(1),
        W::LocalGet(sink),
        W::LocalGet(buffer),
        W::I32Const(0),
        W::LocalGet(count),
        W::Call(write),
        W::LocalGet(total),
        W::LocalGet(count),
        W::I64ExtendI32U,
        W::I64Add,
        W::LocalSet(total),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    if owner != Class::Files.name() {
        return None;
    }
    Method::operation(Class::Files, name, descriptor).map(|_| &["java/io/IOException"][..])
}
