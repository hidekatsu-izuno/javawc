//! ServletContext settings that can change during deployment initialization.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::{
    archive_runtime::{Import, servlet_context_settings as abi},
    bytecode::{
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
    },
};

use super::{
    Class, QUERY_STRING,
    emit::{cast, get, set, virtual_method},
};

const PARAMETERS: u32 = 1;
pub(super) const SESSION_TIMEOUT: u32 = 5;

#[derive(Clone, Copy)]
pub(super) enum Method {
    GetParameter,
    SetParameter,
    SetSessionTimeout,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::GetParameter => {
                nonnull(1, linker, code);
                super::emit::parameter(class, linker, code)?;
                Ok(vec![PAYLOAD, ValType::I32])
            }
            Self::SetParameter => {
                nonnull(1, linker, code);
                check_starting(linker, code);
                nonnull(2, linker, code);
                set_parameter(class, linker, code)?;
                Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
            }
            Self::SetSessionTimeout => {
                code.extend([
                    W::LocalGet(1),
                    W::I32Eqz,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(-1),
                    W::Else,
                    W::LocalGet(1),
                    W::End,
                    W::LocalSet(1),
                ]);
                configure(abi::SESSION_TIMEOUT, W::LocalGet(1), linker, code);
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    set(class, SESSION_TIMEOUT),
                ]);
                Ok(Vec::new())
            }
        }
    }
}

pub(super) fn check_starting<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    configure(abi::CHECK_STARTING, W::I32Const(0), linker, code);
}

fn set_parameter<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const OLD: u32 = 3;
    const NEW: u32 = 4;
    const COUNT: u32 = 5;

    let exists = virtual_method(
        class,
        Class::Context,
        "getInitParameter",
        QUERY_STRING,
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(exists),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    let array = linker.classes.load("[Ljava/lang/String;")?;
    code.extend(get(class, PARAMETERS, 0));
    code.extend([
        W::LocalTee(OLD),
        cast(array),
        W::ArrayLen,
        W::LocalTee(COUNT),
        W::I32Const(2),
        W::I32Add,
        W::ArrayNewDefault(array),
        W::LocalSet(NEW),
        W::LocalGet(NEW),
        cast(array),
        W::I32Const(0),
        W::LocalGet(OLD),
        cast(array),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(NEW),
        cast(array),
        W::LocalGet(COUNT),
        W::LocalGet(1),
        W::ArraySet(array),
        W::LocalGet(NEW),
        cast(array),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(2),
        W::ArraySet(array),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(NEW),
        set(class, PARAMETERS),
        W::I32Const(1),
    ]);
    Ok(())
}

fn nonnull<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(local));
    exceptions::check_nonnull(code, local, linker.exception(Builtin::NullPointerException));
    code.push(W::Drop);
}

fn configure<R: Read + Seek>(
    operation: i32,
    value: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::I32Const(operation), value]);
    configure_after_arguments(linker, code);
}

pub(super) fn configure_after_arguments<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::Call(linker.import(Import::ServletContextConfigure)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalStateException),
    ));
    code.push(W::End);
}
