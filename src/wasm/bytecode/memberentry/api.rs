//! Member, name-and-type and signature API descriptors for class files.
use super::*;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm::bytecode) enum Class {
    MemberRefEntry,
    FieldRefEntry,
    MethodRefEntry,
    InterfaceMethodRefEntry,
    InvokeDynamicEntry,
    NameAndTypeEntry,
    DynamicConstantPoolEntry,
    MethodHandleEntry,
    BootstrapMethodEntry,
    ConstantPool,
    ConstantPoolException,
    MethodTypeEntry,
    ModuleEntry,
    PackageEntry,
    ConstantDynamicEntry,
    ConstantPoolBuilder,
    ModuleDesc,
    PackageDesc,
    ModuleDescImpl,
    PackageDescImpl,
    DynamicConstantSymbol,
    PoolIterator,
    PoolBuilder,
    TemporaryPool,
    PoolUtf8Entry,
    PoolClassEntry,
    PoolIntegerEntry,
    PoolFloatEntry,
    PoolLongEntry,
    PoolDoubleEntry,
    PoolStringEntry,
    ParsedMethodTypeEntry,
    ParsedModuleEntry,
    ParsedPackageEntry,
    ParsedMethodHandleEntry,
    ParsedBootstrapMethodEntry,
    ParsedConstantDynamicEntry,
    ClassSignature,
    MethodSignature,
    TypeParam,
    ParsedClassSignature,
    ParsedMethodSignature,
    ParsedTypeParam,
    Signature,
    BaseTypeSig,
    ClassTypeSig,
    TypeVarSig,
    ArrayTypeSig,
    RefTypeSig,
    ThrowableSig,
    DirectMethodHandleDesc,
    MethodHandleDesc,
    DynamicCallSiteDesc,
    HandleSymbol,
    AsTypeSymbol,
    TypeArg,
    Bounded,
    Unbounded,
    BoundArg,
    StarArg,
    ParsedFieldRefEntry,
    ParsedMethodRefEntry,
    ParsedInterfaceMethodRefEntry,
    ParsedNameAndTypeEntry,
    ParsedInvokeDynamicEntry,
    ParsedBaseTypeSig,
    ParsedClassTypeSig,
    ParsedTypeVarSig,
    ParsedArrayTypeSig,
}
impl Class {
    pub(in crate::wasm::bytecode) const ALL: &[Self] = &[
        Self::MemberRefEntry,
        Self::FieldRefEntry,
        Self::MethodRefEntry,
        Self::InterfaceMethodRefEntry,
        Self::InvokeDynamicEntry,
        Self::NameAndTypeEntry,
        Self::DynamicConstantPoolEntry,
        Self::MethodHandleEntry,
        Self::BootstrapMethodEntry,
        Self::ConstantPool,
        Self::ConstantPoolException,
        Self::MethodTypeEntry,
        Self::ModuleEntry,
        Self::PackageEntry,
        Self::ConstantDynamicEntry,
        Self::ConstantPoolBuilder,
        Self::ModuleDesc,
        Self::PackageDesc,
        Self::ModuleDescImpl,
        Self::PackageDescImpl,
        Self::DynamicConstantSymbol,
        Self::PoolIterator,
        Self::PoolBuilder,
        Self::TemporaryPool,
        Self::PoolUtf8Entry,
        Self::PoolClassEntry,
        Self::PoolIntegerEntry,
        Self::PoolFloatEntry,
        Self::PoolLongEntry,
        Self::PoolDoubleEntry,
        Self::PoolStringEntry,
        Self::ParsedMethodTypeEntry,
        Self::ParsedModuleEntry,
        Self::ParsedPackageEntry,
        Self::ParsedMethodHandleEntry,
        Self::ParsedBootstrapMethodEntry,
        Self::ParsedConstantDynamicEntry,
        Self::ClassSignature,
        Self::MethodSignature,
        Self::TypeParam,
        Self::ParsedClassSignature,
        Self::ParsedMethodSignature,
        Self::ParsedTypeParam,
        Self::Signature,
        Self::BaseTypeSig,
        Self::ClassTypeSig,
        Self::TypeVarSig,
        Self::ArrayTypeSig,
        Self::RefTypeSig,
        Self::ThrowableSig,
        Self::DirectMethodHandleDesc,
        Self::MethodHandleDesc,
        Self::DynamicCallSiteDesc,
        Self::HandleSymbol,
        Self::AsTypeSymbol,
        Self::TypeArg,
        Self::Bounded,
        Self::Unbounded,
        Self::BoundArg,
        Self::StarArg,
        Self::ParsedFieldRefEntry,
        Self::ParsedMethodRefEntry,
        Self::ParsedInterfaceMethodRefEntry,
        Self::ParsedNameAndTypeEntry,
        Self::ParsedInvokeDynamicEntry,
        Self::ParsedBaseTypeSig,
        Self::ParsedClassTypeSig,
        Self::ParsedTypeVarSig,
        Self::ParsedArrayTypeSig,
    ];
    pub(in crate::wasm::bytecode) fn name(self) -> &'static str {
        match self {
            Self::MemberRefEntry => "java/lang/classfile/constantpool/MemberRefEntry",
            Self::FieldRefEntry => "java/lang/classfile/constantpool/FieldRefEntry",
            Self::MethodRefEntry => "java/lang/classfile/constantpool/MethodRefEntry",
            Self::InterfaceMethodRefEntry => {
                "java/lang/classfile/constantpool/InterfaceMethodRefEntry"
            }
            Self::InvokeDynamicEntry => "java/lang/classfile/constantpool/InvokeDynamicEntry",
            Self::NameAndTypeEntry => "java/lang/classfile/constantpool/NameAndTypeEntry",
            Self::DynamicConstantPoolEntry => {
                "java/lang/classfile/constantpool/DynamicConstantPoolEntry"
            }
            Self::MethodHandleEntry => "java/lang/classfile/constantpool/MethodHandleEntry",
            Self::BootstrapMethodEntry => "java/lang/classfile/BootstrapMethodEntry",
            Self::ConstantPool => "java/lang/classfile/constantpool/ConstantPool",
            Self::ConstantPoolException => {
                "java/lang/classfile/constantpool/ConstantPoolException"
            }
            Self::MethodTypeEntry => "java/lang/classfile/constantpool/MethodTypeEntry",
            Self::ModuleEntry => "java/lang/classfile/constantpool/ModuleEntry",
            Self::PackageEntry => "java/lang/classfile/constantpool/PackageEntry",
            Self::ConstantDynamicEntry => "java/lang/classfile/constantpool/ConstantDynamicEntry",
            Self::ConstantPoolBuilder => "java/lang/classfile/constantpool/ConstantPoolBuilder",
            Self::ModuleDesc => "java/lang/constant/ModuleDesc",
            Self::PackageDesc => "java/lang/constant/PackageDesc",
            Self::ModuleDescImpl => "jdk/internal/constant/ModuleDescImpl",
            Self::PackageDescImpl => "jdk/internal/constant/PackageDescImpl",
            Self::DynamicConstantSymbol => "javawc/internal/DynamicConstantSymbol",
            Self::PoolIterator => "javawc/internal/ConstantPoolIterator",
            Self::PoolBuilder => "javawc/internal/ConstantPoolBuilderImpl",
            Self::TemporaryPool => "jdk/internal/classfile/impl/TemporaryConstantPool",
            Self::PoolUtf8Entry => "jdk/internal/classfile/impl/AbstractPoolEntry$Utf8EntryImpl",
            Self::PoolClassEntry => "jdk/internal/classfile/impl/AbstractPoolEntry$ClassEntryImpl",
            Self::PoolIntegerEntry => "javawc/internal/PoolIntegerEntry",
            Self::PoolFloatEntry => "javawc/internal/PoolFloatEntry",
            Self::PoolLongEntry => "javawc/internal/PoolLongEntry",
            Self::PoolDoubleEntry => "javawc/internal/PoolDoubleEntry",
            Self::PoolStringEntry => "javawc/internal/PoolStringEntry",
            Self::ParsedMethodTypeEntry => "javawc/internal/ParsedMethodTypeEntry",
            Self::ParsedModuleEntry => "javawc/internal/ParsedModuleEntry",
            Self::ParsedPackageEntry => "javawc/internal/ParsedPackageEntry",
            Self::ParsedMethodHandleEntry => "javawc/internal/ParsedMethodHandleEntry",
            Self::ParsedBootstrapMethodEntry => "javawc/internal/ParsedBootstrapMethodEntry",
            Self::ParsedConstantDynamicEntry => "javawc/internal/ParsedConstantDynamicEntry",
            Self::ClassSignature => "java/lang/classfile/ClassSignature",
            Self::MethodSignature => "java/lang/classfile/MethodSignature",
            Self::TypeParam => "java/lang/classfile/Signature$TypeParam",
            Self::ParsedClassSignature => "javawc/internal/ParsedClassSignature",
            Self::ParsedMethodSignature => "javawc/internal/ParsedMethodSignature",
            Self::ParsedTypeParam => "javawc/internal/ParsedTypeParam",
            Self::Signature => "java/lang/classfile/Signature",
            Self::BaseTypeSig => "java/lang/classfile/Signature$BaseTypeSig",
            Self::ClassTypeSig => "java/lang/classfile/Signature$ClassTypeSig",
            Self::TypeVarSig => "java/lang/classfile/Signature$TypeVarSig",
            Self::ArrayTypeSig => "java/lang/classfile/Signature$ArrayTypeSig",
            Self::RefTypeSig => "java/lang/classfile/Signature$RefTypeSig",
            Self::ThrowableSig => "java/lang/classfile/Signature$ThrowableSig",
            Self::DirectMethodHandleDesc => "java/lang/constant/DirectMethodHandleDesc",
            Self::MethodHandleDesc => "java/lang/constant/MethodHandleDesc",
            Self::AsTypeSymbol => "java/lang/constant/AsTypeMethodHandleDesc",
            Self::HandleSymbol => "jdk/internal/constant/DirectMethodHandleDescImpl",
            Self::DynamicCallSiteDesc => "java/lang/constant/DynamicCallSiteDesc",
            Self::TypeArg => "java/lang/classfile/Signature$TypeArg",
            Self::Bounded => "java/lang/classfile/Signature$TypeArg$Bounded",
            Self::Unbounded => "java/lang/classfile/Signature$TypeArg$Unbounded",
            Self::BoundArg => "javawc/internal/BoundArg",
            Self::StarArg => "javawc/internal/StarArg",
            Self::ParsedFieldRefEntry => "javawc/internal/ParsedFieldRefEntry",
            Self::ParsedMethodRefEntry => "javawc/internal/ParsedMethodRefEntry",
            Self::ParsedInterfaceMethodRefEntry => "javawc/internal/ParsedInterfaceMethodRefEntry",
            Self::ParsedNameAndTypeEntry => "javawc/internal/ParsedNameAndTypeEntry",
            Self::ParsedInvokeDynamicEntry => "javawc/internal/ParsedInvokeDynamicEntry",
            Self::ParsedBaseTypeSig => "javawc/internal/ParsedBaseTypeSig",
            Self::ParsedClassTypeSig => "javawc/internal/ParsedClassTypeSig",
            Self::ParsedTypeVarSig => "javawc/internal/ParsedTypeVarSig",
            Self::ParsedArrayTypeSig => "javawc/internal/ParsedArrayTypeSig",
        }
    }
    pub(in crate::wasm::bytecode) fn access(self) -> u16 {
        match self {
            Self::MemberRefEntry
            | Self::FieldRefEntry
            | Self::MethodRefEntry
            | Self::InterfaceMethodRefEntry
            | Self::InvokeDynamicEntry
            | Self::NameAndTypeEntry
            | Self::DynamicConstantPoolEntry
            | Self::MethodHandleEntry
            | Self::BootstrapMethodEntry
            | Self::ConstantPool
            | Self::MethodTypeEntry
            | Self::ModuleEntry
            | Self::PackageEntry
            | Self::ConstantDynamicEntry
            | Self::ConstantPoolBuilder
            | Self::ModuleDesc
            | Self::PackageDesc
            | Self::ClassSignature | Self::MethodSignature
            | Self::Signature
            | Self::DirectMethodHandleDesc
            | Self::MethodHandleDesc => 1537,
            Self::ConstantPoolException => 1,
            Self::TypeParam | Self::BaseTypeSig
            | Self::ClassTypeSig
            | Self::TypeVarSig
            | Self::ArrayTypeSig
            | Self::RefTypeSig
            | Self::ThrowableSig
            | Self::TypeArg
            | Self::Bounded
            | Self::Unbounded => 1545,
            Self::HandleSymbol
            | Self::AsTypeSymbol
            | Self::ModuleDescImpl
            | Self::PackageDescImpl
            | Self::DynamicConstantSymbol
            | Self::PoolIterator
            | Self::PoolBuilder
            | Self::TemporaryPool
            | Self::PoolUtf8Entry
            | Self::PoolClassEntry
            | Self::PoolIntegerEntry
            | Self::PoolFloatEntry
            | Self::PoolLongEntry
            | Self::PoolDoubleEntry
            | Self::PoolStringEntry
            | Self::ParsedMethodTypeEntry
            | Self::ParsedModuleEntry
            | Self::ParsedPackageEntry
            | Self::ParsedMethodHandleEntry
            | Self::ParsedBootstrapMethodEntry
            | Self::ParsedConstantDynamicEntry => 16,
            Self::DynamicCallSiteDesc => 17,
            Self::ParsedClassSignature | Self::ParsedMethodSignature | Self::ParsedTypeParam | Self::BoundArg
            | Self::StarArg
            | Self::ParsedFieldRefEntry
            | Self::ParsedMethodRefEntry
            | Self::ParsedInterfaceMethodRefEntry
            | Self::ParsedNameAndTypeEntry
            | Self::ParsedInvokeDynamicEntry
            | Self::ParsedBaseTypeSig
            | Self::ParsedClassTypeSig
            | Self::ParsedTypeVarSig
            | Self::ParsedArrayTypeSig => 16,
        }
    }
    pub(in crate::wasm::bytecode) fn interfaces(self) -> Vec<Builtin> {
        match self {
            Self::ClassSignature | Self::MethodSignature | Self::TypeParam => vec![],
            Self::ParsedClassSignature => vec![Builtin::MemberEntry(Self::ClassSignature)],
            Self::ParsedMethodSignature => vec![Builtin::MemberEntry(Self::MethodSignature)],
            Self::ParsedTypeParam => vec![Builtin::MemberEntry(Self::TypeParam)],
            Self::MemberRefEntry
            | Self::NameAndTypeEntry
            | Self::DynamicConstantPoolEntry
            | Self::ModuleEntry
            | Self::PackageEntry => {
                vec![contract("java/lang/classfile/constantpool/PoolEntry")]
            }
            Self::FieldRefEntry | Self::MethodRefEntry | Self::InterfaceMethodRefEntry => {
                vec![contract("java/lang/classfile/constantpool/MemberRefEntry")]
            }
            Self::InvokeDynamicEntry => vec![contract(
                "java/lang/classfile/constantpool/DynamicConstantPoolEntry",
            )],
            Self::ConstantDynamicEntry => vec![
                Builtin::MemberEntry(Self::DynamicConstantPoolEntry),
                contract("java/lang/classfile/constantpool/LoadableConstantEntry"),
            ],
            Self::MethodHandleEntry | Self::MethodTypeEntry => vec![contract(
                "java/lang/classfile/constantpool/LoadableConstantEntry",
            )],
            Self::BootstrapMethodEntry
            | Self::ConstantPoolException
            | Self::ModuleDesc
            | Self::PackageDesc
            | Self::DynamicConstantSymbol
            | Self::Signature
            | Self::DynamicCallSiteDesc
            | Self::TypeArg => vec![],
            Self::ConstantPool => vec![contract("java/lang/Iterable")],
            Self::ConstantPoolBuilder => vec![Builtin::MemberEntry(Self::ConstantPool)],
            Self::ModuleDescImpl => vec![Builtin::MemberEntry(Self::ModuleDesc)],
            Self::PackageDescImpl => vec![Builtin::MemberEntry(Self::PackageDesc)],
            Self::PoolIterator => vec![contract("java/util/Iterator")],
            Self::PoolBuilder | Self::TemporaryPool => vec![Builtin::MemberEntry(Self::ConstantPoolBuilder)],
            Self::PoolUtf8Entry => vec![contract("java/lang/classfile/constantpool/Utf8Entry")],
            Self::PoolClassEntry => vec![contract("java/lang/classfile/constantpool/ClassEntry")],
            Self::PoolIntegerEntry => {
                vec![contract("java/lang/classfile/constantpool/IntegerEntry")]
            }
            Self::PoolFloatEntry => vec![contract("java/lang/classfile/constantpool/FloatEntry")],
            Self::PoolLongEntry => vec![contract("java/lang/classfile/constantpool/LongEntry")],
            Self::PoolDoubleEntry => {
                vec![contract("java/lang/classfile/constantpool/DoubleEntry")]
            }
            Self::PoolStringEntry => {
                vec![contract("java/lang/classfile/constantpool/StringEntry")]
            }
            Self::ParsedMethodTypeEntry => vec![Builtin::MemberEntry(Self::MethodTypeEntry)],
            Self::ParsedModuleEntry => vec![Builtin::MemberEntry(Self::ModuleEntry)],
            Self::ParsedPackageEntry => vec![Builtin::MemberEntry(Self::PackageEntry)],
            Self::ParsedMethodHandleEntry => vec![Builtin::MemberEntry(Self::MethodHandleEntry)],
            Self::ParsedBootstrapMethodEntry => {
                vec![Builtin::MemberEntry(Self::BootstrapMethodEntry)]
            }
            Self::ParsedConstantDynamicEntry => {
                vec![Builtin::MemberEntry(Self::ConstantDynamicEntry)]
            }
            Self::BaseTypeSig | Self::RefTypeSig | Self::ThrowableSig => {
                vec![contract("java/lang/classfile/Signature")]
            }
            Self::ClassTypeSig | Self::TypeVarSig => vec![
                contract("java/lang/classfile/Signature$RefTypeSig"),
                contract("java/lang/classfile/Signature$ThrowableSig"),
            ],
            Self::ArrayTypeSig => vec![contract("java/lang/classfile/Signature$RefTypeSig")],
            Self::AsTypeSymbol => vec![Builtin::MemberEntry(Self::MethodHandleDesc)],
            Self::HandleSymbol => vec![Builtin::MemberEntry(Self::DirectMethodHandleDesc)],
            Self::DirectMethodHandleDesc => vec![contract("java/lang/constant/MethodHandleDesc")],
            Self::MethodHandleDesc => vec![contract("java/lang/constant/ConstantDesc")],
            Self::Bounded | Self::Unbounded => {
                vec![contract("java/lang/classfile/Signature$TypeArg")]
            }
            Self::BoundArg => vec![contract("java/lang/classfile/Signature$TypeArg$Bounded")],
            Self::StarArg => vec![contract("java/lang/classfile/Signature$TypeArg$Unbounded")],
            Self::ParsedFieldRefEntry => {
                vec![contract("java/lang/classfile/constantpool/FieldRefEntry")]
            }
            Self::ParsedMethodRefEntry => {
                vec![contract("java/lang/classfile/constantpool/MethodRefEntry")]
            }
            Self::ParsedInterfaceMethodRefEntry => vec![contract(
                "java/lang/classfile/constantpool/InterfaceMethodRefEntry",
            )],
            Self::ParsedNameAndTypeEntry => vec![contract(
                "java/lang/classfile/constantpool/NameAndTypeEntry",
            )],
            Self::ParsedInvokeDynamicEntry => vec![contract(
                "java/lang/classfile/constantpool/InvokeDynamicEntry",
            )],
            Self::ParsedBaseTypeSig => vec![contract("java/lang/classfile/Signature$BaseTypeSig")],
            Self::ParsedClassTypeSig => {
                vec![contract("java/lang/classfile/Signature$ClassTypeSig")]
            }
            Self::ParsedTypeVarSig => vec![contract("java/lang/classfile/Signature$TypeVarSig")],
            Self::ParsedArrayTypeSig => {
                vec![contract("java/lang/classfile/Signature$ArrayTypeSig")]
            }
        }
    }
}
pub(super) fn entries(k: Class) -> &'static [(&'static str, &'static str, u16)] {
    match k {
        Class::MemberRefEntry => &[
            ("name", "()Ljava/lang/classfile/constantpool/Utf8Entry;", 1),
            (
                "nameAndType",
                "()Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                1025,
            ),
            (
                "owner",
                "()Ljava/lang/classfile/constantpool/ClassEntry;",
                1025,
            ),
            ("type", "()Ljava/lang/classfile/constantpool/Utf8Entry;", 1),
        ],
        Class::FieldRefEntry => &[("typeSymbol", "()Ljava/lang/constant/ClassDesc;", 1)],
        Class::MethodRefEntry => &[("typeSymbol", "()Ljava/lang/constant/MethodTypeDesc;", 1)],
        Class::InterfaceMethodRefEntry => {
            &[("typeSymbol", "()Ljava/lang/constant/MethodTypeDesc;", 1)]
        }
        Class::InvokeDynamicEntry => &[
            ("asSymbol", "()Ljava/lang/constant/DynamicCallSiteDesc;", 1),
            ("typeSymbol", "()Ljava/lang/constant/MethodTypeDesc;", 1),
        ],
        Class::NameAndTypeEntry => &[
            (
                "name",
                "()Ljava/lang/classfile/constantpool/Utf8Entry;",
                1025,
            ),
            (
                "type",
                "()Ljava/lang/classfile/constantpool/Utf8Entry;",
                1025,
            ),
        ],
        Class::DynamicConstantPoolEntry => &[
            (
                "bootstrap",
                "()Ljava/lang/classfile/BootstrapMethodEntry;",
                1025,
            ),
            ("bootstrapMethodIndex", "()I", 1025),
            ("name", "()Ljava/lang/classfile/constantpool/Utf8Entry;", 1),
            (
                "nameAndType",
                "()Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                1025,
            ),
            ("type", "()Ljava/lang/classfile/constantpool/Utf8Entry;", 1),
        ],
        Class::MethodHandleEntry => &[
            (
                "asSymbol",
                "()Ljava/lang/constant/DirectMethodHandleDesc;",
                1025,
            ),
            ("constantValue", "()Ljava/lang/constant/ConstantDesc;", 1),
            ("kind", "()I", 1025),
            (
                "reference",
                "()Ljava/lang/classfile/constantpool/MemberRefEntry;",
                1025,
            ),
        ],
        Class::BootstrapMethodEntry => &[
            ("arguments", "()Ljava/util/List;", 1025),
            (
                "bootstrapMethod",
                "()Ljava/lang/classfile/constantpool/MethodHandleEntry;",
                1025,
            ),
            ("bsmIndex", "()I", 1025),
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1025,
            ),
        ],
        Class::ConstantPool => &[
            ("bootstrapMethodCount", "()I", 1025),
            (
                "bootstrapMethodEntry",
                "(I)Ljava/lang/classfile/BootstrapMethodEntry;",
                1025,
            ),
            (
                "entryByIndex",
                "(I)Ljava/lang/classfile/constantpool/PoolEntry;",
                1025,
            ),
            (
                "entryByIndex",
                "(ILjava/lang/Class;)Ljava/lang/classfile/constantpool/PoolEntry;",
                1025,
            ),
            ("iterator", "()Ljava/util/Iterator;", 1),
            ("size", "()I", 1025),
        ],
        Class::ConstantPoolException => &[
            ("<init>", "()V", 1),
            ("<init>", "(Ljava/lang/String;)V", 1),
            ("<init>", "(Ljava/lang/Throwable;)V", 1),
            ("<init>", "(Ljava/lang/String;Ljava/lang/Throwable;)V", 1),
        ],
        Class::MethodTypeEntry => &[
            ("asSymbol", "()Ljava/lang/constant/MethodTypeDesc;", 1025),
            ("constantValue", "()Ljava/lang/constant/ConstantDesc;", 1),
            (
                "descriptor",
                "()Ljava/lang/classfile/constantpool/Utf8Entry;",
                1025,
            ),
            ("matches", "(Ljava/lang/constant/MethodTypeDesc;)Z", 1025),
        ],
        Class::ModuleEntry => &[
            ("asSymbol", "()Ljava/lang/constant/ModuleDesc;", 1025),
            ("matches", "(Ljava/lang/constant/ModuleDesc;)Z", 1025),
            ("name", "()Ljava/lang/classfile/constantpool/Utf8Entry;", 1025),
        ],
        Class::PackageEntry => &[
            ("asSymbol", "()Ljava/lang/constant/PackageDesc;", 1025),
            ("matches", "(Ljava/lang/constant/PackageDesc;)Z", 1025),
            ("name", "()Ljava/lang/classfile/constantpool/Utf8Entry;", 1025),
        ],
        Class::ConstantDynamicEntry => &[
            ("asSymbol", "()Ljava/lang/constant/DynamicConstantDesc;", 1),
            ("constantValue", "()Ljava/lang/constant/ConstantDesc;", 1),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1),
            ("typeSymbol", "()Ljava/lang/constant/ClassDesc;", 1),
        ],
        Class::ConstantPoolBuilder => &[
            (
                "bsmEntry",
                "(Ljava/lang/constant/DirectMethodHandleDesc;Ljava/util/List;)Ljava/lang/classfile/BootstrapMethodEntry;",
                1,
            ),
            (
                "bsmEntry",
                "(Ljava/lang/classfile/constantpool/MethodHandleEntry;Ljava/util/List;)Ljava/lang/classfile/BootstrapMethodEntry;",
                1025,
            ),
            (
                "canWriteDirect",
                "(Ljava/lang/classfile/constantpool/ConstantPool;)Z",
                1025,
            ),
            (
                "classEntry",
                "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/ClassEntry;",
                1025,
            ),
            (
                "classEntry",
                "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/ClassEntry;",
                1,
            ),
            (
                "constantDynamicEntry",
                "(Ljava/lang/constant/DynamicConstantDesc;)Ljava/lang/classfile/constantpool/ConstantDynamicEntry;",
                1,
            ),
            (
                "constantDynamicEntry",
                "(Ljava/lang/classfile/BootstrapMethodEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/ConstantDynamicEntry;",
                1025,
            ),
            (
                "constantValueEntry",
                "(Ljava/lang/constant/ConstantDesc;)Ljava/lang/classfile/constantpool/ConstantValueEntry;",
                1,
            ),
            (
                "doubleEntry",
                "(D)Ljava/lang/classfile/constantpool/DoubleEntry;",
                1025,
            ),
            (
                "fieldRefEntry",
                "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/FieldRefEntry;",
                1025,
            ),
            (
                "fieldRefEntry",
                "(Ljava/lang/constant/ClassDesc;Ljava/lang/String;Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/FieldRefEntry;",
                1,
            ),
            (
                "floatEntry",
                "(F)Ljava/lang/classfile/constantpool/FloatEntry;",
                1025,
            ),
            (
                "intEntry",
                "(I)Ljava/lang/classfile/constantpool/IntegerEntry;",
                1025,
            ),
            (
                "interfaceMethodRefEntry",
                "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/InterfaceMethodRefEntry;",
                1025,
            ),
            (
                "interfaceMethodRefEntry",
                "(Ljava/lang/constant/ClassDesc;Ljava/lang/String;Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/constantpool/InterfaceMethodRefEntry;",
                1,
            ),
            (
                "invokeDynamicEntry",
                "(Ljava/lang/constant/DynamicCallSiteDesc;)Ljava/lang/classfile/constantpool/InvokeDynamicEntry;",
                1,
            ),
            (
                "invokeDynamicEntry",
                "(Ljava/lang/classfile/BootstrapMethodEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/InvokeDynamicEntry;",
                1025,
            ),
            (
                "loadableConstantEntry",
                "(Ljava/lang/constant/ConstantDesc;)Ljava/lang/classfile/constantpool/LoadableConstantEntry;",
                1,
            ),
            (
                "longEntry",
                "(J)Ljava/lang/classfile/constantpool/LongEntry;",
                1025,
            ),
            (
                "methodHandleEntry",
                "(Ljava/lang/constant/DirectMethodHandleDesc;)Ljava/lang/classfile/constantpool/MethodHandleEntry;",
                1,
            ),
            (
                "methodHandleEntry",
                "(ILjava/lang/classfile/constantpool/MemberRefEntry;)Ljava/lang/classfile/constantpool/MethodHandleEntry;",
                1025,
            ),
            (
                "methodRefEntry",
                "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/MethodRefEntry;",
                1025,
            ),
            (
                "methodRefEntry",
                "(Ljava/lang/constant/ClassDesc;Ljava/lang/String;Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/constantpool/MethodRefEntry;",
                1,
            ),
            (
                "methodTypeEntry",
                "(Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/constantpool/MethodTypeEntry;",
                1025,
            ),
            (
                "methodTypeEntry",
                "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/MethodTypeEntry;",
                1025,
            ),
            (
                "moduleEntry",
                "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/ModuleEntry;",
                1025,
            ),
            (
                "moduleEntry",
                "(Ljava/lang/constant/ModuleDesc;)Ljava/lang/classfile/constantpool/ModuleEntry;",
                1,
            ),
            (
                "nameAndTypeEntry",
                "(Ljava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                1025,
            ),
            (
                "nameAndTypeEntry",
                "(Ljava/lang/String;Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                1,
            ),
            (
                "nameAndTypeEntry",
                "(Ljava/lang/String;Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                1,
            ),
            (
                "of",
                "()Ljava/lang/classfile/constantpool/ConstantPoolBuilder;",
                9,
            ),
            (
                "of",
                "(Ljava/lang/classfile/ClassModel;)Ljava/lang/classfile/constantpool/ConstantPoolBuilder;",
                9,
            ),
            (
                "packageEntry",
                "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/PackageEntry;",
                1025,
            ),
            (
                "packageEntry",
                "(Ljava/lang/constant/PackageDesc;)Ljava/lang/classfile/constantpool/PackageEntry;",
                1,
            ),
            (
                "stringEntry",
                "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/StringEntry;",
                1025,
            ),
            (
                "stringEntry",
                "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/StringEntry;",
                1,
            ),
            (
                "utf8Entry",
                "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                1025,
            ),
            (
                "utf8Entry",
                "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                1,
            ),
            (
                "utf8Entry",
                "(Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                1,
            ),
        ],
        Class::ModuleDesc => &[
            ("equals", "(Ljava/lang/Object;)Z", 1025),
            ("name", TEXT, 1025),
            ("of", "(Ljava/lang/String;)Ljava/lang/constant/ModuleDesc;", 9),
        ],
        Class::PackageDesc => &[
            ("equals", "(Ljava/lang/Object;)Z", 1025),
            ("internalName", TEXT, 1025),
            ("name", TEXT, 1),
            ("of", "(Ljava/lang/String;)Ljava/lang/constant/PackageDesc;", 9),
            (
                "ofInternalName",
                "(Ljava/lang/String;)Ljava/lang/constant/PackageDesc;",
                9,
            ),
        ],
        Class::ModuleDescImpl => &[
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("name", TEXT, 1),
            ("toString", TEXT, 1),
        ],
        Class::PackageDescImpl => &[
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("internalName", TEXT, 1),
            ("toString", TEXT, 1),
        ],
        Class::DynamicConstantSymbol => &[
            (
                "resolveConstantDesc",
                "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Object;",
                1,
            ),
            ("toString", TEXT, 1),
        ],
        Class::PoolIterator => &[
            ("hasNext", "()Z", 1),
            ("next", "()Ljava/lang/Object;", 1),
        ],
        Class::PoolBuilder | Class::TemporaryPool => &[
            ("bootstrapMethodCount", "()I", 1),
            (
                "bootstrapMethodEntry",
                "(I)Ljava/lang/classfile/BootstrapMethodEntry;",
                1,
            ),
            (
                "bsmEntry",
                "(Ljava/lang/classfile/constantpool/MethodHandleEntry;Ljava/util/List;)Ljava/lang/classfile/BootstrapMethodEntry;",
                1,
            ),
            (
                "canWriteDirect",
                "(Ljava/lang/classfile/constantpool/ConstantPool;)Z",
                1,
            ),
            (
                "classEntry",
                "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/ClassEntry;",
                1,
            ),
            (
                "constantDynamicEntry",
                "(Ljava/lang/classfile/BootstrapMethodEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/ConstantDynamicEntry;",
                1,
            ),
            (
                "doubleEntry",
                "(D)Ljava/lang/classfile/constantpool/DoubleEntry;",
                1,
            ),
            (
                "entryByIndex",
                "(I)Ljava/lang/classfile/constantpool/PoolEntry;",
                1,
            ),
            (
                "entryByIndex",
                "(ILjava/lang/Class;)Ljava/lang/classfile/constantpool/PoolEntry;",
                1,
            ),
            (
                "fieldRefEntry",
                "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/FieldRefEntry;",
                1,
            ),
            (
                "floatEntry",
                "(F)Ljava/lang/classfile/constantpool/FloatEntry;",
                1,
            ),
            (
                "intEntry",
                "(I)Ljava/lang/classfile/constantpool/IntegerEntry;",
                1,
            ),
            (
                "interfaceMethodRefEntry",
                "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/InterfaceMethodRefEntry;",
                1,
            ),
            (
                "invokeDynamicEntry",
                "(Ljava/lang/classfile/BootstrapMethodEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/InvokeDynamicEntry;",
                1,
            ),
            (
                "longEntry",
                "(J)Ljava/lang/classfile/constantpool/LongEntry;",
                1,
            ),
            (
                "methodHandleEntry",
                "(ILjava/lang/classfile/constantpool/MemberRefEntry;)Ljava/lang/classfile/constantpool/MethodHandleEntry;",
                1,
            ),
            (
                "methodRefEntry",
                "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/MethodRefEntry;",
                1,
            ),
            (
                "methodTypeEntry",
                "(Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/constantpool/MethodTypeEntry;",
                1,
            ),
            (
                "methodTypeEntry",
                "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/MethodTypeEntry;",
                1,
            ),
            (
                "moduleEntry",
                "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/ModuleEntry;",
                1,
            ),
            (
                "nameAndTypeEntry",
                "(Ljava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                1,
            ),
            (
                "packageEntry",
                "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/PackageEntry;",
                1,
            ),
            ("size", "()I", 1),
            (
                "stringEntry",
                "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/StringEntry;",
                1,
            ),
            (
                "utf8Entry",
                "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                1,
            ),
        ],
        Class::PoolUtf8Entry => &[
            ("charAt", "(I)C", 1),
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("constantValue", "()Ljava/lang/constant/ConstantDesc;", 1),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("equalsString", "(Ljava/lang/String;)Z", 1),
            ("hashCode", "()I", 1),
            ("index", "()I", 1),
            ("isFieldType", "(Ljava/lang/constant/ClassDesc;)Z", 1),
            ("isMethodType", "(Ljava/lang/constant/MethodTypeDesc;)Z", 1),
            ("length", "()I", 1),
            ("stringValue", TEXT, 1),
            ("subSequence", "(II)Ljava/lang/CharSequence;", 1),
            ("tag", "()I", 1),
            ("toString", TEXT, 1),
            ("width", "()I", 1),
        ],
        Class::PoolClassEntry => &[
            ("asInternalName", TEXT, 1),
            ("asSymbol", "()Ljava/lang/constant/ClassDesc;", 1),
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("constantValue", "()Ljava/lang/constant/ConstantDesc;", 1),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("index", "()I", 1),
            ("matches", "(Ljava/lang/constant/ClassDesc;)Z", 1),
            ("name", UTF, 1),
            ("tag", "()I", 1),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1),
            ("width", "()I", 1),
        ],
        Class::PoolIntegerEntry => &[
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("constantValue", "()Ljava/lang/constant/ConstantDesc;", 1),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("index", "()I", 1),
            ("intValue", "()I", 1),
            ("tag", "()I", 1),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1),
            ("width", "()I", 1),
        ],
        Class::PoolFloatEntry => &[
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("constantValue", "()Ljava/lang/constant/ConstantDesc;", 1),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("floatValue", "()F", 1),
            ("hashCode", "()I", 1),
            ("index", "()I", 1),
            ("tag", "()I", 1),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1),
            ("width", "()I", 1),
        ],
        Class::PoolLongEntry => &[
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("constantValue", "()Ljava/lang/constant/ConstantDesc;", 1),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("index", "()I", 1),
            ("longValue", "()J", 1),
            ("tag", "()I", 1),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1),
            ("width", "()I", 1),
        ],
        Class::PoolDoubleEntry => &[
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("constantValue", "()Ljava/lang/constant/ConstantDesc;", 1),
            ("doubleValue", "()D", 1),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("index", "()I", 1),
            ("tag", "()I", 1),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1),
            ("width", "()I", 1),
        ],
        Class::PoolStringEntry => &[
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("constantValue", "()Ljava/lang/constant/ConstantDesc;", 1),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("equalsString", "(Ljava/lang/String;)Z", 1),
            ("hashCode", "()I", 1),
            ("index", "()I", 1),
            ("stringValue", TEXT, 1),
            ("tag", "()I", 1),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1),
            ("utf8", UTF, 1),
            ("width", "()I", 1),
        ],
        Class::ParsedMethodTypeEntry => &[
            ("asSymbol", "()Ljava/lang/constant/MethodTypeDesc;", 1),
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("descriptor", UTF, 1),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("index", "()I", 1),
            ("matches", "(Ljava/lang/constant/MethodTypeDesc;)Z", 1),
            ("tag", "()I", 1),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1),
            ("width", "()I", 1),
        ],
        Class::ParsedModuleEntry => &[
            ("asSymbol", "()Ljava/lang/constant/ModuleDesc;", 1),
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("index", "()I", 1),
            ("matches", "(Ljava/lang/constant/ModuleDesc;)Z", 1),
            ("name", UTF, 1),
            ("tag", "()I", 1),
            ("width", "()I", 1),
        ],
        Class::ParsedPackageEntry => &[
            ("asSymbol", "()Ljava/lang/constant/PackageDesc;", 1),
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("index", "()I", 1),
            ("matches", "(Ljava/lang/constant/PackageDesc;)Z", 1),
            ("name", UTF, 1),
            ("tag", "()I", 1),
            ("width", "()I", 1),
        ],
        Class::ParsedMethodHandleEntry => &[
            ("asSymbol", "()Ljava/lang/constant/DirectMethodHandleDesc;", 1),
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("index", "()I", 1),
            ("kind", "()I", 1),
            (
                "reference",
                "()Ljava/lang/classfile/constantpool/MemberRefEntry;",
                1,
            ),
            ("tag", "()I", 1),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1),
            ("width", "()I", 1),
        ],
        Class::ParsedBootstrapMethodEntry => &[
            ("arguments", "()Ljava/util/List;", 1),
            (
                "bootstrapMethod",
                "()Ljava/lang/classfile/constantpool/MethodHandleEntry;",
                1,
            ),
            ("bsmIndex", "()I", 1),
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
        ],
        Class::ParsedConstantDynamicEntry => &[
            (
                "bootstrap",
                "()Ljava/lang/classfile/BootstrapMethodEntry;",
                1,
            ),
            ("bootstrapMethodIndex", "()I", 1),
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("index", "()I", 1),
            ("nameAndType", NAT, 1),
            ("tag", "()I", 1),
            ("width", "()I", 1),
        ],
        Class::ClassSignature => &[
            ("parseFrom", "(Ljava/lang/String;)Ljava/lang/classfile/ClassSignature;", 9),
            ("of", "(Ljava/lang/classfile/Signature$ClassTypeSig;[Ljava/lang/classfile/Signature$ClassTypeSig;)Ljava/lang/classfile/ClassSignature;", 137),
            ("of", "(Ljava/util/List;Ljava/lang/classfile/Signature$ClassTypeSig;[Ljava/lang/classfile/Signature$ClassTypeSig;)Ljava/lang/classfile/ClassSignature;", 137),
            ("typeParameters", "()Ljava/util/List;", 1025),
            ("superclassSignature", "()Ljava/lang/classfile/Signature$ClassTypeSig;", 1025),
            ("superinterfaceSignatures", "()Ljava/util/List;", 1025),
            ("signatureString", "()Ljava/lang/String;", 1025),
        ],
        Class::ParsedClassSignature => &[
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("typeParameters", "()Ljava/util/List;", 1),
            ("superclassSignature", "()Ljava/lang/classfile/Signature$ClassTypeSig;", 1),
            ("superinterfaceSignatures", "()Ljava/util/List;", 1),
            ("signatureString", "()Ljava/lang/String;", 1),
        ],
        Class::MethodSignature => &[
            ("parseFrom", "(Ljava/lang/String;)Ljava/lang/classfile/MethodSignature;", 9),
            ("of", "(Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/MethodSignature;", 9),
            ("of", "(Ljava/lang/classfile/Signature;[Ljava/lang/classfile/Signature;)Ljava/lang/classfile/MethodSignature;", 137),
            ("of", "(Ljava/util/List;Ljava/util/List;Ljava/lang/classfile/Signature;[Ljava/lang/classfile/Signature;)Ljava/lang/classfile/MethodSignature;", 137),
            ("typeParameters", "()Ljava/util/List;", 1025),
            ("result", "()Ljava/lang/classfile/Signature;", 1025),
            ("arguments", "()Ljava/util/List;", 1025),
            ("throwableSignatures", "()Ljava/util/List;", 1025),
            ("signatureString", "()Ljava/lang/String;", 1025),
        ],
        Class::ParsedMethodSignature => &[
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("typeParameters", "()Ljava/util/List;", 1),
            ("result", "()Ljava/lang/classfile/Signature;", 1),
            ("arguments", "()Ljava/util/List;", 1),
            ("throwableSignatures", "()Ljava/util/List;", 1),
            ("signatureString", "()Ljava/lang/String;", 1),
        ],
        Class::TypeParam => &[
            ("of", "(Ljava/lang/String;Ljava/lang/classfile/Signature$RefTypeSig;[Ljava/lang/classfile/Signature$RefTypeSig;)Ljava/lang/classfile/Signature$TypeParam;", 137),
            ("of", "(Ljava/lang/String;Ljava/util/Optional;[Ljava/lang/classfile/Signature$RefTypeSig;)Ljava/lang/classfile/Signature$TypeParam;", 137),
            ("identifier", "()Ljava/lang/String;", 1025),
            ("classBound", "()Ljava/util/Optional;", 1025),
            ("interfaceBounds", "()Ljava/util/List;", 1025),
        ],
        Class::ParsedTypeParam => &[
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("identifier", "()Ljava/lang/String;", 1),
            ("classBound", "()Ljava/util/Optional;", 1),
            ("interfaceBounds", "()Ljava/util/List;", 1),
        ],
        Class::Signature => &[
            (
                "of",
                "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/Signature;",
                9,
            ),
            (
                "parseFrom",
                "(Ljava/lang/String;)Ljava/lang/classfile/Signature;",
                9,
            ),
            ("signatureString", "()Ljava/lang/String;", 1025),
        ],
        Class::BaseTypeSig => &[
            ("baseType", "()C", 1025),
            ("of", "(C)Ljava/lang/classfile/Signature$BaseTypeSig;", 9),
            (
                "of",
                "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/Signature$BaseTypeSig;",
                9,
            ),
        ],
        Class::ClassTypeSig => &[
            ("classDesc", "()Ljava/lang/constant/ClassDesc;", 1),
            ("className", "()Ljava/lang/String;", 1025),
            (
                "of",
                "(Ljava/lang/String;[Ljava/lang/classfile/Signature$TypeArg;)Ljava/lang/classfile/Signature$ClassTypeSig;",
                137,
            ),
            (
                "of",
                "(Ljava/lang/classfile/Signature$ClassTypeSig;Ljava/lang/String;[Ljava/lang/classfile/Signature$TypeArg;)Ljava/lang/classfile/Signature$ClassTypeSig;",
                137,
            ),
            (
                "of",
                "(Ljava/lang/classfile/Signature$ClassTypeSig;Ljava/lang/constant/ClassDesc;[Ljava/lang/classfile/Signature$TypeArg;)Ljava/lang/classfile/Signature$ClassTypeSig;",
                137,
            ),
            (
                "of",
                "(Ljava/lang/constant/ClassDesc;[Ljava/lang/classfile/Signature$TypeArg;)Ljava/lang/classfile/Signature$ClassTypeSig;",
                137,
            ),
            ("outerType", "()Ljava/util/Optional;", 1025),
            ("typeArgs", "()Ljava/util/List;", 1025),
        ],
        Class::TypeVarSig => &[
            ("identifier", "()Ljava/lang/String;", 1025),
            (
                "of",
                "(Ljava/lang/String;)Ljava/lang/classfile/Signature$TypeVarSig;",
                9,
            ),
        ],
        Class::ArrayTypeSig => &[
            (
                "componentSignature",
                "()Ljava/lang/classfile/Signature;",
                1025,
            ),
            (
                "of",
                "(ILjava/lang/classfile/Signature;)Ljava/lang/classfile/Signature$ArrayTypeSig;",
                9,
            ),
            (
                "of",
                "(Ljava/lang/classfile/Signature;)Ljava/lang/classfile/Signature$ArrayTypeSig;",
                9,
            ),
        ],
        Class::RefTypeSig => &[],
        Class::ThrowableSig => &[],
        Class::DirectMethodHandleDesc => &[
            ("kind", "()Ljava/lang/constant/DirectMethodHandleDesc$Kind;", 1025),
            ("isOwnerInterface", "()Z", 1025),
            ("lookupDescriptor", "()Ljava/lang/String;", 1025),
            ("methodName", "()Ljava/lang/String;", 1025),
            ("owner", "()Ljava/lang/constant/ClassDesc;", 1025),
            ("refKind", "()I", 1025),
        ],
        Class::HandleSymbol => &[
            ("kind","()Ljava/lang/constant/DirectMethodHandleDesc$Kind;",1),
            ("methodName",TEXT,1),
            ("owner","()Ljava/lang/constant/ClassDesc;",1),
            ("refKind","()I",1),
            ("isOwnerInterface","()Z",1),
            ("lookupDescriptor",TEXT,1),
            ("invocationType","()Ljava/lang/constant/MethodTypeDesc;",1),
            ("resolveConstantDesc","(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/invoke/MethodHandle;",1),
            ("resolveConstantDesc","(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Object;",4161),
            ("equals","(Ljava/lang/Object;)Z",1),
            ("hashCode","()I",1),
            ("toString",TEXT,1),
        ],
        Class::AsTypeSymbol => &[
            ("invocationType", "()Ljava/lang/constant/MethodTypeDesc;", 1),
            ("resolveConstantDesc","(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/invoke/MethodHandle;",1),
            ("resolveConstantDesc","(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Object;",4161),
            ("toString", TEXT, 1),
        ],
        Class::MethodHandleDesc => &[
            ("asType","(Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/constant/MethodHandleDesc;",1),
            ("of","(Ljava/lang/constant/DirectMethodHandleDesc$Kind;Ljava/lang/constant/ClassDesc;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/constant/DirectMethodHandleDesc;",9),
            ("ofField",handles::FIELD,9),
            ("ofMethod",handles::METHOD_FACTORY,9),
            ("ofConstructor","(Ljava/lang/constant/ClassDesc;[Ljava/lang/constant/ClassDesc;)Ljava/lang/constant/DirectMethodHandleDesc;",137),
            ("equals", "(Ljava/lang/Object;)Z", 1025),
            (
                "invocationType",
                "()Ljava/lang/constant/MethodTypeDesc;",
                1025,
            ),
            (
                "resolveConstantDesc",
                "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/invoke/MethodHandle;",
                1025,
            ),
        ],
        Class::DynamicCallSiteDesc => &[
            ("resolveCallSiteDesc", "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/invoke/CallSite;", 1),
            ("equals", "(Ljava/lang/Object;)Z", 17),
            ("hashCode", "()I", 17),
            ("toString", TEXT, 1),
            ("bootstrapArgs", "()[Ljava/lang/constant/ConstantDesc;", 1),
            (
                "bootstrapMethod",
                "()Ljava/lang/constant/MethodHandleDesc;",
                1,
            ),
            ("invocationName", "()Ljava/lang/String;", 1),
            ("invocationType", "()Ljava/lang/constant/MethodTypeDesc;", 1),
            (
                "of",
                "(Ljava/lang/constant/DirectMethodHandleDesc;Ljava/lang/String;Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/constant/DynamicCallSiteDesc;",
                9,
            ),
            (
                "of",
                "(Ljava/lang/constant/DirectMethodHandleDesc;Ljava/lang/String;Ljava/lang/constant/MethodTypeDesc;[Ljava/lang/constant/ConstantDesc;)Ljava/lang/constant/DynamicCallSiteDesc;",
                137,
            ),
            (
                "of",
                "(Ljava/lang/constant/DirectMethodHandleDesc;Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/constant/DynamicCallSiteDesc;",
                9,
            ),
            (
                "withArgs",
                "([Ljava/lang/constant/ConstantDesc;)Ljava/lang/constant/DynamicCallSiteDesc;",
                129,
            ),
            (
                "withNameAndType",
                "(Ljava/lang/String;Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/constant/DynamicCallSiteDesc;",
                1,
            ),
        ],
        Class::TypeArg => &[
            (
                "bounded",
                "(Ljava/lang/classfile/Signature$TypeArg$Bounded$WildcardIndicator;Ljava/lang/classfile/Signature$RefTypeSig;)Ljava/lang/classfile/Signature$TypeArg$Bounded;",
                9,
            ),
            (
                "extendsOf",
                "(Ljava/lang/classfile/Signature$RefTypeSig;)Ljava/lang/classfile/Signature$TypeArg$Bounded;",
                9,
            ),
            (
                "of",
                "(Ljava/lang/classfile/Signature$RefTypeSig;)Ljava/lang/classfile/Signature$TypeArg$Bounded;",
                9,
            ),
            (
                "superOf",
                "(Ljava/lang/classfile/Signature$RefTypeSig;)Ljava/lang/classfile/Signature$TypeArg$Bounded;",
                9,
            ),
            (
                "unbounded",
                "()Ljava/lang/classfile/Signature$TypeArg$Unbounded;",
                9,
            ),
        ],
        Class::Bounded => &[
            (
                "boundType",
                "()Ljava/lang/classfile/Signature$RefTypeSig;",
                1025,
            ),
            (
                "wildcardIndicator",
                "()Ljava/lang/classfile/Signature$TypeArg$Bounded$WildcardIndicator;",
                1025,
            ),
        ],
        Class::Unbounded => &[],
        Class::BoundArg => &[
            (
                "boundType",
                "()Ljava/lang/classfile/Signature$RefTypeSig;",
                1,
            ),
            (
                "wildcardIndicator",
                "()Ljava/lang/classfile/Signature$TypeArg$Bounded$WildcardIndicator;",
                1,
            ),
        ],
        Class::StarArg => &[],
        Class::ParsedFieldRefEntry => &[
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("index", "()I", 1),
            (
                "nameAndType",
                "()Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                1,
            ),
            (
                "owner",
                "()Ljava/lang/classfile/constantpool/ClassEntry;",
                1,
            ),
            ("tag", "()I", 1),
            ("width", "()I", 1),
        ],
        Class::ParsedMethodRefEntry => &[
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("index", "()I", 1),
            (
                "nameAndType",
                "()Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                1,
            ),
            (
                "owner",
                "()Ljava/lang/classfile/constantpool/ClassEntry;",
                1,
            ),
            ("tag", "()I", 1),
            ("width", "()I", 1),
        ],
        Class::ParsedInterfaceMethodRefEntry => &[
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("index", "()I", 1),
            (
                "nameAndType",
                "()Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                1,
            ),
            (
                "owner",
                "()Ljava/lang/classfile/constantpool/ClassEntry;",
                1,
            ),
            ("tag", "()I", 1),
            ("width", "()I", 1),
        ],
        Class::ParsedNameAndTypeEntry => &[
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("index", "()I", 1),
            ("name", "()Ljava/lang/classfile/constantpool/Utf8Entry;", 1),
            ("tag", "()I", 1),
            ("type", "()Ljava/lang/classfile/constantpool/Utf8Entry;", 1),
            ("width", "()I", 1),
        ],
        Class::ParsedInvokeDynamicEntry => &[
            (
                "bootstrap",
                "()Ljava/lang/classfile/BootstrapMethodEntry;",
                1,
            ),
            ("bootstrapMethodIndex", "()I", 1),
            (
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                1,
            ),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("index", "()I", 1),
            (
                "nameAndType",
                "()Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                1,
            ),
            ("tag", "()I", 1),
            ("width", "()I", 1),
        ],
        Class::ParsedBaseTypeSig => &[
            ("baseType", "()C", 1),
            ("signatureString", "()Ljava/lang/String;", 1),
            ("toString", "()Ljava/lang/String;", 1),
        ],
        Class::ParsedClassTypeSig => &[
            ("className", "()Ljava/lang/String;", 1),
            ("outerType", "()Ljava/util/Optional;", 1),
            ("signatureString", "()Ljava/lang/String;", 1),
            ("toString", "()Ljava/lang/String;", 1),
            ("typeArgs", "()Ljava/util/List;", 1),
        ],
        Class::ParsedTypeVarSig => &[
            ("identifier", "()Ljava/lang/String;", 1),
            ("signatureString", "()Ljava/lang/String;", 1),
            ("toString", "()Ljava/lang/String;", 1),
        ],
        Class::ParsedArrayTypeSig => &[
            ("componentSignature", "()Ljava/lang/classfile/Signature;", 1),
            ("signatureString", "()Ljava/lang/String;", 1),
            ("toString", "()Ljava/lang/String;", 1),
        ],
    }
}
