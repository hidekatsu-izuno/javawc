//! Final Class-File API enums and their instruction layout.
mod options;
mod table;
mod types;
use super::{
    Body,
    boxing::Primitive,
    class_file, concat,
    documents::{field, nonnull, virtual_call},
    enums,
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    language,
    link::Linker,
};
use crate::java::classfile::{ENUM, FINAL, PRIVATE, PUBLIC, STATIC};
use Builtin::Opcodes as B;
use Class::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
use crate::wasm::bytecode::Code;
const I: ValType = ValType::I32;
const R: ValType = PAYLOAD;
const DECODE: &str = "$javawc$decodeOpcode";
const RAW: &str = "(I)Ljava/lang/classfile/Opcode;";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    Opcode,
    Kind,
    TypeKind,
    WildcardIndicator,
    AttributeStability,
    AttributesProcessingOption,
    ConstantPoolSharingOption,
    DeadCodeOption,
    DeadLabelsOption,
    DebugElementsOption,
    LineNumbersOption,
    ShortJumpsOption,
    StackMapsOption,
    TargetType,
    TypePathKind,
    SimpleVerification,
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        Opcode,
        Kind,
        TypeKind,
        WildcardIndicator,
        AttributeStability,
        AttributesProcessingOption,
        ConstantPoolSharingOption,
        DeadCodeOption,
        DeadLabelsOption,
        DebugElementsOption,
        LineNumbersOption,
        ShortJumpsOption,
        StackMapsOption,
        TargetType,
        TypePathKind,
        SimpleVerification,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            Opcode => "java/lang/classfile/Opcode",
            Kind => "java/lang/classfile/Opcode$Kind",
            TypeKind => "java/lang/classfile/TypeKind",
            WildcardIndicator => "java/lang/classfile/Signature$TypeArg$Bounded$WildcardIndicator",
            AttributeStability => "java/lang/classfile/AttributeMapper$AttributeStability",
            AttributesProcessingOption => "java/lang/classfile/ClassFile$AttributesProcessingOption",
            ConstantPoolSharingOption => "java/lang/classfile/ClassFile$ConstantPoolSharingOption",
            DeadCodeOption => "java/lang/classfile/ClassFile$DeadCodeOption",
            DeadLabelsOption => "java/lang/classfile/ClassFile$DeadLabelsOption",
            DebugElementsOption => "java/lang/classfile/ClassFile$DebugElementsOption",
            LineNumbersOption => "java/lang/classfile/ClassFile$LineNumbersOption",
            ShortJumpsOption => "java/lang/classfile/ClassFile$ShortJumpsOption",
            StackMapsOption => "java/lang/classfile/ClassFile$StackMapsOption",
            TargetType => "java/lang/classfile/TypeAnnotation$TargetType",
            SimpleVerification => "java/lang/classfile/attribute/StackMapFrameInfo$SimpleVerificationTypeInfo",
            TypePathKind => "java/lang/classfile/TypeAnnotation$TypePathComponent$Kind",
        }
    }
    pub(super) fn since(self) -> u16 {
        24
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | FINAL
            | ENUM
            | if matches!(self, Opcode | TypeKind) {
                0
            } else {
                STATIC
            }
    }
    pub(super) fn parent(self) -> Builtin {
        Builtin::Enum
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        &[]
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            SimpleVerification => vec![Builtin::ClassFileApi(class_file::Class::VerificationInfo)],
            AttributesProcessingOption
            | ConstantPoolSharingOption
            | DeadCodeOption
            | DeadLabelsOption
            | DebugElementsOption
            | LineNumbersOption
            | ShortJumpsOption
            | StackMapsOption => vec![Builtin::ClassFileApi(class_file::Class::ClassFileOption)],
            _ => vec![],
        }
    }
}

pub(super) fn constants(class: Class) -> &'static [&'static str] {
    match class {
        Opcode => table::OPS,
        Kind => table::KINDS,
        TypeKind => table::TYPES,
        WildcardIndicator => &["NONE", "EXTENDS", "SUPER"],
        AttributeStability => options::ATTRIBUTE_STABILITY,
        AttributesProcessingOption => options::ATTRIBUTES_PROCESSING,
        ConstantPoolSharingOption => options::CONSTANT_POOL_SHARING,
        DeadCodeOption => options::DEAD_CODE,
        DeadLabelsOption => options::DEAD_LABELS,
        DebugElementsOption => options::DEBUG_ELEMENTS,
        LineNumbersOption => options::LINE_NUMBERS,
        ShortJumpsOption => options::SHORT_JUMPS,
        StackMapsOption => options::STACK_MAPS,
        TargetType => options::TARGET_TYPES,
        TypePathKind => options::TYPE_PATH_KINDS,
        SimpleVerification => &["TOP", "INTEGER", "FLOAT", "DOUBLE", "LONG", "NULL", "UNINITIALIZED_THIS"],
    }
}
pub(super) fn group(index: usize) -> &'static str {
    table::KINDS[table::KIND[index] as usize]
}
pub(super) fn opcode(index: usize) -> i32 {
    table::BYTECODE[index]
}

