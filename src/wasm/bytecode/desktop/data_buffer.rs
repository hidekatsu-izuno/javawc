//! Sample banks. Wrap caller arrays by reference and copy the
//! outer bank and offset arrays so changes to samples remain visible.
use super::*;
use crate::wasm::bytecode::{
    crypto::clone_array,
    documents::{cast, field, nonnull, throw},
};
const INT: ValType = ValType::I32;
const BASE: Builtin = Builtin::Desktop(DataBuffer);
pub(super) const FIELDS: &[ValType] = &[INT, INT, INT, PAYLOAD, PAYLOAD, INT];
const TYPE: u32 = 0;
pub(super) const SIZE: u32 = 1;
const BANKS: u32 = 2;
const OFFSETS: u32 = 3;
pub(super) const DATA: u32 = 4;
const OFFSET: u32 = 5;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Allocate(bool),
    Wrap(bool, bool),
    Get(u32),
    Base(u32, bool),
    Copy(bool),
    Bank(bool),
    Element(bool, bool, ValType),
    Abstract,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (DataBuffer,"<init>","(II)V")=>Self::Base(2,false),
        (DataBuffer,"<init>","(III)V")=>Self::Base(3,false),
        (DataBuffer,"<init>","(IIII)V")=>Self::Base(4,false),
        (DataBuffer,"<init>","(III[I)V")=>Self::Base(4,true),
        (DataBuffer,"getDataType","()I")=>Self::Get(TYPE),
        (DataBuffer,"getSize","()I")=>Self::Get(SIZE),
        (DataBuffer,"getNumBanks","()I")=>Self::Get(BANKS),
        (DataBuffer,"getOffset","()I")=>Self::Get(OFFSET),
        (DataBuffer,"getOffsets","()[I")=>Self::Copy(false),
        (DataBuffer,"getElem","(II)I")=>Self::Abstract,
        (DataBuffer,"setElem","(III)V")=>Self::Abstract,
        (DataBufferByte,"<init>","([BI)V")=>Self::Wrap(false,false),
        (DataBufferByte,"<init>","([BII)V")=>Self::Wrap(false,true),
        (DataBufferByte,"<init>","([[BI)V")=>Self::Wrap(true,false),
        (DataBufferByte,"<init>","([[BI[I)V")=>Self::Wrap(true,true),
        (DataBufferByte,"getData","()[B")=>Self::Bank(false),
        (DataBufferByte,"getData","(I)[B")=>Self::Bank(true),
        (DataBufferByte,"getBankData","()[[B")=>Self::Copy(true),
        (DataBufferUShort,"<init>","([SI)V")=>Self::Wrap(false,false),
        (DataBufferUShort,"<init>","([SII)V")=>Self::Wrap(false,true),
        (DataBufferUShort,"<init>","([[SI)V")=>Self::Wrap(true,false),
        (DataBufferUShort,"<init>","([[SI[I)V")=>Self::Wrap(true,true),
        (DataBufferUShort,"getData","()[S")=>Self::Bank(false),
        (DataBufferUShort,"getData","(I)[S")=>Self::Bank(true),
        (DataBufferUShort,"getBankData","()[[S")=>Self::Copy(true),
        (DataBufferShort,"<init>","([SI)V")=>Self::Wrap(false,false),
        (DataBufferShort,"<init>","([SII)V")=>Self::Wrap(false,true),
        (DataBufferShort,"<init>","([[SI)V")=>Self::Wrap(true,false),
        (DataBufferShort,"<init>","([[SI[I)V")=>Self::Wrap(true,true),
        (DataBufferShort,"getData","()[S")=>Self::Bank(false),
        (DataBufferShort,"getData","(I)[S")=>Self::Bank(true),
        (DataBufferShort,"getBankData","()[[S")=>Self::Copy(true),
        (DataBufferInt,"<init>","([II)V")=>Self::Wrap(false,false),
        (DataBufferInt,"<init>","([III)V")=>Self::Wrap(false,true),
        (DataBufferInt,"<init>","([[II)V")=>Self::Wrap(true,false),
        (DataBufferInt,"<init>","([[II[I)V")=>Self::Wrap(true,true),
        (DataBufferInt,"getData","()[I")=>Self::Bank(false),
        (DataBufferInt,"getData","(I)[I")=>Self::Bank(true),
        (DataBufferInt,"getBankData","()[[I")=>Self::Copy(true),
        (DataBufferFloat,"<init>","([FI)V")=>Self::Wrap(false,false),
        (DataBufferFloat,"<init>","([FII)V")=>Self::Wrap(false,true),
        (DataBufferFloat,"<init>","([[FI)V")=>Self::Wrap(true,false),
        (DataBufferFloat,"<init>","([[FI[I)V")=>Self::Wrap(true,true),
        (DataBufferFloat,"getData","()[F")=>Self::Bank(false),
        (DataBufferFloat,"getData","(I)[F")=>Self::Bank(true),
        (DataBufferFloat,"getBankData","()[[F")=>Self::Copy(true),
        (DataBufferDouble,"<init>","([DI)V")=>Self::Wrap(false,false),
        (DataBufferDouble,"<init>","([DII)V")=>Self::Wrap(false,true),
        (DataBufferDouble,"<init>","([[DI)V")=>Self::Wrap(true,false),
        (DataBufferDouble,"<init>","([[DI[I)V")=>Self::Wrap(true,true),
        (DataBufferDouble,"getData","()[D")=>Self::Bank(false),
        (DataBufferDouble,"getData","(I)[D")=>Self::Bank(true),
        (DataBufferDouble,"getBankData","()[[D")=>Self::Copy(true),
        (DataBufferByte | DataBufferUShort | DataBufferShort | DataBufferInt | DataBufferFloat | DataBufferDouble,"<init>","(I)V")=>Self::Allocate(false),
        (DataBufferByte | DataBufferUShort | DataBufferShort | DataBufferInt | DataBufferFloat | DataBufferDouble,"<init>","(II)V")=>Self::Allocate(true),
        (DataBuffer | DataBufferByte | DataBufferUShort | DataBufferShort | DataBufferInt | DataBufferFloat | DataBufferDouble,"getElem","(I)I")=>Self::Element(false,false,INT),
        (DataBuffer | DataBufferByte | DataBufferUShort | DataBufferShort | DataBufferInt | DataBufferFloat | DataBufferDouble,"setElem","(II)V")=>Self::Element(true,false,INT),
        (DataBufferByte | DataBufferUShort | DataBufferShort | DataBufferInt | DataBufferFloat | DataBufferDouble,"getElem","(II)I")=>Self::Element(false,true,INT),
        (DataBufferByte | DataBufferUShort | DataBufferShort | DataBufferInt | DataBufferFloat | DataBufferDouble,"setElem","(III)V")=>Self::Element(true,true,INT),
        (DataBuffer | DataBufferFloat | DataBufferDouble,"getElemFloat","(I)F")=>Self::Element(false,false,ValType::F32),
        (DataBuffer | DataBufferFloat | DataBufferDouble,"setElemFloat","(IF)V")=>Self::Element(true,false,ValType::F32),
        (DataBuffer | DataBufferFloat | DataBufferDouble,"getElemFloat","(II)F")=>Self::Element(false,true,ValType::F32),
        (DataBuffer | DataBufferFloat | DataBufferDouble,"setElemFloat","(IIF)V")=>Self::Element(true,true,ValType::F32),
        (DataBuffer | DataBufferFloat | DataBufferDouble,"getElemDouble","(I)D")=>Self::Element(false,false,ValType::F64),
        (DataBuffer | DataBufferFloat | DataBufferDouble,"setElemDouble","(ID)V")=>Self::Element(true,false,ValType::F64),
        (DataBuffer | DataBufferFloat | DataBufferDouble,"getElemDouble","(II)D")=>Self::Element(false,true,ValType::F64),
        (DataBuffer | DataBufferFloat | DataBufferDouble,"setElemDouble","(IID)V")=>Self::Element(true,true,ValType::F64),
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Base(..)) {
            PROTECTED
        } else if matches!(self, Self::Abstract) {
            PUBLIC | ABSTRACT
        } else {
            PUBLIC
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        owner: Class,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let (kind, desc, storage) = match owner {
            DataBufferByte => (0, "[B", INT),
            DataBufferUShort => (1, "[S", INT),
            DataBufferShort => (2, "[S", INT),
            DataBufferInt | DataBuffer => (3, "[I", INT),
            DataBufferFloat => (4, "[F", ValType::F32),
            DataBufferDouble => (5, "[D", ValType::F64),
            _ => unreachable!(),
        };
        let ints = l.classes.load("[I")?;
        let row = l.classes.load(desc)?;
        let table = l.classes.load(&format!("[{desc}"))?;
        let packed = matches!(owner, DataBufferByte | DataBufferUShort);
        if packed && matches!(self, Self::Copy(true) | Self::Bank(_)) {
            field(class, DATA, 0, c);
            c.extend([
                W::RefTestNonNull(HeapType::Concrete(
                    l.builtin_instance(Builtin::Desktop(Raster)),
                )),
                W::If(BlockType::Empty),
            ]);
            throw(Builtin::UnsupportedOperationException, l, c);
            c.push(W::End);
        }
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Get(slot) => field(class, slot, 0, c),
            Self::Base(args, per_bank) => {
                // Protected constructors leave storage to the application's subclass.
                let offsets = args + 1;
                let count = || {
                    if args >= 3 {
                        W::LocalGet(3)
                    } else {
                        W::I32Const(1)
                    }
                };
                if per_bank {
                    nonnull(4, l, c);
                    c.extend([W::LocalGet(4), cast(ints), W::ArrayLen, count(), W::I32Ne]);
                    fail(Builtin::ArrayIndexOutOfBoundsException, l, c);
                    c.extend([count(), W::I32Eqz]);
                    fail(Builtin::ArrayIndexOutOfBoundsException, l, c);
                    clone_array(ints, 4, offsets, offsets + 1, false, c);
                } else {
                    c.extend([count(), W::I32Const(0), W::I32LtS]);
                    fail(Builtin::NegativeArraySizeException, l, c);
                    c.extend([
                        if args == 4 {
                            W::LocalGet(4)
                        } else {
                            W::I32Const(0)
                        },
                        count(),
                        W::ArrayNew(ints),
                        W::LocalSet(offsets),
                    ]);
                }
                for (field_index, value) in [
                    (TYPE, W::LocalGet(1)),
                    (SIZE, W::LocalGet(2)),
                    (BANKS, count()),
                    (OFFSETS, W::LocalGet(offsets)),
                ] {
                    c.extend([
                        W::LocalGet(0),
                        cast(class),
                        value,
                        W::StructSet {
                            struct_type_index: class,
                            field_index,
                        },
                    ]);
                }
                c.extend([W::LocalGet(0), cast(class)]);
                if per_bank {
                    c.extend([
                        W::LocalGet(offsets),
                        cast(ints),
                        W::I32Const(0),
                        W::ArrayGet(ints),
                    ]);
                } else {
                    c.push(if args == 4 {
                        W::LocalGet(4)
                    } else {
                        W::I32Const(0)
                    });
                }
                c.push(W::StructSet {
                    struct_type_index: class,
                    field_index: OFFSET,
                });
                return Ok(vec![PAYLOAD, INT]);
            }
            Self::Copy(banks) => {
                field(class, if banks { DATA } else { OFFSETS }, 0, c);
                c.push(W::LocalSet(1));
                clone_array(if banks { table } else { ints }, 1, 2, 3, false, c);
                c.push(W::LocalGet(2));
                return Ok(vec![PAYLOAD, PAYLOAD, INT]);
            }
            Self::Allocate(many) | Self::Wrap(many, _) => {
                let wrap = matches!(self, Self::Wrap(..));
                let has_offset = matches!(self, Self::Wrap(_, true));
                let size = if wrap { 2 } else { 1 };
                let count = if wrap {
                    3 + u32::from(has_offset)
                } else {
                    2 + u32::from(many)
                };
                let offsets = count + 1;
                let banks = count + 2;
                let index = count + 3;
                if wrap {
                    nonnull(1, l, c);
                    if many {
                        c.extend([W::LocalGet(1), cast(table), W::ArrayLen]);
                    } else {
                        c.push(W::I32Const(1));
                    }
                } else {
                    c.push(if many { W::LocalGet(2) } else { W::I32Const(1) });
                }
                c.push(W::LocalSet(count));
                if !wrap {
                    for slot in [count, size] {
                        c.extend([W::LocalGet(slot), W::I32Const(0), W::I32LtS]);
                        fail(Builtin::NegativeArraySizeException, l, c);
                    }
                }
                c.extend([W::LocalGet(count), W::I32Eqz]);
                fail(Builtin::ArrayIndexOutOfBoundsException, l, c);
                if many && has_offset {
                    nonnull(3, l, c);
                    c.extend([
                        W::LocalGet(3),
                        cast(ints),
                        W::ArrayLen,
                        W::LocalGet(count),
                        W::I32Ne,
                    ]);
                    fail(Builtin::ArrayIndexOutOfBoundsException, l, c);
                    clone_array(ints, 3, offsets, index, false, c);
                } else {
                    c.extend([
                        if has_offset {
                            W::LocalGet(3)
                        } else {
                            W::I32Const(0)
                        },
                        W::LocalGet(count),
                        W::ArrayNew(ints),
                        W::LocalSet(offsets),
                    ]);
                }
                if wrap && many {
                    clone_array(table, 1, banks, index, false, c);
                } else if wrap {
                    c.extend([
                        W::LocalGet(1),
                        cast(row),
                        W::ArrayNewFixed {
                            array_type_index: table,
                            array_size: 1,
                        },
                        W::LocalSet(banks),
                    ]);
                } else {
                    c.extend([
                        W::LocalGet(count),
                        W::ArrayNewDefault(table),
                        W::LocalSet(banks),
                        W::Loop(BlockType::Empty),
                        W::LocalGet(banks),
                        cast(table),
                        W::LocalGet(index),
                        W::LocalGet(size),
                        W::ArrayNewDefault(row),
                        W::ArraySet(table),
                        W::LocalGet(index),
                        W::I32Const(1),
                        W::I32Add,
                        W::LocalTee(index),
                        W::LocalGet(count),
                        W::I32LtU,
                        W::BrIf(0),
                        W::End,
                    ]);
                }
                if kind == 1 && wrap && (many || has_offset) {
                    c.extend([
                        W::I32Const(0),
                        W::LocalSet(index),
                        W::Loop(BlockType::Empty),
                        W::LocalGet(banks),
                        cast(table),
                        W::LocalGet(index),
                        W::ArrayGet(table),
                        W::LocalSet(1),
                    ]);
                    nonnull(1, l, c);
                    c.extend([
                        W::LocalGet(1),
                        cast(row),
                        W::ArrayLen,
                        W::LocalGet(size),
                        W::LocalGet(offsets),
                        cast(ints),
                        W::LocalGet(index),
                        W::ArrayGet(ints),
                        W::I32Add,
                        W::I32LtS,
                    ]);
                    fail(Builtin::IllegalArgumentException, l, c);
                    c.extend([
                        W::LocalGet(index),
                        W::I32Const(1),
                        W::I32Add,
                        W::LocalTee(index),
                        W::LocalGet(count),
                        W::I32LtU,
                        W::BrIf(0),
                        W::End,
                    ]);
                }
                for (field_index, value) in [
                    (TYPE, W::I32Const(kind)),
                    (SIZE, W::LocalGet(size)),
                    (BANKS, W::LocalGet(count)),
                    (OFFSETS, W::LocalGet(offsets)),
                    (DATA, W::LocalGet(banks)),
                ] {
                    c.extend([
                        W::LocalGet(0),
                        cast(class),
                        value,
                        W::StructSet {
                            struct_type_index: class,
                            field_index,
                        },
                    ]);
                }
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(offsets),
                    cast(ints),
                    W::I32Const(0),
                    W::ArrayGet(ints),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: OFFSET,
                    },
                ]);
                return Ok(vec![INT, PAYLOAD, PAYLOAD, INT]);
            }
            Self::Bank(many) | Self::Element(_, many, _) => {
                let bank = || if many { W::LocalGet(1) } else { W::I32Const(0) };
                let index = if many { 2 } else { 1 };
                // The abstract base implements float/double access via the integer methods.
                if owner == DataBuffer {
                    let Self::Element(write, _, ty) = self else {
                        unreachable!()
                    };
                    c.extend([W::LocalGet(0), bank(), W::LocalGet(index)]);
                    if write {
                        c.push(W::LocalGet(index + 1));
                        convert(ty, INT, c);
                    }
                    let (name, descriptor) = if write {
                        ("setElem", "(III)V")
                    } else {
                        ("getElem", "(II)I")
                    };
                    c.push(W::Call(virtual_call(BASE, name, descriptor, l)?));
                    if !write {
                        convert(INT, ty, c);
                    }
                    return Ok(vec![]);
                }
                c.push(bank());
                field(class, BANKS, 0, c);
                c.push(W::I32GeU);
                fail(Builtin::ArrayIndexOutOfBoundsException, l, c);
                if packed && let Self::Element(write, _, _) = self {
                    image::raster::buffer::element(class, owner, index, write, l, c)?;
                }
                field(class, DATA, 0, c);
                c.extend([cast(table), bank(), W::ArrayGet(table)]);
                if let Self::Element(write, _, ty) = self {
                    let data = index + 1 + u32::from(write);
                    let pos = data + 1;
                    c.push(W::LocalSet(data));
                    nonnull(data, l, c);
                    field(class, OFFSETS, 0, c);
                    c.extend([
                        cast(ints),
                        bank(),
                        W::ArrayGet(ints),
                        W::LocalGet(index),
                        W::I32Add,
                        W::LocalTee(pos),
                        W::LocalGet(data),
                        cast(row),
                        W::ArrayLen,
                        W::I32GeU,
                    ]);
                    fail(Builtin::ArrayIndexOutOfBoundsException, l, c);
                    c.extend([W::LocalGet(data), cast(row), W::LocalGet(pos)]);
                    if write {
                        c.push(W::LocalGet(index + 1));
                        convert(ty, storage, c);
                        c.push(W::ArraySet(row));
                    } else {
                        c.push(match kind {
                            0 | 1 => W::ArrayGetU(row),
                            2 => W::ArrayGetS(row),
                            _ => W::ArrayGet(row),
                        });
                        convert(storage, ty, c);
                    }
                    let mut locals = vec![PAYLOAD, INT];
                    if packed {
                        locals.extend([INT; 5]);
                    }
                    return Ok(locals);
                }
            }
        }
        Ok(vec![])
    }
}

fn fail<R: Read + Seek>(error: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    throw(error, l, c);
    c.push(W::End);
}

fn convert(from: ValType, to: ValType, c: &mut Vec<W<'static>>) {
    use ValType::*;
    c.push(match (from, to) {
        (I32, F32) => W::F32ConvertI32S,
        (I32, F64) => W::F64ConvertI32S,
        (F32, I32) => W::I32TruncSatF32S,
        (F64, I32) => W::I32TruncSatF64S,
        (F32, F64) => W::F64PromoteF32,
        (F64, F32) => W::F32DemoteF64,
        _ => return,
    });
}
