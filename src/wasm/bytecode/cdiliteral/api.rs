#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm::bytecode) enum Class {
    ApplicationScopedLiteral,
    BeforeDestroyedLiteral,
    ConversationScopedLiteral,
    DependentLiteral,
    DestroyedLiteral,
    InitializedLiteral,
    RequestScopedLiteral,
    SessionScopedLiteral,
    AlternativeLiteral,
    AnyLiteral,
    DefaultLiteral,
    SpecializesLiteral,
    TransientReferenceLiteral,
    TypedLiteral,
    VetoedLiteral,
    InjectLiteral,
    NamedLiteral,
    QualifierLiteral,
    SingletonLiteral,
    AnnotationLiteral,
    NonbindingLiteral,
    TypeLiteral,
}
impl Class {
    pub(in crate::wasm::bytecode) const ALL: &[Self] = &[
        Self::ApplicationScopedLiteral,
        Self::BeforeDestroyedLiteral,
        Self::ConversationScopedLiteral,
        Self::DependentLiteral,
        Self::DestroyedLiteral,
        Self::InitializedLiteral,
        Self::RequestScopedLiteral,
        Self::SessionScopedLiteral,
        Self::AlternativeLiteral,
        Self::AnyLiteral,
        Self::DefaultLiteral,
        Self::SpecializesLiteral,
        Self::TransientReferenceLiteral,
        Self::TypedLiteral,
        Self::VetoedLiteral,
        Self::InjectLiteral,
        Self::NamedLiteral,
        Self::QualifierLiteral,
        Self::SingletonLiteral,
        Self::AnnotationLiteral,
        Self::NonbindingLiteral,
        Self::TypeLiteral,
    ];
    pub(in crate::wasm::bytecode) fn name(self) -> &'static str {
        match self {
            Self::ApplicationScopedLiteral => {
                "jakarta/enterprise/context/ApplicationScoped$Literal"
            }
            Self::BeforeDestroyedLiteral => "jakarta/enterprise/context/BeforeDestroyed$Literal",
            Self::ConversationScopedLiteral => {
                "jakarta/enterprise/context/ConversationScoped$Literal"
            }
            Self::DependentLiteral => "jakarta/enterprise/context/Dependent$Literal",
            Self::DestroyedLiteral => "jakarta/enterprise/context/Destroyed$Literal",
            Self::InitializedLiteral => "jakarta/enterprise/context/Initialized$Literal",
            Self::RequestScopedLiteral => "jakarta/enterprise/context/RequestScoped$Literal",
            Self::SessionScopedLiteral => "jakarta/enterprise/context/SessionScoped$Literal",
            Self::AlternativeLiteral => "jakarta/enterprise/inject/Alternative$Literal",
            Self::AnyLiteral => "jakarta/enterprise/inject/Any$Literal",
            Self::DefaultLiteral => "jakarta/enterprise/inject/Default$Literal",
            Self::SpecializesLiteral => "jakarta/enterprise/inject/Specializes$Literal",
            Self::TransientReferenceLiteral => {
                "jakarta/enterprise/inject/TransientReference$Literal"
            }
            Self::TypedLiteral => "jakarta/enterprise/inject/Typed$Literal",
            Self::VetoedLiteral => "jakarta/enterprise/inject/Vetoed$Literal",
            Self::InjectLiteral => "jakarta/enterprise/inject/literal/InjectLiteral",
            Self::NamedLiteral => "jakarta/enterprise/inject/literal/NamedLiteral",
            Self::QualifierLiteral => "jakarta/enterprise/inject/literal/QualifierLiteral",
            Self::SingletonLiteral => "jakarta/enterprise/inject/literal/SingletonLiteral",
            Self::AnnotationLiteral => "jakarta/enterprise/util/AnnotationLiteral",
            Self::NonbindingLiteral => "jakarta/enterprise/util/Nonbinding$Literal",
            Self::TypeLiteral => "jakarta/enterprise/util/TypeLiteral",
        }
    }
    pub(super) fn annotation(self) -> &'static str {
        match self {
            Self::ApplicationScopedLiteral => "jakarta/enterprise/context/ApplicationScoped",
            Self::BeforeDestroyedLiteral => "jakarta/enterprise/context/BeforeDestroyed",
            Self::ConversationScopedLiteral => "jakarta/enterprise/context/ConversationScoped",
            Self::DependentLiteral => "jakarta/enterprise/context/Dependent",
            Self::DestroyedLiteral => "jakarta/enterprise/context/Destroyed",
            Self::InitializedLiteral => "jakarta/enterprise/context/Initialized",
            Self::RequestScopedLiteral => "jakarta/enterprise/context/RequestScoped",
            Self::SessionScopedLiteral => "jakarta/enterprise/context/SessionScoped",
            Self::AlternativeLiteral => "jakarta/enterprise/inject/Alternative",
            Self::AnyLiteral => "jakarta/enterprise/inject/Any",
            Self::DefaultLiteral => "jakarta/enterprise/inject/Default",
            Self::SpecializesLiteral => "jakarta/enterprise/inject/Specializes",
            Self::TransientReferenceLiteral => "jakarta/enterprise/inject/TransientReference",
            Self::TypedLiteral => "jakarta/enterprise/inject/Typed",
            Self::VetoedLiteral => "jakarta/enterprise/inject/Vetoed",
            Self::InjectLiteral => "jakarta/inject/Inject",
            Self::NamedLiteral => "jakarta/inject/Named",
            Self::QualifierLiteral => "jakarta/inject/Qualifier",
            Self::SingletonLiteral => "jakarta/inject/Singleton",
            Self::NonbindingLiteral => "jakarta/enterprise/util/Nonbinding",
            _ => unreachable!(),
        }
    }
}
pub(super) fn entries(kind: Class) -> &'static [(&'static str, &'static str, u16)] {
    match kind {
        Class::ApplicationScopedLiteral => &[("<init>", "()V", 1)],
        Class::BeforeDestroyedLiteral => &[
            (
                "of",
                "(Ljava/lang/Class;)Ljakarta/enterprise/context/BeforeDestroyed$Literal;",
                9,
            ),
            ("value", "()Ljava/lang/Class;", 1),
        ],
        Class::ConversationScopedLiteral => &[("<init>", "()V", 1)],
        Class::DependentLiteral => &[("<init>", "()V", 1)],
        Class::DestroyedLiteral => &[
            (
                "of",
                "(Ljava/lang/Class;)Ljakarta/enterprise/context/Destroyed$Literal;",
                9,
            ),
            ("value", "()Ljava/lang/Class;", 1),
        ],
        Class::InitializedLiteral => &[
            (
                "of",
                "(Ljava/lang/Class;)Ljakarta/enterprise/context/Initialized$Literal;",
                9,
            ),
            ("value", "()Ljava/lang/Class;", 1),
        ],
        Class::RequestScopedLiteral => &[("<init>", "()V", 1)],
        Class::SessionScopedLiteral => &[("<init>", "()V", 1)],
        Class::AlternativeLiteral => &[("<init>", "()V", 1)],
        Class::AnyLiteral => &[("<init>", "()V", 1)],
        Class::DefaultLiteral => &[("<init>", "()V", 1)],
        Class::SpecializesLiteral => &[("<init>", "()V", 1)],
        Class::TransientReferenceLiteral => &[("<init>", "()V", 1)],
        Class::TypedLiteral => &[
            (
                "of",
                "([Ljava/lang/Class;)Ljakarta/enterprise/inject/Typed$Literal;",
                9,
            ),
            ("value", "()[Ljava/lang/Class;", 1),
        ],
        Class::VetoedLiteral => &[("<init>", "()V", 1)],
        Class::InjectLiteral => &[("<init>", "()V", 1)],
        Class::NamedLiteral => &[
            (
                "of",
                "(Ljava/lang/String;)Ljakarta/enterprise/inject/literal/NamedLiteral;",
                9,
            ),
            ("value", "()Ljava/lang/String;", 1),
        ],
        Class::QualifierLiteral => &[("<init>", "()V", 1)],
        Class::SingletonLiteral => &[("<init>", "()V", 1)],
        Class::AnnotationLiteral => &[
            ("<init>", "()V", 4),
            ("annotationType", "()Ljava/lang/Class;", 1),
            ("toString", "()Ljava/lang/String;", 1),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
        ],
        Class::NonbindingLiteral => &[("<init>", "()V", 1)],
        Class::TypeLiteral => &[
            ("<init>", "()V", 4),
            ("getType", "()Ljava/lang/reflect/Type;", 17),
            ("getRawType", "()Ljava/lang/Class;", 17),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("toString", "()Ljava/lang/String;", 1),
        ],
    }
}
pub(crate) fn class_signature(owner: &str) -> Option<&'static str> {
    Some(match owner {
        "jakarta/enterprise/util/TypeLiteral" => {
            "<T:Ljava/lang/Object;>Ljava/lang/Object;Ljava/io/Serializable;"
        }
        "jakarta/enterprise/util/AnnotationLiteral" => {
            "<T::Ljava/lang/annotation/Annotation;>Ljava/lang/Object;Ljava/lang/annotation/Annotation;Ljava/io/Serializable;"
        }
        "jakarta/enterprise/context/ApplicationScoped$Literal" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/enterprise/context/ApplicationScoped;>;Ljakarta/enterprise/context/ApplicationScoped;"
        }
        "jakarta/enterprise/context/BeforeDestroyed$Literal" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/enterprise/context/BeforeDestroyed;>;Ljakarta/enterprise/context/BeforeDestroyed;"
        }
        "jakarta/enterprise/context/ConversationScoped$Literal" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/enterprise/context/ConversationScoped;>;Ljakarta/enterprise/context/ConversationScoped;"
        }
        "jakarta/enterprise/context/Dependent$Literal" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/enterprise/context/Dependent;>;Ljakarta/enterprise/context/Dependent;"
        }
        "jakarta/enterprise/context/Destroyed$Literal" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/enterprise/context/Destroyed;>;Ljakarta/enterprise/context/Destroyed;"
        }
        "jakarta/enterprise/context/Initialized$Literal" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/enterprise/context/Initialized;>;Ljakarta/enterprise/context/Initialized;"
        }
        "jakarta/enterprise/context/RequestScoped$Literal" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/enterprise/context/RequestScoped;>;Ljakarta/enterprise/context/RequestScoped;"
        }
        "jakarta/enterprise/context/SessionScoped$Literal" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/enterprise/context/SessionScoped;>;Ljakarta/enterprise/context/SessionScoped;"
        }
        "jakarta/enterprise/inject/Alternative$Literal" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/enterprise/inject/Alternative;>;Ljakarta/enterprise/inject/Alternative;"
        }
        "jakarta/enterprise/inject/Any$Literal" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/enterprise/inject/Any;>;Ljakarta/enterprise/inject/Any;"
        }
        "jakarta/enterprise/inject/Default$Literal" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/enterprise/inject/Default;>;Ljakarta/enterprise/inject/Default;"
        }
        "jakarta/enterprise/inject/Specializes$Literal" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/enterprise/inject/Specializes;>;Ljakarta/enterprise/inject/Specializes;"
        }
        "jakarta/enterprise/inject/TransientReference$Literal" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/enterprise/inject/TransientReference;>;Ljakarta/enterprise/inject/TransientReference;"
        }
        "jakarta/enterprise/inject/Typed$Literal" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/enterprise/inject/Typed;>;Ljakarta/enterprise/inject/Typed;"
        }
        "jakarta/enterprise/inject/Vetoed$Literal" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/enterprise/inject/Vetoed;>;Ljakarta/enterprise/inject/Vetoed;"
        }
        "jakarta/enterprise/inject/literal/InjectLiteral" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/inject/Inject;>;Ljakarta/inject/Inject;"
        }
        "jakarta/enterprise/inject/literal/NamedLiteral" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/inject/Named;>;Ljakarta/inject/Named;"
        }
        "jakarta/enterprise/inject/literal/QualifierLiteral" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/inject/Qualifier;>;Ljakarta/inject/Qualifier;"
        }
        "jakarta/enterprise/inject/literal/SingletonLiteral" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/inject/Singleton;>;Ljakarta/inject/Singleton;"
        }
        "jakarta/enterprise/util/Nonbinding$Literal" => {
            "Ljakarta/enterprise/util/AnnotationLiteral<Ljakarta/enterprise/util/Nonbinding;>;Ljakarta/enterprise/util/Nonbinding;"
        }
        _ => return None,
    })
}
