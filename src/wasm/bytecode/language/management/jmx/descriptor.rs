//! JMX descriptors. The field arrays are sorted together and never exposed.
use super::{Class, Class::*, IMMUTABLE_DESCRIPTOR, builtin};
use crate::{
    java::classfile::{BRIDGE, FINAL, SYNTHETIC, VARARGS},
    wasm::bytecode::{
        arrays::ARRAY_HEAP,
        collections,
        concat::word,
        documents::{cast, field, nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        link::{Linker, NULL_REF},
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
mod build;
pub(super) mod annotations;
mod fields;
mod union;
mod value;
const NAMES: &str = "[Ljava/lang/String;";
const VALUES: &str = "[Ljava/lang/Object;";
const GET: &str = "(Ljava/lang/String;)Ljava/lang/Object;";
const SET: &str = "(Ljava/lang/String;Ljava/lang/Object;)V";
const PAIR: &str = "([Ljava/lang/String;[Ljava/lang/Object;)V";
const CLONE: &str = "()Ljava/lang/Object;";
const READ: &str = "()Ljavax/management/Descriptor;";
const NULL: W<'static> = W::RefNull(NULL_REF);
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    ReadDescriptor(u32),
    With(Class, u32),
    Build(bool),
    FromMap,
    Names,
    Values,
    Fields,
    Get,
    Set,
    SetAll,
    Remove,
    Valid,
    Clone(bool),
    Union,
    Equals,
    Hash,
    Text,
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (DescriptorRead | Feature | Info, "getDescriptor", READ) => Self::ReadDescriptor(if class == Info { 6 } else { 2 }),
        (Feature, "<init>", "(Ljava/lang/String;Ljava/lang/String;Ljavax/management/Descriptor;)V") => Self::With(class, 3),
        (Info, "<init>", "(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/MBeanAttributeInfo;[Ljavax/management/MBeanConstructorInfo;[Ljavax/management/MBeanOperationInfo;[Ljavax/management/MBeanNotificationInfo;Ljavax/management/Descriptor;)V") => Self::With(class, 7),
        (ParameterInfo, "<init>", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljavax/management/Descriptor;)V") => Self::With(class, 4),
        (NotificationInfo, "<init>", "([Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljavax/management/Descriptor;)V") => Self::With(class, 4),
        (ConstructorInfo, "<init>", "(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/MBeanParameterInfo;Ljavax/management/Descriptor;)V") => Self::With(class, 4),
        (AttributeInfo, "<init>", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ZZZLjavax/management/Descriptor;)V") => Self::With(class, 7),
        (OperationInfo, "<init>", "(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/MBeanParameterInfo;Ljava/lang/String;ILjavax/management/Descriptor;)V") => Self::With(class, 6),
        (ImmutableDescriptor, "<init>", "(Ljava/util/Map;)V") => Self::FromMap,
        (ImmutableDescriptor, "<init>", PAIR | "([Ljava/lang/String;)V") => Self::Build(descriptor == PAIR),
        (Descriptor | ImmutableDescriptor, "getFieldNames", "()[Ljava/lang/String;") => Self::Names,
        (Descriptor | ImmutableDescriptor, "getFields", "()[Ljava/lang/String;") => Self::Fields,
        (Descriptor | ImmutableDescriptor, "getFieldValues", "([Ljava/lang/String;)[Ljava/lang/Object;") => Self::Values,
        (Descriptor | ImmutableDescriptor, "getFieldValue", GET) => Self::Get,
        (Descriptor | ImmutableDescriptor, "setField", SET) => Self::Set,
        (Descriptor | ImmutableDescriptor, "setFields", PAIR) => Self::SetAll,
        (Descriptor | ImmutableDescriptor, "removeField", "(Ljava/lang/String;)V") => Self::Remove,
        (Descriptor | ImmutableDescriptor, "isValid", "()Z") => Self::Valid,
        (Descriptor | ImmutableDescriptor, "clone", CLONE) => Self::Clone(true),
        (ImmutableDescriptor, "clone", READ) => Self::Clone(false),
        (ImmutableDescriptor, "union", "([Ljavax/management/Descriptor;)Ljavax/management/ImmutableDescriptor;") => Self::Union,
        (Descriptor | ImmutableDescriptor, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (Descriptor | ImmutableDescriptor, "hashCode", "()I") => Self::Hash,
        (ImmutableDescriptor, "toString", "()Ljava/lang/String;") => Self::Text,
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Union => crate::java::classfile::STATIC | VARARGS,
            Self::Values => FINAL | VARARGS,
            Self::Get | Self::Set | Self::Remove | Self::SetAll | Self::Names | Self::Fields => {
                FINAL
            }
            Self::Build(false) => VARARGS,
            Self::Clone(true) => BRIDGE | SYNTHETIC,
            _ => 0,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Union => return union::emit(class, l, c),
            Self::Equals => return value::equals(class, l, c),
            Self::Hash => return value::hash(class, l, c),
            Self::Text => return value::text(class, l, c),
            Self::ReadDescriptor(index) => {
                let empty = l.object_constant(IMMUTABLE_DESCRIPTOR, "EMPTY_DESCRIPTOR");
                field(class, index, 0, c);
                c.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(l.initialize(empty.owner)),
                    W::GlobalGet(empty.index),
                    W::Else,
                    W::LocalGet(1),
                    W::Call(virtual_call(builtin(Descriptor), "clone", CLONE, l)?),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::With(owner, arg) => {
                // Delegate validation and defensive array copies to the original overload.
                let base = match owner {
                    Feature => "(Ljava/lang/String;Ljava/lang/String;)V",
                    Info => super::values::INFO_INIT,
                    AttributeInfo => super::attribute_info::CONSTRUCTOR,
                    ParameterInfo => super::operation_info::PARAMETER_CONSTRUCTOR,
                    OperationInfo => super::operation_info::CONSTRUCTOR,
                    ConstructorInfo => {
                        "(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/MBeanParameterInfo;)V"
                    }
                    NotificationInfo => super::notifications::INFO,
                    _ => unreachable!(),
                };
                let (_, init) = collections::constructor(class, builtin(owner), base, l)?;
                c.extend((0..arg).map(W::LocalGet));
                c.extend([
                    W::Call(init),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(arg),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: if owner == Info { 6 } else { 2 },
                    },
                ]);
            }
            Self::FromMap | Self::Build(_) => return build::emit(self, class, l, c),
            Self::Names => {
                field(class, 0, 0, c);
                c.push(W::Call(l.object_clone()));
            }
            Self::Valid => c.push(W::I32Const(1)),
            Self::Clone(_) => c.push(W::LocalGet(0)),
            _ => return fields::emit(self, class, l, c),
        }
        Ok(vec![])
    }
}
fn increment(i: u32, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(i), W::I32Const(1), W::I32Add, W::LocalSet(i)]);
}
fn invalid_name<R: Read + Seek>(
    name: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(name),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(name),
        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        W::End,
    ]);
    Ok(())
}
