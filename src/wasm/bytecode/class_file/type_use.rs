//! Class-File API type annotations. Targets store the enum, two numeric
//! operands, and an optional code label or local-variable range list.
use super::*;
use crate::wasm::bytecode::{Code, documents::throw, opcodes};
use W::*;

const TARGET: Builtin = Builtin::Opcodes(opcodes::Class::TargetType);
const KIND: Builtin = Builtin::Opcodes(opcodes::Class::TypePathKind);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Create,
    Range,
    Path,
    Target(u32, u32),
    Size,
    RangeSize,
    Read(i32),
}

fn implementation(ordinal: u32) -> Class {
    match ordinal {
        0 | 1 => ParsedTypeParameterTarget,
        2 => ParsedSupertypeTarget,
        3 | 4 => ParsedTypeParameterBoundTarget,
        5..=7 => ParsedEmptyTarget,
        8 => ParsedFormalParameterTarget,
        9 => ParsedThrowsTarget,
        10 | 11 => ParsedLocalVarTarget,
        12 => ParsedCatchTarget,
        13..=16 => ParsedOffsetTarget,
        17..=21 => ParsedTypeArgumentTarget,
        _ => unreachable!(),
    }
}
fn constant<R: Read + Seek>(owner: Builtin, name: &str, l: &mut Linker<R>, c: &mut Code) {
    let ty = l.builtin_instance(owner);
    c.extend([
        Call(l.initialize(ty)),
        GlobalGet(l.object_constant(owner, name).index),
    ]);
}
impl Op {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Size | Self::RangeSize | Self::Read(_) => 0,
            _ => STATIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Create => {
                for i in 0..3 {
                    nonnull(i, l, c);
                }
                c.push(LocalGet(0));
                attributes::immutable_list(id, 1, false, l, c)?;
                c.extend([
                    LocalGet(2),
                    StructNew(l.builtin_instance(ParsedTypeAnnotation.builtin())),
                ]);
            }
            Self::Range => {
                nonnull(0, l, c);
                nonnull(1, l, c);
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    LocalGet(2),
                    StructNew(l.builtin_instance(ParsedLocalVarTargetInfo.builtin())),
                ]);
            }
            Self::Path => {
                nonnull(0, l, c);
                for (i, name) in ["ARRAY", "INNER_TYPE", "WILDCARD"].into_iter().enumerate() {
                    field(l.builtin_instance(KIND), 1, 0, c);
                    c.extend([I32Const(i as i32), I32Eq, If(BlockType::Empty)]);
                    constant(TypePathComponent.builtin(), name, l, c);
                    c.extend([Return, End]);
                }
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    StructNew(l.builtin_instance(ParsedTypePathComponent.builtin())),
                ]);
            }
            Self::Size => c.extend([
                LocalGet(0),
                Call(virtual_call(
                    TargetInfo.builtin(),
                    "targetType",
                    "()Ljava/lang/classfile/TypeAnnotation$TargetType;",
                    l,
                )?),
                Call(virtual_call(TARGET, "sizeIfFixed", "()I", l)?),
            ]),
            Self::RangeSize => {
                field(id, 3, 0, c);
                c.extend([
                    Call(virtual_call(
                        Builtin::Collections(Collection::List),
                        "size",
                        "()I",
                        l,
                    )?),
                    I32Const(6),
                    I32Mul,
                    I32Const(2),
                    I32Add,
                ]);
            }
            Self::Target(first, last) => {
                let arg = u32::from(first != last);
                if arg == 1 {
                    nonnull(0, l, c);
                    field(l.builtin_instance(TARGET), 1, 0, c);
                    c.extend([
                        I32Const(first as i32),
                        I32Sub,
                        I32Const((last - first) as i32),
                        I32GtU,
                        If(BlockType::Empty),
                    ]);
                    throw(Builtin::IllegalArgumentException, l, c);
                    c.extend([End, LocalGet(0)]);
                } else {
                    constant(
                        TARGET,
                        opcodes::constants(opcodes::Class::TargetType)[first as usize],
                        l,
                        c,
                    );
                }
                c.push(if matches!(first, 0..=4 | 8 | 9 | 12) {
                    LocalGet(arg)
                } else {
                    I32Const(0)
                });
                c.push(if matches!(first, 3 | 4 | 17..=21) {
                    LocalGet(arg + 1)
                } else {
                    I32Const(0)
                });
                if matches!(first, 10 | 11 | 13..=21) {
                    nonnull(arg, l, c);
                    if first <= 11 {
                        attributes::immutable_list(id, arg, false, l, c)?;
                    } else {
                        c.push(LocalGet(arg));
                    }
                } else {
                    c.push(RefNull(NULL_REF));
                }
                c.push(StructNew(
                    l.builtin_instance(implementation(first).builtin()),
                ));
            }
            Self::Read(property) => {
                cached(id, 4, c, |c| read(id, property, l, c))?;
                use ValType::I32;
                return Ok(vec![
                    PAYLOAD, I32, I32, I32, PAYLOAD, PAYLOAD, PAYLOAD, I32, I32, PAYLOAD, I32, I32,
                    I32, PAYLOAD, PAYLOAD, I32,
                ]);
            }
        }
        Ok(vec![])
    }
}

