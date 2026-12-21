//! Indexed constant pool for parsed classes. Create the entries before
//! wiring references so forward references and cyclic condy graphs work.
use super::*;
use crate::wasm::bytecode::{Code, documents::throw, memberentry::Class as M};
use W::*;

const ERROR: Builtin = Builtin::MemberEntry(M::ConstantPoolException);
const POOL: u32 = 2;
const ENTRIES: u32 = 3;
const METHODS: u32 = 4;
const SIZE: u32 = 5;
const COUNT: u32 = 6;
const INDEX: u32 = 7;
const TAG: u32 = 8;
const ARGS: u32 = 9;
const ARG: u32 = 10;
const NARGS: u32 = 11;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Size(u32),
    Entry(u32, bool),
    Count,
    Methods,
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let arr = l.classes.load("[Ljava/lang/Object;")?;
        match self {
            Self::Size(slot) => {
                field(id, slot, 0, c);
                c.extend([cast(arr), ArrayLen]);
            }
            Self::Entry(slot, typed) => {
                let tmp = if typed { 3 } else { 2 };
                c.push(LocalGet(1));
                field(id, slot, 0, c);
                c.extend([cast(arr), ArrayLen, I32GeU, If(BlockType::Empty)]);
                throw(ERROR, l, c);
                c.push(End);
                field(id, slot, 0, c);
                c.extend([
                    cast(arr),
                    LocalGet(1),
                    ArrayGet(arr),
                    LocalTee(tmp),
                    RefIsNull,
                    If(BlockType::Empty),
                ]);
                throw(ERROR, l, c);
                c.push(End);
                if typed {
                    nonnull(2, l, c);
                    c.extend([
                        LocalGet(2),
                        LocalGet(3),
                        Call(virtual_call(
                            Builtin::Class,
                            "isInstance",
                            "(Ljava/lang/Object;)Z",
                            l,
                        )?),
                        I32Eqz,
                        If(BlockType::Empty),
                    ]);
                    throw(ERROR, l, c);
                    c.push(End);
                }
                c.push(LocalGet(tmp));
                return Ok(vec![PAYLOAD]);
            }
            Self::Count => {
                field(id, 1, 0, c);
                c.extend([
                    RefAsNonNull,
                    I32Const(abi::BOOTSTRAP_RECORD),
                    I32Const(abi::COUNT),
                    I32Const(0),
                    Call(l.import(Import::ClassFileNumber)),
                ]);
            }
            Self::Methods => {
                cached(id, 4, c, |c| {
                    collections::snapshot_list(l, c, |l, c| {
                        field(id, 5, 0, c);
                        let ty = l.builtin_instance(ParsedPool.builtin());
                        c.extend([
                            Call(virtual_call(
                                ParsedClass.builtin(),
                                "constantPool",
                                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                                l,
                            )?),
                            cast(ty),
                            StructGet {
                                struct_type_index: ty,
                                field_index: 1,
                            },
                            LocalTee(2),
                            cast(arr),
                            ArrayLen,
                            LocalTee(3),
                            ArrayNewDefault(arr),
                            LocalSet(4),
                        ]);
                        // ClassReader has distinct wrappers for the attribute and pool,
                        // sharing each method handle and immutable argument list.
                        let row =
                            l.builtin_instance(Builtin::MemberEntry(M::ParsedBootstrapMethodEntry));
                        code::start(5, 3, c);
                        c.extend([
                            LocalGet(2),
                            cast(arr),
                            LocalGet(5),
                            ArrayGet(arr),
                            LocalSet(6),
                            LocalGet(4),
                            cast(arr),
                            LocalGet(5),
                        ]);
                        for slot in 0..4 {
                            field(row, slot, 6, c);
                        }
                        c.extend([StructNew(row), ArraySet(arr)]);
                        code::end(5, c);
                        c.extend([LocalGet(4), cast(arr)]);
                        Ok(())
                    })
                })?;
                return Ok(vec![
                    PAYLOAD,
                    PAYLOAD,
                    ValType::I32,
                    PAYLOAD,
                    ValType::I32,
                    PAYLOAD,
                ]);
            }
        }
        Ok(vec![])
    }
}

fn query(id: u32, category: i32, property: i32, c: &mut Code) {
    field(id, 0, 0, c);
    c.extend([RefAsNonNull, I32Const(category), I32Const(property)]);
}
fn read<R: Read + Seek>(id: u32, category: i32, property: i32, l: &mut Linker<R>, c: &mut Code) {
    query(id, category, property, c);
    c.extend([LocalGet(INDEX), Call(l.import(Import::ClassFileNumber))]);
}
fn operand<R: Read + Seek>(id: u32, property: i32, l: &mut Linker<R>, c: &mut Code) {
    read(id, abi::POOL_RECORD, property, l, c);
}

