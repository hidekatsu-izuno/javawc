//! Managed Java Class-File API metadata backed by the structural classfile decoder.

mod annotations;
pub(super) mod bridges;
pub(super) mod constants;
use annotations::{A, Op};
mod code;
pub(in crate::wasm) mod decoded;
mod elements;
mod options;
mod pool;
mod attributes;
pub(super) mod handles;
pub(super) mod symbols;
use crate::wasm::archive_runtime::symbol as sym;
use abi::AttributeKind as Kind;
use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{ABSTRACT, FINAL, INTERFACE, MODULE, PUBLIC, STATIC},
    wasm::archive_runtime::{Import, class_file as abi},
};

use super::{
    Body, Value,
    arrays::ARRAY_HEAP,
    collections::{self, Class as Collection},
    concat::word,
    documents::{cast, field, nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    http,
    instant::static_call,
    language::{self, access_flags},
    link::{Linker, NULL_REF},
    resource,
};

use constants::BOOTSTRAP_FACTORY;
const STATE: u32 = 0;
const THIS_CLASS: u32 = 1;
const SUPERCLASS: u32 = 2;
const INTERFACES: u32 = 3;
const FIELDS: u32 = 4;
const METHODS: u32 = 5;
const MEMBER_INDEX: u32 = 1;
const MEMBER_PARENT: u32 = 2;
const MEMBER_NAME: u32 = 3;
const MEMBER_DESCRIPTOR: u32 = 4;
const MASK: u32 = 0;
const LOCATION: u32 = 1;
const ACCESS_FLAGS: u32 = 2;
const STATE_TYPE: ValType = ValType::Ref(RefType::EXTERNREF);
const ARRAY: ValType = ValType::Ref(RefType {
    nullable: true,
    heap_type: ARRAY_HEAP,
});

const CONTEXT: &str = "()Ljava/lang/classfile/ClassFile;";
const PARSE: &str = "([B)Ljava/lang/classfile/ClassModel;";
const FLAG: &str = "()Ljava/lang/classfile/AccessFlags;";
const FLAG_LOCATION: &str = "()Ljava/lang/reflect/AccessFlag$Location;";
const ENTRY: &str = "()Ljava/lang/classfile/constantpool/ClassEntry;";
const UTF8: &str = "()Ljava/lang/classfile/constantpool/Utf8Entry;";
const MAPPER: &str = "()Ljava/lang/classfile/AttributeMapper;";
const LIST: &str = "()Ljava/util/List;";
const OPTIONAL: &str = "()Ljava/util/Optional;";
const SET: &str = "()Ljava/util/Set;";
const TEXT: &str = "()Ljava/lang/String;";

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    File,
    Context,
    ClassFileOption,
    AttributeMapperOption,
    ParsedAttributeMapperOption,
    ClassHierarchyResolverOption,
    ParsedClassHierarchyResolverOption,
    ClassHierarchyResolver,
    ClassHierarchyInfo,
    HierarchyInfo,
    HierarchyResolverImpl,
    ClassModel,
    ParsedClass,
    FieldModel,
    ParsedField,
    MethodModel,
    CodeModel,
    ParsedMethod,
    AccessFlags,
    ParsedFlags,
    ClassEntry,
    ParsedClassEntry,
    Utf8Entry,
    ParsedUtf8,
    ClassFileVersion,
    ParsedVersion,
    Superclass,
    ParsedSuperclass,
    Interfaces,
    ParsedInterfaces,
    Attribute,
    Attributes,
    AttributeMapper,
    StandardMapper,
    InnerClassInfo,
    ParsedInner,
    AttributeType(Kind),
    Bound(Kind),
    ValueType(A),
    ParsedValue(A),
    Constable,
    Annotation,
    ParsedAnnotation,
    AnnotationElement,
    ParsedElement,
    AnnotationValue,
    OfConstant,
    ConstantDesc,
    ConstantDescs,
    DynamicConstantDesc,
    EnumDesc,
    AnonymousDescriptor,
    DirectDescriptor,
    HandleKind,
    TypeDescriptor,
    OfField,
    OfMethod,
    ClassDesc,
    MethodTypeDesc,
    ClassSymbol,
    MethodSymbol,
    CompoundElement,
    AttributedElement,
    ClassFileElement,
    ClassElement,
    FieldElement,
    MethodElement,
    PoolEntry,
    LoadableConstantEntry,
    ParsedConstant,
    ConstantValueEntry,
    LiteralEntry(u8),
    LiteralValue(u8),
    AnnotationConstantValueEntry,
}

use Class::*;

impl Class {
    pub(super) const ALL: &[Self] = &[
        File,
        Context,
        ClassFileOption,
        AttributeMapperOption,
        ParsedAttributeMapperOption,
        ClassHierarchyResolverOption,
        ParsedClassHierarchyResolverOption,
        ClassHierarchyResolver,
        ClassHierarchyInfo,
        HierarchyInfo,
        HierarchyResolverImpl,
        ClassModel,
        ParsedClass,
        FieldModel,
        ParsedField,
        MethodModel,
        CodeModel,
        ParsedMethod,
        AccessFlags,
        ParsedFlags,
        ClassEntry,
        ParsedClassEntry,
        Utf8Entry,
        ParsedUtf8,
        ClassFileVersion,
        ParsedVersion,
        Superclass,
        ParsedSuperclass,
        Interfaces,
        ParsedInterfaces,
        Attribute,
        Attributes,
        AttributeMapper,
        StandardMapper,
        InnerClassInfo,
        ParsedInner,
        Constable,
        Annotation,
        ParsedAnnotation,
        AnnotationElement,
        ParsedElement,
        AnnotationValue,
        OfConstant,
        ConstantDesc,
        ClassDesc,
        MethodTypeDesc,
        ClassSymbol,
        MethodSymbol,
        CompoundElement,
        AttributedElement,
        ClassFileElement,
        ClassElement,
        FieldElement,
        MethodElement,
        PoolEntry,
        LoadableConstantEntry,
        ParsedConstant,
        ConstantValueEntry,
        AnnotationConstantValueEntry,
        ConstantDescs,
        DynamicConstantDesc,
        EnumDesc,
        AnonymousDescriptor,
        DirectDescriptor,
        HandleKind,
        TypeDescriptor,
        OfField,
        OfMethod,
    ];

    pub(super) fn all() -> impl Iterator<Item = Self> {
        Self::ALL
            .iter()
            .copied()
            .chain((1..=5).flat_map(|tag| [LiteralEntry(tag), LiteralValue(tag)]))
            .chain(A::ALL.iter().flat_map(|&a| [ValueType(a), ParsedValue(a)]))
            .chain(
                Kind::ALL
                    .iter()
                    .flat_map(|&kind| [AttributeType(kind), Bound(kind)]),
            )
    }

    fn builtin(self) -> Builtin {
        Builtin::ClassFileApi(self)
    }

