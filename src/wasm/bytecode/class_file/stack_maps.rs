//! StackMapTable entries use the owning Code attribute's label cache.
use super::*;
use crate::wasm::bytecode::{Code, documents::throw, memberentry, opcodes};
use W::*;
use decoded::frames as host;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Entries,
    Frame,
    Table,
    Tag(i32),
    Object(bool),
    Symbol,
    Uninitialized,
}

impl Op {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Entries | Self::Tag(_) | Self::Symbol => 0,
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
            Self::Tag(tag) => c.push(I32Const(tag)),
            Self::Object(symbol) => {
                if symbol {
                    memberentry::class_entry(0, l, c)?;
                } else {
                    nonnull(0, l, c);
                    c.push(LocalGet(0));
                }
                c.push(StructNew(l.builtin_instance(ParsedObjectInfo.builtin())));
            }
            Self::Symbol => c.extend([
                LocalGet(0),
                Call(virtual_call(ObjectInfo.builtin(), "className", ENTRY, l)?),
                Call(virtual_call(
                    ClassEntry.builtin(),
                    "asSymbol",
                    "()Ljava/lang/constant/ClassDesc;",
                    l,
                )?),
            ]),
            Self::Uninitialized => {
                nonnull(0, l, c);
                c.extend([
                    LocalGet(0),
                    StructNew(l.builtin_instance(ParsedUninitializedInfo.builtin())),
                ]);
            }
            Self::Frame => {
                nonnull(0, l, c);
                c.extend([I32Const(255), LocalGet(0)]);
                attributes::immutable_list(id, 1, false, l, c)?;
                attributes::immutable_list(id, 2, false, l, c)?;
                c.push(StructNew(l.builtin_instance(ParsedFrame.builtin())));
            }
            Self::Table => {
                nonnull(0, l, c);
                c.push(Call(word("StackMapTable", l)));
                c.extend(unbound_utf8(l));
                c.extend([
                    RefNull(HeapType::EXTERN),
                    I32Const(0),
                    I32Const(0),
                ]);
                attributes::immutable_list(id, 0, false, l, c)?;
                c.extend([
                    RefNull(NULL_REF),
                    StructNew(l.builtin_instance(Bound(Kind::StackMapTable).builtin())),
                ]);
            }
            Self::Entries => {
                cached(id, 4, c, |c| entries(id, l, c))?;
                use ValType::I32;
                return Ok(vec![
                    PAYLOAD, PAYLOAD, I32, I32, PAYLOAD, PAYLOAD, I32, PAYLOAD, I32, I32, I32,
                    PAYLOAD, PAYLOAD, I32, I32,
                ]);
            }
        }
        Ok(vec![])
    }
}

const FRAMES: u32 = 2;
const FRAME: u32 = 3;
const COUNT: u32 = 4;
// Local 5 is the shared label array used by code::label.
const OWNER: u32 = 6;
const PC: u32 = 7;
const ITEMS: u32 = 8;
const ITEM: u32 = 9;
const SIZE: u32 = 10;
const TAG: u32 = 11;
const SIMPLE: u32 = 12;
const PREVIOUS: u32 = 13;
const FORMAT: u32 = 14;
const POOL_INDEX: u32 = 15;

fn query(id: u32, category: i32, c: &mut Code) {
    field(id, 1, 0, c);
    c.extend([RefAsNonNull, I32Const(category)]);
    field(id, 3, 0, c);
    c.push(LocalGet(FRAME));
    if matches!(category, host::LOCAL_TYPE | host::STACK_TYPE | host::LOCAL_INDEX | host::STACK_INDEX) {
        c.extend([I32Const(16), I32Shl, LocalGet(ITEM), I32Or]);
    }
}
fn number<R: Read + Seek>(id: u32, category: i32, l: &mut Linker<R>, c: &mut Code) {
    query(id, category, c);
    c.push(Call(l.import(Import::ClassFileNumber)));
}

