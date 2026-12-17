//! The values used by the dynamic MBean contract.

mod metadata;

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        collections,
        concat::word,
        documents::{cast, field, nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        link::{Linker, NULL_REF},
    },
};

use super::super::NAME;
use super::{Class, Class::*, attribute_info, builtin, operation_info};

const LIST: Builtin = Builtin::Collections(collections::Class::ArrayList);
pub(super) const INFO_INIT: &str = "(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/MBeanAttributeInfo;[Ljavax/management/MBeanConstructorInfo;[Ljavax/management/MBeanOperationInfo;[Ljavax/management/MBeanNotificationInfo;)V";
const INSTANCE_INIT: &str = "(Ljavax/management/ObjectName;Ljava/lang/String;)V";
const INSTANCE_TEXT: &str = "(Ljava/lang/String;Ljava/lang/String;)V";
const ATTRIBUTE_INIT: &str = "(Ljava/lang/String;Ljava/lang/Object;)V";
const ATTRIBUTE_INFO_INIT: &str = attribute_info::CONSTRUCTOR;
const OPERATION_INFO_INIT: &str = operation_info::CONSTRUCTOR;
const PARAMETER_INFO_INIT: &str = operation_info::PARAMETER_CONSTRUCTOR;
const GET_SIGNATURE: &str = operation_info::GET_SIGNATURE;
const STRING: &str = "()Ljava/lang/String;";
const OBJECT: &str = "()Ljava/lang/Object;";
const EQUALS: &str = "(Ljava/lang/Object;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(u32),
    InstanceInit(bool),
    AttributeInfoInit,
    ReflectAttribute,
    OperationInfoInit(bool),
    ReflectInfo(bool),
    FeatureClone,
    MetadataEquals(Class),
    MetadataHash(Class),
    MetadataText(Class),
    OperationSignature,
    ParameterInfoInit,
    Get(u32),
    InfoArray(u32, &'static str),
    ListInit(bool),
    ListOp(super::attribute_list::Op),
    AttributeText,
    InstanceText,
    PairEquals,
    PairHash,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Instance, "<init>", INSTANCE_INIT | INSTANCE_TEXT) => Self::InstanceInit(descriptor == INSTANCE_TEXT),
        (Instance, "getObjectName", "()Ljavax/management/ObjectName;") => Self::Get(0),
        (Instance, "getClassName", STRING) => Self::Get(1),
        (Instance, "toString", STRING) => Self::InstanceText,
        (Instance | Attribute, "equals", EQUALS) => Self::PairEquals,
        (Instance | Attribute, "hashCode", "()I") => Self::PairHash,
        (Info, "<init>", INFO_INIT) => Self::Init(6),
        (Info, "getClassName", STRING) => Self::Get(0),
        (Info | Feature, "getDescription", STRING) => Self::Get(1),
        (Feature, "getName", STRING) => Self::Get(0),
        (Feature, "<init>", INSTANCE_TEXT) => Self::Init(2),
        (AttributeInfo, "<init>", ATTRIBUTE_INFO_INIT) => Self::AttributeInfoInit,
        (AttributeInfo, "<init>", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/reflect/Method;Ljava/lang/reflect/Method;)V") => Self::ReflectAttribute,
        (AttributeInfo, "getType", STRING) => Self::Get(attribute_info::TYPE),
        (AttributeInfo, "isReadable", "()Z") => Self::Get(attribute_info::READABLE),
        (AttributeInfo, "isWritable", "()Z") => Self::Get(attribute_info::WRITABLE),
        (AttributeInfo, "isIs", "()Z") => Self::Get(attribute_info::IS_GETTER),
        (OperationInfo, "<init>", OPERATION_INFO_INIT) => Self::OperationInfoInit(true),
        (ConstructorInfo,"<init>","(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/MBeanParameterInfo;)V") => Self::OperationInfoInit(false),
        (ConstructorInfo, "<init>", "(Ljava/lang/String;Ljava/lang/reflect/Constructor;)V") => Self::ReflectInfo(false),
        (OperationInfo, "<init>", "(Ljava/lang/String;Ljava/lang/reflect/Method;)V") => Self::ReflectInfo(true),
        (Info | Feature | AttributeInfo | ConstructorInfo | NotificationInfo | OperationInfo | ParameterInfo, "equals", EQUALS) => Self::MetadataEquals(class),
        (Info | Feature | AttributeInfo | ConstructorInfo | NotificationInfo | OperationInfo | ParameterInfo, "hashCode", "()I") => Self::MetadataHash(class),
        (Info | AttributeInfo | ConstructorInfo | NotificationInfo | OperationInfo | ParameterInfo, "toString", STRING) => Self::MetadataText(class),
        (Info | AttributeInfo | ConstructorInfo | OperationInfo | ParameterInfo,"clone",OBJECT) => Self::FeatureClone,
        (OperationInfo | ConstructorInfo, "getSignature", GET_SIGNATURE) => Self::OperationSignature,
        (OperationInfo, "getReturnType", STRING) => Self::Get(operation_info::RETURN_TYPE),
        (OperationInfo, "getImpact", "()I") => Self::Get(operation_info::IMPACT),
        (ParameterInfo, "<init>", PARAMETER_INFO_INIT) => Self::ParameterInfoInit,
        (ParameterInfo, "getType", STRING) => Self::Get(operation_info::PARAMETER_TYPE),
        (Info, "getAttributes", "()[Ljavax/management/MBeanAttributeInfo;") => Self::InfoArray(2, "[Ljavax/management/MBeanAttributeInfo;"),
        (Info, "getConstructors", "()[Ljavax/management/MBeanConstructorInfo;") => Self::InfoArray(3, "[Ljavax/management/MBeanConstructorInfo;"),
        (Info, "getOperations", "()[Ljavax/management/MBeanOperationInfo;") => Self::InfoArray(4, "[Ljavax/management/MBeanOperationInfo;"),
        (Info, "getNotifications", "()[Ljavax/management/MBeanNotificationInfo;") => Self::InfoArray(5, "[Ljavax/management/MBeanNotificationInfo;"),
        (Attribute, "<init>", ATTRIBUTE_INIT) => Self::Init(2),
        (Attribute, "toString", STRING) => Self::AttributeText,
        (Attribute, "getName", STRING) => Self::Get(0),
        (Attribute, "getValue", OBJECT) => Self::Get(1),
        (AttributeList, "<init>", "()V" | "(I)V") => Self::ListInit(descriptor == "(I)V"),
        (AttributeList, "<init>", "(Ljava/util/List;)V") => Self::ListOp(super::attribute_list::Op::Copy(false)),
        (AttributeList, "<init>", "(Ljavax/management/AttributeList;)V") => Self::ListOp(super::attribute_list::Op::Copy(true)),
        (AttributeList, "add", "(Ljavax/management/Attribute;)V" | "(Ljava/lang/Object;)Z") => Self::ListOp(super::attribute_list::Op::Add(false, descriptor.ends_with('V'))),
        (AttributeList, "add", "(ILjavax/management/Attribute;)V" | "(ILjava/lang/Object;)V") => Self::ListOp(super::attribute_list::Op::Add(true, descriptor.contains("Attribute"))),
        (AttributeList, "set", "(ILjavax/management/Attribute;)V" | "(ILjava/lang/Object;)Ljava/lang/Object;") => Self::ListOp(super::attribute_list::Op::Set(descriptor.ends_with('V'))),
        (AttributeList, "addAll", "(Ljavax/management/AttributeList;)Z" | "(Ljava/util/Collection;)Z") => Self::ListOp(super::attribute_list::Op::Bulk(false, descriptor.contains("Attribute"))),
        (AttributeList, "addAll", "(ILjavax/management/AttributeList;)Z" | "(ILjava/util/Collection;)Z") => Self::ListOp(super::attribute_list::Op::Bulk(true, descriptor.contains("Attribute"))),
        (AttributeList, "asList", "()Ljava/util/List;") => Self::ListOp(super::attribute_list::Op::View),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init(count) => {
                for index in 0..count {
                    store(class, index, index + 1, code);
                }
            }
            Self::InstanceInit(text) => {
                nonnull(1, linker, code);
                if text {
                    code.extend([W::LocalGet(0), cast(class), W::LocalGet(1)]);
                    let get = MethodRef {
                        class: NAME.name().into(),
                        name: "getInstance".into(),
                        descriptor: "(Ljava/lang/String;)Ljavax/management/ObjectName;".into(),
                    };
                    code.extend([
                        W::Call(linker.call(class, &get, false)?),
                        W::StructSet {
                            struct_type_index: class,
                            field_index: 0,
                        },
                    ]);
                } else {
                    store(class, 0, 1, code);
                }
                store(class, 1, 2, code);
            }
            Self::Get(index) => field(class, index, 0, code),
            Self::AttributeInfoInit => attribute_info::initialize(class, linker, code),
            Self::ReflectAttribute => return attribute_info::reflect(class, linker, code),
            Self::ReflectInfo(operation) => {
                return operation_info::reflect(class, operation, linker, code);
            }
            Self::OperationInfoInit(operation) => {
                return operation_info::initialize(class, operation, linker, code);
            }
            Self::MetadataEquals(kind) => metadata::equals(kind, class, linker, code)?,
            Self::MetadataHash(kind) => return metadata::hash(kind, class, linker, code),
            Self::MetadataText(kind) => return metadata::text(kind, class, linker, code),
            Self::FeatureClone => code.extend([W::LocalGet(0), W::Call(linker.object_clone())]),
            Self::OperationSignature => return operation_info::signature(class, linker, code),
            Self::ParameterInfoInit => {
                for (member, local) in [(0, 1), (1, 3), (operation_info::PARAMETER_TYPE, 2)] {
                    store(class, member, local, code);
                }
            }
            Self::InfoArray(index, descriptor) => {
                let array = linker.classes.load(descriptor)?;
                field(class, index, 0, code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::ArrayNewFixed {
                        array_type_index: array,
                        array_size: 0,
                    },
                    W::Else,
                    W::LocalGet(1),
                    W::Call(linker.object_clone()),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::ListInit(sized) => {
                let list = linker.classes.load_builtin(LIST);
                let descriptor = if sized { "(I)V" } else { "()V" };
                let ctor = MethodRef {
                    class: LIST.name().into(),
                    name: "<init>".into(),
                    descriptor: descriptor.into(),
                };
                code.push(W::LocalGet(0));
                if sized {
                    code.push(W::LocalGet(1));
                }
                code.push(W::Call(
                    linker
                        .construct(class, &ctor, list, class)?
                        .context("AttributeList base constructor")?,
                ));
            }
            Self::ListOp(op) => return op.emit(class, linker, code),
            Self::AttributeText => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(builtin(Attribute), "getName", STRING, linker)?),
                    W::Call(word(" = ", linker)),
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        builtin(Attribute),
                        "getValue",
                        OBJECT,
                        linker,
                    )?),
                    W::Call(crate::wasm::bytecode::instant::static_call(
                        class,
                        Builtin::String,
                        "valueOf",
                        "(Ljava/lang/Object;)Ljava/lang/String;",
                        linker,
                    )?),
                    W::Call(linker.concatenate_strings(3)),
                ]);
            }
            Self::InstanceText => {
                field(class, 1, 0, code);
                code.push(W::Call(word("[", linker)));
                field(class, 0, 0, code);
                code.extend([
                    W::Call(linker.object_to_string()?),
                    W::Call(word("]", linker)),
                    W::Call(linker.concatenate_strings(4)),
                ]);
            }
            Self::PairEquals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(wasm_encoder::HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                let equals = MethodRef {
                    class: "java/util/Objects".into(),
                    name: "equals".into(),
                    descriptor: "(Ljava/lang/Object;Ljava/lang/Object;)Z".into(),
                };
                let equals = linker.call(class, &equals, false)?;
                for index in 0..2 {
                    field(class, index, 0, code);
                    field(class, index, 1, code);
                    code.push(W::Call(equals));
                }
                code.extend([W::I32And, W::Else, W::I32Const(0), W::End]);
            }
            Self::PairHash => {
                let hash = MethodRef {
                    class: "java/util/Objects".into(),
                    name: "hashCode".into(),
                    descriptor: "(Ljava/lang/Object;)I".into(),
                };
                let hash = linker.call(class, &hash, false)?;
                for index in 0..2 {
                    field(class, index, 0, code);
                    code.push(W::Call(hash));
                }
                code.push(W::I32Xor);
            }
        }
        Ok(Vec::new())
    }
}

fn store(class: u32, index: u32, local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(local),
        W::StructSet {
            struct_type_index: class,
            field_index: index,
        },
    ]);
}

pub(super) fn info_class_name<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(builtin(Info), "getClassName", STRING, linker)
}

pub(super) fn checked_null<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    invalid_operation(linker, code);
    code.push(W::End);
}

pub(super) fn invalid_operation<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let cause = linker.exception(Builtin::IllegalArgumentException);
    let wrapper = linker.exception(builtin(RuntimeOperationsException));
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNewDefault(cause),
        W::StructNew(wrapper),
        W::Throw(exceptions::TAG),
    ]);
}
