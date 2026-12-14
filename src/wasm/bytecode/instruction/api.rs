//! Java 25 instruction interfaces. Bridge methods retain their JVM descriptors.
use super::*;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm::bytecode) enum Class {
    ArgumentConstantInstruction,
    ArrayLoadInstruction,
    ArrayStoreInstruction,
    BranchInstruction,
    CharacterRange,
    CodeElement,
    ConstantInstruction,
    ConvertInstruction,
    DiscontinuedInstruction,
    ExceptionCatch,
    FieldInstruction,
    IncrementInstruction,
    Instruction,
    IntrinsicConstantInstruction,
    InvokeDynamicInstruction,
    InvokeInstruction,
    JsrInstruction,
    Label,
    LabelTarget,
    LineNumber,
    LoadConstantInstruction,
    LoadInstruction,
    LocalVariable,
    LocalVariableType,
    LookupSwitchInstruction,
    MonitorInstruction,
    NewMultiArrayInstruction,
    NewObjectInstruction,
    NewPrimitiveArrayInstruction,
    NewReferenceArrayInstruction,
    NopInstruction,
    OperatorInstruction,
    PseudoInstruction,
    RetInstruction,
    ReturnInstruction,
    StackInstruction,
    StoreInstruction,
    SwitchCase,
    TableSwitchInstruction,
    ThrowInstruction,
    TypeCheckInstruction,
}
impl Class {
    pub(in crate::wasm::bytecode) const ALL: &[Self] = &[
        Self::ArgumentConstantInstruction,
        Self::ArrayLoadInstruction,
        Self::ArrayStoreInstruction,
        Self::BranchInstruction,
        Self::CharacterRange,
        Self::CodeElement,
        Self::ConstantInstruction,
        Self::ConvertInstruction,
        Self::DiscontinuedInstruction,
        Self::ExceptionCatch,
        Self::FieldInstruction,
        Self::IncrementInstruction,
        Self::Instruction,
        Self::IntrinsicConstantInstruction,
        Self::InvokeDynamicInstruction,
        Self::InvokeInstruction,
        Self::JsrInstruction,
        Self::Label,
        Self::LabelTarget,
        Self::LineNumber,
        Self::LoadConstantInstruction,
        Self::LoadInstruction,
        Self::LocalVariable,
        Self::LocalVariableType,
        Self::LookupSwitchInstruction,
        Self::MonitorInstruction,
        Self::NewMultiArrayInstruction,
        Self::NewObjectInstruction,
        Self::NewPrimitiveArrayInstruction,
        Self::NewReferenceArrayInstruction,
        Self::NopInstruction,
        Self::OperatorInstruction,
        Self::PseudoInstruction,
        Self::RetInstruction,
        Self::ReturnInstruction,
        Self::StackInstruction,
        Self::StoreInstruction,
        Self::SwitchCase,
        Self::TableSwitchInstruction,
        Self::ThrowInstruction,
        Self::TypeCheckInstruction,
    ];
    pub(in crate::wasm::bytecode) fn name(self) -> &'static str {
        match self {
            Self::ArgumentConstantInstruction => {
                "java/lang/classfile/instruction/ConstantInstruction$ArgumentConstantInstruction"
            }
            Self::ArrayLoadInstruction => "java/lang/classfile/instruction/ArrayLoadInstruction",
            Self::ArrayStoreInstruction => "java/lang/classfile/instruction/ArrayStoreInstruction",
            Self::BranchInstruction => "java/lang/classfile/instruction/BranchInstruction",
            Self::CharacterRange => "java/lang/classfile/instruction/CharacterRange",
            Self::CodeElement => "java/lang/classfile/CodeElement",
            Self::ConstantInstruction => "java/lang/classfile/instruction/ConstantInstruction",
            Self::ConvertInstruction => "java/lang/classfile/instruction/ConvertInstruction",
            Self::DiscontinuedInstruction => {
                "java/lang/classfile/instruction/DiscontinuedInstruction"
            }
            Self::ExceptionCatch => "java/lang/classfile/instruction/ExceptionCatch",
            Self::FieldInstruction => "java/lang/classfile/instruction/FieldInstruction",
            Self::IncrementInstruction => "java/lang/classfile/instruction/IncrementInstruction",
            Self::Instruction => "java/lang/classfile/Instruction",
            Self::IntrinsicConstantInstruction => {
                "java/lang/classfile/instruction/ConstantInstruction$IntrinsicConstantInstruction"
            }
            Self::InvokeDynamicInstruction => {
                "java/lang/classfile/instruction/InvokeDynamicInstruction"
            }
            Self::InvokeInstruction => "java/lang/classfile/instruction/InvokeInstruction",
            Self::JsrInstruction => {
                "java/lang/classfile/instruction/DiscontinuedInstruction$JsrInstruction"
            }
            Self::Label => "java/lang/classfile/Label",
            Self::LabelTarget => "java/lang/classfile/instruction/LabelTarget",
            Self::LineNumber => "java/lang/classfile/instruction/LineNumber",
            Self::LoadConstantInstruction => {
                "java/lang/classfile/instruction/ConstantInstruction$LoadConstantInstruction"
            }
            Self::LoadInstruction => "java/lang/classfile/instruction/LoadInstruction",
            Self::LocalVariable => "java/lang/classfile/instruction/LocalVariable",
            Self::LocalVariableType => "java/lang/classfile/instruction/LocalVariableType",
            Self::LookupSwitchInstruction => {
                "java/lang/classfile/instruction/LookupSwitchInstruction"
            }
            Self::MonitorInstruction => "java/lang/classfile/instruction/MonitorInstruction",
            Self::NewMultiArrayInstruction => {
                "java/lang/classfile/instruction/NewMultiArrayInstruction"
            }
            Self::NewObjectInstruction => "java/lang/classfile/instruction/NewObjectInstruction",
            Self::NewPrimitiveArrayInstruction => {
                "java/lang/classfile/instruction/NewPrimitiveArrayInstruction"
            }
            Self::NewReferenceArrayInstruction => {
                "java/lang/classfile/instruction/NewReferenceArrayInstruction"
            }
            Self::NopInstruction => "java/lang/classfile/instruction/NopInstruction",
            Self::OperatorInstruction => "java/lang/classfile/instruction/OperatorInstruction",
            Self::PseudoInstruction => "java/lang/classfile/PseudoInstruction",
            Self::RetInstruction => {
                "java/lang/classfile/instruction/DiscontinuedInstruction$RetInstruction"
            }
            Self::ReturnInstruction => "java/lang/classfile/instruction/ReturnInstruction",
            Self::StackInstruction => "java/lang/classfile/instruction/StackInstruction",
            Self::StoreInstruction => "java/lang/classfile/instruction/StoreInstruction",
            Self::SwitchCase => "java/lang/classfile/instruction/SwitchCase",
            Self::TableSwitchInstruction => {
                "java/lang/classfile/instruction/TableSwitchInstruction"
            }
            Self::ThrowInstruction => "java/lang/classfile/instruction/ThrowInstruction",
            Self::TypeCheckInstruction => "java/lang/classfile/instruction/TypeCheckInstruction",
        }
    }
    pub(in crate::wasm::bytecode) fn access(self) -> u16 {
        match self {
            Self::ArgumentConstantInstruction => 1545,
            Self::IntrinsicConstantInstruction => 1545,
            Self::JsrInstruction => 1545,
            Self::LoadConstantInstruction => 1545,
            Self::RetInstruction => 1545,
            _ => 1537,
        }
    }
    pub(in crate::wasm::bytecode) fn interfaces(self) -> Vec<Builtin> {
        match self {
            Self::ArgumentConstantInstruction
            | Self::IntrinsicConstantInstruction
            | Self::LoadConstantInstruction => vec![contract(
                "java/lang/classfile/instruction/ConstantInstruction",
            )],
            Self::ArrayLoadInstruction
            | Self::ArrayStoreInstruction
            | Self::BranchInstruction
            | Self::ConstantInstruction
            | Self::ConvertInstruction
            | Self::DiscontinuedInstruction
            | Self::FieldInstruction
            | Self::IncrementInstruction
            | Self::InvokeDynamicInstruction
            | Self::InvokeInstruction
            | Self::LoadInstruction
            | Self::LookupSwitchInstruction
            | Self::MonitorInstruction
            | Self::NewMultiArrayInstruction
            | Self::NewObjectInstruction
            | Self::NewPrimitiveArrayInstruction
            | Self::NewReferenceArrayInstruction
            | Self::NopInstruction
            | Self::OperatorInstruction
            | Self::ReturnInstruction
            | Self::StackInstruction
            | Self::StoreInstruction
            | Self::TableSwitchInstruction
            | Self::ThrowInstruction
            | Self::TypeCheckInstruction => vec![contract("java/lang/classfile/Instruction")],
            Self::CharacterRange
            | Self::ExceptionCatch
            | Self::LabelTarget
            | Self::LineNumber
            | Self::LocalVariable
            | Self::LocalVariableType => vec![contract("java/lang/classfile/PseudoInstruction")],
            Self::CodeElement => vec![contract("java/lang/classfile/ClassFileElement")],
            Self::Instruction | Self::PseudoInstruction => {
                vec![contract("java/lang/classfile/CodeElement")]
            }
            Self::JsrInstruction | Self::RetInstruction => vec![contract(
                "java/lang/classfile/instruction/DiscontinuedInstruction",
            )],
            Self::Label | Self::SwitchCase => vec![],
        }
    }
}
pub(in crate::wasm::bytecode) fn entries(k: Class) -> &'static [(&'static str, &'static str, u16)] {
    match k {
        Class::ArgumentConstantInstruction => &[
            ("constantValue", "()Ljava/lang/Integer;", 1025),
            ("constantValue", "()Ljava/lang/constant/ConstantDesc;", 4161),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1),
        ],
        Class::ArrayLoadInstruction => &[
            (
                "of",
                "(Ljava/lang/classfile/Opcode;)Ljava/lang/classfile/instruction/ArrayLoadInstruction;",
                9,
            ),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1025),
        ],
        Class::ArrayStoreInstruction => &[
            (
                "of",
                "(Ljava/lang/classfile/Opcode;)Ljava/lang/classfile/instruction/ArrayStoreInstruction;",
                9,
            ),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1025),
        ],
        Class::BranchInstruction => &[
            (
                "of",
                "(Ljava/lang/classfile/Opcode;Ljava/lang/classfile/Label;)Ljava/lang/classfile/instruction/BranchInstruction;",
                9,
            ),
            ("target", "()Ljava/lang/classfile/Label;", 1025),
        ],
        Class::CharacterRange => &[
            ("characterRangeEnd", "()I", 1025),
            ("characterRangeStart", "()I", 1025),
            ("endScope", "()Ljava/lang/classfile/Label;", 1025),
            ("flags", "()I", 1025),
            (
                "of",
                "(Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;III)Ljava/lang/classfile/instruction/CharacterRange;",
                9,
            ),
            ("startScope", "()Ljava/lang/classfile/Label;", 1025),
        ],
        Class::CodeElement => &[],
        Class::ConstantInstruction => &[
            ("constantValue", "()Ljava/lang/constant/ConstantDesc;", 1025),
            (
                "ofArgument",
                "(Ljava/lang/classfile/Opcode;I)Ljava/lang/classfile/instruction/ConstantInstruction$ArgumentConstantInstruction;",
                9,
            ),
            (
                "ofIntrinsic",
                "(Ljava/lang/classfile/Opcode;)Ljava/lang/classfile/instruction/ConstantInstruction$IntrinsicConstantInstruction;",
                9,
            ),
            (
                "ofLoad",
                "(Ljava/lang/classfile/Opcode;Ljava/lang/classfile/constantpool/LoadableConstantEntry;)Ljava/lang/classfile/instruction/ConstantInstruction$LoadConstantInstruction;",
                9,
            ),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1025),
        ],
        Class::ConvertInstruction => &[
            ("fromType", "()Ljava/lang/classfile/TypeKind;", 1025),
            (
                "of",
                "(Ljava/lang/classfile/Opcode;)Ljava/lang/classfile/instruction/ConvertInstruction;",
                9,
            ),
            (
                "of",
                "(Ljava/lang/classfile/TypeKind;Ljava/lang/classfile/TypeKind;)Ljava/lang/classfile/instruction/ConvertInstruction;",
                9,
            ),
            ("toType", "()Ljava/lang/classfile/TypeKind;", 1025),
        ],
        Class::DiscontinuedInstruction => &[],
        Class::ExceptionCatch => &[
            ("catchType", "()Ljava/util/Optional;", 1025),
            ("handler", "()Ljava/lang/classfile/Label;", 1025),
            (
                "of",
                "(Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;)Ljava/lang/classfile/instruction/ExceptionCatch;",
                9,
            ),
            (
                "of",
                "(Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;Ljava/util/Optional;)Ljava/lang/classfile/instruction/ExceptionCatch;",
                9,
            ),
            ("tryEnd", "()Ljava/lang/classfile/Label;", 1025),
            ("tryStart", "()Ljava/lang/classfile/Label;", 1025),
        ],
        Class::FieldInstruction => &[
            (
                "field",
                "()Ljava/lang/classfile/constantpool/FieldRefEntry;",
                1025,
            ),
            ("name", "()Ljava/lang/classfile/constantpool/Utf8Entry;", 1),
            (
                "of",
                "(Ljava/lang/classfile/Opcode;Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/instruction/FieldInstruction;",
                9,
            ),
            (
                "of",
                "(Ljava/lang/classfile/Opcode;Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/instruction/FieldInstruction;",
                9,
            ),
            (
                "of",
                "(Ljava/lang/classfile/Opcode;Ljava/lang/classfile/constantpool/FieldRefEntry;)Ljava/lang/classfile/instruction/FieldInstruction;",
                9,
            ),
            (
                "owner",
                "()Ljava/lang/classfile/constantpool/ClassEntry;",
                1,
            ),
            ("type", "()Ljava/lang/classfile/constantpool/Utf8Entry;", 1),
            ("typeSymbol", "()Ljava/lang/constant/ClassDesc;", 1),
        ],
        Class::IncrementInstruction => &[
            ("constant", "()I", 1025),
            (
                "of",
                "(II)Ljava/lang/classfile/instruction/IncrementInstruction;",
                9,
            ),
            ("slot", "()I", 1025),
        ],
        Class::Instruction => &[
            ("opcode", "()Ljava/lang/classfile/Opcode;", 1025),
            ("sizeInBytes", "()I", 1025),
        ],
        Class::IntrinsicConstantInstruction => {
            &[("typeKind", "()Ljava/lang/classfile/TypeKind;", 1)]
        }
        Class::InvokeDynamicInstruction => &[
            ("bootstrapArgs", "()Ljava/util/List;", 1),
            (
                "bootstrapMethod",
                "()Ljava/lang/constant/DirectMethodHandleDesc;",
                1,
            ),
            (
                "invokedynamic",
                "()Ljava/lang/classfile/constantpool/InvokeDynamicEntry;",
                1025,
            ),
            ("name", "()Ljava/lang/classfile/constantpool/Utf8Entry;", 1),
            (
                "of",
                "(Ljava/lang/classfile/constantpool/InvokeDynamicEntry;)Ljava/lang/classfile/instruction/InvokeDynamicInstruction;",
                9,
            ),
            ("type", "()Ljava/lang/classfile/constantpool/Utf8Entry;", 1),
            ("typeSymbol", "()Ljava/lang/constant/MethodTypeDesc;", 1),
        ],
        Class::InvokeInstruction => &[
            ("count", "()I", 1025),
            ("isInterface", "()Z", 1025),
            (
                "method",
                "()Ljava/lang/classfile/constantpool/MemberRefEntry;",
                1025,
            ),
            ("name", "()Ljava/lang/classfile/constantpool/Utf8Entry;", 1),
            (
                "of",
                "(Ljava/lang/classfile/Opcode;Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;Z)Ljava/lang/classfile/instruction/InvokeInstruction;",
                9,
            ),
            (
                "of",
                "(Ljava/lang/classfile/Opcode;Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/constantpool/Utf8Entry;Z)Ljava/lang/classfile/instruction/InvokeInstruction;",
                9,
            ),
            (
                "of",
                "(Ljava/lang/classfile/Opcode;Ljava/lang/classfile/constantpool/MemberRefEntry;)Ljava/lang/classfile/instruction/InvokeInstruction;",
                9,
            ),
            (
                "owner",
                "()Ljava/lang/classfile/constantpool/ClassEntry;",
                1,
            ),
            ("type", "()Ljava/lang/classfile/constantpool/Utf8Entry;", 1),
            ("typeSymbol", "()Ljava/lang/constant/MethodTypeDesc;", 1),
        ],
        Class::JsrInstruction => &[
            (
                "of",
                "(Ljava/lang/classfile/Label;)Ljava/lang/classfile/instruction/DiscontinuedInstruction$JsrInstruction;",
                9,
            ),
            (
                "of",
                "(Ljava/lang/classfile/Opcode;Ljava/lang/classfile/Label;)Ljava/lang/classfile/instruction/DiscontinuedInstruction$JsrInstruction;",
                9,
            ),
            ("target", "()Ljava/lang/classfile/Label;", 1025),
        ],
        Class::Label => &[],
        Class::LabelTarget => &[("label", "()Ljava/lang/classfile/Label;", 1025)],
        Class::LineNumber => &[
            ("line", "()I", 1025),
            ("of", "(I)Ljava/lang/classfile/instruction/LineNumber;", 9),
        ],
        Class::LoadConstantInstruction => &[
            (
                "constantEntry",
                "()Ljava/lang/classfile/constantpool/LoadableConstantEntry;",
                1025,
            ),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1),
        ],
        Class::LoadInstruction => &[
            (
                "of",
                "(Ljava/lang/classfile/Opcode;I)Ljava/lang/classfile/instruction/LoadInstruction;",
                9,
            ),
            (
                "of",
                "(Ljava/lang/classfile/TypeKind;I)Ljava/lang/classfile/instruction/LoadInstruction;",
                9,
            ),
            ("slot", "()I", 1025),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1025),
        ],
        Class::LocalVariable => &[
            ("endScope", "()Ljava/lang/classfile/Label;", 1025),
            (
                "name",
                "()Ljava/lang/classfile/constantpool/Utf8Entry;",
                1025,
            ),
            (
                "of",
                "(ILjava/lang/String;Ljava/lang/constant/ClassDesc;Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;)Ljava/lang/classfile/instruction/LocalVariable;",
                9,
            ),
            (
                "of",
                "(ILjava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;)Ljava/lang/classfile/instruction/LocalVariable;",
                9,
            ),
            ("slot", "()I", 1025),
            ("startScope", "()Ljava/lang/classfile/Label;", 1025),
            (
                "type",
                "()Ljava/lang/classfile/constantpool/Utf8Entry;",
                1025,
            ),
            ("typeSymbol", "()Ljava/lang/constant/ClassDesc;", 1),
        ],
        Class::LocalVariableType => &[
            ("endScope", "()Ljava/lang/classfile/Label;", 1025),
            (
                "name",
                "()Ljava/lang/classfile/constantpool/Utf8Entry;",
                1025,
            ),
            (
                "of",
                "(ILjava/lang/String;Ljava/lang/classfile/Signature;Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;)Ljava/lang/classfile/instruction/LocalVariableType;",
                9,
            ),
            (
                "of",
                "(ILjava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;)Ljava/lang/classfile/instruction/LocalVariableType;",
                9,
            ),
            (
                "signature",
                "()Ljava/lang/classfile/constantpool/Utf8Entry;",
                1025,
            ),
            ("signatureSymbol", "()Ljava/lang/classfile/Signature;", 1),
            ("slot", "()I", 1025),
            ("startScope", "()Ljava/lang/classfile/Label;", 1025),
        ],
        Class::LookupSwitchInstruction => &[
            ("cases", "()Ljava/util/List;", 1025),
            ("defaultTarget", "()Ljava/lang/classfile/Label;", 1025),
            (
                "of",
                "(Ljava/lang/classfile/Label;Ljava/util/List;)Ljava/lang/classfile/instruction/LookupSwitchInstruction;",
                9,
            ),
        ],
        Class::MonitorInstruction => &[(
            "of",
            "(Ljava/lang/classfile/Opcode;)Ljava/lang/classfile/instruction/MonitorInstruction;",
            9,
        )],
        Class::NewMultiArrayInstruction => &[
            (
                "arrayType",
                "()Ljava/lang/classfile/constantpool/ClassEntry;",
                1025,
            ),
            ("dimensions", "()I", 1025),
            (
                "of",
                "(Ljava/lang/classfile/constantpool/ClassEntry;I)Ljava/lang/classfile/instruction/NewMultiArrayInstruction;",
                9,
            ),
        ],
        Class::NewObjectInstruction => &[
            (
                "className",
                "()Ljava/lang/classfile/constantpool/ClassEntry;",
                1025,
            ),
            (
                "of",
                "(Ljava/lang/classfile/constantpool/ClassEntry;)Ljava/lang/classfile/instruction/NewObjectInstruction;",
                9,
            ),
        ],
        Class::NewPrimitiveArrayInstruction => &[
            (
                "of",
                "(Ljava/lang/classfile/TypeKind;)Ljava/lang/classfile/instruction/NewPrimitiveArrayInstruction;",
                9,
            ),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1025),
        ],
        Class::NewReferenceArrayInstruction => &[
            (
                "componentType",
                "()Ljava/lang/classfile/constantpool/ClassEntry;",
                1025,
            ),
            (
                "of",
                "(Ljava/lang/classfile/constantpool/ClassEntry;)Ljava/lang/classfile/instruction/NewReferenceArrayInstruction;",
                9,
            ),
        ],
        Class::NopInstruction => &[(
            "of",
            "()Ljava/lang/classfile/instruction/NopInstruction;",
            9,
        )],
        Class::OperatorInstruction => &[
            (
                "of",
                "(Ljava/lang/classfile/Opcode;)Ljava/lang/classfile/instruction/OperatorInstruction;",
                9,
            ),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1025),
        ],
        Class::PseudoInstruction => &[],
        Class::RetInstruction => &[
            (
                "of",
                "(I)Ljava/lang/classfile/instruction/DiscontinuedInstruction$RetInstruction;",
                9,
            ),
            (
                "of",
                "(Ljava/lang/classfile/Opcode;I)Ljava/lang/classfile/instruction/DiscontinuedInstruction$RetInstruction;",
                9,
            ),
            ("slot", "()I", 1025),
        ],
        Class::ReturnInstruction => &[
            (
                "of",
                "(Ljava/lang/classfile/Opcode;)Ljava/lang/classfile/instruction/ReturnInstruction;",
                9,
            ),
            (
                "of",
                "(Ljava/lang/classfile/TypeKind;)Ljava/lang/classfile/instruction/ReturnInstruction;",
                9,
            ),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1025),
        ],
        Class::StackInstruction => &[(
            "of",
            "(Ljava/lang/classfile/Opcode;)Ljava/lang/classfile/instruction/StackInstruction;",
            9,
        )],
        Class::StoreInstruction => &[
            (
                "of",
                "(Ljava/lang/classfile/Opcode;I)Ljava/lang/classfile/instruction/StoreInstruction;",
                9,
            ),
            (
                "of",
                "(Ljava/lang/classfile/TypeKind;I)Ljava/lang/classfile/instruction/StoreInstruction;",
                9,
            ),
            ("slot", "()I", 1025),
            ("typeKind", "()Ljava/lang/classfile/TypeKind;", 1025),
        ],
        Class::SwitchCase => &[
            ("caseValue", "()I", 1025),
            (
                "of",
                "(ILjava/lang/classfile/Label;)Ljava/lang/classfile/instruction/SwitchCase;",
                9,
            ),
            ("target", "()Ljava/lang/classfile/Label;", 1025),
        ],
        Class::TableSwitchInstruction => &[
            ("cases", "()Ljava/util/List;", 1025),
            ("defaultTarget", "()Ljava/lang/classfile/Label;", 1025),
            ("highValue", "()I", 1025),
            ("lowValue", "()I", 1025),
            (
                "of",
                "(IILjava/lang/classfile/Label;Ljava/util/List;)Ljava/lang/classfile/instruction/TableSwitchInstruction;",
                9,
            ),
        ],
        Class::ThrowInstruction => &[(
            "of",
            "()Ljava/lang/classfile/instruction/ThrowInstruction;",
            9,
        )],
        Class::TypeCheckInstruction => &[
            (
                "of",
                "(Ljava/lang/classfile/Opcode;Ljava/lang/classfile/constantpool/ClassEntry;)Ljava/lang/classfile/instruction/TypeCheckInstruction;",
                9,
            ),
            (
                "of",
                "(Ljava/lang/classfile/Opcode;Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/instruction/TypeCheckInstruction;",
                9,
            ),
            (
                "type",
                "()Ljava/lang/classfile/constantpool/ClassEntry;",
                1025,
            ),
        ],
    }
}
