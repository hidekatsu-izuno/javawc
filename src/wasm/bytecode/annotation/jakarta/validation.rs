//! Jakarta Validation 3.1 built-in constraints and their repeatable containers.
//! Keep the type names, element descriptors and message keys together so
//! the metadata reader and annotation proxies agree without an API JAR.
use super::{Class, DefaultValue, DefaultValue::*, STRING};

type Element = (&'static str, &'static str, DefaultValue);
const FLAGS: &str = "()[Ljakarta/validation/constraints/Pattern$Flag;";
const CLASSES: &str = "()[Ljava/lang/Class;";

macro_rules! constraints {
    ($($kind:ident $([$($field:expr),* $(,)?])?),* $(,)?) => {
        #[derive(Clone, Copy, Eq, PartialEq)]
        pub(in crate::wasm::bytecode) enum Standard { $($kind),* }

        pub(super) const TYPES: &[Class] = &[
            $(Class::Validation(Standard::$kind, false), Class::Validation(Standard::$kind, true)),*
        ];

        impl Standard {
            pub(super) fn name(self, list: bool) -> &'static str {
                match (self, list) {
                    $((Self::$kind, false) => concat!("jakarta/validation/constraints/",stringify!($kind)),
                      (Self::$kind, true) => concat!("jakarta/validation/constraints/",stringify!($kind),"$List"),)*
                }
            }

            pub(super) fn elements(self, list: bool) -> &'static [Element] {
                match (self, list) {
                    $((Self::$kind, true) => &[
                        ("value",concat!("()[Ljakarta/validation/constraints/",stringify!($kind),";"), Required)
                    ],
                    (Self::$kind, false) => &[
                        ("message", STRING, Text(concat!("{jakarta.validation.constraints.",stringify!($kind),".message}"))),
                        ("groups", CLASSES, EmptyArray),
                        ("payload", CLASSES, EmptyArray),
                        $($($field,)*)?
                    ],)*
                }
            }
        }
    }
}

constraints! {
    AssertFalse,
    AssertTrue,
    DecimalMax [("value", STRING, Required), ("inclusive","()Z",True)],
    DecimalMin [("value", STRING, Required), ("inclusive","()Z",True)],
    Digits [("integer","()I",Required), ("fraction","()I",Required)],
    Email [("regexp",STRING,Text(".*")), ("flags", FLAGS, EmptyArray)],
    Future,
    FutureOrPresent,
    Max [("value","()J",Required)],
    Min [("value","()J",Required)],
    Negative,
    NegativeOrZero,
    NotBlank,
    NotEmpty,
    NotNull,
    Null,
    Past,
    PastOrPresent,
    Pattern [("regexp",STRING,Required), ("flags", FLAGS, EmptyArray)],
    Positive,
    PositiveOrZero,
    Size [("min","()I",Integer(0)), ("max","()I",Integer(i32::MAX))],
}

// Interface methods have no annotation defaults. Reuse the descriptor table
// used for jakarta.inject.Provider. Context builder return types encode which
// operations are legal at each step of a custom constraint violation.
macro_rules! interfaces {
    ($($kind:ident => $name:literal [$($method:expr),* $(,)?]),* $(,)?) => {
        #[derive(Clone, Copy, Eq, PartialEq)]
        pub(in crate::wasm::bytecode) enum Interface { $($kind),* }

        pub(super) const INTERFACES: &[Class] = &[
            $(Class::ValidationApi(Interface::$kind)),*
        ];

        impl Interface {
            pub(super) fn name(self) -> &'static str {
                match self { $(Self::$kind => concat!("jakarta/validation/",$name)),* }
            }
            pub(super) fn elements(self) -> &'static [Element] {
                match self { $(Self::$kind => &[$($method),*]),* }
            }
        }
    }
}

const ADD_PROPERTY_NODE: Element = (
    "addPropertyNode",
    "(Ljava/lang/String;)Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder$NodeBuilderCustomizableContext;",
    Required,
);
const ADD_BEAN_NODE: Element = (
    "addBeanNode",
    "()Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder$LeafNodeBuilderCustomizableContext;",
    Required,
);
const ADD_CONTAINER_ELEMENT_NODE: Element = (
    "addContainerElementNode",
    "(Ljava/lang/String;Ljava/lang/Class;Ljava/lang/Integer;)Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder$ContainerElementNodeBuilderCustomizableContext;",
    Required,
);
const ADD_CONSTRAINT_VIOLATION: Element = (
    "addConstraintViolation",
    "()Ljakarta/validation/ConstraintValidatorContext;",
    Required,
);
const ADD_NODE: Element = (
    "addNode",
    "(Ljava/lang/String;)Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder$NodeBuilderCustomizableContext;",
    Required,
);

