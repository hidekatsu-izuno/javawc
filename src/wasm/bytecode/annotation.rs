//! Platform annotation types and deferred annotation member errors.

pub(super) mod declarations;
mod errors;
pub(super) mod instances;
pub(super) mod jakarta;
pub(super) mod presence;
pub(super) mod queries;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{Instruction as W, ValType};

use crate::java::classfile::{
    ABSTRACT, ANNOTATION, ENUM, FINAL, INTERFACE, PROTECTED, PUBLIC, STATIC,
};

use super::{
    Body, enums,
    exceptions::{Builtin, PAYLOAD},
    link::Linker,
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Annotation,
    AnnotatedElement,
    GenericDeclaration,
    Documented,
    Inherited,
    Native,
    Repeatable,
    Retention,
    Target,
    Deprecated,
    BeanTransient,
    BeanProperty,
    JavaBean,
    ConstructorProperties,
    ConstructorParameters,
    DescriptorKey,
    MXBean,
    FunctionalInterface,
    Override,
    SupportedOptions,
    SupportedAnnotationTypes,
    SupportedSourceVersion,
    ProcessingGenerated,
    SafeVarargs,
    Serial,
    SuppressWarnings,
    ElementType,
    RetentionPolicy,
    ExceptionProxy,
    EnumConstantProxy,
    EnumConstantMissing,
    TypeMismatch,
    Incomplete,
    AnnotationType,
    FormatError,
    Jakarta(jakarta::Class),
}

use Class::*;

