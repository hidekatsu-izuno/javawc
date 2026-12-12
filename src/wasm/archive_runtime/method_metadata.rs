//! Selects an operation in the Wasm image that owns a reflection table.

pub const INVOCATION_DETAILS: i32 = 0;
pub const LEGACY_QUERIES: u64 = (1 << (Query::Equals as u32 + 1)) - 1;

#[repr(i32)]
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum FieldAccess {
    Read,
    Write,
    Initialize,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Owner {
    Method,
    Constructor,
    Field,
    Parameter,
    TypeVariable,
    AnnotatedType,
}

impl Owner {
    pub const fn class(self) -> &'static str {
        match self {
            Self::Method => "java/lang/reflect/Method",
            Self::Constructor => "java/lang/reflect/Constructor",
            Self::Field => "java/lang/reflect/Field",
            Self::Parameter => "java/lang/reflect/Parameter",
            Self::TypeVariable => "sun/reflect/generics/reflectiveObjects/TypeVariableImpl",
            Self::AnnotatedType => {
                "sun/reflect/annotation/AnnotatedTypeFactory$AnnotatedTypeBaseImpl"
            }
        }
    }

    pub fn of(class: &str) -> Option<Self> {
        match class {
            name if name == Self::Method.class() => Some(Self::Method),
            name if name == Self::Constructor.class() => Some(Self::Constructor),
            name if name == Self::Field.class() => Some(Self::Field),
            name if name == Self::Parameter.class() => Some(Self::Parameter),
            name if name == Self::TypeVariable.class() => Some(Self::TypeVariable),
            name if name == Self::AnnotatedType.class() => Some(Self::AnnotatedType),
            "sun/reflect/annotation/AnnotatedTypeFactory$AnnotatedArrayTypeImpl"
            | "sun/reflect/annotation/AnnotatedTypeFactory$AnnotatedParameterizedTypeImpl"
            | "sun/reflect/annotation/AnnotatedTypeFactory$AnnotatedWildcardTypeImpl"
            | "sun/reflect/annotation/AnnotatedTypeFactory$AnnotatedTypeVariableImpl" => {
                Some(Self::AnnotatedType)
            }
            _ => None,
        }
    }

    pub fn queries(self, release: u16) -> impl Iterator<Item = Query> {
        Query::ALL.into_iter().filter(move |&query| {
            use Query::*;
            match self {
                Self::Method => {
                    !matches!(
                        query,
                        Bounds
                            | AnnotatedBounds
                            | ParameterizedType
                            | AnnotatedType
                            | GenericType
                            | FieldType
                            | EnumConstant
                    ) && (query != AccessFlags || release >= 20)
                }
                Self::Constructor => {
                    matches!(
                        query,
                        Name | Owner
                            | ParameterTypes
                            | Parameters
                            | Modifiers
                            | Count
                            | Hash
                            | Synthetic
                            | VarArgs
                            | Text
                            | GenericText
                            | Equals
                    ) || query.executable_metadata(self).is_some()
                }
                Self::Field => {
                    matches!(
                        query,
                        Name | Owner
                            | FieldType
                            | Modifiers
                            | Hash
                            | Synthetic
                            | EnumConstant
                            | Text
                            | GenericText
                            | Equals
                    ) || query == AccessFlags && release >= 20
                        || query.field_metadata().is_some()
                }
                Self::Parameter => {
                    matches!(query, ParameterizedType | AnnotatedType | Text | Equals)
                        || (query.annotation() && query != AnnotationPresent)
                }
                Self::TypeVariable => {
                    query.annotation() || matches!(query, Bounds | AnnotatedBounds)
                }
                Self::AnnotatedType => query.annotation(),
            }
        })
    }

    pub fn find(self, release: u16, name: &str, descriptor: &str) -> Option<Query> {
        self.queries(release)
            .find(|query| query.signature() == (name, descriptor))
    }
}

