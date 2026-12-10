//! Operation signatures and parameter metadata for JMX beans.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        Value,
        arrays::ARRAY_HEAP,
        boxing::Primitive,
        concat::word,
        documents::{cast, field},
        exceptions::{self, Builtin, PAYLOAD},
        link::{Linker, NULL_REF},
    },
};

pub(super) const CONSTRUCTOR: &str = "(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/MBeanParameterInfo;Ljava/lang/String;I)V";
pub(super) const PARAMETER_CONSTRUCTOR: &str =
    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
pub(super) const GET_SIGNATURE: &str = "()[Ljavax/management/MBeanParameterInfo;";
const PARAMETER_ARRAY: &str = "[Ljavax/management/MBeanParameterInfo;";

const SIGNATURE: u32 = 2;
pub(super) const RETURN_TYPE: u32 = 3;
pub(super) const IMPACT: u32 = 4;
pub(super) const PARAMETER_TYPE: u32 = 2;
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, ValType::I32];
pub(super) const PARAMETER_FIELDS: &[ValType] = &[PAYLOAD];

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PARAMETERS: u32 = 3;
    const IMPACT_ARGUMENT: u32 = 5;
    const MESSAGE: u32 = 6;

    let mut locals = Vec::new();
    if linker.classes.target_release() >= 11 {
        let reference = MethodRef {
            class: Builtin::Wrapper(Primitive::Int).name().into(),
            name: "toString".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        };
        let to_string = linker.call(class, &reference, false)?;
        let prefix = word(
            "Argument impact can only be one of ACTION, ACTION_INFO, INFO, or UNKNOWN given value is :",
            linker,
        );
        code.extend([
            W::LocalGet(IMPACT_ARGUMENT),
            W::I32Const(3),
            W::I32GtU,
            W::If(BlockType::Empty),
            W::Call(prefix),
            W::LocalGet(IMPACT_ARGUMENT),
            W::Call(to_string),
            W::Call(linker.concatenate_strings(2)),
            W::LocalSet(MESSAGE),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::LocalGet(MESSAGE),
            code,
        );
        code.push(W::End);
        locals.push(PAYLOAD);
    }

    for (member, local) in [(0, 1), (1, 2), (RETURN_TYPE, 4), (IMPACT, IMPACT_ARGUMENT)] {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(local),
            W::StructSet {
                struct_type_index: class,
                field_index: member,
            },
        ]);
    }
    code.extend([W::LocalGet(0), cast(class)]);
    nonempty(PARAMETERS, code);
    code.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(PARAMETERS),
        W::Call(linker.object_clone()),
        W::Else,
        W::RefNull(NULL_REF),
        W::End,
        W::StructSet {
            struct_type_index: class,
            field_index: SIGNATURE,
        },
    ]);
    Ok(locals)
}

pub(super) fn signature<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const STORED: u32 = 1;
    let parameters = linker.classes.load(PARAMETER_ARRAY)?;
    let empty = linker.global(Value::Ref(parameters));
    field(class, SIGNATURE, 0, code);
    code.push(W::LocalSet(STORED));
    nonempty(STORED, code);
    code.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(STORED),
        W::Call(linker.object_clone()),
        W::Else,
        W::GlobalGet(empty),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::ArrayNewFixed {
            array_type_index: parameters,
            array_size: 0,
        },
        W::GlobalSet(empty),
        W::End,
        W::GlobalGet(empty),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

fn nonempty(local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(local),
        W::RefCastNonNull(ARRAY_HEAP),
        W::ArrayLen,
        W::I32Eqz,
        W::I32Eqz,
        W::End,
    ]);
}
