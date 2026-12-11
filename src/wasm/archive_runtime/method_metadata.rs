//! Selects an operation in the Wasm image that owns a reflection table.

pub const INVOCATION_DETAILS: i32 = 0;
pub const LEGACY_QUERIES: u64 = (1 << (Query::Equals as u32 + 1)) - 1;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Owner {
    Method,
    TypeVariable,
}

impl Owner {
    pub const fn class(self) -> &'static str {
        match self {
            Self::Method => "java/lang/reflect/Method",
            Self::TypeVariable => "sun/reflect/generics/reflectiveObjects/TypeVariableImpl",
        }
    }

    pub fn of(class: &str) -> Option<Self> {
        [Self::Method, Self::TypeVariable]
            .into_iter()
            .find(|owner| owner.class() == class)
    }

    pub fn queries(self, release: u16) -> impl Iterator<Item = Query> {
        Query::ALL.into_iter().filter(move |&query| {
            use Query::*;
            match self {
                Self::Method => !matches!(query, Bounds | AnnotatedBounds)
                    && (query != AccessFlags || release >= 20),
                Self::TypeVariable => matches!(query,
                    Bounds | AnnotatedBounds | DeclaredAnnotations | Annotations
                    | DeclaredAnnotation | Annotation | DeclaredAnnotationsByType
                    | AnnotationsByType | AnnotationPresent),
            }
        })
    }

    pub fn find(self, release: u16, name: &str, descriptor: &str) -> Option<Query> {
        self.queries(release)
            .find(|query| query.signature() == (name, descriptor))
    }
}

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
}

impl Query {
    const ALL: [Self; 36] = [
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
    ];

    pub fn signature(self) -> (&'static str, &'static str) {
        match self {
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
            Self::AnnotatedReturn => ("getAnnotatedReturnType", "()Ljava/lang/reflect/AnnotatedType;"),
            Self::AnnotatedReceiver => ("getAnnotatedReceiverType", "()Ljava/lang/reflect/AnnotatedType;"),
            Self::AnnotatedParameters => ("getAnnotatedParameterTypes", "()[Ljava/lang/reflect/AnnotatedType;"),
            Self::AnnotatedExceptions => ("getAnnotatedExceptionTypes", "()[Ljava/lang/reflect/AnnotatedType;"),
            Self::GenericText => ("toGenericString", "()Ljava/lang/String;"),
            Self::ParameterAnnotations => ("getParameterAnnotations", "()[[Ljava/lang/annotation/Annotation;"),
            Self::DeclaredAnnotations => ("getDeclaredAnnotations", "()[Ljava/lang/annotation/Annotation;"),
            Self::Annotations => ("getAnnotations", "()[Ljava/lang/annotation/Annotation;"),
            Self::DeclaredAnnotation => ("getDeclaredAnnotation", "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;"),
            Self::Annotation => ("getAnnotation", "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;"),
            Self::DeclaredAnnotationsByType => ("getDeclaredAnnotationsByType", "(Ljava/lang/Class;)[Ljava/lang/annotation/Annotation;"),
            Self::AnnotationsByType => ("getAnnotationsByType", "(Ljava/lang/Class;)[Ljava/lang/annotation/Annotation;"),
            Self::AnnotationPresent => ("isAnnotationPresent", "(Ljava/lang/Class;)Z"),
            Self::DefaultValue => ("getDefaultValue", "()Ljava/lang/Object;"),
            Self::Bounds => ("getBounds", "()[Ljava/lang/reflect/Type;"),
            Self::AnnotatedBounds => ("getAnnotatedBounds", "()[Ljava/lang/reflect/AnnotatedType;"),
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

    pub fn scalar(self) -> bool {
        self.signature().1.ends_with(['I', 'Z'])
    }
}