    pub fn name(self) -> &'static str {
        match self {
            File => "java/lang/classfile/ClassFile",
            Context => "jdk/internal/classfile/impl/ClassFileImpl",
            ClassFileOption => "java/lang/classfile/ClassFile$Option",
            AttributeMapperOption => "java/lang/classfile/ClassFile$AttributeMapperOption",
            ParsedAttributeMapperOption => "javawc/internal/AttributeMapperOptionImpl",
            ClassHierarchyResolverOption => "java/lang/classfile/ClassFile$ClassHierarchyResolverOption",
            ParsedClassHierarchyResolverOption => "javawc/internal/ClassHierarchyResolverOptionImpl",
            ClassHierarchyResolver => "java/lang/classfile/ClassHierarchyResolver",
            ClassHierarchyInfo => "java/lang/classfile/ClassHierarchyResolver$ClassHierarchyInfo",
            HierarchyInfo => "javawc/internal/ClassHierarchyInfoImpl",
            HierarchyResolverImpl => "javawc/internal/ClassHierarchyResolverImpl",
            ClassModel => "java/lang/classfile/ClassModel",
            ParsedClass => "jdk/internal/classfile/impl/ClassImpl",
            FieldModel => "java/lang/classfile/FieldModel",
            ParsedField => "jdk/internal/classfile/impl/FieldImpl",
            MethodModel => "java/lang/classfile/MethodModel",
            CodeModel => "java/lang/classfile/CodeModel",
            ParsedMethod => "jdk/internal/classfile/impl/MethodImpl",
            AccessFlags => "java/lang/classfile/AccessFlags",
            ParsedFlags => "jdk/internal/classfile/impl/AccessFlagsImpl",
            ClassEntry => "java/lang/classfile/constantpool/ClassEntry",
            ParsedClassEntry => "jdk/internal/classfile/impl/AbstractPoolEntry$ClassEntryImpl",
            Utf8Entry => "java/lang/classfile/constantpool/Utf8Entry",
            ParsedUtf8 => "jdk/internal/classfile/impl/AbstractPoolEntry$Utf8EntryImpl",
            ClassFileVersion => "java/lang/classfile/ClassFileVersion",
            ParsedVersion => "jdk/internal/classfile/impl/ClassFileVersionImpl",
            Superclass => "java/lang/classfile/Superclass",
            ParsedSuperclass => "jdk/internal/classfile/impl/SuperclassImpl",
            Interfaces => "java/lang/classfile/Interfaces",
            ParsedInterfaces => "jdk/internal/classfile/impl/InterfacesImpl",
            Attribute => "java/lang/classfile/Attribute",
            Attributes => "java/lang/classfile/Attributes",
            AttributeMapper => "java/lang/classfile/AttributeMapper",
            StandardMapper => "javawc/internal/StandardAttributeMapper",
            InnerClassInfo => "java/lang/classfile/attribute/InnerClassInfo",
            ParsedInner => "jdk/internal/classfile/impl/UnboundAttribute$UnboundInnerClassInfo",
            AttributeType(kind) => kind.interface(),
            Bound(kind) => kind.implementation(),
            Constable => "java/lang/constant/Constable",
            Annotation => "java/lang/classfile/Annotation",
            ParsedAnnotation => "javawc/internal/ParsedAnnotation",
            AnnotationElement => "java/lang/classfile/AnnotationElement",
            ParsedElement => "javawc/internal/ParsedElement",
            AnnotationValue => "java/lang/classfile/AnnotationValue",
            OfConstant => "java/lang/classfile/AnnotationValue$OfConstant",
            ValueType(a) => a.name(),
            ParsedValue(a) => a.implementation(),
            ConstantDesc => "java/lang/constant/ConstantDesc",
            ConstantDescs => "java/lang/constant/ConstantDescs",
            DynamicConstantDesc => "java/lang/constant/DynamicConstantDesc",
            EnumDesc => "java/lang/Enum$EnumDesc",
            AnonymousDescriptor => "java/lang/constant/DynamicConstantDesc$AnonymousDynamicConstantDesc",
            HandleKind => "java/lang/constant/DirectMethodHandleDesc$Kind",
            DirectDescriptor => "java/lang/constant/DirectMethodHandleDescImpl",
            TypeDescriptor => "java/lang/invoke/TypeDescriptor",
            OfField => "java/lang/invoke/TypeDescriptor$OfField",
            OfMethod => "java/lang/invoke/TypeDescriptor$OfMethod",
            ClassDesc => "java/lang/constant/ClassDesc",
            MethodTypeDesc => "java/lang/constant/MethodTypeDesc",
            ClassSymbol => "javawc/internal/ClassSymbol",
            MethodSymbol => "javawc/internal/MethodSymbol",
            CompoundElement => "java/lang/classfile/CompoundElement",
            AttributedElement => "java/lang/classfile/AttributedElement",
            ClassFileElement => "java/lang/classfile/ClassFileElement",
            ClassElement => "java/lang/classfile/ClassElement",
            FieldElement => "java/lang/classfile/FieldElement",
            MethodElement => "java/lang/classfile/MethodElement",
            PoolEntry => "java/lang/classfile/constantpool/PoolEntry",
            ConstantValueEntry => "java/lang/classfile/constantpool/ConstantValueEntry",
            LiteralEntry(k) => pool::NAMES[(k - 1) as usize].0,
            LiteralValue(k) => pool::NAMES[(k - 1) as usize].1,
            ParsedConstant => "javawc/internal/ParsedConstant",
            LoadableConstantEntry => "java/lang/classfile/constantpool/LoadableConstantEntry",
            AnnotationConstantValueEntry => {
                "java/lang/classfile/constantpool/AnnotationConstantValueEntry"
            }
        }
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                HandleKind => FINAL | crate::java::classfile::ENUM,
                DynamicConstantDesc => ABSTRACT,
                EnumDesc | AnonymousDescriptor | DirectDescriptor => FINAL,
                ConstantDescs | Attributes | StandardMapper | ClassSymbol | MethodSymbol
                | ParsedConstant | LiteralValue(_) | Context | ParsedClass | ParsedField | ParsedMethod
                | ParsedFlags | ParsedClassEntry | ParsedUtf8 | ParsedVersion
                | ParsedSuperclass | ParsedInterfaces | ParsedInner | Bound(_)
                | ParsedAnnotation | ParsedElement | ParsedValue(_)
                | ParsedAttributeMapperOption | ParsedClassHierarchyResolverOption
                | HierarchyInfo | HierarchyResolverImpl => FINAL,
                _ => INTERFACE | ABSTRACT,
            }
    }

    pub fn interfaces(self) -> Vec<Builtin> {
        match self {
            ClassFileVersion | Superclass | Interfaces => vec![ClassElement.builtin()],
            ParsedAnnotation => vec![Annotation.builtin()],
            ParsedElement => vec![AnnotationElement.builtin()],
            ParsedValue(a) => vec![ValueType(a).builtin()],
            OfConstant | ValueType(A::Class | A::Enum | A::Annotation | A::Array) => {
                vec![AnnotationValue.builtin()]
            }
            ValueType(_) => vec![OfConstant.builtin()],
            ParsedInner => vec![InnerClassInfo.builtin()],
            ParsedVersion => vec![ClassFileVersion.builtin()],
            ParsedSuperclass => vec![Superclass.builtin()],
            ParsedInterfaces => vec![Interfaces.builtin()],
            StandardMapper => vec![AttributeMapper.builtin()],
            Attribute => vec![ClassFileElement.builtin()],
            AttributeType(kind) => elements::interfaces(kind),
            Bound(kind) => vec![AttributeType(kind).builtin()],
            ClassSymbol => vec![ClassDesc.builtin()],
            MethodSymbol => vec![MethodTypeDesc.builtin()],
            OfField | OfMethod => vec![TypeDescriptor.builtin()],
            DynamicConstantDesc => vec![ConstantDesc.builtin()],
            DirectDescriptor => vec![constants::DIRECT],
            ClassDesc => vec![ConstantDesc.builtin(), OfField.builtin()],
            MethodTypeDesc => vec![ConstantDesc.builtin(), OfMethod.builtin()],
            Context => vec![File.builtin()],
            AttributeMapperOption | ClassHierarchyResolverOption => vec![ClassFileOption.builtin()],
            ParsedAttributeMapperOption => vec![AttributeMapperOption.builtin()],
            ParsedClassHierarchyResolverOption => vec![ClassHierarchyResolverOption.builtin()],
            HierarchyInfo => vec![ClassHierarchyInfo.builtin()],
            HierarchyResolverImpl => vec![ClassHierarchyResolver.builtin()],
            ParsedClass => vec![ClassModel.builtin()],
            ParsedField => vec![FieldModel.builtin()],
            ParsedMethod => vec![MethodModel.builtin()],
            ParsedFlags => vec![AccessFlags.builtin()],
            ParsedClassEntry => vec![ClassEntry.builtin()],
            ParsedUtf8 => vec![Utf8Entry.builtin()],
            ClassModel => vec![CompoundElement.builtin(), AttributedElement.builtin()],
            CodeModel => vec![
                CompoundElement.builtin(),
                AttributedElement.builtin(),
                MethodElement.builtin(),
            ],
            FieldModel | MethodModel => vec![
                CompoundElement.builtin(),
                AttributedElement.builtin(),
                ClassElement.builtin(),
            ],
            AccessFlags => vec![
                ClassElement.builtin(),
                MethodElement.builtin(),
                FieldElement.builtin(),
            ],
            CompoundElement => vec![
                ClassFileElement.builtin(),
                Builtin::Collections(Collection::Iterable),
            ],
            AttributedElement | ClassElement | FieldElement | MethodElement => {
                vec![ClassFileElement.builtin()]
            }
            LiteralValue(k) => vec![LiteralEntry(k).builtin()],
            LiteralEntry(5) => vec![ConstantValueEntry.builtin()],
            LiteralEntry(_) => vec![AnnotationConstantValueEntry.builtin(), ConstantValueEntry.builtin()],
            ParsedConstant | ConstantValueEntry | ClassEntry => vec![LoadableConstantEntry.builtin()],
            Utf8Entry => vec![
                Builtin::Language(language::Class::CharSequence),
                AnnotationConstantValueEntry.builtin(),
            ],
            LoadableConstantEntry | AnnotationConstantValueEntry => vec![PoolEntry.builtin()],
            _ => Vec::new(),
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            ParsedAnnotation | ParsedElement | ParsedValue(_) => &[STATE_TYPE, ValType::I32],
            StandardMapper => &[PAYLOAD, ValType::I32, ValType::I32],
            Context | ParsedAttributeMapperOption | ParsedClassHierarchyResolverOption => &[PAYLOAD],
            HierarchyInfo => &[ValType::I32, PAYLOAD],
            HierarchyResolverImpl => &[ValType::I32, PAYLOAD, PAYLOAD],
            ParsedInner => &[ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD],
            Bound(k) if attributes::cached_kind(k) => {
                &[PAYLOAD, STATE_TYPE, ValType::I32, ValType::I32, PAYLOAD]
            }
            ParsedVersion => &[ValType::I32; 2],
            ParsedSuperclass | ParsedInterfaces => &[PAYLOAD],
            Bound(Kind::Code) => &[
                PAYLOAD,
                STATE_TYPE,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
            ],
            Bound(_) => &[PAYLOAD, STATE_TYPE, ValType::I32, ValType::I32],
            ParsedClass => &[
                STATE_TYPE, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD,
            ],
            ParsedField | ParsedMethod => {
                &[STATE_TYPE, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD]
            }
            ParsedConstant | LiteralValue(_) => &[ValType::I32, PAYLOAD, ValType::I32],
            ParsedFlags => &[ValType::I32, PAYLOAD, PAYLOAD],
            DynamicConstantDesc => &[PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32],
            HandleKind => &[ValType::I32; 2],
            DirectDescriptor => &[PAYLOAD; 5],
            MethodSymbol => &[PAYLOAD; 4],
            ClassSymbol | ParsedClassEntry | ParsedUtf8 => &[PAYLOAD],
            _ => &[],
        }
    }

    fn category(self) -> i32 {
        match self {
            ParsedClass => abi::CLASS,
            ParsedField => abi::FIELD,
            ParsedMethod => abi::METHOD,
            Bound(Kind::Code) => abi::CODE,
            _ => unreachable!("model category"),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Of,
    OptionOp(options::Op),
    AttributeOp(attributes::Op),
    Pool(pool::Op),
    Handles(handles::Op),
    BootstrapFactory(bool),
    DescriptorValue(&'static str),
    Latest(bool),
    Abstract,
    Parse,
    Version(i32),
    ModuleInfo,
    ModelFlags,
    NewVersion,
    Read(Op),
    Symbol(i32),
    MemberSymbol(bool),
    EntrySymbol,
    Parameters(bool),
    SymbolEquality(bool),
    Resolve(bool),
    TypedResolution,
    Bridge(bridges::Bridge),
    Compose(i32),
    VarargsAbstract,
    InnerClasses,
    InnerFlags,
    InnerHas,
    Elements,
    Attributes,
    MapperFactory(Kind),
    SingleAttribute,
    Mapper,
    Find(bool),
    Traverse(&'static str, &'static str),
    CodeNumber(i32),
    Code(&'static str),
    ClassName(bool),
    List(i32, u32),
    Parent,
    MemberText(bool),
    Field(u32),
    InternalName,
    Utf8(&'static str, &'static str),
    Mask,
    Flags,
    HasFlag,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, desc => Self;
        (ParsedConstant | LiteralValue(_),"constantValue","()Ljava/lang/constant/ConstantDesc;")=>Self::Field(1),
        (ParsedConstant | LiteralValue(_),"index","()I")=>Self::Field(0),
        (ParsedConstant | LiteralValue(_),"width","()I")=>Self::Code("width"),
        (ParsedConstant | LiteralValue(_),"tag","()I")=>Self::Code("tag"),
        (ParsedConstant | LiteralValue(_),"typeKind","()Ljava/lang/classfile/TypeKind;")=>Self::Code("typeKind"),
        (AttributeType(Kind::ConstantValue),"constant","()Ljava/lang/classfile/constantpool/ConstantValueEntry;")=>Self::Abstract,
        (AttributeType(Kind::ConstantValue),"of","(Ljava/lang/classfile/constantpool/ConstantValueEntry;)Ljava/lang/classfile/attribute/ConstantValueAttribute;")=>Self::Pool(pool::Op::Factory(false)),
        (AttributeType(Kind::ConstantValue),"of","(Ljava/lang/constant/ConstantDesc;)Ljava/lang/classfile/attribute/ConstantValueAttribute;")=>Self::Pool(pool::Op::Factory(true)),
        (Bound(Kind::ConstantValue),"constant","()Ljava/lang/classfile/constantpool/ConstantValueEntry;")=>Self::Pool(pool::Op::Attribute),
        (AnnotationConstantValueEntry | ConstantValueEntry,"constantValue","()Ljava/lang/constant/ConstantDesc;")=>Self::Abstract,
        (ParsedUtf8,"constantValue","()Ljava/lang/constant/ConstantDesc;")=>Self::Field(0),
        (LiteralEntry(1),"intValue","()I")=>Self::Abstract,
        (LiteralEntry(2),"longValue","()J")=>Self::Abstract,
        (LiteralEntry(3),"floatValue","()F")=>Self::Abstract,
        (LiteralEntry(4),"doubleValue","()D")=>Self::Abstract,
        (LiteralEntry(5),"stringValue",TEXT)=>Self::Abstract,
        (LiteralEntry(5),"utf8",UTF8)=>Self::Abstract,
        (LiteralEntry(5),"equalsString","(Ljava/lang/String;)Z")=>Self::Abstract,
        (LiteralEntry(1..=4),"typeKind","()Ljava/lang/classfile/TypeKind;")=>Self::Pool(pool::Op::Type),
        (LiteralValue(1),"intValue","()I")=>Self::Pool(pool::Op::Unbox),
        (LiteralValue(2),"longValue","()J")=>Self::Pool(pool::Op::Unbox),
        (LiteralValue(3),"floatValue","()F")=>Self::Pool(pool::Op::Unbox),
        (LiteralValue(4),"doubleValue","()D")=>Self::Pool(pool::Op::Unbox),
        (LiteralValue(5),"stringValue",TEXT)=>Self::Field(1),
        (LiteralValue(5),"utf8",UTF8)=>Self::Pool(pool::Op::Utf8),
        (LiteralValue(5),"equalsString","(Ljava/lang/String;)Z")=>Self::Pool(pool::Op::Equals),
        (PoolEntry, "index" | "tag" | "width", "()I") => Self::Abstract,
        (PoolEntry, "constantPool", "()Ljava/lang/classfile/constantpool/ConstantPool;") => Self::Abstract,
        (LoadableConstantEntry, "constantValue", "()Ljava/lang/constant/ConstantDesc;") => Self::Abstract,
        (LoadableConstantEntry, "typeKind", "()Ljava/lang/classfile/TypeKind;") => Self::Abstract,
        (TypeDescriptor, "descriptorString", TEXT) => Self::Abstract,
        (OfField, "isArray" | "isPrimitive", "()Z") => Self::Abstract,
        (OfField, "componentType" | "arrayType", "()Ljava/lang/invoke/TypeDescriptor$OfField;") => Self::Abstract,
        (OfMethod, "parameterCount", "()I") => Self::Abstract,
        (OfMethod, "parameterList", LIST) => Self::Abstract,
        (OfMethod, "returnType", "()Ljava/lang/invoke/TypeDescriptor$OfField;") => Self::Abstract,
        (OfMethod, "parameterType", "(I)Ljava/lang/invoke/TypeDescriptor$OfField;") => Self::Abstract,
        (OfMethod, "parameterArray", "()[Ljava/lang/invoke/TypeDescriptor$OfField;") => Self::Abstract,
        (OfMethod, "changeReturnType", "(Ljava/lang/invoke/TypeDescriptor$OfField;)Ljava/lang/invoke/TypeDescriptor$OfMethod;") => Self::Abstract,
        (OfMethod, "changeParameterType", "(ILjava/lang/invoke/TypeDescriptor$OfField;)Ljava/lang/invoke/TypeDescriptor$OfMethod;") => Self::Abstract,
        (OfMethod, "dropParameterTypes", "(II)Ljava/lang/invoke/TypeDescriptor$OfMethod;") => Self::Abstract,
        (OfMethod, "insertParameterTypes", "(I[Ljava/lang/invoke/TypeDescriptor$OfField;)Ljava/lang/invoke/TypeDescriptor$OfMethod;") => Self::VarargsAbstract,
        (AttributeType(Kind::RuntimeVisibleAnnotations | Kind::RuntimeInvisibleAnnotations),"annotations",LIST)=>Self::Abstract,
        (Bound(Kind::RuntimeVisibleAnnotations | Kind::RuntimeInvisibleAnnotations),"annotations",LIST)=>Self::Read(Op::Children),
        (AttributeType(Kind::RuntimeVisibleParameterAnnotations | Kind::RuntimeInvisibleParameterAnnotations),"parameterAnnotations",LIST)=>Self::Abstract,
        (Bound(Kind::RuntimeVisibleParameterAnnotations | Kind::RuntimeInvisibleParameterAnnotations),"parameterAnnotations",LIST)=>Self::Read(Op::Children),
        (AttributeType(Kind::AnnotationDefault),"defaultValue","()Ljava/lang/classfile/AnnotationValue;")=>Self::Abstract,
        (Bound(Kind::AnnotationDefault),"defaultValue","()Ljava/lang/classfile/AnnotationValue;")=>Self::Read(Op::Value),
        (Annotation,"elements",LIST)=>Self::Abstract,
        (ParsedAnnotation,"elements",LIST)=>Self::Read(Op::Children),
        (AnnotationElement,"name",UTF8)=>Self::Abstract,
        (ParsedElement,"name",UTF8)=>Self::Read(Op::Entry(abi::NAME)),
        (AnnotationElement,"value","()Ljava/lang/classfile/AnnotationValue;")=>Self::Abstract,
        (ParsedElement,"value","()Ljava/lang/classfile/AnnotationValue;")=>Self::Read(Op::Value),
        (AnnotationValue,"tag","()I")=>Self::Abstract,
        (ParsedValue(_),"tag","()I")=>Self::Read(Op::Tag),
        (Annotation | ValueType(A::Class | A::Enum),"className",UTF8)=>Self::Abstract,
        (ParsedAnnotation | ParsedValue(A::Class | A::Enum),"className",UTF8)=>Self::Read(Op::Entry(abi::DESCRIPTOR)),
        (Annotation | ValueType(A::Class | A::Enum),"classSymbol","()Ljava/lang/constant/ClassDesc;")=>Self::Read(Op::Symbol),
        (ValueType(A::Enum),"constantName",UTF8)=>Self::Abstract,
        (ParsedValue(A::Enum),"constantName",UTF8)=>Self::Read(Op::Entry(abi::VALUE)),
        (ValueType(A::Array),"values",LIST)=>Self::Abstract,
        (ParsedValue(A::Array),"values",LIST)=>Self::Read(Op::Children),
        (ValueType(A::Annotation),"annotation","()Ljava/lang/classfile/Annotation;")=>Self::Abstract,
        (ParsedValue(A::Annotation),"annotation","()Ljava/lang/classfile/Annotation;")=>Self::Read(Op::Nested),
        (OfConstant,"resolvedValue","()Ljava/lang/constant/Constable;")=>Self::Abstract,
        (ParsedValue(A::Int|A::Byte|A::Char|A::Short|A::Boolean|A::Long|A::Float|A::Double|A::String),"resolvedValue","()Ljava/lang/constant/Constable;")=>Self::Read(Op::Constant(true)),
        (ValueType(A::Int),"intValue","()I")=>Self::Abstract,
        (ParsedValue(A::Int),"intValue","()I")=>Self::Read(Op::Constant(false)),
        (ValueType(A::Int),"resolvedValue","()Ljava/lang/Integer;")=>Self::Abstract,
        (ParsedValue(A::Int),"resolvedValue","()Ljava/lang/Integer;")=>Self::Read(Op::Constant(true)),
        (ValueType(A::Byte),"byteValue","()B")=>Self::Abstract,
        (ParsedValue(A::Byte),"byteValue","()B")=>Self::Read(Op::Constant(false)),
        (ValueType(A::Byte),"resolvedValue","()Ljava/lang/Byte;")=>Self::Abstract,
        (ParsedValue(A::Byte),"resolvedValue","()Ljava/lang/Byte;")=>Self::Read(Op::Constant(true)),
        (ValueType(A::Char),"charValue","()C")=>Self::Abstract,
        (ParsedValue(A::Char),"charValue","()C")=>Self::Read(Op::Constant(false)),
        (ValueType(A::Char),"resolvedValue","()Ljava/lang/Character;")=>Self::Abstract,
        (ParsedValue(A::Char),"resolvedValue","()Ljava/lang/Character;")=>Self::Read(Op::Constant(true)),
        (ValueType(A::Short),"shortValue","()S")=>Self::Abstract,
        (ParsedValue(A::Short),"shortValue","()S")=>Self::Read(Op::Constant(false)),
        (ValueType(A::Short),"resolvedValue","()Ljava/lang/Short;")=>Self::Abstract,
        (ParsedValue(A::Short),"resolvedValue","()Ljava/lang/Short;")=>Self::Read(Op::Constant(true)),
        (ValueType(A::Boolean),"booleanValue","()Z")=>Self::Abstract,
        (ParsedValue(A::Boolean),"booleanValue","()Z")=>Self::Read(Op::Constant(false)),
        (ValueType(A::Boolean),"resolvedValue","()Ljava/lang/Boolean;")=>Self::Abstract,
        (ParsedValue(A::Boolean),"resolvedValue","()Ljava/lang/Boolean;")=>Self::Read(Op::Constant(true)),
        (ValueType(A::Long),"longValue","()J")=>Self::Abstract,
        (ParsedValue(A::Long),"longValue","()J")=>Self::Read(Op::Constant(false)),
        (ValueType(A::Long),"resolvedValue","()Ljava/lang/Long;")=>Self::Abstract,
        (ParsedValue(A::Long),"resolvedValue","()Ljava/lang/Long;")=>Self::Read(Op::Constant(true)),
        (ValueType(A::Float),"floatValue","()F")=>Self::Abstract,
        (ParsedValue(A::Float),"floatValue","()F")=>Self::Read(Op::Constant(false)),
        (ValueType(A::Float),"resolvedValue","()Ljava/lang/Float;")=>Self::Abstract,
        (ParsedValue(A::Float),"resolvedValue","()Ljava/lang/Float;")=>Self::Read(Op::Constant(true)),
        (ValueType(A::Double),"doubleValue","()D")=>Self::Abstract,
        (ParsedValue(A::Double),"doubleValue","()D")=>Self::Read(Op::Constant(false)),
        (ValueType(A::Double),"resolvedValue","()Ljava/lang/Double;")=>Self::Abstract,
        (ParsedValue(A::Double),"resolvedValue","()Ljava/lang/Double;")=>Self::Read(Op::Constant(true)),
        (ValueType(A::String),"stringValue",TEXT)=>Self::Abstract,
        (ParsedValue(A::String),"stringValue",TEXT)=>Self::Read(Op::Constant(false)),
        (ValueType(A::String),"resolvedValue","()Ljava/lang/String;")=>Self::Abstract,
        (ParsedValue(A::String),"resolvedValue","()Ljava/lang/String;")=>Self::Read(Op::Constant(true)),
        (MethodModel, "methodTypeSymbol", "()Ljava/lang/constant/MethodTypeDesc;") => Self::MemberSymbol(true),
        (FieldModel, "fieldTypeSymbol", "()Ljava/lang/constant/ClassDesc;") => Self::MemberSymbol(false),
        (ClassEntry, "asSymbol", "()Ljava/lang/constant/ClassDesc;") => Self::Abstract,
        (ParsedClassEntry, "asSymbol", "()Ljava/lang/constant/ClassDesc;") => Self::EntrySymbol,
        (Constable, "describeConstable", "()Ljava/util/Optional;") => Self::Abstract,
        (ConstantDescs, "ofCallsiteBootstrap", BOOTSTRAP_FACTORY) => Self::BootstrapFactory(true),
        (ConstantDescs, "ofConstantBootstrap", BOOTSTRAP_FACTORY) => Self::BootstrapFactory(false),
        (EnumDesc, "of", "(Ljava/lang/constant/ClassDesc;Ljava/lang/String;)Ljava/lang/Enum$EnumDesc;") => Self::DescriptorValue("enumOf"),
        (EnumDesc, "resolveConstantDesc", "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Enum;") => Self::DescriptorValue("enumResolve"),
        (EnumDesc, "resolveConstantDesc", "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Object;") => Self::DescriptorValue("enumBridge"),
        (EnumDesc, "toString", TEXT) => Self::DescriptorValue("description"),
        (DynamicConstantDesc, "equals", "(Ljava/lang/Object;)Z") => Self::DescriptorValue("descriptorEquals"),
        (DynamicConstantDesc, "hashCode", "()I") => Self::DescriptorValue("descriptorHash"),
        (DynamicConstantDesc, "constantName", TEXT) => Self::DescriptorValue("constantName"),
        (DynamicConstantDesc, "constantType", "()Ljava/lang/constant/ClassDesc;") => Self::DescriptorValue("constantType"),
        (DynamicConstantDesc, "bootstrapMethod", "()Ljava/lang/constant/DirectMethodHandleDesc;") => Self::DescriptorValue("bootstrapMethod"),
        (DynamicConstantDesc, "bootstrapArgs", "()[Ljava/lang/constant/ConstantDesc;") => Self::DescriptorValue("bootstrapArgs"),
        (DynamicConstantDesc, "bootstrapArgsList", LIST) => Self::DescriptorValue("bootstrapArgsList"),
        (DynamicConstantDesc, "resolveConstantDesc", "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Object;") => Self::DescriptorValue("resolve"),
        (DynamicConstantDesc, "toString", TEXT) => Self::DescriptorValue("description"),
        (DirectDescriptor, "resolveConstantDesc", "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/invoke/MethodHandle;" | "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Object;") => Self::DescriptorValue("resolveHandle"),
        (DirectDescriptor, "kind", "()Ljava/lang/constant/DirectMethodHandleDesc$Kind;")=>Self::Handles(handles::Op::Kind),
        (HandleKind,"values","()[Ljava/lang/constant/DirectMethodHandleDesc$Kind;")=>Self::Handles(handles::Op::Values),
        (HandleKind,"valueOf","(Ljava/lang/String;)Ljava/lang/constant/DirectMethodHandleDesc$Kind;")=>Self::Handles(handles::Op::Named),
        (HandleKind,"valueOf","(I)Ljava/lang/constant/DirectMethodHandleDesc$Kind;")=>Self::Handles(handles::Op::Lookup(false)),
        (HandleKind,"valueOf","(IZ)Ljava/lang/constant/DirectMethodHandleDesc$Kind;")=>Self::Handles(handles::Op::Lookup(true)),
        (DirectDescriptor, "methodName", TEXT) => Self::DescriptorValue("methodName"),
        (DirectDescriptor, "owner", "()Ljava/lang/constant/ClassDesc;") => Self::DescriptorValue("owner"),
        (DirectDescriptor, "refKind", "()I") => Self::DescriptorValue("refKind"),
        (DirectDescriptor, "isOwnerInterface", "()Z") => Self::DescriptorValue("isOwnerInterface"),
        (DirectDescriptor, "lookupDescriptor", TEXT) => Self::DescriptorValue("lookupDescriptor"),
        (DirectDescriptor, "invocationType", "()Ljava/lang/constant/MethodTypeDesc;") => Self::DescriptorValue("invocationType"),
        (DirectDescriptor, "toString", TEXT) => Self::DescriptorValue("bootstrapText"),
        (ConstantDesc, "resolveConstantDesc", "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Object;") => Self::Abstract,
        (ClassDesc | MethodTypeDesc, "equals", "(Ljava/lang/Object;)Z") => Self::Abstract,
        (ClassDesc, "resolveConstantDesc", "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Class;") => Self::TypedResolution,
        (MethodTypeDesc, "resolveConstantDesc", "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/invoke/MethodType;") => Self::TypedResolution,
        (ClassSymbol, "resolveConstantDesc", "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Class;" | "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Object;") => Self::Resolve(false),
        (MethodSymbol, "resolveConstantDesc", "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/invoke/MethodType;" | "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Object;") => Self::Resolve(true),
        (ClassDesc, "of", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/constant/ClassDesc;") => Self::Compose(sym::QUALIFIED),
        (ClassDesc, "nested", "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;") => Self::Abstract,
        (ClassSymbol, "nested", "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;") => Self::Compose(sym::NESTED),
        (ClassDesc, "nested", "(Ljava/lang/String;[Ljava/lang/String;)Ljava/lang/constant/ClassDesc;") => Self::VarargsAbstract,
        (ClassSymbol, "nested", "(Ljava/lang/String;[Ljava/lang/String;)Ljava/lang/constant/ClassDesc;") => Self::Compose(sym::NESTED_PATH),
        (MethodTypeDesc, "of", "(Ljava/lang/constant/ClassDesc;)Ljava/lang/constant/MethodTypeDesc;") => Self::Compose(sym::FACTORY_EMPTY),
        (MethodTypeDesc, "of", "(Ljava/lang/constant/ClassDesc;Ljava/util/List;)Ljava/lang/constant/MethodTypeDesc;") => Self::Compose(sym::FACTORY_LIST),
        (MethodTypeDesc, "of", "(Ljava/lang/constant/ClassDesc;[Ljava/lang/constant/ClassDesc;)Ljava/lang/constant/MethodTypeDesc;") => Self::Compose(sym::FACTORY),
        (MethodTypeDesc, "changeReturnType", "(Ljava/lang/constant/ClassDesc;)Ljava/lang/constant/MethodTypeDesc;") => Self::Abstract,
        (MethodSymbol, "changeReturnType", "(Ljava/lang/constant/ClassDesc;)Ljava/lang/constant/MethodTypeDesc;") => Self::Compose(sym::CHANGE_RETURN),
        (MethodTypeDesc, "changeParameterType", "(ILjava/lang/constant/ClassDesc;)Ljava/lang/constant/MethodTypeDesc;") => Self::Abstract,
        (MethodSymbol, "changeParameterType", "(ILjava/lang/constant/ClassDesc;)Ljava/lang/constant/MethodTypeDesc;") => Self::Compose(sym::CHANGE_PARAMETER),
        (MethodTypeDesc, "insertParameterTypes", "(I[Ljava/lang/constant/ClassDesc;)Ljava/lang/constant/MethodTypeDesc;") => Self::VarargsAbstract,
        (MethodSymbol, "insertParameterTypes", "(I[Ljava/lang/constant/ClassDesc;)Ljava/lang/constant/MethodTypeDesc;") => Self::Compose(sym::INSERT),
        (MethodTypeDesc, "dropParameterTypes", "(II)Ljava/lang/constant/MethodTypeDesc;") => Self::Abstract,
        (MethodSymbol, "dropParameterTypes", "(II)Ljava/lang/constant/MethodTypeDesc;") => Self::Compose(sym::DROP),
        (ClassDesc, "ofDescriptor", "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;") => Self::Symbol(sym::CLASS),
        (ClassDesc, "of", "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;") => Self::Symbol(sym::BINARY),
        (ClassDesc, "ofInternalName", "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;") => Self::Symbol(sym::INTERNAL),
        (MethodTypeDesc, "ofDescriptor", "(Ljava/lang/String;)Ljava/lang/constant/MethodTypeDesc;") => Self::Symbol(sym::METHOD),
        (ClassDesc | MethodTypeDesc, "descriptorString", TEXT) => Self::Abstract,
        (ClassSymbol, "descriptorString", TEXT) => Self::Field(0),
        (MethodSymbol, "descriptorString", TEXT) => Self::Compose(sym::REBUILD),
        (ClassSymbol | MethodSymbol, "equals", "(Ljava/lang/Object;)Z") => Self::SymbolEquality(false),
        (ClassSymbol | MethodSymbol, "hashCode", "()I") => Self::SymbolEquality(true),
        (ClassSymbol, "toString", TEXT) => Self::Symbol(sym::CLASS_STRING),
        (MethodSymbol, "toString", TEXT) => Self::Symbol(sym::METHOD_STRING),
        (ClassDesc, "isArray" | "isPrimitive" | "isClassOrInterface", "()Z") => Self::Abstract,
        (ClassSymbol, "isArray", "()Z") => Self::Symbol(sym::IS_ARRAY),
        (ClassSymbol, "isPrimitive", "()Z") => Self::Symbol(sym::PRIMITIVE),
        (ClassSymbol, "isClassOrInterface", "()Z") => Self::Symbol(sym::REFERENCE),
        (ClassDesc, "displayName" | "packageName", TEXT) => Self::Abstract,
        (ClassSymbol, "displayName", TEXT) => Self::Symbol(sym::DISPLAY),
        (ClassSymbol, "packageName", TEXT) => Self::Symbol(sym::PACKAGE),
        (ClassDesc, "arrayType", "()Ljava/lang/constant/ClassDesc;" | "(I)Ljava/lang/constant/ClassDesc;") => Self::Abstract,
        (ClassSymbol, "arrayType", "()Ljava/lang/constant/ClassDesc;") => Self::Symbol(sym::ONE_DIMENSION),
        (ClassSymbol, "arrayType", "(I)Ljava/lang/constant/ClassDesc;") => Self::Symbol(sym::ARRAY),
        (ClassDesc, "componentType", "()Ljava/lang/constant/ClassDesc;") => Self::Abstract,
        (ClassSymbol, "componentType", "()Ljava/lang/constant/ClassDesc;") => Self::Symbol(sym::COMPONENT),
        (MethodTypeDesc, "returnType", "()Ljava/lang/constant/ClassDesc;") => Self::Abstract,
        (MethodSymbol, "returnType", "()Ljava/lang/constant/ClassDesc;") => Self::Symbol(sym::RETURN),
        (MethodTypeDesc, "displayDescriptor", TEXT) => Self::Abstract,
        (MethodSymbol, "displayDescriptor", TEXT) => Self::Symbol(sym::METHOD_DISPLAY),
        (MethodTypeDesc, "parameterCount", "()I") => Self::Abstract,
        (MethodSymbol, "parameterCount", "()I") => Self::Symbol(sym::COUNT),
        (MethodTypeDesc, "parameterType", "(I)Ljava/lang/constant/ClassDesc;") => Self::Abstract,
        (MethodSymbol, "parameterType", "(I)Ljava/lang/constant/ClassDesc;") => Self::Symbol(sym::PARAMETER),
        (MethodTypeDesc, "parameterArray", "()[Ljava/lang/constant/ClassDesc;") => Self::Abstract,
        (MethodSymbol, "parameterArray", "()[Ljava/lang/constant/ClassDesc;") => Self::Parameters(false),
        (MethodTypeDesc, "parameterList", LIST) => Self::Abstract,
        (MethodSymbol, "parameterList", LIST) => Self::Parameters(true),
        (AttributeType(Kind::InnerClasses), "classes", LIST) => Self::Abstract,
        (Bound(Kind::InnerClasses), "classes", LIST) => Self::InnerClasses,
        (InnerClassInfo, "innerClass", ENTRY) => Self::Abstract,
        (InnerClassInfo, "outerClass" | "innerName", OPTIONAL) => Self::Abstract,
        (ParsedInner, "innerClass", ENTRY) => Self::Field(1),
        (ParsedInner, "outerClass", OPTIONAL) => Self::Field(2),
        (ParsedInner, "innerName", OPTIONAL) => Self::Field(3),
        (InnerClassInfo, "flagsMask", "()I") => Self::Abstract,
        (ParsedInner, "flagsMask", "()I") => Self::Mask,
        (InnerClassInfo, "flags", SET) => Self::InnerFlags,
        (InnerClassInfo, "has", "(Ljava/lang/reflect/AccessFlag;)Z") => Self::InnerHas,
        (ClassFileVersion,"of","(II)Ljava/lang/classfile/ClassFileVersion;")=>Self::NewVersion,
        (ClassFileVersion,"majorVersion"|"minorVersion","()I")=>Self::Abstract,
        (ParsedVersion,"majorVersion","()I")=>Self::Field(0),
        (ParsedVersion,"minorVersion","()I")=>Self::Field(1),
        (Superclass,"of","(Ljava/lang/classfile/constantpool/ClassEntry;)Ljava/lang/classfile/Superclass;")=>Self::OptionOp(options::Op::SuperclassOf),
        (Superclass,"superclassEntry",ENTRY)=>Self::Abstract,
        (ParsedSuperclass,"superclassEntry",ENTRY)=>Self::Field(0),
        (Interfaces,"of","(Ljava/util/List;)Ljava/lang/classfile/Interfaces;")=>Self::OptionOp(options::Op::InterfacesOf(false,false)),
        (Interfaces,"of","([Ljava/lang/classfile/constantpool/ClassEntry;)Ljava/lang/classfile/Interfaces;")=>Self::OptionOp(options::Op::InterfacesOf(false,true)),
        (Interfaces,"ofSymbols","(Ljava/util/List;)Ljava/lang/classfile/Interfaces;")=>Self::OptionOp(options::Op::InterfacesOf(true,false)),
        (Interfaces,"ofSymbols","([Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/Interfaces;")=>Self::OptionOp(options::Op::InterfacesOf(true,true)),
        (Interfaces,"interfaces",LIST)=>Self::Abstract,
        (ParsedInterfaces,"interfaces",LIST)=>Self::Field(0),
        (MethodModel,"code",OPTIONAL)=>Self::Abstract,
        (ParsedMethod,"code",OPTIONAL)=>Self::Code("code"),
        (CodeModel,"parent",OPTIONAL)=>Self::Abstract,
        (CodeModel,"exceptionHandlers",LIST)=>Self::Abstract,
        (AttributeType(Kind::Code),"codeArray","()[B")=>Self::Abstract,
        (AttributeType(Kind::Code),"labelToBci","(Ljava/lang/classfile/Label;)I")=>Self::Abstract,
        (Bound(Kind::Code),"codeArray","()[B")=>Self::Code("codeArray"),
        (Bound(Kind::Code),"labelToBci","(Ljava/lang/classfile/Label;)I")=>Self::Code("labelToBci"),
        (Bound(Kind::Code),"parent",OPTIONAL)=>Self::Code("parent"),
        (Bound(Kind::Code),"attributes",LIST)=>Self::Attributes,
        (Bound(Kind::Code),"elementList",LIST)=>Self::Code("elementList"),
        (Bound(Kind::Code),"exceptionHandlers",LIST)=>Self::Code("exceptionHandlers"),
        (Bound(Kind::Code),"forEach","(Ljava/util/function/Consumer;)V")=>Self::Traverse("forEach","(Ljava/util/function/Consumer;)V"),
        (CompoundElement,"elementList",LIST)=>Self::Elements,
        (CompoundElement,"iterator","()Ljava/util/Iterator;")=>Self::Traverse("iterator","()Ljava/util/Iterator;"),
        (CompoundElement,"elementStream","()Ljava/util/stream/Stream;")=>Self::Traverse("stream","()Ljava/util/stream/Stream;"),
        (CompoundElement,"forEach","(Ljava/util/function/Consumer;)V")=>Self::Abstract,
        (ParsedClass|ParsedField|ParsedMethod,"forEach","(Ljava/util/function/Consumer;)V")=>Self::Traverse("forEach","(Ljava/util/function/Consumer;)V"),
        (ParsedClass|ParsedField|ParsedMethod,"elementList",LIST)=>Self::Elements,
        (Attributes,"constantValue",MAPPER)=>Self::MapperFactory(Kind::ConstantValue),
        (Attributes,"code",MAPPER)=>Self::MapperFactory(Kind::Code),
        (Attributes,"exceptions",MAPPER)=>Self::MapperFactory(Kind::Exceptions),
        (Attributes,"innerClasses",MAPPER)=>Self::MapperFactory(Kind::InnerClasses),
        (Attributes,"enclosingMethod",MAPPER)=>Self::MapperFactory(Kind::EnclosingMethod),
        (Attributes,"synthetic",MAPPER)=>Self::MapperFactory(Kind::Synthetic),
        (Attributes,"signature",MAPPER)=>Self::MapperFactory(Kind::Signature),
        (Attributes,"sourceFile",MAPPER)=>Self::MapperFactory(Kind::SourceFile),
        (Attributes,"sourceDebugExtension",MAPPER)=>Self::MapperFactory(Kind::SourceDebugExtension),
        (Attributes,"deprecated",MAPPER)=>Self::MapperFactory(Kind::Deprecated),
        (Attributes,"runtimeVisibleAnnotations",MAPPER)=>Self::MapperFactory(Kind::RuntimeVisibleAnnotations),
        (Attributes,"runtimeInvisibleAnnotations",MAPPER)=>Self::MapperFactory(Kind::RuntimeInvisibleAnnotations),
        (Attributes,"runtimeVisibleParameterAnnotations",MAPPER)=>Self::MapperFactory(Kind::RuntimeVisibleParameterAnnotations),
        (Attributes,"runtimeInvisibleParameterAnnotations",MAPPER)=>Self::MapperFactory(Kind::RuntimeInvisibleParameterAnnotations),
        (Attributes,"runtimeVisibleTypeAnnotations",MAPPER)=>Self::MapperFactory(Kind::RuntimeVisibleTypeAnnotations),
        (Attributes,"runtimeInvisibleTypeAnnotations",MAPPER)=>Self::MapperFactory(Kind::RuntimeInvisibleTypeAnnotations),
        (Attributes,"annotationDefault",MAPPER)=>Self::MapperFactory(Kind::AnnotationDefault),
        (Attributes,"bootstrapMethods",MAPPER)=>Self::MapperFactory(Kind::BootstrapMethods),
        (Attributes,"methodParameters",MAPPER)=>Self::MapperFactory(Kind::MethodParameters),
        (Attributes,"module",MAPPER)=>Self::MapperFactory(Kind::Module),
        (Attributes,"modulePackages",MAPPER)=>Self::MapperFactory(Kind::ModulePackages),
        (Attributes,"moduleMainClass",MAPPER)=>Self::MapperFactory(Kind::ModuleMainClass),
        (Attributes,"nestHost",MAPPER)=>Self::MapperFactory(Kind::NestHost),
        (Attributes,"nestMembers",MAPPER)=>Self::MapperFactory(Kind::NestMembers),
        (Attributes,"record",MAPPER)=>Self::MapperFactory(Kind::Record),
        (Attributes,"permittedSubclasses",MAPPER)=>Self::MapperFactory(Kind::PermittedSubclasses),
        (Attributes,"characterRangeTable",MAPPER)=>Self::MapperFactory(Kind::CharacterRangeTable),
        (Attributes,"compilationId",MAPPER)=>Self::MapperFactory(Kind::CompilationID),
        (Attributes,"lineNumberTable",MAPPER)=>Self::MapperFactory(Kind::LineNumberTable),
        (Attributes,"localVariableTable",MAPPER)=>Self::MapperFactory(Kind::LocalVariableTable),
        (Attributes,"localVariableTypeTable",MAPPER)=>Self::MapperFactory(Kind::LocalVariableTypeTable),
        (Attributes,"moduleHashes",MAPPER)=>Self::MapperFactory(Kind::ModuleHashes),
        (Attributes,"moduleResolution",MAPPER)=>Self::MapperFactory(Kind::ModuleResolution),
        (Attributes,"moduleTarget",MAPPER)=>Self::MapperFactory(Kind::ModuleTarget),
        (Attributes,"sourceId",MAPPER)=>Self::MapperFactory(Kind::SourceID),
        (Attributes,"stackMapTable",MAPPER)=>Self::MapperFactory(Kind::StackMapTable),
        (AttributeMapper,"name",TEXT)=>Self::Abstract,
        (StandardMapper,"name",TEXT)=>Self::Field(0),
        (AttributeMapper,"allowMultiple","()Z")=>Self::SingleAttribute,
        (StandardMapper,"allowMultiple","()Z")=>Self::Field(1),
        (AttributeMapper,"stability","()Ljava/lang/classfile/AttributeMapper$AttributeStability;")=>Self::Abstract,
        (StandardMapper,"stability","()Ljava/lang/classfile/AttributeMapper$AttributeStability;")=>Self::OptionOp(options::Op::Stability),
        (Attribute,"attributeMapper",MAPPER)=>Self::Abstract,
        (Bound(_),"attributeMapper",MAPPER)=>Self::Mapper,
        (AttributedElement,"findAttribute","(Ljava/lang/classfile/AttributeMapper;)Ljava/util/Optional;")=>Self::Find(false),
        (AttributedElement,"findAttributes","(Ljava/lang/classfile/AttributeMapper;)Ljava/util/List;")=>Self::Find(true),
        (AttributedElement,"attributes",LIST)=>Self::Abstract,
        (ParsedClass|ParsedField|ParsedMethod,"attributes",LIST)=>Self::Attributes,
        (Attribute,"attributeName",UTF8)=>Self::Abstract,
        (Bound(_),"attributeName",UTF8)=>Self::Field(0),
        (AttributeType(Kind::Deprecated),"of","()Ljava/lang/classfile/attribute/DeprecatedAttribute;")=>Self::AttributeOp(attributes::Op::Marker),
        (AttributeType(Kind::Synthetic),"of","()Ljava/lang/classfile/attribute/SyntheticAttribute;")=>Self::AttributeOp(attributes::Op::Marker),
        (AttributeType(Kind::SourceFile),"of","(Ljava/lang/String;)Ljava/lang/classfile/attribute/SourceFileAttribute;")=>Self::AttributeOp(attributes::Op::Text),
        (AttributeType(Kind::SourceFile),"of","(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/attribute/SourceFileAttribute;")=>Self::AttributeOp(attributes::Op::Entry),
        (AttributeType(Kind::Signature),"of","(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/attribute/SignatureAttribute;")=>Self::AttributeOp(attributes::Op::Entry),
        (AttributeType(Kind::NestHost),"nestHost",ENTRY)=>Self::Abstract,
        (Bound(Kind::NestHost),"nestHost",ENTRY)=>Self::AttributeOp(attributes::Op::Read(abi::NEST_HOST)),
        (AttributeType(Kind::NestHost),"of","(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/attribute/NestHostAttribute;")=>Self::AttributeOp(attributes::Op::Class),
        (AttributeType(Kind::NestHost),"of","(Ljava/lang/classfile/constantpool/ClassEntry;)Ljava/lang/classfile/attribute/NestHostAttribute;")=>Self::AttributeOp(attributes::Op::Entry),
        (AttributeType(Kind::ModuleMainClass),"mainClass",ENTRY)=>Self::Abstract,
        (Bound(Kind::ModuleMainClass),"mainClass",ENTRY)=>Self::AttributeOp(attributes::Op::Read(abi::MODULE_MAIN)),
        (AttributeType(Kind::ModuleMainClass),"of","(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/attribute/ModuleMainClassAttribute;")=>Self::AttributeOp(attributes::Op::Class),
        (AttributeType(Kind::ModuleMainClass),"of","(Ljava/lang/classfile/constantpool/ClassEntry;)Ljava/lang/classfile/attribute/ModuleMainClassAttribute;")=>Self::AttributeOp(attributes::Op::Entry),
        (AttributeType(Kind::NestMembers),"nestMembers",LIST)=>Self::Abstract,
        (Bound(Kind::NestMembers),"nestMembers",LIST)=>Self::AttributeOp(attributes::Op::Read(abi::NEST_MEMBERS)),
        (AttributeType(Kind::NestMembers),"of","(Ljava/util/List;)Ljava/lang/classfile/attribute/NestMembersAttribute;")=>Self::AttributeOp(attributes::Op::List(false,false)),
        (AttributeType(Kind::NestMembers),"of","([Ljava/lang/classfile/constantpool/ClassEntry;)Ljava/lang/classfile/attribute/NestMembersAttribute;")=>Self::AttributeOp(attributes::Op::List(false,true)),
        (AttributeType(Kind::NestMembers),"ofSymbols","(Ljava/util/List;)Ljava/lang/classfile/attribute/NestMembersAttribute;")=>Self::AttributeOp(attributes::Op::List(true,false)),
        (AttributeType(Kind::NestMembers),"ofSymbols","([Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/attribute/NestMembersAttribute;")=>Self::AttributeOp(attributes::Op::List(true,true)),
        (AttributeType(Kind::PermittedSubclasses),"permittedSubclasses",LIST)=>Self::Abstract,
        (Bound(Kind::PermittedSubclasses),"permittedSubclasses",LIST)=>Self::AttributeOp(attributes::Op::Read(abi::PERMITTED)),
        (AttributeType(Kind::PermittedSubclasses),"of","(Ljava/util/List;)Ljava/lang/classfile/attribute/PermittedSubclassesAttribute;")=>Self::AttributeOp(attributes::Op::List(false,false)),
        (AttributeType(Kind::PermittedSubclasses),"of","([Ljava/lang/classfile/constantpool/ClassEntry;)Ljava/lang/classfile/attribute/PermittedSubclassesAttribute;")=>Self::AttributeOp(attributes::Op::List(false,true)),
        (AttributeType(Kind::PermittedSubclasses),"ofSymbols","(Ljava/util/List;)Ljava/lang/classfile/attribute/PermittedSubclassesAttribute;")=>Self::AttributeOp(attributes::Op::List(true,false)),
        (AttributeType(Kind::PermittedSubclasses),"ofSymbols","([Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/attribute/PermittedSubclassesAttribute;")=>Self::AttributeOp(attributes::Op::List(true,true)),
        (AttributeType(Kind::Exceptions),"exceptions",LIST)=>Self::Abstract,
        (Bound(Kind::Exceptions),"exceptions",LIST)=>Self::AttributeOp(attributes::Op::Read(abi::THROWS)),
        (AttributeType(Kind::Exceptions),"of","(Ljava/util/List;)Ljava/lang/classfile/attribute/ExceptionsAttribute;")=>Self::AttributeOp(attributes::Op::List(false,false)),
        (AttributeType(Kind::Exceptions),"of","([Ljava/lang/classfile/constantpool/ClassEntry;)Ljava/lang/classfile/attribute/ExceptionsAttribute;")=>Self::AttributeOp(attributes::Op::List(false,true)),
        (AttributeType(Kind::Exceptions),"ofSymbols","(Ljava/util/List;)Ljava/lang/classfile/attribute/ExceptionsAttribute;")=>Self::AttributeOp(attributes::Op::List(true,false)),
        (AttributeType(Kind::Exceptions),"ofSymbols","([Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/attribute/ExceptionsAttribute;")=>Self::AttributeOp(attributes::Op::List(true,true)),
        (AttributeType(Kind::SourceFile),"sourceFile",UTF8)=>Self::Abstract,
        (AttributeType(Kind::Signature),"of","(Ljava/lang/classfile/Signature;)Ljava/lang/classfile/attribute/SignatureAttribute;")=>Self::AttributeOp(attributes::Op::Signature),
        (AttributeType(Kind::Signature),"asTypeSignature","()Ljava/lang/classfile/Signature;")=>Self::AttributeOp(attributes::Op::TypeSignature),
        (AttributeType(Kind::Signature),"signature",UTF8)=>Self::Abstract,
        (Bound(Kind::SourceFile),"sourceFile",UTF8)=>Self::AttributeOp(attributes::Op::Read(abi::SOURCE_FILE)),
        (Bound(Kind::Signature),"signature",UTF8)=>Self::AttributeOp(attributes::Op::Read(abi::SIGNATURE)),
        (AttributeType(Kind::Code),"maxStack"|"maxLocals"|"codeLength","()I")=>Self::Abstract,
        (Bound(Kind::Code),"maxStack","()I")=>Self::CodeNumber(abi::MAX_STACK),
        (Bound(Kind::Code),"maxLocals","()I")=>Self::CodeNumber(abi::MAX_LOCALS),
        (Bound(Kind::Code),"codeLength","()I")=>Self::CodeNumber(abi::CODE_LENGTH),
        (File, "of", CONTEXT) => Self::Of,
        (File, "of", "([Ljava/lang/classfile/ClassFile$Option;)Ljava/lang/classfile/ClassFile;") => Self::OptionOp(options::Op::OfOptions),
        (File, "withOptions", "([Ljava/lang/classfile/ClassFile$Option;)Ljava/lang/classfile/ClassFile;") => Self::VarargsAbstract,
        (Context, "withOptions", "([Ljava/lang/classfile/ClassFile$Option;)Ljava/lang/classfile/ClassFile;") => Self::OptionOp(options::Op::WithOptions),
        (File, "latestMajorVersion", "()I") => Self::Latest(true),
        (File, "latestMinorVersion", "()I") => Self::Latest(false),
        (File, "parse", PARSE) => Self::Abstract,
        (File, "parse", "(Ljava/nio/file/Path;)Ljava/lang/classfile/ClassModel;") => Self::OptionOp(options::Op::ParsePath),
        (Context, "parse", PARSE) => Self::Parse,
        (AttributeMapperOption, "of", "(Ljava/util/function/Function;)Ljava/lang/classfile/ClassFile$AttributeMapperOption;") => Self::OptionOp(options::Op::AttrMapperOptionOf),
        (AttributeMapperOption, "attributeMapper", "()Ljava/util/function/Function;") => Self::Abstract,
        (ParsedAttributeMapperOption, "attributeMapper", "()Ljava/util/function/Function;") => Self::Field(0),
        (ClassHierarchyResolverOption, "of", "(Ljava/lang/classfile/ClassHierarchyResolver;)Ljava/lang/classfile/ClassFile$ClassHierarchyResolverOption;") => Self::OptionOp(options::Op::HierarchyOptionOf),
        (ClassHierarchyResolverOption, "classHierarchyResolver", "()Ljava/lang/classfile/ClassHierarchyResolver;") => Self::Abstract,
        (ParsedClassHierarchyResolverOption, "classHierarchyResolver", "()Ljava/lang/classfile/ClassHierarchyResolver;") => Self::Field(0),
        (ClassHierarchyInfo, "ofClass", "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/ClassHierarchyResolver$ClassHierarchyInfo;") => Self::OptionOp(options::Op::InfoOfClass),
        (ClassHierarchyInfo, "ofInterface", "()Ljava/lang/classfile/ClassHierarchyResolver$ClassHierarchyInfo;") => Self::OptionOp(options::Op::InfoOfInterface),
        (ClassHierarchyResolver, "defaultResolver", "()Ljava/lang/classfile/ClassHierarchyResolver;") => Self::OptionOp(options::Op::ResolverDefault),
        (ClassHierarchyResolver, "getClassInfo", "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/ClassHierarchyResolver$ClassHierarchyInfo;") => Self::Abstract,
        (HierarchyResolverImpl, "getClassInfo", "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/ClassHierarchyResolver$ClassHierarchyInfo;") => Self::OptionOp(options::Op::ResolverGetInfo),
        (ClassHierarchyResolver, "orElse", "(Ljava/lang/classfile/ClassHierarchyResolver;)Ljava/lang/classfile/ClassHierarchyResolver;") => Self::OptionOp(options::Op::ResolverOrElse),
        (ClassHierarchyResolver, "cached", "(Ljava/util/function/Supplier;)Ljava/lang/classfile/ClassHierarchyResolver;") => Self::OptionOp(options::Op::ResolverCached(true)),
        (ClassHierarchyResolver, "cached", "()Ljava/lang/classfile/ClassHierarchyResolver;") => Self::OptionOp(options::Op::ResolverCached(false)),
        (ClassHierarchyResolver, "of", "(Ljava/util/Collection;Ljava/util/Map;)Ljava/lang/classfile/ClassHierarchyResolver;") => Self::OptionOp(options::Op::ResolverOfMap),
        (ClassHierarchyResolver, "ofClassLoading", "(Ljava/lang/ClassLoader;)Ljava/lang/classfile/ClassHierarchyResolver;") => Self::OptionOp(options::Op::ResolverOfClassLoading(false)),
        (ClassHierarchyResolver, "ofClassLoading", "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/classfile/ClassHierarchyResolver;") => Self::OptionOp(options::Op::ResolverOfClassLoading(true)),
        (ClassHierarchyResolver, "ofResourceParsing", "(Ljava/util/function/Function;)Ljava/lang/classfile/ClassHierarchyResolver;") => Self::OptionOp(options::Op::ResolverOfResourceParsing(false)),
        (ClassHierarchyResolver, "ofResourceParsing", "(Ljava/lang/ClassLoader;)Ljava/lang/classfile/ClassHierarchyResolver;") => Self::OptionOp(options::Op::ResolverOfResourceParsing(true)),
        (ClassModel, "constantPool", "()Ljava/lang/classfile/constantpool/ConstantPool;") => Self::Abstract,
        (ParsedClass, "constantPool", "()Ljava/lang/classfile/constantpool/ConstantPool;") => Self::OptionOp(options::Op::ModelConstantPool),
        (ClassModel, "flags", FLAG) => Self::Abstract,
        (FieldModel | MethodModel, "flags", FLAG) => Self::Abstract,
        (ParsedClass | ParsedField | ParsedMethod, "flags", FLAG) => Self::ModelFlags,
        (ClassModel, "majorVersion" | "minorVersion", "()I") => Self::Abstract,
        (ParsedClass, "majorVersion", "()I") => Self::Version(abi::MAJOR),
        (ParsedClass, "minorVersion", "()I") => Self::Version(abi::MINOR),
        (ClassModel, "isModuleInfo", "()Z") => Self::Abstract,
        (ParsedClass, "isModuleInfo", "()Z") => Self::ModuleInfo,
        (ClassModel, "thisClass", ENTRY) => Self::Abstract,
        (ParsedClass, "thisClass", ENTRY) => Self::ClassName(false),
        (ClassModel, "superclass", OPTIONAL) => Self::Abstract,
        (ParsedClass, "superclass", OPTIONAL) => Self::ClassName(true),
        (ClassModel, "interfaces" | "fields" | "methods", LIST) => Self::Abstract,
        (ParsedClass, "interfaces", LIST) => Self::List(abi::INTERFACE, INTERFACES),
        (ParsedClass, "fields", LIST) => Self::List(abi::FIELD, FIELDS),
        (ParsedClass, "methods", LIST) => Self::List(abi::METHOD, METHODS),
        (FieldModel | MethodModel, "parent", OPTIONAL) => Self::Abstract,
        (ParsedField | ParsedMethod, "parent", OPTIONAL) => Self::Parent,
        (FieldModel, "fieldName" | "fieldType", UTF8) => Self::Abstract,
        (MethodModel, "methodName" | "methodType", UTF8) => Self::Abstract,
        (ParsedField, "fieldName", UTF8) => Self::MemberText(false),
        (ParsedField, "fieldType", UTF8) => Self::MemberText(true),
        (ParsedMethod, "methodName", UTF8) => Self::MemberText(false),
        (ParsedMethod, "methodType", UTF8) => Self::MemberText(true),
        (ClassEntry, "name", UTF8) => Self::Abstract,
        (ParsedClassEntry, "name", UTF8) => Self::Field(0),
        (ClassEntry, "asInternalName", TEXT) => Self::Abstract,
        (ParsedClassEntry, "asInternalName", TEXT) => Self::InternalName,
        (ClassEntry, "constantValue", "()Ljava/lang/constant/ConstantDesc;") => Self::OptionOp(options::Op::ClassConstantValue),
        (ClassEntry, "matches", "(Ljava/lang/constant/ClassDesc;)Z") => Self::Abstract,
        (ParsedClassEntry, "matches", "(Ljava/lang/constant/ClassDesc;)Z") => Self::OptionOp(options::Op::ClassMatches),
        (Utf8Entry, "stringValue", TEXT) => Self::Abstract,
        (ParsedUtf8, "stringValue" | "toString", TEXT) => Self::Field(0),
        (Utf8Entry, "equalsString", "(Ljava/lang/String;)Z") => Self::Abstract,
        (ParsedUtf8, "equalsString", "(Ljava/lang/String;)Z") => Self::Utf8("equals", "(Ljava/lang/Object;)Z"),
        (Utf8Entry, "isFieldType", "(Ljava/lang/constant/ClassDesc;)Z") => Self::Abstract,
        (ParsedUtf8, "isFieldType", "(Ljava/lang/constant/ClassDesc;)Z") => Self::OptionOp(options::Op::Utf8IsFieldType),
        (Utf8Entry, "isMethodType", "(Ljava/lang/constant/MethodTypeDesc;)Z") => Self::Abstract,
        (ParsedUtf8, "isMethodType", "(Ljava/lang/constant/MethodTypeDesc;)Z") => Self::OptionOp(options::Op::Utf8IsMethodType),
        (ParsedUtf8, "length", "()I") => Self::Utf8("length", "()I"),
        (ParsedUtf8, "charAt", "(I)C") => Self::Utf8("charAt", "(I)C"),
        (ParsedUtf8, "subSequence", "(II)Ljava/lang/CharSequence;") => Self::Utf8("subSequence", "(II)Ljava/lang/CharSequence;"),
        (AccessFlags, "flagsMask", "()I") => Self::Abstract,
        (ParsedFlags, "flagsMask", "()I") => Self::Mask,
        (AccessFlags, "flags", SET) => Self::Abstract,
        (ParsedFlags, "flags", SET) => Self::Flags,
        (AccessFlags, "has", "(Ljava/lang/reflect/AccessFlag;)Z") => Self::Abstract,
        (ParsedFlags, "has", "(Ljava/lang/reflect/AccessFlag;)Z") => Self::HasFlag,
        (AccessFlags, "location", FLAG_LOCATION) => Self::Abstract,
        (ParsedFlags, "location", FLAG_LOCATION) => Self::Field(LOCATION),
    }

    pub fn access(self) -> u16 {
        use crate::java::classfile::VARARGS;
        PUBLIC
            | match self {
                Self::AttributeOp(op) => op.access(),
                Self::OptionOp(op) => op.access(),
                Self::Handles(op) => op.access(),
                Self::Pool(pool::Op::Factory(_)) => STATIC,
                Self::DescriptorValue("enumOf") => STATIC,
                Self::DescriptorValue("enumBridge") => crate::java::classfile::BRIDGE | crate::java::classfile::SYNTHETIC,
                Self::DescriptorValue("descriptorEquals" | "descriptorHash") => FINAL,
                Self::Compose(sym::FACTORY) | Self::BootstrapFactory(_) => STATIC | VARARGS,
                Self::Compose(sym::FACTORY_LIST | sym::FACTORY_EMPTY | sym::QUALIFIED) => STATIC,
                Self::Compose(sym::INSERT | sym::NESTED_PATH) => VARARGS,
                Self::VarargsAbstract => ABSTRACT | VARARGS,
                Self::Bridge(_) => {
                    crate::java::classfile::BRIDGE | crate::java::classfile::SYNTHETIC
                }
                Self::Symbol(sym::CLASS | sym::METHOD | sym::BINARY | sym::INTERNAL) => STATIC,
                Self::MapperFactory(_) | Self::Of | Self::Latest(_) | Self::NewVersion => STATIC,
                Self::Abstract | Self::TypedResolution => ABSTRACT,
                _ => 0,
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        receiver: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        if let Self::Bridge(bridge) = self {
            return bridge.emit(linker, code);
        }
        let class = match linker.classes.builtin(receiver) {
            Some(Builtin::ClassFileApi(class)) => class,
            _ => unreachable!("classfile method receiver"),
        };
        let locals = match self {
            Self::Bridge(_) => unreachable!(),
            Self::AttributeOp(op) => op.emit(class, receiver, linker, &mut code)?,
            Self::OptionOp(op) => op.emit(receiver, linker, &mut code)?,
            Self::BootstrapFactory(site) => constants::factory(receiver, site, linker, &mut code)?,
            Self::Handles(op) => op.emit(receiver, linker, &mut code)?,
            Self::Pool(op) => pool::emit(op, class, receiver, linker, &mut code)?,
            Self::DescriptorValue(name) => constants::value(name, receiver, linker, &mut code)?,
            Self::Read(op) => annotations::emit(op, class, receiver, linker, &mut code)?,
            Self::Compose(_)
            | Self::Resolve(_)
            | Self::Symbol(_)
            | Self::MemberSymbol(_)
            | Self::EntrySymbol
            | Self::Parameters(_)
            | Self::SymbolEquality(_) => symbols::emit(self, receiver, linker, &mut code)?,
            Self::Of => {
                let context = linker.builtin_instance(Context.builtin());
                let cache = linker.global(Value::Ref(context));
                return Ok(resource::singleton(context, cache, [W::RefNull(NULL_REF)]));
            }
            Self::Latest(major) => {
                code.push(W::I32Const(if major { abi::LATEST_MAJOR } else { 0 }));
                Vec::new()
            }
            Self::Abstract | Self::TypedResolution | Self::VarargsAbstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::InnerClasses => elements::inner_classes(receiver, linker, &mut code)?,
            Self::InnerFlags | Self::InnerHas => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        InnerClassInfo.builtin(),
                        "flagsMask",
                        "()I",
                        linker,
                    )?),
                ]);
                elements::inner_location(receiver, linker, &mut code)?;
                code.push(W::Call(static_call(
                    receiver,
                    access_flag(access_flags::Class::Flag),
                    "maskToAccessFlags",
                    "(ILjava/lang/reflect/AccessFlag$Location;)Ljava/util/Set;",
                    linker,
                )?));
                if matches!(self, Self::InnerHas) {
                    nonnull(1, linker, &mut code);
                    code.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            Builtin::Collections(Collection::Set),
                            "contains",
                            "(Ljava/lang/Object;)Z",
                            linker,
                        )?),
                    ]);
                }
                Vec::new()
            }
            Self::NewVersion => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::StructNew(linker.builtin_instance(ParsedVersion.builtin())),
                ]);
                Vec::new()
            }
            Self::Traverse(name, descriptor) => {
                elements::traverse(receiver, name, descriptor, linker, &mut code)?
            }
            Self::Elements => elements::list(class, receiver, linker, &mut code)?,
            Self::SingleAttribute => {
                code.push(W::I32Const(0));
                Vec::new()
            }
            Self::MapperFactory(kind) => {
                let mapper = linker.builtin_instance(StandardMapper.builtin());
                let cache = linker.global(Value::Ref(mapper));
                let multiple = matches!(
                    kind,
                    Kind::Synthetic
                        | Kind::Deprecated
                        | Kind::CharacterRangeTable
                        | Kind::LineNumberTable
                        | Kind::LocalVariableTable
                        | Kind::LocalVariableTypeTable
                );
                return Ok(resource::singleton(
                    mapper,
                    cache,
                    [
                        W::Call(word(kind.name(), linker)),
                        W::I32Const(i32::from(multiple)),
                        W::I32Const(options::stability_ordinal(kind)),
                    ],
                ));
            }
            Self::Mapper => elements::mapper(class, receiver, linker, &mut code)?,
            Self::Find(all) => elements::find(all, receiver, linker, &mut code)?,
            Self::Attributes => elements::attributes(class, receiver, linker, &mut code)?,
            Self::Code(op) => code::emit(op, receiver, linker, &mut code)?,
            Self::CodeNumber(property) => {
                field(receiver, 1, 0, &mut code);
                code.push(W::RefAsNonNull);
                field(receiver, 2, 0, &mut code);
                code.push(W::I32Const(property));
                field(receiver, 3, 0, &mut code);
                code.push(W::Call(linker.import(Import::ClassFileNumber)));
                Vec::new()
            }
            Self::Parse => parse(linker, &mut code)?,
            Self::Version(property) => {
                number(
                    receiver,
                    abi::CLASS,
                    property,
                    Index::Zero,
                    linker,
                    &mut code,
                );
                Vec::new()
            }
            Self::ModuleInfo => {
                number(
                    receiver,
                    abi::CLASS,
                    abi::FLAGS,
                    Index::Zero,
                    linker,
                    &mut code,
                );
                code.extend([
                    W::I32Const(i32::from(MODULE)),
                    W::I32And,
                    W::I32Eqz,
                    W::I32Eqz,
                ]);
                Vec::new()
            }
            Self::ModelFlags => {
                let location = match class {
                    ParsedClass => "CLASS",
                    ParsedField => "FIELD",
                    ParsedMethod => "METHOD",
                    _ => unreachable!("model access flags"),
                };
                let index = if class == ParsedClass {
                    Index::Zero
                } else {
                    Index::Member
                };
                number(
                    receiver,
                    class.category(),
                    abi::FLAGS,
                    index,
                    linker,
                    &mut code,
                );
                code.push(W::Call(word(location, linker)));
                code.push(W::Call(static_call(
                    receiver,
                    access_flag(access_flags::Class::Location),
                    "valueOf",
                    "(Ljava/lang/String;)Ljava/lang/reflect/AccessFlag$Location;",
                    linker,
                )?));
                code.extend([
                    W::RefNull(NULL_REF),
                    W::StructNew(linker.builtin_instance(ParsedFlags.builtin())),
                ]);
                Vec::new()
            }
            Self::ClassName(superclass) => {
                let slot = if superclass { SUPERCLASS } else { THIS_CLASS };
                cached(receiver, slot, &mut code, |code| {
                    text(
                        receiver,
                        abi::CLASS,
                        if superclass { abi::SUPER } else { abi::NAME },
                        Index::Zero,
                        linker,
                        code,
                    )?;
                    if superclass {
                        code.extend([
                            W::LocalTee(2),
                            W::RefIsNull,
                            W::If(BlockType::Result(PAYLOAD)),
                            W::RefNull(NULL_REF),
                            W::Else,
                            W::LocalGet(2),
                        ]);
                        class_entry(linker, code);
                        code.push(W::End);
                        optional(receiver, linker, code)?;
                    } else {
                        class_entry(linker, code);
                    }
                    Ok(())
                })?;
                if superclass {
                    vec![PAYLOAD, ARRAY]
                } else {
                    vec![PAYLOAD]
                }
            }
            Self::List(category, slot) => list(receiver, category, slot, linker, &mut code)?,
            Self::Parent => {
                field(receiver, MEMBER_PARENT, 0, &mut code);
                optional(receiver, linker, &mut code)?;
                Vec::new()
            }
            Self::MemberText(descriptor) => {
                let slot = if descriptor {
                    MEMBER_DESCRIPTOR
                } else {
                    MEMBER_NAME
                };
                let property = if descriptor {
                    abi::DESCRIPTOR
                } else {
                    abi::NAME
                };
                cached(receiver, slot, &mut code, |code| {
                    text(
                        receiver,
                        class.category(),
                        property,
                        Index::Member,
                        linker,
                        code,
                    )?;
                    utf8_entry(linker, code);
                    Ok(())
                })?;
                vec![PAYLOAD]
            }
            Self::Field(slot) => {
                field(receiver, slot, 0, &mut code);
                Vec::new()
            }
            Self::InternalName => {
                let utf8 = linker.classes.load_builtin(ParsedUtf8.builtin());
                field(receiver, 0, 0, &mut code);
                code.extend([
                    cast(utf8),
                    W::StructGet {
                        struct_type_index: utf8,
                        field_index: 0,
                    },
                ]);
                Vec::new()
            }
            Self::Utf8(method, descriptor) => {
                if method == "equals" {
                    nonnull(1, linker, &mut code);
                }
                let string = virtual_call(Builtin::String, method, descriptor, linker)?;
                field(receiver, 0, 0, &mut code);
                match method {
                    "equals" | "charAt" => code.push(W::LocalGet(1)),
                    "subSequence" => code.extend([W::LocalGet(1), W::LocalGet(2)]),
                    _ => {}
                }
                code.push(W::Call(string));
                Vec::new()
            }
            Self::Mask => {
                field(receiver, MASK, 0, &mut code);
                Vec::new()
            }
            Self::Flags => {
                cached(receiver, ACCESS_FLAGS, &mut code, |code| {
                    let convert = static_call(
                        receiver,
                        access_flag(access_flags::Class::Flag),
                        "maskToAccessFlags",
                        "(ILjava/lang/reflect/AccessFlag$Location;)Ljava/util/Set;",
                        linker,
                    )?;
                    field(receiver, MASK, 0, code);
                    field(receiver, LOCATION, 0, code);
                    code.push(W::Call(convert));
                    Ok(())
                })?;
                vec![PAYLOAD]
            }
            Self::HasFlag => {
                check_null(
                    1,
                    "Cannot invoke \"java.lang.reflect.AccessFlag.mask()\" because \"flag\" is null",
                    linker,
                    &mut code,
                );
                let flag = access_flag(access_flags::Class::Flag);
                let mask = virtual_call(flag, "mask", "()I", linker)?;
                let locations = virtual_call(flag, "locations", SET, linker)?;
                let contains = virtual_call(
                    Builtin::Collections(Collection::Set),
                    "contains",
                    "(Ljava/lang/Object;)Z",
                    linker,
                )?;
                field(receiver, MASK, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(mask),
                    W::I32And,
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(1),
                    W::Call(locations),
                ]);
                field(receiver, LOCATION, 0, &mut code);
                code.extend([W::Call(contains), W::Else, W::I32Const(0), W::End]);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn access_flag(class: access_flags::Class) -> Builtin {
    Builtin::Language(language::Class::Access(class))
}

