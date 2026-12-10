//! JSON numbers preserve their declared Java Number and materialize exact decimal text.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{Import, document as doc},
        bytecode::{
            boxing::Primitive,
            crypto,
            exceptions::{Builtin, PAYLOAD},
            link::{Linker, NULL_REF},
        },
    },
};

use super::{
    Class::{self, Number, NumberImpl},
    builders::Input,
    cast, field, instance, text_at, throw, virtual_call,
};

pub(super) const BIG_DECIMAL: Builtin = Builtin::Crypto(crypto::Class::BigDecimal);
pub(super) const BIG_INTEGER: Builtin = Builtin::Crypto(crypto::Class::BigInteger);

const HANDLE: u32 = 0;
const ORIGINAL: u32 = 1;
const DECIMAL: u32 = 2;
pub(super) const RETAIN_ORIGINAL: u32 = 3;
pub(super) const EQUAL_RETAINED: &str = "equalRetainedJsonNumbers";
pub(super) const EQUAL_DESCRIPTOR: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Z";

pub(super) fn equal_retained<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let owner = instance(NumberImpl, linker);
    let equals = linker
        .special_call(
            owner,
            &MethodRef {
                class: NumberImpl.name().into(),
                name: "equals".into(),
                descriptor: "(Ljava/lang/Object;)Z".into(),
            },
            false,
        )?
        .0;
    code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(equals)]);
    Ok(())
}
const DECIMAL_RESULT: &str = "()Ljava/math/BigDecimal;";
const NUMBER_RESULT: &str = "()Ljava/lang/Number;";
const ENSURE: &str = "materializeNumber";

pub(super) fn fallback<R: Read + Seek>(
    arg: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::RefNull(RefType::EXTERNREF.heap_type),
        W::LocalGet(arg),
        W::RefNull(NULL_REF),
        W::I32Const(1),
        W::StructNew(instance(NumberImpl, linker)),
    ]);
}

pub(super) fn new_native<R: Read + Seek>(
    input: Input,
    decimal: u32,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let wrapper = match input {
        Input::Int => Some((Primitive::Int, "(I)Ljava/lang/Integer;")),
        Input::Long => Some((Primitive::Long, "(J)Ljava/lang/Long;")),
        _ => None,
    };
    if let Some((primitive, descriptor)) = wrapper {
        let builtin = Builtin::Wrapper(primitive);
        let box_value =
            super::json_provider::static_call(class, builtin, "valueOf", descriptor, linker)?;
        code.extend([W::LocalGet(0), W::Call(box_value)]);
    } else {
        code.push(W::RefNull(NULL_REF));
    }
    code.push(if matches!(input, Input::ArbitraryPrecision(BIG_DECIMAL)) {
        W::LocalGet(decimal)
    } else {
        W::RefNull(NULL_REF)
    });
    code.extend([W::I32Const(0), W::StructNew(instance(NumberImpl, linker))]);
    Ok(())
}