pub(super) fn materialize<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let arr = l.classes.load("[Ljava/lang/Object;")?;
    cached(id, POOL_CACHE, c, |c| {
        for (category, size, array) in [
            (abi::POOL_RECORD, SIZE, ENTRIES),
            (abi::BOOTSTRAP_RECORD, COUNT, METHODS),
        ] {
            read(id, category, abi::COUNT, l, c);
            c.extend([LocalTee(size), ArrayNewDefault(arr), LocalTee(array)]);
        }
        c.extend([
            LocalGet(0),
            StructNew(l.builtin_instance(ParsedPool.builtin())),
            LocalSet(POOL),
        ]);
        code::start(INDEX, SIZE, c);
        operand(id, 0, l, c);
        c.push(LocalSet(TAG));
        for &(tag, kind) in TYPES {
            c.extend([
                LocalGet(TAG),
                I32Const(tag),
                I32Eq,
                If(BlockType::Empty),
                LocalGet(ENTRIES),
                cast(arr),
                LocalGet(INDEX),
            ]);
            match tag {
                1 => {
                    query(id, abi::POOL_RECORD, 0, c);
                    c.push(LocalGet(INDEX));
                    chars(l, c)?;
                    c.extend([
                        Call(l.import(Import::ClassFileText)),
                        RefAsNonNull,
                        StructNew(l.runtime_string()),
                    ]);
                }
                3 | 4 => {
                    operand(id, 1, l, c);
                    if tag == 4 {
                        c.push(F32ReinterpretI32);
                    }
                }
                5 | 6 => {
                    operand(id, 1, l, c);
                    c.push(I64ExtendI32U);
                    operand(id, 2, l, c);
                    c.extend([I64ExtendI32U, I64Const(32), I64Shl, I64Or]);
                    if tag == 6 {
                        c.push(F64ReinterpretI64);
                    }
                }
                15 => {
                    operand(id, 1, l, c);
                    c.push(RefNull(NULL_REF));
                }
                9..=12 | 17 | 18 => c.extend([RefNull(NULL_REF), RefNull(NULL_REF)]),
                _ => c.push(RefNull(NULL_REF)),
            }
            c.push(LocalGet(POOL));
            if matches!(tag, 17 | 18) {
                operand(id, 1, l, c);
            }
            c.extend([
                LocalGet(INDEX),
                StructNew(l.builtin_instance(Builtin::MemberEntry(kind))),
                ArraySet(arr),
                End,
            ]);
        }
        code::end(INDEX, c);

        let entry = virtual_call(
            ParsedPool.builtin(),
            "entryByIndex",
            "(I)Ljava/lang/classfile/constantpool/PoolEntry;",
            l,
        )?;
        let bootstrap = virtual_call(
            ParsedPool.builtin(),
            "bootstrapMethodEntry",
            "(I)Ljava/lang/classfile/BootstrapMethodEntry;",
            l,
        )?;
        code::start(INDEX, COUNT, c);
        c.extend([
            LocalGet(METHODS),
            cast(arr),
            LocalGet(INDEX),
            LocalGet(POOL),
        ]);
        read(id, abi::BOOTSTRAP_RECORD, 0, l, c);
        c.push(Call(entry));
        collections::snapshot_list(l, c, |l, c| {
            read(id, abi::BOOTSTRAP_RECORD, 1, l, c);
            c.extend([LocalTee(NARGS), ArrayNewDefault(arr), LocalSet(ARGS)]);
            code::start(ARG, NARGS, c);
            c.extend([LocalGet(ARGS), cast(arr), LocalGet(ARG), LocalGet(POOL)]);
            query(id, abi::BOOTSTRAP_RECORD, 4, c);
            c.extend([
                LocalGet(ARG),
                I32Add,
                LocalGet(INDEX),
                Call(l.import(Import::ClassFileNumber)),
                Call(entry),
                ArraySet(arr),
            ]);
            code::end(ARG, c);
            c.extend([LocalGet(ARGS), cast(arr)]);
            Ok(())
        })?;
        c.extend([
            LocalGet(POOL),
            LocalGet(INDEX),
            StructNew(l.builtin_instance(Builtin::MemberEntry(M::ParsedBootstrapMethodEntry))),
            ArraySet(arr),
        ]);
        code::end(INDEX, c);

        code::start(INDEX, SIZE, c);
        operand(id, 0, l, c);
        c.push(LocalSet(TAG));
        for &(tag, kind) in TYPES {
            // (object field, classfile operand, bootstrap index)
            let links: &[(u32, i32, bool)] = match tag {
                9..=12 => &[(0, 1, false), (1, 2, false)],
                15 => &[(1, 2, false)],
                17 | 18 => &[(0, 2, false), (1, 1, true)],
                7 | 8 | 16 | 19 | 20 => &[(0, 1, false)],
                _ => continue,
            };
            let ty = l.builtin_instance(Builtin::MemberEntry(kind));
            c.extend([LocalGet(TAG), I32Const(tag), I32Eq, If(BlockType::Empty)]);
            for &(slot, p, bsm) in links {
                c.extend([
                    LocalGet(ENTRIES),
                    cast(arr),
                    LocalGet(INDEX),
                    ArrayGet(arr),
                    cast(ty),
                    LocalGet(POOL),
                ]);
                operand(id, p, l, c);
                c.extend([
                    Call(if bsm { bootstrap } else { entry }),
                    StructSet {
                        struct_type_index: ty,
                        field_index: slot,
                    },
                ]);
            }
            c.push(End);
        }
        code::end(INDEX, c);
        c.push(LocalGet(POOL));
        Ok(())
    })?;
    use ValType::I32;
    Ok(vec![
        PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I32, I32, I32, I32, PAYLOAD, I32, I32,
    ])
}

pub(super) const TYPES: &[(i32, M)] = &[
    (1, M::PoolUtf8Entry),
    (3, M::PoolIntegerEntry),
    (4, M::PoolFloatEntry),
    (5, M::PoolLongEntry),
    (6, M::PoolDoubleEntry),
    (7, M::PoolClassEntry),
    (8, M::PoolStringEntry),
    (9, M::ParsedFieldRefEntry),
    (10, M::ParsedMethodRefEntry),
    (11, M::ParsedInterfaceMethodRefEntry),
    (12, M::ParsedNameAndTypeEntry),
    (15, M::ParsedMethodHandleEntry),
    (16, M::ParsedMethodTypeEntry),
    (17, M::ParsedConstantDynamicEntry),
    (18, M::ParsedInvokeDynamicEntry),
    (19, M::ParsedModuleEntry),
    (20, M::ParsedPackageEntry),
];