const ROOT: u32 = 2;
const INDEX: u32 = 3;
const COUNT: u32 = 4;
// Local 5 holds the Code label cache.
const OWNER: u32 = 6;
const ROWS: u32 = 7;
const ITEM: u32 = 8;
const ORD: u32 = 9;
const NESTED: u32 = 10;
const POS: u32 = 11;
const SIZE: u32 = 12;
const TEMP: u32 = 13;
const TARGETS: u32 = 14;
const KINDS: u32 = 15;
const PC: u32 = 16;

fn number<R: Read + Seek>(id: u32, prop: i32, l: &mut Linker<R>, c: &mut Code) {
    field(id, 1, 0, c);
    c.extend([RefAsNonNull, I32Const(abi::NODE), I32Const(prop)]);
    match prop {
        abi::CHILD => c.extend([LocalGet(INDEX), I32Add]),
        abi::PATH_BASE => c.extend([LocalGet(POS), I32Add]),
        p if p >= abi::RANGE_BASE => c.extend([LocalGet(POS), I32Const(3), I32Mul, I32Add]),
        _ => {}
    }
    c.extend([
        LocalGet(if matches!(prop, abi::COUNT | abi::CHILD) {
            ROOT
        } else {
            ITEM
        }),
        Call(l.import(Import::ClassFileNumber)),
    ]);
}