fn parse<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    check_null(
        1,
        "Cannot read the array length because \"classfileBytes\" is null",
        linker,
        code,
    );
    code.extend([W::LocalGet(1), W::RefCastNonNull(ARRAY_HEAP)]);
    chars(linker, code)?;
    code.extend([
        W::Call(linker.import(Import::ClassFileParse)),
        W::LocalSet(3),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::RefAsNonNull,
        W::StructNew(linker.runtime_string()),
        W::LocalSet(4),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(4),
        code,
    );
    code.extend([W::End, W::LocalGet(2)]);
    code.extend(std::iter::repeat_n(W::RefNull(NULL_REF), 7));
    code.push(W::StructNew(linker.builtin_instance(ParsedClass.builtin())));
    Ok(vec![STATE_TYPE, ARRAY, PAYLOAD])
}

fn check_null<R: Read + Seek>(
    local: u32,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let message = word(message, linker);
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(message),
        code,
    );
    code.push(W::End);
}

fn cached(
    class: u32,
    slot: u32,
    code: &mut Vec<W<'static>>,
    value: impl FnOnce(&mut Vec<W<'static>>) -> Result<()>,
) -> Result<()> {
    field(class, slot, 0, code);
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
    ]);
    value(code)?;
    code.extend([
        W::LocalTee(1),
        W::StructSet {
            struct_type_index: class,
            field_index: slot,
        },
        W::End,
        W::LocalGet(1),
    ]);
    Ok(())
}

