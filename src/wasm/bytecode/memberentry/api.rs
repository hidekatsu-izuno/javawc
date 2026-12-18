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
            | Self::Signature
            | Self::DirectMethodHandleDesc
            | Self::MethodHandleDesc => 1537,
            Self::BaseTypeSig
            | Self::ClassTypeSig
            | Self::TypeVarSig
            | Self::ArrayTypeSig
            | Self::RefTypeSig
            | Self::ThrowableSig
            | Self::TypeArg
            | Self::Bounded
            | Self::Unbounded => 1545,
            Self::HandleSymbol | Self::AsTypeSymbol => 16,
            Self::DynamicCallSiteDesc => 17,
            Self::BoundArg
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
            Self::MemberRefEntry | Self::NameAndTypeEntry | Self::DynamicConstantPoolEntry => {
                vec![contract("java/lang/classfile/constantpool/PoolEntry")]
            }
            Self::FieldRefEntry | Self::MethodRefEntry | Self::InterfaceMethodRefEntry => {
                vec![contract("java/lang/classfile/constantpool/MemberRefEntry")]
            }
            Self::InvokeDynamicEntry => vec![contract(
                "java/lang/classfile/constantpool/DynamicConstantPoolEntry",
            )],
            Self::MethodHandleEntry => vec![contract(
                "java/lang/classfile/constantpool/LoadableConstantEntry",
            )],
            Self::BootstrapMethodEntry
            | Self::Signature
            | Self::DynamicCallSiteDesc
            | Self::TypeArg => vec![],
            Self::ConstantPool => vec![contract("java/lang/Iterable")],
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
        Class::InvokeDynamicEntry => &[("typeSymbol", "()Ljava/lang/constant/MethodTypeDesc;", 1)],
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
            ("size", "()I", 1025),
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