pub(super) fn prepare_handle<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let owner = instance(NumberImpl, linker);
    let (ensure, _) = linker.special_call(
        owner,
        &MethodRef {
            class: NumberImpl.name().into(),
            name: ENSURE.into(),
            descriptor: "()V".into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(local),
        W::RefTestNonNull(HeapType::Concrete(owner)),
        W::If(BlockType::Empty),
        W::LocalGet(local),
        W::Call(ensure),
        W::End,
    ]);
    Ok(())
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    NumberValue(bool),
    Equal,
    Hash,
    Materialize,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Number | NumberImpl, "numberValue", NUMBER_RESULT) => Self::NumberValue(class == NumberImpl),
        (NumberImpl, "equals", "(Ljava/lang/Object;)Z") => Self::Equal,
        (NumberImpl, "hashCode", "()I") => Self::Hash,
        (NumberImpl, "materializeNumber", "()V") => Self::Materialize,
    }

    pub(super) fn is_default(self) -> bool {
        matches!(self, Self::NumberValue(false))
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let number = Builtin::Document(Number);
        let decimal = virtual_call(number, "bigDecimalValue", DECIMAL_RESULT, linker)?;
        match self {
            Self::NumberValue(false) => throw(Builtin::UnsupportedOperationException, linker, code),
            Self::NumberValue(true) => {
                field(class, ORIGINAL, 0, code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(0),
                    W::Call(decimal),
                    W::Else,
                    W::LocalGet(1),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Equal => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::Return,
                    W::End,
                ]);
                let number = linker.classes.load_builtin(number);
                code.push(W::LocalGet(1));
                linker.type_test(number, code);
                code.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    W::Call(decimal),
                    W::LocalGet(1),
                    W::Call(decimal),
                    W::Call(virtual_call(
                        BIG_DECIMAL,
                        "equals",
                        "(Ljava/lang/Object;)Z",
                        linker,
                    )?),
                ]);
            }
            Self::Hash => code.extend([
                W::LocalGet(0),
                W::Call(decimal),
                W::Call(virtual_call(BIG_DECIMAL, "hashCode", "()I", linker)?),
            ]),
            Self::Materialize => {
                field(class, HANDLE, 0, code);
                code.extend([
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Call(decimal),
                    W::LocalSet(1),
                    W::LocalGet(0),
                    cast(class),
                ]);
                Input::ArbitraryPrecision(BIG_DECIMAL).lower(1, linker, code)?;
                code.extend([
                    W::Call(linker.import(Import::JsonValueNew)),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: HANDLE,
                    },
                    W::End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(Vec::new())
    }
}

#[derive(Clone, Copy)]
pub(super) enum Value {
    Decimal,
    Integer(bool),
}

impl Value {
    pub(super) fn emit<R: Read + Seek>(
        self,
        number: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if let Self::Integer(exact) = self {
            let decimal = virtual_call(
                Builtin::Document(Number),
                "bigDecimalValue",
                DECIMAL_RESULT,
                linker,
            )?;
            let convert = virtual_call(
                BIG_DECIMAL,
                if exact {
                    "toBigIntegerExact"
                } else {
                    "toBigInteger"
                },
                "()Ljava/math/BigInteger;",
                linker,
            )?;
            code.extend([W::LocalGet(0), W::Call(decimal), W::Call(convert)]);
            return Ok(Vec::new());
        }

        const RESULT: u32 = 1;
        const CHARACTERS: u32 = 2;
        let decimal = linker.builtin_instance(BIG_DECIMAL);
        let init = linker
            .construct(
                number,
                &MethodRef {
                    class: BIG_DECIMAL.name().into(),
                    name: "<init>".into(),
                    descriptor: "(Ljava/lang/String;)V".into(),
                },
                decimal,
                decimal,
            )?
            .expect("BigDecimal String constructor");
        field(number, DECIMAL, 0, code);
        code.extend([
            W::LocalTee(RESULT),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::StructNewDefault(decimal),
            W::LocalTee(RESULT),
        ]);
        field(number, HANDLE, 0, code);
        code.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
        field(number, ORIGINAL, 0, code);
        code.extend([W::Call(linker.object_to_string()?), W::Else]);
        field(number, HANDLE, 0, code);
        text_at(doc::SERIALIZE, false, CHARACTERS, linker, code)?;
        code.extend([
            W::End,
            W::Call(init),
            W::LocalGet(0),
            cast(number),
            W::LocalGet(RESULT),
            W::StructSet {
                struct_type_index: number,
                field_index: DECIMAL,
            },
            W::End,
            W::LocalGet(RESULT),
        ]);
        Ok(vec![PAYLOAD; 2])
    }
}

pub(super) fn format<R: Read + Seek>(kind: Builtin, linker: &mut Linker<R>) -> Result<u32> {
    let class = linker.classes.load_builtin(kind);
    let to_string = MethodRef {
        class: kind.name().into(),
        name: "toString".into(),
        descriptor: "()Ljava/lang/String;".into(),
    };
    Ok(linker.special_call(class, &to_string, false)?.0)
}
