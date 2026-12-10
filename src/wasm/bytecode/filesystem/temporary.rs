//! Classic File temporary creation and the corresponding default directory cache.

use super::{Layout, cast};
use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{
            Import,
            filesystem::{path_io, temporary as abi},
        },
        bytecode::{
            concat,
            documents::nonnull,
            exceptions::{self, Builtin, PAYLOAD},
            link::{Linker, NULL_REF},
            standard,
        },
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

pub(super) fn create<R: Read + Seek>(
    explicit: bool,
    layout: &Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let release = linker.classes.target_release();
    let temporary = 2 + u32::from(explicit);
    let name = temporary + 1;
    let status = temporary + 2;
    if release >= 17 {
        code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
        let message = if release == 17 {
            "Cannot invoke \"String.length()\" because \"<parameter1>\" is null"
        } else {
            "Cannot invoke \"String.length()\" because \"prefix\" is null"
        };
        throw_message(Builtin::NullPointerException, message, linker, code);
        code.push(W::End);
    } else {
        nonnull(0, linker, code);
    }
    code.extend(standard::text(0, layout.string, layout.chars));
    code.extend([
        W::ArrayLen,
        W::I32Const(3),
        W::I32LtU,
        W::If(BlockType::Empty),
    ]);
    if release == 8 {
        throw_message(
            Builtin::IllegalArgumentException,
            "Prefix string too short",
            linker,
            code,
        );
    } else {
        let exception = linker.exception(Builtin::IllegalArgumentException);
        code.extend([
            W::Call(concat::word("Prefix string \"", linker)),
            W::LocalGet(0),
            W::Call(concat::word(
                "\" too short: length must be at least 3",
                linker,
            )),
        ]);
        code.extend([W::Call(linker.concatenate_strings(3)), W::LocalSet(name)]);
        exceptions::throw_new_with_message(exception, W::LocalGet(name), code);
    }
    code.push(W::End);

    directory(temporary, layout.string, layout.chars, true, linker, code)?;
    code.extend(standard::text(0, layout.string, layout.chars));
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word(".tmp", linker)),
        W::Else,
        W::LocalGet(1),
        W::End,
    ]);
    code.extend(standard::backing(layout.string, layout.chars));
    if explicit {
        code.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
    }
    code.push(W::LocalGet(temporary));
    if explicit {
        code.push(W::Else);
        code.extend(layout.units(2));
        code.push(W::End);
    }
    code.extend([
        cast(layout.chars),
        W::I32Const(i32::from(release)),
        W::Call(linker.import(Import::FileTemporaryCreate)),
        W::LocalSet(name),
        W::LocalTee(status),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(name),
        cast(layout.chars),
        W::StructNew(layout.string),
        W::RefNull(NULL_REF),
        W::StructNew(layout.class),
        W::Return,
        W::End,
        W::LocalGet(status),
        W::I32Const(abi::CLASSIC_INVALID_NAME),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Call(concat::word("Unable to create temporary file, ", linker)),
        W::LocalGet(name),
        cast(layout.chars),
        W::StructNew(layout.string),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(name),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IOException),
        W::LocalGet(name),
        code,
    );
    code.push(W::End);
    for (expected, message) in [
        (path_io::NAME_TOO_LONG, "File name too long"),
        (path_io::MISSING, "No such file or directory"),
        (path_io::NOT_DIRECTORY_COMPONENT, "Not a directory"),
        (path_io::DENIED, "Permission denied"),
        (path_io::READ_ONLY, "Read-only file system"),
    ] {
        code.extend([
            W::LocalGet(status),
            W::I32Const(expected),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        throw_message(Builtin::IOException, message, linker, code);
        code.push(W::End);
    }
    throw_message(
        Builtin::IOException,
        "Unable to create temporary file",
        linker,
        code,
    );
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

pub(super) fn directory<R: Read + Seek>(
    local: u32,
    string: u32,
    chars: u32,
    classic: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let legacy = linker.classes.target_release() <= if classic { 17 } else { 11 };
    let (cached, install) = if classic {
        (abi::CLASSIC_CACHED, abi::CLASSIC_INSTALL)
    } else {
        (abi::LEGACY_CACHED, abi::LEGACY_INSTALL)
    };
    let import = linker.import(Import::NioTemporaryDirectory);
    code.extend([
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::I32Const(if legacy { cached } else { abi::STARTUP }),
        W::Call(import),
        W::LocalSet(local),
    ]);
    if legacy {
        let property = linker.call(
            0,
            &MethodRef {
                class: Builtin::System.name().into(),
                name: "getProperty".into(),
                descriptor: "(Ljava/lang/String;)Ljava/lang/String;".into(),
            },
            false,
        )?;
        code.extend([
            W::LocalGet(local),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Call(concat::word(abi::PROPERTY, linker)),
            W::Call(property),
            W::LocalSet(local),
        ]);
        nonnull(local, linker, code);
        code.push(W::LocalGet(local));
        code.extend(standard::backing(string, chars));
        code.extend([
            W::I32Const(install),
            W::Call(import),
            W::LocalSet(local),
            W::End,
        ]);
    }
    Ok(())
}

fn throw_message<R: Read + Seek>(
    kind: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let exception = linker.exception(kind);
    let text = concat::word(message, linker);
    exceptions::throw_new_with_message(exception, W::Call(text), code);
}