interfaces! {
    ValueExtractor => "valueextraction/ValueExtractor" [
        ("extractValues","(Ljava/lang/Object;Ljakarta/validation/valueextraction/ValueExtractor$ValueReceiver;)V", Required),
    ],
    ValueReceiver => "valueextraction/ValueExtractor$ValueReceiver" [
        ("value","(Ljava/lang/String;Ljava/lang/Object;)V",Required),
        ("iterableValue","(Ljava/lang/String;Ljava/lang/Object;)V",Required),
        ("indexedValue","(Ljava/lang/String;ILjava/lang/Object;)V",Required),
        ("keyedValue","(Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;)V",Required),
    ],
    ConstraintValidator => "ConstraintValidator" [
        ("initialize", "(Ljava/lang/annotation/Annotation;)V", Required),
        ("isValid", "(Ljava/lang/Object;Ljakarta/validation/ConstraintValidatorContext;)Z", Required),
    ],
    ConstraintValidatorFactory => "ConstraintValidatorFactory" [
        ("getInstance", "(Ljava/lang/Class;)Ljakarta/validation/ConstraintValidator;", Required),
        ("releaseInstance", "(Ljakarta/validation/ConstraintValidator;)V", Required),
    ],
    ClockProvider => "ClockProvider" [
        ("getClock", "()Ljava/time/Clock;", Required),
    ],
    ContainerElementNodeBuilderCustomizableContext => "ConstraintValidatorContext$ConstraintViolationBuilder$ContainerElementNodeBuilderCustomizableContext" [
        ("inIterable", "()Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder$ContainerElementNodeContextBuilder;", Required),
        ADD_PROPERTY_NODE,
        ADD_BEAN_NODE,
        ADD_CONTAINER_ELEMENT_NODE,
        ADD_CONSTRAINT_VIOLATION,
    ],
    ContainerElementNodeBuilderDefinedContext => "ConstraintValidatorContext$ConstraintViolationBuilder$ContainerElementNodeBuilderDefinedContext" [
        ADD_PROPERTY_NODE,
        ADD_BEAN_NODE,
        ADD_CONTAINER_ELEMENT_NODE,
        ADD_CONSTRAINT_VIOLATION,
    ],
    ContainerElementNodeContextBuilder => "ConstraintValidatorContext$ConstraintViolationBuilder$ContainerElementNodeContextBuilder" [
        ("atKey", "(Ljava/lang/Object;)Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder$ContainerElementNodeBuilderDefinedContext;", Required),
        ("atIndex", "(Ljava/lang/Integer;)Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder$ContainerElementNodeBuilderDefinedContext;", Required),
        ADD_PROPERTY_NODE,
        ADD_BEAN_NODE,
        ADD_CONTAINER_ELEMENT_NODE,
        ADD_CONSTRAINT_VIOLATION,
    ],
    LeafNodeBuilderCustomizableContext => "ConstraintValidatorContext$ConstraintViolationBuilder$LeafNodeBuilderCustomizableContext" [
        ("inIterable", "()Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder$LeafNodeContextBuilder;", Required),
        ("inContainer", "(Ljava/lang/Class;Ljava/lang/Integer;)Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder$LeafNodeBuilderCustomizableContext;", Required),
        ADD_CONSTRAINT_VIOLATION,
    ],
    LeafNodeBuilderDefinedContext => "ConstraintValidatorContext$ConstraintViolationBuilder$LeafNodeBuilderDefinedContext" [
        ADD_CONSTRAINT_VIOLATION,
    ],
    LeafNodeContextBuilder => "ConstraintValidatorContext$ConstraintViolationBuilder$LeafNodeContextBuilder" [
        ("atKey", "(Ljava/lang/Object;)Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder$LeafNodeBuilderDefinedContext;", Required),
        ("atIndex", "(Ljava/lang/Integer;)Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder$LeafNodeBuilderDefinedContext;", Required),
        ADD_CONSTRAINT_VIOLATION,
    ],
    NodeBuilderCustomizableContext => "ConstraintValidatorContext$ConstraintViolationBuilder$NodeBuilderCustomizableContext" [
        ("inIterable", "()Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder$NodeContextBuilder;", Required),
        ("inContainer", "(Ljava/lang/Class;Ljava/lang/Integer;)Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder$NodeBuilderCustomizableContext;", Required),
        ADD_NODE,
        ADD_PROPERTY_NODE,
        ADD_BEAN_NODE,
        ADD_CONTAINER_ELEMENT_NODE,
        ADD_CONSTRAINT_VIOLATION,
    ],
    NodeBuilderDefinedContext => "ConstraintValidatorContext$ConstraintViolationBuilder$NodeBuilderDefinedContext" [
        ADD_NODE,
        ADD_PROPERTY_NODE,
        ADD_BEAN_NODE,
        ADD_CONTAINER_ELEMENT_NODE,
        ADD_CONSTRAINT_VIOLATION,
    ],
    NodeContextBuilder => "ConstraintValidatorContext$ConstraintViolationBuilder$NodeContextBuilder" [
        ("atKey", "(Ljava/lang/Object;)Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder$NodeBuilderDefinedContext;", Required),
        ("atIndex", "(Ljava/lang/Integer;)Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder$NodeBuilderDefinedContext;", Required),
        ADD_NODE,
        ADD_PROPERTY_NODE,
        ADD_BEAN_NODE,
        ADD_CONTAINER_ELEMENT_NODE,
        ADD_CONSTRAINT_VIOLATION,
    ],
    ConstraintViolationBuilder => "ConstraintValidatorContext$ConstraintViolationBuilder" [
        ("addNode", "(Ljava/lang/String;)Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder$NodeBuilderDefinedContext;", Required),
        ADD_PROPERTY_NODE,
        ADD_BEAN_NODE,
        ADD_CONTAINER_ELEMENT_NODE,
        ("addParameterNode", "(I)Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder$NodeBuilderDefinedContext;", Required),
        ADD_CONSTRAINT_VIOLATION,
    ],
    ConstraintValidatorContext => "ConstraintValidatorContext" [
        ("disableDefaultConstraintViolation", "()V", Required),
        ("getDefaultConstraintMessageTemplate", "()Ljava/lang/String;", Required),
        ("getClockProvider", "()Ljakarta/validation/ClockProvider;", Required),
        ("buildConstraintViolationWithTemplate", "(Ljava/lang/String;)Ljakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder;", Required),
        ("unwrap", "(Ljava/lang/Class;)Ljava/lang/Object;", Required),
    ],
}
