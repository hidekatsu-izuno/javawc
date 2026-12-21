//! The parsed constant pool is also the ClassReader. Keep the original
//! classfile array on its owning model so offset reads need no host calls.
use super::*;
use crate::wasm::bytecode::{Code, streams};
use W::*;

const MODEL: u32 = 2;
const INPUT: u32 = 8;
const MAPPER_FN: u32 = 9;

pub(super) fn attach<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) {
    c.push(LocalGet(1));
    let context = l.builtin_instance(Context.builtin());
    field(context, 8, 0, c);
    c.extend([
        LocalTee(4),
        RefIsNull,
        If(BlockType::Result(PAYLOAD)),
        StructNewDefault(l.builtin_instance(DefaultMapper.builtin())),
        Else,
    ]);
    field(
        l.builtin_instance(ParsedAttributeMapperOption.builtin()),
        0,
        4,
        c,
    );
    c.push(End);
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    NoMapping,
    Mapper,
    Flags,
    This,
    Super,
    Length,
    Bytes,
    Copy,
    Number(u32, bool, bool),
    Entry(bool, bool),
}

fn input<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) {
    field(id, MODEL, 0, c);
    let model = l.builtin_instance(ParsedClass.builtin());
    c.extend([
        cast(model),
        StructGet {
            struct_type_index: model,
            field_index: INPUT,
        },
    ]);
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let model = ParsedClass.builtin();
        match self {
            Self::NoMapping => c.push(RefNull(NULL_REF)),
            Self::Mapper => {
                field(id, MODEL, 0, c);
                let ty = l.builtin_instance(model);
                c.extend([
                    cast(ty),
                    StructGet {
                        struct_type_index: ty,
                        field_index: MAPPER_FN,
                    },
                ]);
            }
            Self::Flags | Self::This | Self::Super => {
                field(id, MODEL, 0, c);
                let (name, desc) = match self {
                    Self::Flags => ("flags", FLAG),
                    Self::This => ("thisClass", ENTRY),
                    _ => ("superclass", OPTIONAL),
                };
                c.push(Call(virtual_call(model, name, desc, l)?));
                if matches!(self, Self::Flags) {
                    c.push(Call(virtual_call(
                        AccessFlags.builtin(),
                        "flagsMask",
                        "()I",
                        l,
                    )?));
                }
            }
            Self::Length => {
                input(id, l, c);
                c.extend([RefCastNonNull(ARRAY_HEAP), ArrayLen]);
            }
            Self::Number(width, signed, float) => {
                let bytes = l.classes.load("[B")?;
                input(id, l, c);
                c.extend([
                    cast(bytes),
                    LocalSet(2),
                    LocalGet(1),
                    LocalGet(2),
                    cast(bytes),
                    ArrayLen,
                    I32Const(width as i32),
                    I32Sub,
                    I32GtU,
                    If(BlockType::Empty),
                ]);
                bounds(
                    StructNewDefault(l.exception(Builtin::ArrayIndexOutOfBoundsException)),
                    l,
                    c,
                );
                c.push(End);
                // Class files are at least eight bytes long. The unsigned
                // range check above also rejects negative and wrapping offsets.
                for i in 0..width {
                    if i != 0 {
                        if width == 8 {
                            c.extend([I64Const(8), I64Shl]);
                        } else {
                            c.extend([I32Const(8), I32Shl]);
                        }
                    }
                    c.extend([
                        LocalGet(2),
                        cast(bytes),
                        LocalGet(1),
                        I32Const(i as i32),
                        I32Add,
                        if signed && i == 0 {
                            ArrayGetS(bytes)
                        } else {
                            ArrayGetU(bytes)
                        },
                    ]);
                    if width == 8 {
                        c.push(I64ExtendI32U);
                    }
                    if i != 0 {
                        c.push(if width == 8 { I64Or } else { I32Or });
                    }
                }
                if float {
                    c.push(if width == 8 {
                        F64ReinterpretI64
                    } else {
                        F32ReinterpretI32
                    });
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::Entry(nullable, typed) => {
                if typed {
                    nonnull(2, l, c);
                }
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    Call(virtual_call(ParsedPool.builtin(), "readU2", "(I)I", l)?),
                    LocalSet(1),
                ]);
                if nullable {
                    c.extend([
                        LocalGet(1),
                        I32Eqz,
                        If(BlockType::Empty),
                        RefNull(NULL_REF),
                        Return,
                        End,
                    ]);
                }
                c.extend([LocalGet(0), LocalGet(1)]);
                let desc = if typed {
                    c.push(LocalGet(2));
                    "(ILjava/lang/Class;)Ljava/lang/classfile/constantpool/PoolEntry;"
                } else {
                    "(I)Ljava/lang/classfile/constantpool/PoolEntry;"
                };
                c.push(Call(virtual_call(
                    ParsedPool.builtin(),
                    "entryByIndex",
                    desc,
                    l,
                )?));
            }
            Self::Copy | Self::Bytes => {
                let copy = matches!(self, Self::Copy);
                let error = if copy { 4 } else { 3 };
                if copy {
                    nonnull(1, l, c);
                }
                exceptions::open_catch(c);
                if copy {
                    c.push(LocalGet(1));
                    input(id, l, c);
                    c.extend([
                        LocalGet(2),
                        LocalGet(3),
                        Call(virtual_call(
                            BufWriter.builtin(),
                            "writeBytes",
                            "([BII)V",
                            l,
                        )?),
                    ]);
                } else {
                    input(id, l, c);
                    c.extend([
                        LocalGet(1),
                        LocalGet(1),
                        LocalGet(2),
                        I32Add,
                        Call(static_call(
                            id,
                            Builtin::Streams(streams::Class::Arrays),
                            "copyOfRange",
                            "([BII)[B",
                            l,
                        )?),
                    ]);
                }
                c.push(Return);
                exceptions::close_catch(c);
                c.extend([
                    LocalTee(error),
                    RefTestNonNull(HeapType::Concrete(
                        l.exception(Builtin::IndexOutOfBoundsException),
                    )),
                    If(BlockType::Empty),
                ]);
                bounds(LocalGet(error), l, c);
                c.extend([End, LocalGet(error), Throw(exceptions::TAG)]);
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}

fn bounds<R: Read + Seek>(cause: W<'static>, l: &mut Linker<R>, c: &mut Code) {
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::IllegalArgumentException),
        cause,
        Call(word("Reading beyond classfile bounds", l)),
        true,
    ));
    c.push(Throw(exceptions::TAG));
}
