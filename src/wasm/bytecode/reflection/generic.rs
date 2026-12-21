//! Reification of JVM Signature attributes for linked reflection objects.

mod plan;
pub(in crate::wasm::bytecode) mod types;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::Instruction as W;

use crate::wasm::bytecode::{Value, documents::field, exceptions::Builtin, link::Linker};
use crate::wasm::dynamic_class::ClassMetadata;

use super::{
    CLASS_ID, MEMBER_ID, RECORD_COMPONENT_INDEX, RECORD_COMPONENT_OWNER, parameters::EXECUTABLE,
};
pub(in crate::wasm::bytecode) use plan::{Plan, type_factory};
use types::Class as Generic;

const TYPE_ARRAY: &str = "[Ljava/lang/reflect/Type;";
const VARIABLE_ARRAY: &str = "[Ljava/lang/reflect/TypeVariable;";
const CLASS_ARRAY: &str = "[Ljava/lang/Class;";
const ANNOTATED: &str = "()Ljava/lang/reflect/AnnotatedType;";
const ANNOTATED_ARRAY: &str = "[Ljava/lang/reflect/AnnotatedType;";
const ANNOTATED_TYPES: &str = "()[Ljava/lang/reflect/AnnotatedType;";
const ANNOTATION_ARRAY: &str = "[Ljava/lang/annotation/Annotation;";

#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(in crate::wasm::bytecode) enum Annotated {
    Superclass,
    Interfaces,
    Field,
    Return,
    Receiver,
    Parameter,
    Formals,
    Exceptions,
    Component,
    Bounds,
}

#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(in crate::wasm::bytecode) enum Query {
    Superclass,
    Interfaces,
    RawInterfaces,
    ClassVariables,
    FieldType,
    Return,
    Formals,
    Exceptions,
    RawExceptions,
    MemberVariables,
    Parameter,
    Component,
    Bounds,
    VariableAnnotations,
    Annotated(Annotated),
}

impl Query {
    pub(super) fn class_metadata(self) -> Option<ClassMetadata> {
        Some(match self {
            Self::Superclass => ClassMetadata::GenericSuperclass,
            Self::Interfaces => ClassMetadata::GenericInterfaces,
            Self::ClassVariables => ClassMetadata::TypeParameters,
            Self::Annotated(Annotated::Superclass) => ClassMetadata::AnnotatedSuperclass,
            Self::Annotated(Annotated::Interfaces) => ClassMetadata::AnnotatedInterfaces,
            Self::Component => ClassMetadata::RecordComponentType,
            Self::Annotated(Annotated::Component) => ClassMetadata::AnnotatedRecordComponentType,
            _ => return None,
        })
    }

    pub(in crate::wasm::bytecode) fn defined_class(metadata: ClassMetadata) -> Self {
        match metadata {
            ClassMetadata::GenericSuperclass => Self::Superclass,
            ClassMetadata::GenericInterfaces => Self::Interfaces,
            ClassMetadata::TypeParameters => Self::ClassVariables,
            ClassMetadata::AnnotatedSuperclass => Self::Annotated(Annotated::Superclass),
            ClassMetadata::AnnotatedInterfaces => Self::Annotated(Annotated::Interfaces),
            ClassMetadata::RecordComponentType => Self::Component,
            ClassMetadata::AnnotatedRecordComponentType => Self::Annotated(Annotated::Component),
            ClassMetadata::RecordComponents => unreachable!("not a generic reflection query"),
        }
    }

