//! Multipart configuration elements and request-time virtual getters.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::Import,
        bytecode::{
            exceptions::{self, Builtin, PAYLOAD},
            link::Linker,
        },
    },
};

use super::super::{
    Class, GET_STRING,
    emit::{cast, get, set, virtual_method},
    registration::SERVLET_SLOT,
};

pub(in crate::wasm::bytecode::servlet) const LOCATION: u32 = 0;
pub(in crate::wasm::bytecode::servlet) const MAX_FILE: u32 = 1;
pub(in crate::wasm::bytecode::servlet) const MAX_REQUEST: u32 = 2;
pub(in crate::wasm::bytecode::servlet) const THRESHOLD: u32 = 3;

pub(super) fn construct<R: Read + Seek>(
    class: u32,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(linker.string_literal(&[]).1),
        W::Else,
        W::LocalGet(1),
        W::End,
        set(class, LOCATION),
    ]);
    for (field, argument) in [(MAX_FILE, 2), (MAX_REQUEST, 3)] {
        code.extend([
            W::LocalGet(0),
            cast(class),
            if explicit {
                W::LocalGet(argument)
            } else {
                W::I64Const(-1)
            },
            set(class, field),
        ]);
    }
    code.extend([W::LocalGet(0), cast(class)]);
    if explicit {
        code.extend([
            W::LocalGet(4),
            W::I32Const(0),
            W::LocalGet(4),
            W::I32Const(0),
            W::I32GtS,
            W::Select,
        ]);
    } else {
        code.push(W::I32Const(0));
    }
    code.push(set(class, THRESHOLD));
}

pub(super) fn from_annotation<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    check_argument(Builtin::NullPointerException, linker, code);
    for (field, name, descriptor) in [
        (LOCATION, "location", GET_STRING),
        (MAX_FILE, "maxFileSize", "()J"),
        (MAX_REQUEST, "maxRequestSize", "()J"),
        (THRESHOLD, "fileSizeThreshold", "()I"),
    ] {
        let (member, _) = linker.virtual_call(
            class,
            &MethodRef {
                class: "jakarta/servlet/annotation/MultipartConfig".into(),
                name: name.into(),
                descriptor: descriptor.into(),
            },
            true,
        )?;
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(1),
            W::Call(member),
            set(class, field),
        ]);
    }
    Ok(())
}

pub(super) fn register<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    check_argument(Builtin::IllegalArgumentException, linker, code);
    code.extend(get(class, SERVLET_SLOT, 0));
    code.push(W::LocalGet(1));
    for (getter, descriptor) in [
        ("getLocation", GET_STRING),
        ("getMaxFileSize", "()J"),
        ("getMaxRequestSize", "()J"),
        ("getFileSizeThreshold", "()I"),
    ] {
        code.push(W::RefFunc(virtual_method(
            class,
            Class::MultipartConfigElement,
            getter,
            descriptor,
            linker,
        )?));
    }
    code.extend([
        W::Call(linker.import(Import::ServletSetMultipartConfig)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalStateException),
    ));
    code.push(W::End);
    Ok(())
}

fn check_argument<R: Read + Seek>(
    error: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalGet(1));
    exceptions::check_nonnull(code, 1, linker.exception(error));
    code.push(W::Drop);
}