fn read<R: Read + Seek>(id: u32, property: i32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let arr = l.classes.load("[Ljava/lang/Object;")?;
    field(id, 1, 0, c);
    c.push(RefAsNonNull);
    field(id, 2, 0, c);
    c.push(I32Const(property));
    field(id, 3, 0, c);
    c.extend([Call(l.import(Import::ClassFileNumber)), LocalSet(ROOT)]);
    field(id, 5, 0, c);
    c.extend([LocalTee(OWNER), RefIsNull, If(BlockType::Empty), Else]);
    code::labels(OWNER, arr, l, c)?;
    c.push(End);
    let targets = l
        .classes
        .load("[Ljava/lang/classfile/TypeAnnotation$TargetType;")?;
    let kinds = l
        .classes
        .load("[Ljava/lang/classfile/TypeAnnotation$TypePathComponent$Kind;")?;
    c.extend([
        Call(static_call(
            id,
            TARGET,
            "values",
            "()[Ljava/lang/classfile/TypeAnnotation$TargetType;",
            l,
        )?),
        LocalSet(TARGETS),
        Call(static_call(
            id,
            KIND,
            "values",
            "()[Ljava/lang/classfile/TypeAnnotation$TypePathComponent$Kind;",
            l,
        )?),
        LocalSet(KINDS),
    ]);
    collections::snapshot_list(l, c, |l, c| {
        number(id, abi::COUNT, l, c);
        c.extend([LocalTee(COUNT), ArrayNewDefault(arr), LocalSet(ROWS)]);
        code::start(INDEX, COUNT, c);
        c.extend([LocalGet(ROWS), cast(arr), LocalGet(INDEX)]);
        number(id, abi::CHILD, l, c);
        c.push(LocalSet(ITEM));
        number(id, abi::TARGET_KIND, l, c);
        c.extend([LocalSet(ORD), Block(BlockType::Result(PAYLOAD))]);
        for (first, last) in [
            (0, 1),
            (2, 2),
            (3, 4),
            (5, 7),
            (8, 8),
            (9, 9),
            (10, 11),
            (12, 12),
            (13, 16),
            (17, 21),
        ] {
            c.extend([
                LocalGet(ORD),
                I32Const(last),
                I32LeU,
                If(BlockType::Empty),
                LocalGet(TARGETS),
                cast(targets),
                LocalGet(ORD),
                ArrayGet(targets),
            ]);
            number(id, abi::TARGET_FIRST, l, c);
            if first >= 13 {
                c.extend([LocalSet(PC), I32Const(0)]);
            }
            number(id, abi::TARGET_SECOND, l, c);
            match first {
                10 => nested(id, arr, None, l, c)?,
                13 | 17 => code::label(arr, PC, l, c)?,
                _ => c.push(RefNull(NULL_REF)),
            }
            c.extend([
                StructNew(l.builtin_instance(implementation(first).builtin())),
                Br(1),
                End,
            ]);
        }
        c.extend([Unreachable, End]);
        nested(id, arr, Some(kinds), l, c)?;
        field(id, 1, 0, c);
        c.extend([LocalGet(ITEM), RefNull(NULL_REF), RefNull(NULL_REF)]);
        field(id, 6, 0, c);
        c.extend([
            StructNew(l.builtin_instance(ParsedAnnotation.builtin())),
            StructNew(l.builtin_instance(ParsedTypeAnnotation.builtin())),
            ArraySet(arr),
        ]);
        code::end(INDEX, c);
        c.extend([LocalGet(ROWS), cast(arr)]);
        Ok(())
    })
}

fn nested<R: Read + Seek>(
    id: u32,
    arr: u32,
    kinds: Option<u32>,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    collections::snapshot_list(l, c, |l, c| {
        number(
            id,
            if kinds.is_some() {
                abi::PATH_LEN
            } else {
                abi::RANGE_LEN
            },
            l,
            c,
        );
        c.extend([LocalTee(SIZE), ArrayNewDefault(arr), LocalSet(NESTED)]);
        code::start(POS, SIZE, c);
        c.extend([LocalGet(NESTED), cast(arr), LocalGet(POS)]);
        if let Some(kinds) = kinds {
            number(id, abi::PATH_BASE, l, c);
            c.extend([LocalSet(TEMP),LocalGet(KINDS),cast(kinds),LocalGet(TEMP),I32Const(255),I32And,ArrayGet(kinds),LocalGet(TEMP),I32Const(8),I32ShrU,
                Call(static_call(id,TypePathComponent.builtin(),"of","(Ljava/lang/classfile/TypeAnnotation$TypePathComponent$Kind;I)Ljava/lang/classfile/TypeAnnotation$TypePathComponent;",l)?)]);
        } else {
            for offset in 0..2 {
                number(id, abi::RANGE_BASE + offset, l, c);
                c.push(LocalSet(PC));
                code::label(arr, PC, l, c)?;
            }
            number(id, abi::RANGE_BASE + 2, l, c);
            c.push(StructNew(
                l.builtin_instance(ParsedLocalVarTargetInfo.builtin()),
            ));
        }
        c.push(ArraySet(arr));
        code::end(POS, c);
        c.extend([LocalGet(NESTED), cast(arr)]);
        Ok(())
    })
}
