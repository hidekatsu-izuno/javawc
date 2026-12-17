//! Additional wrapper methods that operate directly on primitive representations.
use super::*;
use crate::wasm::bytecode::class_file::constants;
use Primitive::{Boolean, Byte, Double, Float, Int, Long, Short};
type Class = Primitive;
use sequence_parse::{INT, LONG};
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Logic(u8),
    Reverse,
    FromDouble,
    Half(bool),
    Hex(bool),
    Permute(bool, bool),
    Unsigned(bool),
    Describe,
}
impl Method {
    pub(in crate::wasm::bytecode) fn signatures(
        p: Primitive,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(p)
    }
    runtime_methods! {
     [pub(in crate::wasm::bytecode) fn] class,name,descriptor=>Self;
     (Boolean,"logicalAnd","(ZZ)Z")=>Self::Logic(0),
     (Boolean,"logicalOr","(ZZ)Z")=>Self::Logic(1),
     (Boolean,"logicalXor","(ZZ)Z")=>Self::Logic(2),
     (Byte|Short|Boolean,"describeConstable","()Ljava/util/Optional;")=>Self::Describe,
     (Short,"reverseBytes","(S)S")=>Self::Reverse,
     (Float,"<init>","(D)V")=>Self::FromDouble,
     (Float,"float16ToFloat","(S)F")=>Self::Half(false),
     (Float,"floatToFloat16","(F)S")=>Self::Half(true),
     (Float,"toHexString","(F)Ljava/lang/String;")=>Self::Hex(false),
     (Double,"toHexString","(D)Ljava/lang/String;")=>Self::Hex(true),
     (Int,"compress"|"expand","(II)I")=>Self::Permute(false,name=="expand"),
     (Long,"compress"|"expand","(JJ)J")=>Self::Permute(true,name=="expand"),
     (Int,"parseUnsignedInt",INT)=>Self::Unsigned(false),
     (Long,"parseUnsignedLong",LONG)=>Self::Unsigned(true),
    }
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Describe | Self::FromDouble => 0,
            _ => crate::java::classfile::STATIC,
        }
    }
    pub(super) fn since(self) -> u16 {
        match self {
            Self::Describe => 12,
            Self::Half(_) => 20,
            Self::Permute(..) => 19,
            Self::Unsigned(_) => 9,
            _ => 8,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Logic(op) => c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                match op {
                    0 => W::I32And,
                    1 => W::I32Or,
                    _ => W::I32Xor,
                },
            ]),
            Self::Reverse => c.extend([
                W::LocalGet(0),
                W::I32Const(8),
                W::I32Shl,
                W::LocalGet(0),
                W::I32Const(8),
                W::I32ShrU,
                W::I32Const(255),
                W::I32And,
                W::I32Or,
                W::I32Extend16S,
            ]),
            Self::FromDouble => c.extend([
                W::LocalGet(0),
                W::RefCastNonNull(HeapType::Concrete(class)),
                W::LocalGet(1),
                W::F32DemoteF64,
                W::StructSet {
                    struct_type_index: class,
                    field_index: 0,
                },
            ]),
            Self::Half(to_half) => {
                c.push(W::LocalGet(0));
                if to_half {
                    c.push(W::I32ReinterpretF32);
                }
                c.extend([
                    W::I32Const(i32::from(to_half)),
                    W::Call(l.import(Import::ConvertHalf)),
                ]);
                if !to_half {
                    c.push(W::F32ReinterpretI32);
                }
            }
            Self::Hex(wide) => {
                let chars = l.classes.load("[C")?;
                c.extend([
                    W::ArrayNewFixed {
                        array_type_index: chars,
                        array_size: 0,
                    },
                    W::LocalGet(0),
                ]);
                if wide {
                    c.push(W::I64ReinterpretF64);
                } else {
                    c.extend([W::I32ReinterpretF32, W::I64ExtendI32U]);
                }
                c.extend([
                    W::I32Const(i32::from(wide)),
                    W::Call(l.import(Import::FormatHexFloating)),
                    W::RefCastNonNull(HeapType::Concrete(chars)),
                    W::StructNew(l.runtime_string()),
                ]);
            }
            Self::Permute(wide, expand) => return Ok(permute(wide, expand, c)),
            Self::Describe => constants::character(class, l, c)?,
            Self::Unsigned(wide) => return sequence_parse::emit(wide, true, class, l, c),
        }
        Ok(vec![])
    }
}
// Each iteration consumes the lowest set bit in mask and advances one packed bit.
fn permute(wide: bool, expand: bool, c: &mut Vec<W<'static>>) -> Vec<ValType> {
    let (ty, one, zero, eqz, and, or, sub, add) = if wide {
        (
            ValType::I64,
            W::I64Const(1),
            W::I64Const(0),
            W::I64Eqz,
            W::I64And,
            W::I64Or,
            W::I64Sub,
            W::I64Add,
        )
    } else {
        (
            ValType::I32,
            W::I32Const(1),
            W::I32Const(0),
            W::I32Eqz,
            W::I32And,
            W::I32Or,
            W::I32Sub,
            W::I32Add,
        )
    };
    let (src, dst) = if expand { (2, 3) } else { (3, 2) };
    c.extend([
        one.clone(),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        eqz.clone(),
        W::BrIf(1),
        W::LocalGet(1),
        zero,
        W::LocalGet(1),
        sub.clone(),
        and.clone(),
        W::LocalSet(3),
        W::LocalGet(0),
        W::LocalGet(src),
        and.clone(),
        eqz,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(dst),
        or,
        W::LocalSet(4),
        W::End,
        W::LocalGet(2),
        W::LocalGet(2),
        add,
        W::LocalSet(2),
        W::LocalGet(1),
        W::LocalGet(1),
        one,
        sub,
        and,
        W::LocalSet(1),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(4),
    ]);
    vec![ty; 3]
}