fn entries<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let arr = l.classes.load("[Ljava/lang/Object;")?;
    number(id, host::COUNT, l, c);
    c.extend([LocalTee(COUNT), I32Const(0), I32LtS, If(BlockType::Empty)]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(End);
    field(id, 5, 0, c);
    c.push(LocalSet(OWNER));
    code::labels(OWNER, arr, l, c)?;
    let simple = Builtin::Opcodes(opcodes::Class::SimpleVerification);
    let values = l
        .classes
        .load("[Ljava/lang/classfile/attribute/StackMapFrameInfo$SimpleVerificationTypeInfo;")?;
    c.extend([
        Call(static_call(
            id,
            simple,
            "values",
            "()[Ljava/lang/classfile/attribute/StackMapFrameInfo$SimpleVerificationTypeInfo;",
            l,
        )?),
        LocalSet(SIMPLE),
    ]);
    collections::snapshot_list(l, c, |l, c| {
        c.extend([LocalGet(COUNT), ArrayNewDefault(arr), LocalSet(FRAMES)]);
        code::start(FRAME, COUNT, c);
        c.extend([LocalGet(FRAMES), cast(arr), LocalGet(FRAME)]);
        number(id, host::FRAME_TYPE, l, c);
        c.push(LocalTee(FORMAT));
        number(id, host::TARGET, l, c);
        c.push(LocalSet(PC));
        code::label(arr, PC, l, c)?;
        // same_frame and same_locals_1_stack_item_frame retain the last locals.
        c.extend([
            LocalGet(PREVIOUS),
            RefIsNull,
            LocalGet(FORMAT),
            I32Const(247),
            I32GtU,
            LocalGet(FORMAT),
            I32Const(251),
            I32Ne,
            I32And,
            I32Or,
            If(BlockType::Empty),
        ]);
        items(id, arr, values, true, l, c)?;
        c.extend([LocalSet(PREVIOUS), End, LocalGet(PREVIOUS)]);
        items(id, arr, values, false, l, c)?;
        c.extend([
            StructNew(l.builtin_instance(ParsedFrame.builtin())),
            ArraySet(arr),
        ]);
        code::end(FRAME, c);
        c.extend([LocalGet(FRAMES), cast(arr)]);
        Ok(())
    })
}

fn items<R: Read + Seek>(
    id: u32,
    arr: u32,
    values: u32,
    locals: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let (size, kind) = if locals {
        (host::LOCALS, host::LOCAL_TYPE)
    } else {
        (host::STACK, host::STACK_TYPE)
    };
    collections::snapshot_list(l, c, |l, c| {
        number(id, size, l, c);
        c.extend([LocalTee(SIZE), ArrayNewDefault(arr), LocalSet(ITEMS)]);
        code::start(ITEM, SIZE, c);
        c.extend([LocalGet(ITEMS), cast(arr), LocalGet(ITEM)]);
        number(id, kind, l, c);
        c.extend([
            LocalTee(TAG),
            I32Const(7),
            I32LtU,
            If(BlockType::Result(PAYLOAD)),
            LocalGet(SIMPLE),
            cast(values),
            LocalGet(TAG),
            ArrayGet(values),
            Else,
            LocalGet(TAG),
            I32Const(7),
            I32Eq,
            If(BlockType::Result(PAYLOAD)),
        ]);
        number(id, if locals { host::LOCAL_INDEX } else { host::STACK_INDEX }, l, c);
        c.extend([LocalTee(POOL_INDEX), If(BlockType::Result(PAYLOAD))]);
        attributes::bound_pool(id, l, c)?;
        c.extend([
            LocalGet(POOL_INDEX),
            Call(virtual_call(
                ParsedPool.builtin(),
                "entryByIndex",
                "(I)Ljava/lang/classfile/constantpool/PoolEntry;",
                l,
            )?),
            Else,
        ]);
        // Descriptor-derived parameters are temporary, even when the same
        // class occurs elsewhere in this classfile's constant pool.
        query(id, kind, c);
        chars(l, c)?;
        c.extend([
            Call(l.import(Import::ClassFileText)),
            RefAsNonNull,
            StructNew(l.runtime_string()),
        ]);
        c.extend(unbound_utf8(l));
        c.extend(unbound_class(l));
        c.push(End);
        c.extend([
            StructNew(l.builtin_instance(ParsedObjectInfo.builtin())),
            Else,
            LocalGet(TAG),
            I32Const(8),
            I32ShrU,
            LocalSet(PC),
        ]);
        code::label(arr, PC, l, c)?;
        c.extend([
            StructNew(l.builtin_instance(ParsedUninitializedInfo.builtin())),
            End,
            End,
            ArraySet(arr),
        ]);
        code::end(ITEM, c);
        c.extend([LocalGet(ITEMS), cast(arr)]);
        Ok(())
    })
}