    pub(in crate::wasm::bytecode) fn find(
        class: Builtin,
        name: &str,
        descriptor: &str,
    ) -> Option<Self> {
        ACCESSORS
            .iter()
            .find_map(|&(owner, name_, descriptor_, query)| {
                (owner == class && name_ == name && descriptor_ == descriptor).then_some(query)
            })
            .or_else(|| match (class, name, descriptor) {
                (
                    Builtin::Method | Builtin::ReflectConstructor,
                    "getGenericParameterTypes",
                    "()[Ljava/lang/reflect/Type;",
                ) => Some(Self::Formals),
                (
                    Builtin::Method | Builtin::ReflectConstructor,
                    "getGenericExceptionTypes",
                    "()[Ljava/lang/reflect/Type;",
                ) => Some(Self::Exceptions),
                (
                    Builtin::Method | Builtin::ReflectConstructor,
                    "getExceptionTypes",
                    "()[Ljava/lang/Class;",
                ) => Some(Self::RawExceptions),
                (
                    Builtin::Method | Builtin::ReflectConstructor,
                    "getTypeParameters",
                    "()[Ljava/lang/reflect/TypeVariable;",
                ) => Some(Self::MemberVariables),
                (
                    Builtin::Method | Builtin::ReflectConstructor,
                    "getAnnotatedParameterTypes",
                    ANNOTATED_TYPES,
                ) => Some(Self::Annotated(Annotated::Formals)),
                (
                    Builtin::Method | Builtin::ReflectConstructor,
                    "getAnnotatedExceptionTypes",
                    ANNOTATED_TYPES,
                ) => Some(Self::Annotated(Annotated::Exceptions)),
                (Builtin::Method, "getAnnotatedReceiverType", ANNOTATED) => {
                    Some(Self::Annotated(Annotated::Receiver))
                }
                _ => None,
            })
    }

    pub(in crate::wasm::bytecode) fn result<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
    ) -> Result<Value> {
        let class = match self {
            Self::Annotated(query) if query.array() => linker.classes.load(ANNOTATED_ARRAY)?,
            Self::Annotated(_) => linker
                .classes
                .load_builtin(Builtin::Generic(Generic::Annotated)),
            Self::RawInterfaces | Self::RawExceptions => linker.classes.load(CLASS_ARRAY)?,
            Self::Interfaces | Self::Formals | Self::Exceptions | Self::Bounds => {
                linker.classes.load(TYPE_ARRAY)?
            }
            Self::ClassVariables | Self::MemberVariables => linker.classes.load(VARIABLE_ARRAY)?,
            Self::VariableAnnotations => linker.classes.load(ANNOTATION_ARRAY)?,
            _ => linker.classes.load_builtin(Builtin::Generic(Generic::Type)),
        };
        Ok(Value::Ref(class))
    }

    pub(in crate::wasm::bytecode) fn indexed(self) -> bool {
        matches!(
            self,
            Self::Parameter
                | Self::Component
                | Self::Annotated(Annotated::Parameter | Annotated::Component)
        )
    }

    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        receiver: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        use wasm_encoder::HeapType;
        if self == Self::RawInterfaces {
            code.extend([W::LocalGet(0), W::Call(linker.raw_class_interfaces())]);
            return Ok(());
        }
        match self {
            Self::Superclass
            | Self::Interfaces
            | Self::ClassVariables
            | Self::Annotated(Annotated::Superclass | Annotated::Interfaces) => {
                field(receiver, CLASS_ID, 0, code)
            }
            Self::Parameter | Self::Annotated(Annotated::Parameter) => {
                let executable = linker.classes.load_builtin(Builtin::Executable);
                field(receiver, EXECUTABLE, 0, code);
                code.extend([
                    W::RefCastNonNull(HeapType::Concrete(executable)),
                    W::StructGet {
                        struct_type_index: executable,
                        field_index: MEMBER_ID,
                    },
                ]);
                field(receiver, super::parameters::INDEX, 0, code);
            }
            Self::Component | Self::Annotated(Annotated::Component) => {
                let mirror = linker.classes.load_builtin(Builtin::Class);
                field(receiver, RECORD_COMPONENT_OWNER, 0, code);
                code.extend([
                    W::RefCastNonNull(HeapType::Concrete(mirror)),
                    W::StructGet {
                        struct_type_index: mirror,
                        field_index: CLASS_ID,
                    },
                ]);
                field(receiver, RECORD_COMPONENT_INDEX, 0, code);
            }
            Self::Bounds | Self::Annotated(Annotated::Bounds) | Self::VariableAnnotations => {
                unreachable!("type variable queries use their own ID")
            }
            _ => {
                linker.enable_reflection()?;
                field(receiver, MEMBER_ID, 0, code);
            }
        }
        code.push(W::Call(linker.generic_query(self)));
        Ok(())
    }
}

impl Annotated {
    fn array(self) -> bool {
        matches!(
            self,
            Self::Interfaces | Self::Formals | Self::Exceptions | Self::Bounds
        )
    }
}

