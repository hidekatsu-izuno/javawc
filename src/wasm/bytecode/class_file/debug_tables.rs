//! Raw Code attribute tables, independent of pseudo-instruction filtering.
use super::*;
use crate::wasm::bytecode::Code;
use W::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Line,
    Range,
    Read,
    TypeSymbol,
}

impl Op {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Line | Self::Range => STATIC,
            _ => 0,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        owner: Class,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Range => {
                c.extend((0..5).map(LocalGet));
                c.push(StructNew(
                    l.builtin_instance(ParsedCharacterRangeInfo.builtin()),
                ));
            }
            Self::Line => c.extend([
                LocalGet(0),
                LocalGet(1),
                StructNew(l.builtin_instance(ParsedLineNumberInfo.builtin())),
            ]),
            Self::TypeSymbol => c.extend([
                LocalGet(0),
                Call(virtual_call(LocalVariableInfo.builtin(), "type", UTF8, l)?),
                Call(virtual_call(Utf8Entry.builtin(), "stringValue", TEXT, l)?),
                Call(static_call(
                    id,
                    ClassDesc.builtin(),
                    "ofDescriptor",
                    "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;",
                    l,
                )?),
            ]),
            Self::Read => {
                let row = match owner {
                    Bound(Kind::CharacterRangeTable) => ParsedCharacterRangeInfo,
                    Bound(Kind::LineNumberTable) => ParsedLineNumberInfo,
                    Bound(Kind::LocalVariableTable) => ParsedLocalVariableInfo,
                    Bound(Kind::LocalVariableTypeTable) => ParsedLocalVariableTypeInfo,
                    _ => unreachable!(),
                };
                cached(id, 4, c, |c| rows(row, id, l, c))?;
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32]);
            }
        }
        Ok(vec![])
    }
}

fn rows<R: Read + Seek>(row: Class, id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    const ARRAY_LOCAL: u32 = 2;
    const INDEX: u32 = 3;
    const COUNT: u32 = 4;
    let query = |kind, c: &mut Code| {
        field(id, 1, 0, c);
        c.extend([RefAsNonNull, I32Const(kind)]);
        field(id, 3, 0, c);
        field(id, 2, 0, c);
        c.extend([I32Const(16), I32Shl, LocalGet(INDEX), I32Or]);
    };
    collections::snapshot_list(l, c, |l, c| {
        query(abi::DEBUG_COUNT, c);
        c.extend([
            Call(l.import(Import::ClassFileNumber)),
            LocalTee(COUNT),
            ArrayNewDefault(objects),
            LocalSet(ARRAY_LOCAL),
            Block(BlockType::Empty),
            Loop(BlockType::Empty),
            LocalGet(INDEX),
            LocalGet(COUNT),
            I32GeU,
            BrIf(1),
            LocalGet(ARRAY_LOCAL),
            cast(objects),
            LocalGet(INDEX),
        ]);
        let columns: &[i32] = match row {
            ParsedCharacterRangeInfo => &[
                abi::RANGE_START,
                abi::RANGE_END,
                abi::RANGE_SOURCE_START,
                abi::RANGE_SOURCE_END,
                abi::RANGE_FLAGS,
            ],
            ParsedLineNumberInfo => &[abi::DEBUG_START, abi::DEBUG_LENGTH],
            _ => &[abi::DEBUG_START, abi::DEBUG_LENGTH, abi::DEBUG_SLOT],
        };
        for &k in columns {
            query(k, c);
            c.push(Call(l.import(Import::ClassFileNumber)));
        }
        if matches!(row, ParsedLocalVariableInfo | ParsedLocalVariableTypeInfo) {
            for k in [abi::DEBUG_NAME, abi::DEBUG_DESCRIPTOR] {
                attributes::bound_pool(id, l, c)?;
                query(k, c);
                c.extend([
                    Call(l.import(Import::ClassFileNumber)),
                    Call(virtual_call(
                        ParsedPool.builtin(), "entryByIndex",
                        "(I)Ljava/lang/classfile/constantpool/PoolEntry;", l,
                    )?),
                ]);
            }
        }
        c.extend([
            StructNew(l.builtin_instance(row.builtin())),
            ArraySet(objects),
            LocalGet(INDEX),
            I32Const(1),
            I32Add,
            LocalSet(INDEX),
            Br(0),
            End,
            End,
            LocalGet(ARRAY_LOCAL),
            cast(objects),
        ]);
        Ok(())
    })
}