// These selectors are part of the Wasm import ABI. Append new queries.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[repr(i32)]
pub enum Query {
    Name = 1,
    Owner,
    ReturnType,
    ParameterTypes,
    ExceptionTypes,
    Parameters,
    Modifiers,
    Count,
    Hash,
    Bridge,
    Synthetic,
    VarArgs,
    Default,
    AccessFlags,
    Text,
    Equals,
    GenericReturn,
    GenericParameters,
    GenericExceptions,
    TypeParameters,
    AnnotatedReturn,
    AnnotatedReceiver,
    AnnotatedParameters,
    AnnotatedExceptions,
    GenericText,
    ParameterAnnotations,
    DeclaredAnnotations,
    Annotations,
    DeclaredAnnotation,
    Annotation,
    DeclaredAnnotationsByType,
    AnnotationsByType,
    AnnotationPresent,
    DefaultValue,
    Bounds,
    AnnotatedBounds,
    ParameterizedType,
    AnnotatedType,
    GenericType,
    FieldType,
    EnumConstant,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum FieldMetadata {
    GenericType,
    AnnotatedType,
    Annotations,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ExecutableMetadata {
    GenericParameters,
    AnnotatedParameters,
    ParameterAnnotations,
    DeclarationAnnotations,
    Getter(Query),
}

impl ExecutableMetadata {
    pub fn queries(self, executable: Owner) -> impl Iterator<Item = (Owner, Query)> {
        [executable, Owner::Parameter]
            .into_iter()
            .flat_map(move |owner| {
                Query::ALL.into_iter().filter_map(move |query| {
                    (query.executable_metadata(owner) == Some(self)).then_some((owner, query))
                })
            })
    }
}

impl FieldMetadata {
    pub fn queries(self) -> impl Iterator<Item = Query> {
        Query::ALL
            .into_iter()
            .filter(move |query| query.field_metadata() == Some(self))
    }
}

impl Query {
    const ALL: [Self; 41] = [
        Self::Name,
        Self::Owner,
        Self::ReturnType,
        Self::ParameterTypes,
        Self::ExceptionTypes,
        Self::Parameters,
        Self::Modifiers,
        Self::Count,
        Self::Hash,
        Self::Bridge,
        Self::Synthetic,
        Self::VarArgs,
        Self::Default,
        Self::AccessFlags,
        Self::Text,
        Self::Equals,
        Self::GenericReturn,
        Self::GenericParameters,
        Self::GenericExceptions,
        Self::TypeParameters,
        Self::AnnotatedReturn,
        Self::AnnotatedReceiver,
        Self::AnnotatedParameters,
        Self::AnnotatedExceptions,
        Self::GenericText,
        Self::ParameterAnnotations,
        Self::DeclaredAnnotations,
        Self::Annotations,
        Self::DeclaredAnnotation,
        Self::Annotation,
        Self::DeclaredAnnotationsByType,
        Self::AnnotationsByType,
        Self::AnnotationPresent,
        Self::DefaultValue,
        Self::Bounds,
        Self::AnnotatedBounds,
        Self::ParameterizedType,
        Self::AnnotatedType,
        Self::GenericType,
        Self::FieldType,
        Self::EnumConstant,
    ];

    pub fn signature(self) -> (&'static str, &'static str) {
        match self {
            Self::FieldType => ("getType", "()Ljava/lang/Class;"),
            Self::EnumConstant => ("isEnumConstant", "()Z"),
            Self::Name => ("getName", "()Ljava/lang/String;"),
            Self::Owner => ("getDeclaringClass", "()Ljava/lang/Class;"),
            Self::ReturnType => ("getReturnType", "()Ljava/lang/Class;"),
            Self::ParameterTypes => ("getParameterTypes", "()[Ljava/lang/Class;"),
            Self::ExceptionTypes => ("getExceptionTypes", "()[Ljava/lang/Class;"),
            Self::Parameters => ("getParameters", "()[Ljava/lang/reflect/Parameter;"),
            Self::Modifiers => ("getModifiers", "()I"),
            Self::Count => ("getParameterCount", "()I"),
            Self::Hash => ("hashCode", "()I"),
            Self::Bridge => ("isBridge", "()Z"),
            Self::Synthetic => ("isSynthetic", "()Z"),
            Self::VarArgs => ("isVarArgs", "()Z"),
            Self::Default => ("isDefault", "()Z"),
            Self::AccessFlags => ("accessFlags", "()Ljava/util/Set;"),
            Self::Text => ("toString", "()Ljava/lang/String;"),
            Self::Equals => ("equals", "(Ljava/lang/Object;)Z"),
            Self::GenericReturn => ("getGenericReturnType", "()Ljava/lang/reflect/Type;"),
            Self::GenericParameters => ("getGenericParameterTypes", "()[Ljava/lang/reflect/Type;"),
            Self::GenericExceptions => ("getGenericExceptionTypes", "()[Ljava/lang/reflect/Type;"),
            Self::TypeParameters => ("getTypeParameters", "()[Ljava/lang/reflect/TypeVariable;"),
            Self::AnnotatedReturn => (
                "getAnnotatedReturnType",
                "()Ljava/lang/reflect/AnnotatedType;",
            ),
            Self::AnnotatedReceiver => (
                "getAnnotatedReceiverType",
                "()Ljava/lang/reflect/AnnotatedType;",
            ),
            Self::AnnotatedParameters => (
                "getAnnotatedParameterTypes",
                "()[Ljava/lang/reflect/AnnotatedType;",
            ),
            Self::AnnotatedExceptions => (
                "getAnnotatedExceptionTypes",
                "()[Ljava/lang/reflect/AnnotatedType;",
            ),
            Self::GenericText => ("toGenericString", "()Ljava/lang/String;"),
            Self::ParameterAnnotations => (
                "getParameterAnnotations",
                "()[[Ljava/lang/annotation/Annotation;",
            ),
            Self::DeclaredAnnotations => (
                "getDeclaredAnnotations",
                "()[Ljava/lang/annotation/Annotation;",
            ),
            Self::Annotations => ("getAnnotations", "()[Ljava/lang/annotation/Annotation;"),
            Self::DeclaredAnnotation => (
                "getDeclaredAnnotation",
                "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;",
            ),
            Self::Annotation => (
                "getAnnotation",
                "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;",
            ),
            Self::DeclaredAnnotationsByType => (
                "getDeclaredAnnotationsByType",
                "(Ljava/lang/Class;)[Ljava/lang/annotation/Annotation;",
            ),
            Self::AnnotationsByType => (
                "getAnnotationsByType",
                "(Ljava/lang/Class;)[Ljava/lang/annotation/Annotation;",
            ),
            Self::AnnotationPresent => ("isAnnotationPresent", "(Ljava/lang/Class;)Z"),
            Self::DefaultValue => ("getDefaultValue", "()Ljava/lang/Object;"),
            Self::Bounds => ("getBounds", "()[Ljava/lang/reflect/Type;"),
            Self::AnnotatedBounds => ("getAnnotatedBounds", "()[Ljava/lang/reflect/AnnotatedType;"),
            Self::ParameterizedType => ("getParameterizedType", "()Ljava/lang/reflect/Type;"),
            Self::AnnotatedType => ("getAnnotatedType", "()Ljava/lang/reflect/AnnotatedType;"),
            Self::GenericType => ("getGenericType", "()Ljava/lang/reflect/Type;"),
        }
    }

    pub fn from_id(id: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|&query| query as i32 == id)
    }

    pub fn bit(self) -> u64 {
        1 << self as i32
    }

    pub fn has_operand(self) -> bool {
        !self.signature().1.starts_with("()")
    }

    pub fn annotation(self) -> bool {
        matches!(
            self,
            Self::DeclaredAnnotations
                | Self::Annotations
                | Self::DeclaredAnnotation
                | Self::Annotation
                | Self::DeclaredAnnotationsByType
                | Self::AnnotationsByType
                | Self::AnnotationPresent
        )
    }

    pub const DECLARED_ANNOTATIONS: [Self; 3] = [
        Self::DeclaredAnnotations,
        Self::DeclaredAnnotation,
        Self::DeclaredAnnotationsByType,
    ];

    pub fn scalar(self) -> bool {
        self.signature().1.ends_with(['I', 'Z'])
    }

    pub fn field_metadata(self) -> Option<FieldMetadata> {
        match self {
            Self::GenericType => Some(FieldMetadata::GenericType),
            Self::AnnotatedType => Some(FieldMetadata::AnnotatedType),
            query if query.annotation() => Some(FieldMetadata::Annotations),
            _ => None,
        }
    }

    pub fn executable_metadata(self, owner: Owner) -> Option<ExecutableMetadata> {
        use ExecutableMetadata as Metadata;
        match owner {
            Owner::Parameter => match self {
                Self::ParameterizedType => Some(Metadata::GenericParameters),
                Self::AnnotatedType => Some(Metadata::AnnotatedParameters),
                query if query.annotation() && query != Self::AnnotationPresent => {
                    Some(Metadata::ParameterAnnotations)
                }
                _ => None,
            },
            Owner::Method | Owner::Constructor => match self {
                Self::GenericParameters => Some(Metadata::GenericParameters),
                Self::AnnotatedParameters => Some(Metadata::AnnotatedParameters),
                Self::ParameterAnnotations => Some(Metadata::ParameterAnnotations),
                query if query.annotation() => Some(Metadata::DeclarationAnnotations),
                Self::GenericReturn | Self::DefaultValue if owner == Owner::Method => {
                    Some(Metadata::Getter(self))
                }
                Self::ExceptionTypes
                | Self::GenericExceptions
                | Self::TypeParameters
                | Self::AnnotatedReturn
                | Self::AnnotatedReceiver
                | Self::AnnotatedExceptions => Some(Metadata::Getter(self)),
                _ => None,
            },
            _ => None,
        }
    }
}