const ACCESSORS: &[(Builtin, &str, &str, Query)] = &[
    (
        Builtin::Class,
        "getAnnotatedSuperclass",
        ANNOTATED,
        Query::Annotated(Annotated::Superclass),
    ),
    (
        Builtin::Class,
        "getAnnotatedInterfaces",
        ANNOTATED_TYPES,
        Query::Annotated(Annotated::Interfaces),
    ),
    (
        Builtin::Field,
        "getAnnotatedType",
        ANNOTATED,
        Query::Annotated(Annotated::Field),
    ),
    (
        Builtin::Executable,
        "getAnnotatedReturnType",
        ANNOTATED,
        Query::Annotated(Annotated::Return),
    ),
    (
        Builtin::Method,
        "getAnnotatedReturnType",
        ANNOTATED,
        Query::Annotated(Annotated::Return),
    ),
    (
        Builtin::ReflectConstructor,
        "getAnnotatedReturnType",
        ANNOTATED,
        Query::Annotated(Annotated::Return),
    ),
    (
        Builtin::Executable,
        "getAnnotatedReceiverType",
        ANNOTATED,
        Query::Annotated(Annotated::Receiver),
    ),
    (
        Builtin::ReflectConstructor,
        "getAnnotatedReceiverType",
        ANNOTATED,
        Query::Annotated(Annotated::Receiver),
    ),
    (
        Builtin::Executable,
        "getAnnotatedParameterTypes",
        ANNOTATED_TYPES,
        Query::Annotated(Annotated::Formals),
    ),
    (
        Builtin::Executable,
        "getAnnotatedExceptionTypes",
        ANNOTATED_TYPES,
        Query::Annotated(Annotated::Exceptions),
    ),
    (
        Builtin::ReflectParameter,
        "getAnnotatedType",
        ANNOTATED,
        Query::Annotated(Annotated::Parameter),
    ),
    (
        Builtin::RecordComponent,
        "getAnnotatedType",
        ANNOTATED,
        Query::Annotated(Annotated::Component),
    ),
    (
        Builtin::Class,
        "getGenericSuperclass",
        "()Ljava/lang/reflect/Type;",
        Query::Superclass,
    ),
    (
        Builtin::Class,
        "getGenericInterfaces",
        "()[Ljava/lang/reflect/Type;",
        Query::Interfaces,
    ),
    (
        Builtin::Class,
        "getInterfaces",
        "()[Ljava/lang/Class;",
        Query::RawInterfaces,
    ),
    (
        Builtin::Class,
        "getTypeParameters",
        "()[Ljava/lang/reflect/TypeVariable;",
        Query::ClassVariables,
    ),
    (
        Builtin::Field,
        "getGenericType",
        "()Ljava/lang/reflect/Type;",
        Query::FieldType,
    ),
    (
        Builtin::Method,
        "getGenericReturnType",
        "()Ljava/lang/reflect/Type;",
        Query::Return,
    ),
    (
        Builtin::Executable,
        "getGenericParameterTypes",
        "()[Ljava/lang/reflect/Type;",
        Query::Formals,
    ),
    (
        Builtin::Executable,
        "getGenericExceptionTypes",
        "()[Ljava/lang/reflect/Type;",
        Query::Exceptions,
    ),
    (
        Builtin::Executable,
        "getExceptionTypes",
        "()[Ljava/lang/Class;",
        Query::RawExceptions,
    ),
    (
        Builtin::Executable,
        "getTypeParameters",
        "()[Ljava/lang/reflect/TypeVariable;",
        Query::MemberVariables,
    ),
    (
        Builtin::ReflectParameter,
        "getParameterizedType",
        "()Ljava/lang/reflect/Type;",
        Query::Parameter,
    ),
    (
        Builtin::RecordComponent,
        "getGenericType",
        "()Ljava/lang/reflect/Type;",
        Query::Component,
    ),
];

pub(super) fn signatures(class: Builtin) -> impl Iterator<Item = (&'static str, &'static str)> {
    ACCESSORS
        .iter()
        .filter_map(move |&(owner, name, descriptor, _)| {
            (owner == class).then_some((name, descriptor))
        })
}
