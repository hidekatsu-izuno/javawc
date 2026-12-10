//! Integer and Long bit operations lowered to Wasm integer instructions.

use wasm_encoder::Instruction as W;

use super::Primitive;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Count,
    Leading,
    Trailing,
    RotateLeft,
    RotateRight,
    Highest,
    Lowest,
    Reverse,
    ReverseBytes,
}

impl Operation {
    const METHODS: &[(&'static str, &'static str, &'static str, Self)] = &[
        ("bitCount", "(I)I", "(J)I", Self::Count),
        ("numberOfLeadingZeros", "(I)I", "(J)I", Self::Leading),
        ("numberOfTrailingZeros", "(I)I", "(J)I", Self::Trailing),
        ("rotateLeft", "(II)I", "(JI)J", Self::RotateLeft),
        ("rotateRight", "(II)I", "(JI)J", Self::RotateRight),
        ("highestOneBit", "(I)I", "(J)J", Self::Highest),
        ("lowestOneBit", "(I)I", "(J)J", Self::Lowest),
        ("reverse", "(I)I", "(J)J", Self::Reverse),
        ("reverseBytes", "(I)I", "(J)J", Self::ReverseBytes),
    ];

    pub(super) fn find(primitive: Primitive, name: &str, descriptor: &str) -> Option<(Self, bool)> {
        let wide = wide(primitive)?;
        Self::METHODS
            .iter()
            .find_map(|&(method, int, long, operation)| {
                let signature = if wide { long } else { int };
                (name == method && descriptor == signature).then_some((operation, wide))
            })
    }

    pub(in crate::wasm::bytecode) fn signatures(
        primitive: Primitive,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        wide(primitive).into_iter().flat_map(|wide| {
            Self::METHODS
                .iter()
                .map(move |&(name, int, long, _)| (name, if wide { long } else { int }))
        })
    }

    pub(super) fn emit(self, wide: bool, code: &mut Vec<W<'static>>) {
        match self {
            Self::Count | Self::Leading | Self::Trailing => {
                let operation = match (self, wide) {
                    (Self::Count, false) => W::I32Popcnt,
                    (Self::Count, true) => W::I64Popcnt,
                    (Self::Leading, false) => W::I32Clz,
                    (Self::Leading, true) => W::I64Clz,
                    (Self::Trailing, false) => W::I32Ctz,
                    (Self::Trailing, true) => W::I64Ctz,
                    _ => unreachable!(),
                };
                code.extend([W::LocalGet(0), operation]);
                if wide {
                    code.push(W::I32WrapI64);
                }
            }
            Self::RotateLeft | Self::RotateRight => {
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                if wide {
                    code.push(W::I64ExtendI32U);
                }
                code.push(match (self, wide) {
                    (Self::RotateLeft, false) => W::I32Rotl,
                    (Self::RotateLeft, true) => W::I64Rotl,
                    (Self::RotateRight, false) => W::I32Rotr,
                    (Self::RotateRight, true) => W::I64Rotr,
                    _ => unreachable!(),
                });
            }
            Self::Highest => code.extend(if wide {
                [
                    W::I64Const(i64::MIN),
                    W::LocalGet(0),
                    W::I64Clz,
                    W::I64ShrU,
                    W::LocalGet(0),
                    W::I64And,
                ]
            } else {
                [
                    W::I32Const(i32::MIN),
                    W::LocalGet(0),
                    W::I32Clz,
                    W::I32ShrU,
                    W::LocalGet(0),
                    W::I32And,
                ]
            }),
            Self::Lowest => code.extend(if wide {
                [
                    W::LocalGet(0),
                    W::I64Const(0),
                    W::LocalGet(0),
                    W::I64Sub,
                    W::I64And,
                ]
            } else {
                [
                    W::LocalGet(0),
                    W::I32Const(0),
                    W::LocalGet(0),
                    W::I32Sub,
                    W::I32And,
                ]
            }),
            Self::Reverse | Self::ReverseBytes => {
                reverse(wide, matches!(self, Self::Reverse), code)
            }
        }
    }
}

fn reverse(wide: bool, bits: bool, code: &mut Vec<W<'static>>) {
    const LANES: [(u32, u64); 5] = [
        (1, 0x5555_5555_5555_5555),
        (2, 0x3333_3333_3333_3333),
        (4, 0x0f0f_0f0f_0f0f_0f0f),
        (8, 0x00ff_00ff_00ff_00ff),
        (16, 0x0000_ffff_0000_ffff),
    ];
    let half = if wide { 32 } else { 16 };
    let constant = |value: u64| {
        if wide {
            W::I64Const(value as i64)
        } else {
            W::I32Const(value as i32)
        }
    };
    let and = || if wide { W::I64And } else { W::I32And };
    for (width, mask) in LANES {
        if width >= half || !bits && width < 8 {
            continue;
        }
        code.extend([
            W::LocalGet(0),
            constant(u64::from(width)),
            if wide { W::I64ShrU } else { W::I32ShrU },
            constant(mask),
            and(),
            W::LocalGet(0),
            constant(mask),
            and(),
            constant(u64::from(width)),
            if wide { W::I64Shl } else { W::I32Shl },
            if wide { W::I64Or } else { W::I32Or },
            W::LocalSet(0),
        ]);
    }
    code.extend([
        W::LocalGet(0),
        constant(u64::from(half)),
        if wide { W::I64Rotl } else { W::I32Rotl },
    ]);
}

fn wide(primitive: Primitive) -> Option<bool> {
    match primitive {
        Primitive::Int => Some(false),
        Primitive::Long => Some(true),
        _ => None,
    }
}
