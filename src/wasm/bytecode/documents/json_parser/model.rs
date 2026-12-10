//! Model parsing retains Java numbers independently of the text-parser input buffer.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{Import, json_parser as abi},
        bytecode::{
            concat,
            exceptions::{self, Builtin, PAYLOAD},
            link::Linker,
        },
    },
};

use super::{DECIMAL, EVENT_NAMES, STRING, event, field, state, throw};
use crate::wasm::bytecode::documents::{Class, cast, instance};

const CARRIER: u32 = super::INPUT;
const CURRENT_NUMBER: u32 = super::BUFFER;

pub(super) fn next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([W::LocalGet(0), cast(class)]);
    state(class, code);
    field(class, CARRIER, 0, code);
    code.extend([
        W::RefCastNullable(RefType::ARRAYREF.heap_type),
        W::Call(linker.import(Import::JsonParserModelNext)),
        W::LocalSet(2),
        W::LocalSet(1),
        W::LocalGet(2),
        W::StructSet {
            struct_type_index: class,
            field_index: CURRENT_NUMBER,
        },
        W::LocalGet(1),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::NoSuchElementException, linker, code);
    code.push(W::End);
    event(1, linker, code);
    Ok(vec![ValType::I32, PAYLOAD])
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) enum Getter {
    String,
    Decimal,
    Integral,
    Int,
    Long,
}

impl Getter {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        const STATE: u32 = 3;
        let (name, delegate, descriptor) = match self {
            Self::String => ("getString", "toString", STRING),
            Self::Decimal => ("getBigDecimal", "bigDecimalValue", DECIMAL),
            Self::Integral => ("isIntegralNumber", "isIntegral", "()Z"),
            Self::Int => ("getInt", "intValue", "()I"),
            Self::Long => ("getLong", "longValue", "()J"),
        };
        state(class, code);
        code.extend([
            W::I32Const(abi::CURRENT),
            W::Call(linker.import(Import::JsonParserStep)),
            W::LocalTee(STATE),
        ]);
        if matches!(self, Self::String) {
            code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            throw(Builtin::NullPointerException, linker, code);
            code.extend([
                W::End,
                W::LocalGet(STATE),
                W::I32Const(abi::KEY_NAME),
                W::I32Sub,
                W::I32Const(abi::VALUE_NUMBER - abi::KEY_NAME),
                W::I32LeU,
            ]);
        } else {
            code.extend([W::I32Const(abi::VALUE_NUMBER), W::I32Eq]);
        }
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        invalid(name, matches!(self, Self::String), STATE, linker, code);
        code.push(W::End);

        code.extend([
            W::LocalGet(STATE),
            W::I32Const(abi::VALUE_NUMBER),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        field(class, CURRENT_NUMBER, 0, code);
        code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
        field(class, CURRENT_NUMBER, 0, code);
        let owner = instance(Class::NumberImpl, linker);
        let method = MethodRef {
            class: Class::NumberImpl.name().into(),
            name: delegate.into(),
            descriptor: descriptor.into(),
        };
        code.extend([
            W::Call(linker.special_call(owner, &method, false)?.0),
            W::Return,
            W::End,
            W::End,
        ]);

        let locals = match self {
            Self::String => super::text(class, false, linker, code)?,
            Self::Decimal => super::text(class, true, linker, code)?,
            Self::Integral | Self::Int | Self::Long => super::numeric(
                class,
                matches!(self, Self::Integral),
                !matches!(self, Self::Long),
                linker,
                code,
            ),
        };
        let mut locals = locals;
        locals.resize(2, PAYLOAD);
        locals.push(ValType::I32);
        locals.push(PAYLOAD);
        Ok(locals)
    }
}

fn invalid<R: Read + Seek>(
    method: &str,
    string: bool,
    event: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let allowed = if string {
        "KEY_NAME, VALUE_STRING, VALUE_NUMBER parser states"
    } else {
        "VALUE_NUMBER parser state"
    };
    let prefix =
        format!("JsonParser#{method}() is valid only for {allowed}. But current parser state is ");
    code.push(W::Call(concat::word(&prefix, linker)));
    code.push(W::Block(BlockType::Result(PAYLOAD)));
    for (index, name) in EVENT_NAMES.iter().enumerate() {
        code.extend([
            W::LocalGet(event),
            W::I32Const(index as i32 + 1),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Call(concat::word(name, linker)),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend([
        W::Call(concat::word("null", linker)),
        W::End,
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(4),
    ]);
    let exception = linker.builtin_instance(Builtin::IllegalStateException);
    exceptions::throw_new_with_message(exception, W::LocalGet(4), code);
}