#[derive(Clone, Copy)]
enum Index {
    Zero,
    Member,
    Local(u32),
}

fn query(class: u32, category: i32, property: i32, index: Index, code: &mut Vec<W<'static>>) {
    field(class, STATE, 0, code);
    code.extend([
        W::RefAsNonNull,
        W::I32Const(category),
        W::I32Const(property),
    ]);
    match index {
        Index::Zero => code.push(W::I32Const(0)),
        Index::Member => field(class, MEMBER_INDEX, 0, code),
        Index::Local(local) => code.push(W::LocalGet(local)),
    }
}

fn number<R: Read + Seek>(
    class: u32,
    category: i32,
    property: i32,
    index: Index,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    query(class, category, property, index, code);
    code.push(W::Call(linker.import(Import::ClassFileNumber)));
}

fn text<R: Read + Seek>(
    class: u32,
    category: i32,
    property: i32,
    index: Index,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    query(class, category, property, index, code);
    chars(linker, code)?;
    code.push(W::Call(linker.import(Import::ClassFileText)));
    Ok(())
}

fn chars<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    code.extend([W::I32Const(0), W::ArrayNewDefault(chars)]);
    Ok(())
}

fn utf8_entry<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::RefAsNonNull,
        W::StructNew(linker.runtime_string()),
        W::StructNew(linker.builtin_instance(ParsedUtf8.builtin())),
    ]);
}