#[derive(Clone, Copy)]
pub(super) struct Method(Class, &'static str);
impl Method {
    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        table::methods(class).iter().copied()
    }
    pub(super) fn find(class: Class, name: &str, desc: &str) -> Option<Self> {
        if class == Opcode && name == DECODE && desc == RAW {
            return Some(Self(Opcode, DECODE));
        }
        Self::signatures(class)
            .find(|&(n, d)| n == name && d == desc)
            .map(|(n, _)| Self(class, n))
    }
    pub(super) fn access(self) -> u16 {
        match self.1 {
            DECODE => PRIVATE | STATIC,
            "values" | "valueOf" | "from" | "fromDescriptor" | "fromNewarrayCode" => {
                PUBLIC | STATIC
            }
            _ => PUBLIC,
        }
    }
    pub(super) fn since(self) -> u16 {
        24
    }
    pub(super) fn emit<Rd: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<Rd>,
        mut code: Code,
    ) -> Result<Body> {
        let c = &mut code;
        let Self(owner, name) = self;
        let mut locals = vec![];
        match (owner, name) {
            (_, "values") => enums::values(B(owner), l, c)?,
            (_, "valueOf") => enums::value_of(B(owner), l, c),
            (Opcode, "bytecode") => lookup(class, table::BYTECODE, l, c)?,
            (Opcode, "sizeIfFixed") => {
                lookup(class, table::SIZE, l, c)?;
                c.push(W::I32Extend16S)
            }
            (TargetType, "targetTypeValue") => lookup(class, options::TARGET_VALUES, l, c)?,
            (TargetType, "sizeIfFixed") => {
                lookup(class, options::TARGET_SIZES, l, c)?;
                c.push(W::I32Extend16S)
            }
            (TypePathKind | SimpleVerification, "tag") => field(class, 1, 0, c),
            (Opcode, "isWide") => {
                field(class, 1, 0, c);
                c.extend([
                    W::I32Const(table::BYTECODE.iter().position(|&x| x > 255).unwrap() as i32),
                    W::I32GeU,
                ])
            }
            (Opcode, "kind") => {
                lookup(class, table::KIND, l, c)?;
                c.push(W::LocalSet(1));
                locals.push(I);
                choices(
                    B(Kind),
                    1,
                    table::KINDS.iter().enumerate().map(|(i, &s)| (i as i32, s)),
                    l,
                    c,
                );
                c.push(W::Unreachable)
            }
            (Opcode, DECODE) => {
                choices(
                    B(Opcode),
                    0,
                    table::OPS.iter().enumerate().map(|(i, &s)| (opcode(i), s)),
                    l,
                    c,
                );
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::IllegalArgumentException),
                ));
            }
            (TypeKind, _) => locals = types::emit(name, class, l, c)?,
            _ => unreachable!(),
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

// One UTF-16 code unit per ordinal, including the 0xc4xx wide opcodes.
// Literal storage gives us a shared constant table without per-call allocation.
fn lookup<Rd: Read + Seek>(
    class: u32,
    values: &[i32],
    l: &mut Linker<Rd>,
    c: &mut Code,
) -> Result<()> {
    let units = values.iter().map(|&x| x as u16).collect::<Vec<_>>();
    c.push(W::Call(l.string_literal(&units).1));
    field(class, 1, 0, c);
    c.push(W::Call(virtual_call(Builtin::String, "charAt", "(I)C", l)?));
    Ok(())
}
fn choices<Rd: Read + Seek>(
    owner: Builtin,
    local: u32,
    items: impl IntoIterator<Item = (i32, &'static str)>,
    l: &mut Linker<Rd>,
    c: &mut Code,
) {
    let owner_id = l.classes.load_builtin(owner);
    c.push(W::Call(l.initialize(owner_id)));
    let mut entries = items
        .into_iter()
        .map(|(index, name)| (index, l.object_constant(owner, name).index))
        .collect::<Vec<_>>();
    entries.sort_unstable_by_key(|&(key, _)| key);
    lookup_constant(local, &entries, c);
}

// The opcode range has large holes before and among the wide forms. Split
// on numeric ranges so decoding a method takes at most ten comparisons per opcode.
fn lookup_constant(local: u32, items: &[(i32, u32)], c: &mut Code) {
    if items.len() > 4 {
        let (low, high) = items.split_at(items.len() / 2);
        c.extend([
            W::LocalGet(local),
            W::I32Const(high[0].0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        lookup_constant(local, low, c);
        c.push(W::Else);
        lookup_constant(local, high, c);
        c.push(W::End);
        return;
    }
    for &(index, global) in items {
        c.extend([
            W::LocalGet(local),
            W::I32Const(index),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::GlobalGet(global),
            W::Return,
            W::End,
        ])
    }
}
pub(super) fn from_bytecode<Rd: Read + Seek>(l: &mut Linker<Rd>, c: &mut Code) -> Result<()> {
    let class = l.classes.load_builtin(B(Opcode));
    c.push(W::Call(static_call(class, B(Opcode), DECODE, RAW, l)?));
    Ok(())
}