impl Class {
    pub const ALL: &[Self] = &[
        Annotation,
        AnnotatedElement,
        GenericDeclaration,
        Documented,
        Inherited,
        Native,
        Repeatable,
        Retention,
        Target,
        Deprecated,
        BeanTransient,
        BeanProperty,
        JavaBean,
        ConstructorProperties,
        ConstructorParameters,
        DescriptorKey,
        MXBean,
        FunctionalInterface,
        Override,
        SupportedOptions,
        SupportedAnnotationTypes,
        SupportedSourceVersion,
        ProcessingGenerated,
        SafeVarargs,
        Serial,
        SuppressWarnings,
        ElementType,
        RetentionPolicy,
        ExceptionProxy,
        EnumConstantProxy,
        EnumConstantMissing,
        TypeMismatch,
        Incomplete,
        AnnotationType,
        FormatError,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Annotation => "java/lang/annotation/Annotation",
            AnnotatedElement => "java/lang/reflect/AnnotatedElement",
            GenericDeclaration => "java/lang/reflect/GenericDeclaration",
            Documented => "java/lang/annotation/Documented",
            Inherited => "java/lang/annotation/Inherited",
            Native => "java/lang/annotation/Native",
            Repeatable => "java/lang/annotation/Repeatable",
            Retention => "java/lang/annotation/Retention",
            Target => "java/lang/annotation/Target",
            Deprecated => "java/lang/Deprecated",
            BeanTransient => "java/beans/Transient",
            BeanProperty => "java/beans/BeanProperty",
            JavaBean => "java/beans/JavaBean",
            ConstructorParameters => "javax/management/ConstructorParameters",
            DescriptorKey => "javax/management/DescriptorKey",
            MXBean => "javax/management/MXBean",
            ConstructorProperties => "java/beans/ConstructorProperties",
            FunctionalInterface => "java/lang/FunctionalInterface",
            Override => "java/lang/Override",
            Serial => "java/io/Serial",
            SupportedOptions => "javax/annotation/processing/SupportedOptions",
            SupportedAnnotationTypes => "javax/annotation/processing/SupportedAnnotationTypes",
            SupportedSourceVersion => "javax/annotation/processing/SupportedSourceVersion",
            ProcessingGenerated => "javax/annotation/processing/Generated",
            SafeVarargs => "java/lang/SafeVarargs",
            SuppressWarnings => "java/lang/SuppressWarnings",
            ElementType => "java/lang/annotation/ElementType",
            RetentionPolicy => "java/lang/annotation/RetentionPolicy",
            ExceptionProxy => "sun/reflect/annotation/ExceptionProxy",
            EnumConstantProxy => "sun/reflect/annotation/EnumConstantNotPresentExceptionProxy",
            EnumConstantMissing => "java/lang/EnumConstantNotPresentException",
            TypeMismatch => "java/lang/annotation/AnnotationTypeMismatchException",
            Incomplete => "java/lang/annotation/IncompleteAnnotationException",
            AnnotationType => "sun/reflect/annotation/AnnotationType",
            FormatError => "java/lang/annotation/AnnotationFormatError",
            Jakarta(class) => class.name(),
        }
    }

    pub fn constants(self, release: u16) -> Option<&'static [&'static str]> {
        const ELEMENTS: &[&str] = &[
            "TYPE",
            "FIELD",
            "METHOD",
            "PARAMETER",
            "CONSTRUCTOR",
            "LOCAL_VARIABLE",
            "ANNOTATION_TYPE",
            "PACKAGE",
            "TYPE_PARAMETER",
            "TYPE_USE",
            "MODULE",
            "RECORD_COMPONENT",
        ];
        match self {
            ElementType => Some(
                &ELEMENTS[..match release {
                    8 => 10,
                    11 => 11,
                    _ => 12,
                }],
            ),
            RetentionPolicy => Some(&["SOURCE", "CLASS", "RUNTIME"]),
            Jakarta(class) => class.constants(),
            _ => None,
        }
    }

    pub fn is_interface(self) -> bool {
        self.access() & INTERFACE != 0
    }

    fn is_enum(self) -> bool {
        matches!(self, ElementType | RetentionPolicy)
            || matches!(self, Jakarta(class) if class.constants().is_some())
    }

    pub fn parent(self) -> Builtin {
        match self {
            class if class.is_enum() => Builtin::Enum,
            EnumConstantProxy => Builtin::Annotation(ExceptionProxy),
            EnumConstantMissing | TypeMismatch | Incomplete => Builtin::RuntimeException,
            FormatError => Builtin::Error,
            _ => Builtin::Object,
        }
    }

    pub fn interfaces(self) -> Option<Builtin> {
        match self {
            Jakarta(jakarta::Class::NoSql(api)) if api.targets().is_none() => {
                api.parent().map(|parent| Builtin::Annotation(Jakarta(jakarta::Class::NoSql(parent))))
            }
            ExceptionProxy => Some(Builtin::Serializable),
            GenericDeclaration => Some(Builtin::Annotation(AnnotatedElement)),
            class if class.access() & ANNOTATION != 0 => Some(Builtin::Annotation(Annotation)),
            _ => None,
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Jakarta(jakarta::Class::NoSql(api)) if api.targets().is_none() => PUBLIC | INTERFACE | ABSTRACT,
            Annotation
            | AnnotatedElement
            | GenericDeclaration
            | Jakarta(
                jakarta::Class::Provider
                | jakarta::Class::ValidationApi(_)
                | jakarta::Class::ValidationPayload
                | jakarta::Class::ValidationDefault,
            ) => PUBLIC | INTERFACE | ABSTRACT,
            class if class.is_enum() => PUBLIC | FINAL | ENUM,
            ExceptionProxy => PUBLIC | ABSTRACT,
            EnumConstantProxy | EnumConstantMissing | TypeMismatch | Incomplete
            | AnnotationType | FormatError => PUBLIC,
            _ => PUBLIC | INTERFACE | ABSTRACT | ANNOTATION,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            EnumConstantProxy | EnumConstantMissing | TypeMismatch | Incomplete => &[PAYLOAD; 2],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Element(u16),
    PatternFlagValue,
    ValidatorInitialize,
    Values,
    ValueOf,
    ProxyConstructor,
    ProxyException(bool),
    EnumProxyConstructor,
    EnumProxyText,
    ExceptionConstructor,
    ExceptionField(u32),
    InvocationReturnType,
    Present,
}

impl Method {
    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        match class {
            Jakarta(class) => class.method(name, descriptor),
            _ => Self::operation(class, name, descriptor),
        }
    }

    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Annotation, "annotationType", "()Ljava/lang/Class;") => Self::Element(8),
        (Annotation, "equals", "(Ljava/lang/Object;)Z") => Self::Element(8),
        (Annotation, "hashCode", "()I") => Self::Element(8),
        (Annotation, "toString", "()Ljava/lang/String;") => Self::Element(8),
        (AnnotatedElement, "getAnnotation" | "getDeclaredAnnotation", "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;") => Self::Element(8),
        (AnnotatedElement, "getAnnotationsByType" | "getDeclaredAnnotationsByType", "(Ljava/lang/Class;)[Ljava/lang/annotation/Annotation;") => Self::Element(8),
        (AnnotatedElement, "getAnnotations" | "getDeclaredAnnotations", "()[Ljava/lang/annotation/Annotation;") => Self::Element(8),
        (AnnotatedElement, "isAnnotationPresent", "(Ljava/lang/Class;)Z") => Self::Present,
        (GenericDeclaration, "getTypeParameters", "()[Ljava/lang/reflect/TypeVariable;") => Self::Element(8),
        (Target, "value", "()[Ljava/lang/annotation/ElementType;") => Self::Element(8),
        (Retention, "value", "()Ljava/lang/annotation/RetentionPolicy;") => Self::Element(8),
        (Repeatable, "value", "()Ljava/lang/Class;") => Self::Element(8),
        (SupportedOptions | SupportedAnnotationTypes, "value", "()[Ljava/lang/String;") => Self::Element(8),
        (SupportedSourceVersion, "value", "()Ljavax/lang/model/SourceVersion;") => Self::Element(8),
        (ProcessingGenerated, "value", "()[Ljava/lang/String;") => Self::Element(9),
        (ProcessingGenerated, "date" | "comments", "()Ljava/lang/String;") => Self::Element(9),
        (SuppressWarnings | ConstructorProperties, "value", "()[Ljava/lang/String;") => Self::Element(8),
        (Deprecated, "since", "()Ljava/lang/String;") => Self::Element(9),
        (Deprecated, "forRemoval", "()Z") => Self::Element(9),
        (ConstructorParameters, "value", "()[Ljava/lang/String;") => Self::Element(9),
        (DescriptorKey, "value", "()Ljava/lang/String;") => Self::Element(8),
        (BeanTransient | MXBean, "value", "()Z") => Self::Element(8),
        (BeanProperty, "bound" | "expert" | "hidden" | "preferred" | "required" | "visualUpdate", "()Z") => Self::Element(9),
        (BeanProperty, "enumerationValues", "()[Ljava/lang/String;") => Self::Element(9),
        (BeanProperty | JavaBean, "description", "()Ljava/lang/String;") => Self::Element(9),
        (JavaBean, "defaultProperty" | "defaultEventSet", "()Ljava/lang/String;") => Self::Element(9),
        (ElementType, "values", "()[Ljava/lang/annotation/ElementType;") => Self::Values,
        (ElementType, "valueOf", "(Ljava/lang/String;)Ljava/lang/annotation/ElementType;") => Self::ValueOf,
        (RetentionPolicy, "values", "()[Ljava/lang/annotation/RetentionPolicy;") => Self::Values,
        (RetentionPolicy, "valueOf", "(Ljava/lang/String;)Ljava/lang/annotation/RetentionPolicy;") => Self::ValueOf,
        (ExceptionProxy, "<init>", "()V") => Self::ProxyConstructor,
        (ExceptionProxy | EnumConstantProxy, "generateException", "()Ljava/lang/RuntimeException;") => Self::ProxyException(class == ExceptionProxy),
        (EnumConstantProxy, "<init>", "(Ljava/lang/Class;Ljava/lang/String;)V") => Self::EnumProxyConstructor,
        (EnumConstantProxy, "toString", "()Ljava/lang/String;") => Self::EnumProxyText,
        (EnumConstantMissing, "<init>", "(Ljava/lang/Class;Ljava/lang/String;)V") => Self::ExceptionConstructor,
        (EnumConstantMissing, "enumType", "()Ljava/lang/Class;") => Self::ExceptionField(0),
        (EnumConstantMissing, "constantName", "()Ljava/lang/String;") => Self::ExceptionField(1),
        (Incomplete, "<init>", "(Ljava/lang/Class;Ljava/lang/String;)V") => Self::ExceptionConstructor,
        (Incomplete, "annotationType", "()Ljava/lang/Class;") => Self::ExceptionField(0),
        (Incomplete, "elementName", "()Ljava/lang/String;") => Self::ExceptionField(1),
        (TypeMismatch, "<init>", "(Ljava/lang/reflect/Method;Ljava/lang/String;)V") => Self::ExceptionConstructor,
        (TypeMismatch, "element", "()Ljava/lang/reflect/Method;") => Self::ExceptionField(0),
        (TypeMismatch, "foundType", "()Ljava/lang/String;") => Self::ExceptionField(1),
        (AnnotationType, "invocationHandlerReturnType", "(Ljava/lang/Class;)Ljava/lang/Class;") => Self::InvocationReturnType,
    }

    pub fn since(self) -> u16 {
        match self {
            Self::Element(release) => release,
            _ => 8,
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::ProxyException(true) => PROTECTED | ABSTRACT,
            Self::ProxyException(false) => PROTECTED,
            Self::Element(_) => PUBLIC | ABSTRACT,
            Self::Values | Self::ValueOf | Self::InvocationReturnType => PUBLIC | STATIC,
            _ => PUBLIC,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: Class,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let builtin = Builtin::Annotation(class);
        match self {
            Self::Element(_) | Self::ProxyException(true) => code.push(W::Unreachable),
            Self::Values => enums::values(builtin, linker, &mut code)?,
            Self::ValueOf => enums::value_of(builtin, linker, &mut code),
            Self::PatternFlagValue => {
                // The validation API omits java.util.regex.Pattern.LITERAL (bit 4).
                let ordinal =
                    super::documents::virtual_call(Builtin::Enum, "ordinal", "()I", linker)?;
                code.extend([
                    W::I32Const(1),
                    W::LocalGet(0),
                    W::Call(ordinal),
                    W::LocalTee(1),
                    W::LocalGet(1),
                    W::I32Const(4),
                    W::I32GeU,
                    W::I32Add,
                    W::I32Shl,
                    W::End,
                ]);
                return Ok(Body::new([ValType::I32], code));
            }
            Self::ProxyConstructor | Self::ValidatorInitialize => {}
            Self::Present => {
                let call = super::documents::virtual_call(
                    builtin,
                    "getAnnotation",
                    "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(call),
                    W::RefIsNull,
                    W::I32Eqz,
                ]);
            }
            method => return errors::emit(method, class, linker, code),
        }
        code.push(W::End);
        Ok(Body::new([], code))
    }
}