fn class_entry<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    utf8_entry(linker, code);
    code.push(W::StructNew(
        linker.builtin_instance(ParsedClassEntry.builtin()),
    ));
}

fn optional<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Call(static_call(
        class,
        Builtin::Http(http::Class::Optional),
        "ofNullable",
        "(Ljava/lang/Object;)Ljava/util/Optional;",
        linker,
    )?));
    Ok(())
}

fn list<R: Read + Seek>(
    class: u32,
    category: i32,
    slot: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let array_ref = ValType::Ref(RefType {
        nullable: true,
        heap_type: HeapType::Concrete(array),
    });
    let array_local = 2;
    let index = 3;
    let count = 4;
    cached(class, slot, code, |code| {
        collections::snapshot_list(linker, code, |linker, code| {
            number(class, category, abi::COUNT, Index::Zero, linker, code);
            code.extend([
                W::LocalTee(count),
                W::ArrayNewDefault(array),
                W::LocalSet(array_local),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(index),
                W::LocalGet(count),
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(array_local),
                W::LocalGet(index),
            ]);
            if category == abi::INTERFACE {
                text(
                    class,
                    category,
                    abi::NAME,
                    Index::Local(index),
                    linker,
                    code,
                )?;
                class_entry(linker, code);
            } else {
                let member = if category == abi::FIELD {
                    ParsedField
                } else {
                    ParsedMethod
                };
                field(class, STATE, 0, code);
                code.extend([
                    W::LocalGet(index),
                    W::LocalGet(0),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(linker.builtin_instance(member.builtin())),
                ]);
            }
            code.extend([
                W::ArraySet(array),
                W::LocalGet(index),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(index),
                W::Br(0),
                W::End,
                W::End,
                W::LocalGet(array_local),
            ]);
            Ok(())
        })
    })?;
    Ok(vec![PAYLOAD, array_ref, ValType::I32, ValType::I32])
}
