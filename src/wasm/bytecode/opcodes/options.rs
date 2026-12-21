//! Java 25 Class-File API option, stability, and type-annotation enums.
use super::Class::{self, *};

pub(super) const ATTRIBUTE_STABILITY: &[&str] = &[
    "STATELESS",
    "CP_REFS",
    "LABELS",
    "UNSTABLE",
    "UNKNOWN",
];

pub(super) const ATTRIBUTES_PROCESSING: &[&str] = &[
    "PASS_ALL_ATTRIBUTES",
    "DROP_UNKNOWN_ATTRIBUTES",
    "DROP_UNSTABLE_ATTRIBUTES",
];

pub(super) const CONSTANT_POOL_SHARING: &[&str] = &["SHARED_POOL", "NEW_POOL"];

pub(super) const DEAD_CODE: &[&str] = &["PATCH_DEAD_CODE", "KEEP_DEAD_CODE"];

pub(super) const DEAD_LABELS: &[&str] = &["FAIL_ON_DEAD_LABELS", "DROP_DEAD_LABELS"];

pub(super) const DEBUG_ELEMENTS: &[&str] = &["PASS_DEBUG", "DROP_DEBUG"];

pub(super) const LINE_NUMBERS: &[&str] = &["PASS_LINE_NUMBERS", "DROP_LINE_NUMBERS"];

pub(super) const SHORT_JUMPS: &[&str] = &["FIX_SHORT_JUMPS", "FAIL_ON_SHORT_JUMPS"];

pub(super) const STACK_MAPS: &[&str] = &[
    "STACK_MAPS_WHEN_REQUIRED",
    "GENERATE_STACK_MAPS",
    "DROP_STACK_MAPS",
];

// JVMS §4.7.20.1 target_type tag and fixed target_info byte size (-1 if variable).
// The positions below are observable through Enum.ordinal() and values().
macro_rules! target_types {
    ($($value:literal => $name:ident, $size:literal;)+) => {
        pub(super) const TARGET_TYPES: &[&str] = &[$(stringify!($name)),+];
        pub(super) const TARGET_VALUES: &[i32; TARGET_TYPES.len()] = &[$($value),+];
        pub(super) const TARGET_SIZES: &[i32; TARGET_TYPES.len()] = &[$($size),+];
    };
}
target_types! {
    0x00 => CLASS_TYPE_PARAMETER, 1;
    0x01 => METHOD_TYPE_PARAMETER, 1;
    0x10 => CLASS_EXTENDS, 2;
    0x11 => CLASS_TYPE_PARAMETER_BOUND, 2;
    0x12 => METHOD_TYPE_PARAMETER_BOUND, 2;
    0x13 => FIELD, 0;
    0x14 => METHOD_RETURN, 0;
    0x15 => METHOD_RECEIVER, 0;
    0x16 => METHOD_FORMAL_PARAMETER, 1;
    0x17 => THROWS, 2;
    0x40 => LOCAL_VARIABLE, -1;
    0x41 => RESOURCE_VARIABLE, -1;
    0x42 => EXCEPTION_PARAMETER, 2;
    0x43 => INSTANCEOF, 2;
    0x44 => NEW, 2;
    0x45 => CONSTRUCTOR_REFERENCE, 2;
    0x46 => METHOD_REFERENCE, 2;
    0x47 => CAST, 3;
    0x48 => CONSTRUCTOR_INVOCATION_TYPE_ARGUMENT, 3;
    0x49 => METHOD_INVOCATION_TYPE_ARGUMENT, 3;
    0x4a => CONSTRUCTOR_REFERENCE_TYPE_ARGUMENT, 3;
    0x4b => METHOD_REFERENCE_TYPE_ARGUMENT, 3;
}

// JVMS §4.7.20.2 type_path_kind tags match ordinal() (0..=3).
pub(super) const TYPE_PATH_KINDS: &[&str] = &[
    "ARRAY",
    "INNER_TYPE",
    "WILDCARD",
    "TYPE_ARGUMENT",
];

macro_rules! enum_methods {
    ($name:literal) => {
        &[
            ("values", concat!("()[L", $name, ";")),
            ("valueOf", concat!("(Ljava/lang/String;)L", $name, ";")),
        ]
    };
}

pub(super) fn methods(class: Class) -> &'static [(&'static str, &'static str)] {
    match class {
        AttributeStability => enum_methods!("java/lang/classfile/AttributeMapper$AttributeStability"),
        AttributesProcessingOption => {
            enum_methods!("java/lang/classfile/ClassFile$AttributesProcessingOption")
        }
        ConstantPoolSharingOption => {
            enum_methods!("java/lang/classfile/ClassFile$ConstantPoolSharingOption")
        }
        DeadCodeOption => enum_methods!("java/lang/classfile/ClassFile$DeadCodeOption"),
        DeadLabelsOption => enum_methods!("java/lang/classfile/ClassFile$DeadLabelsOption"),
        DebugElementsOption => enum_methods!("java/lang/classfile/ClassFile$DebugElementsOption"),
        LineNumbersOption => enum_methods!("java/lang/classfile/ClassFile$LineNumbersOption"),
        ShortJumpsOption => enum_methods!("java/lang/classfile/ClassFile$ShortJumpsOption"),
        StackMapsOption => enum_methods!("java/lang/classfile/ClassFile$StackMapsOption"),
        TargetType => &[
            ("values", "()[Ljava/lang/classfile/TypeAnnotation$TargetType;"),
            (
                "valueOf",
                "(Ljava/lang/String;)Ljava/lang/classfile/TypeAnnotation$TargetType;",
            ),
            ("targetTypeValue", "()I"),
            ("sizeIfFixed", "()I"),
        ],
        SimpleVerification => &[
            ("values", "()[Ljava/lang/classfile/attribute/StackMapFrameInfo$SimpleVerificationTypeInfo;"),
            ("valueOf", "(Ljava/lang/String;)Ljava/lang/classfile/attribute/StackMapFrameInfo$SimpleVerificationTypeInfo;"),
            ("tag", "()I"),
        ],
        TypePathKind => &[
            (
                "values",
                "()[Ljava/lang/classfile/TypeAnnotation$TypePathComponent$Kind;",
            ),
            (
                "valueOf",
                "(Ljava/lang/String;)Ljava/lang/classfile/TypeAnnotation$TypePathComponent$Kind;",
            ),
            ("tag", "()I"),
        ],
        Opcode | Kind | TypeKind | WildcardIndicator => unreachable!(),
    }
}
