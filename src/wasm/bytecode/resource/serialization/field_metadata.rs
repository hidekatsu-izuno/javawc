//! Local ObjectStreamField metadata and public field constructors.

use super::*;
use crate::java::classfile::{MethodRef, PROTECTED};
use crate::wasm::bytecode::language::method_type::render::class_descriptor;

pub(super) const NAME: u32 = 0;
pub(super) const TYPE: u32 = 1;
const SIGNATURE: u32 = 2;
const OFFSET: u32 = 3;
pub(super) const UNSHARED: u32 = 4;
const TEXT: &str = "(Ljava/lang/String;Ljava/lang/Class;)V";
const EXTENDED: &str = "(Ljava/lang/String;Ljava/lang/Class;Z)V";

pub(super) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Initialize(bool),
    Name,
    Type,
    TypeCode,
    TypeString,
    GetSignature,
    Offset,
    SetOffset,
    Primitive,
    Unshared,
    Compare,
    Text,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (Class::Field, "<init>", TEXT) => Self::Initialize(false),
        (Class::Field, "<init>", EXTENDED) => Self::Initialize(true),
        (Class::Field, "getName", STRING) => Self::Name,
        (Class::Field, "getType", "()Ljava/lang/Class;") => Self::Type,
        (Class::Field, "getTypeCode", "()C") => Self::TypeCode,
        (Class::Field, "getTypeString", STRING) => Self::TypeString,
        (Class::Field, "getSignature", STRING) => Self::GetSignature,
        (Class::Field, "getOffset", "()I") => Self::Offset,
        (Class::Field, "setOffset", "(I)V") => Self::SetOffset,
        (Class::Field, "isPrimitive", "()Z") => Self::Primitive,
        (Class::Field, "isUnshared", "()Z") => Self::Unshared,
        (Class::Field, "compareTo", "(Ljava/lang/Object;)I") => Self::Compare,
        (Class::Field, "toString", STRING) => Self::Text,
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::GetSignature => 0,
            Self::SetOffset => PROTECTED,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Initialize(unshared) => {
                nonnull(1, linker, code);
                put(class, NAME, [W::LocalGet(1)], code);
                put(class, TYPE, [W::LocalGet(2)], code);
                if unshared {
                    put(class, UNSHARED, [W::LocalGet(3)], code);
                }
            }
            Self::Name | Self::Type | Self::Offset | Self::Unshared => {
                let slot = match self {
                    Self::Name => NAME,
                    Self::Type => TYPE,
                    Self::Offset => OFFSET,
                    _ => UNSHARED,
                };
                field(class, slot, 0, code);
            }
            Self::SetOffset => put(class, OFFSET, [W::LocalGet(1)], code),
            Self::GetSignature => {
                let (cached, ty, key, name) = (1, 2, 3, 4);
                field(class, SIGNATURE, 0, code);
                code.extend([
                    W::LocalTee(cached),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(cached),
                    W::Return,
                    W::End,
                ]);
                field(class, TYPE, 0, code);
                code.push(W::LocalSet(ty));
                nonnull(ty, linker, code);
                class_descriptor(class, ty, key, name, linker, code)?;
                code.push(W::Call(virtual_call(
                    Builtin::String,
                    "intern",
                    STRING,
                    linker,
                )?));
                code.push(W::LocalSet(cached));
                put(class, SIGNATURE, [W::LocalGet(cached)], code);
                code.push(W::LocalGet(cached));
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD]);
            }
            Self::TypeCode => code.extend([
                W::LocalGet(0),
                W::Call(signature(class, linker)?),
                W::I32Const(0),
                W::Call(virtual_call(Builtin::String, "charAt", "(I)C", linker)?),
            ]),
            Self::TypeString => code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(MEMBER, "isPrimitive", "()Z", linker)?),
                W::If(BlockType::Result(PAYLOAD)),
                null(),
                W::Else,
                W::LocalGet(0),
                W::Call(signature(class, linker)?),
                W::End,
            ]),
            Self::Primitive => {
                let read = virtual_call(MEMBER, "getTypeCode", "()C", linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(read),
                    W::LocalTee(1),
                    W::I32Const(i32::from(b'L')),
                    W::I32Ne,
                    W::LocalGet(1),
                    W::I32Const(i32::from(b'[')),
                    W::I32Ne,
                    W::I32And,
                ]);
                return Ok(vec![ValType::I32]);
            }
            Self::Compare => {
                let primitive = virtual_call(MEMBER, "isPrimitive", "()Z", linker)?;
                let compare = virtual_call(
                    Builtin::String,
                    "compareTo",
                    "(Ljava/lang/String;)I",
                    linker,
                )?;
                code.push(W::LocalGet(1));
                linker.checked_cast(class, 1, code);
                code.push(W::Drop);
                code.extend([
                    W::LocalGet(0),
                    W::Call(primitive),
                    W::LocalSet(2),
                    W::LocalGet(1),
                    W::Call(primitive),
                    W::LocalGet(2),
                    W::I32Ne,
                    W::If(BlockType::Empty),
                    W::I32Const(-1),
                    W::I32Const(1),
                    W::LocalGet(2),
                    W::Select,
                    W::Return,
                    W::End,
                ]);
                field(class, NAME, 0, code);
                field(class, NAME, 1, code);
                code.push(W::Call(compare));
                return Ok(vec![ValType::I32]);
            }
            Self::Text => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(signature(class, linker)?),
                    W::Call(concat::word(" ", linker)),
                ]);
                field(class, NAME, 0, code);
                code.push(W::Call(linker.concatenate_strings(3)));
            }
        }
        Ok(vec![])
    }
}

pub(super) fn signature<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    let reference = MethodRef {
        class: MEMBER.name().into(),
        name: "getSignature".into(),
        descriptor: STRING.into(),
    };
    Ok(linker.virtual_call(class, &reference, false)?.0)
}

fn put(
    class: u32,
    slot: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(value);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: slot,
    });
}
