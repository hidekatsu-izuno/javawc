use wasm_encoder::{BlockType, Instruction as W, ValType};

pub(super) mod integer;

pub(super) fn copy_sign(double: bool, strict: bool, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), W::LocalGet(1)]);
    if strict {
        code.extend([
            if double {
                W::F64Const(0.0.into())
            } else {
                W::F32Const(0.0.into())
            },
            W::LocalGet(1),
            W::LocalGet(1),
            if double { W::F64Eq } else { W::F32Eq },
            W::Select,
        ]);
    }
    code.push(if double {
        W::F64Copysign
    } else {
        W::F32Copysign
    });
}

pub(super) fn signum(double: bool, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        if double {
            W::F64Const(1.0.into())
        } else {
            W::F32Const(1.0.into())
        },
        W::LocalGet(0),
        if double {
            W::F64Copysign
        } else {
            W::F32Copysign
        },
        W::LocalGet(0),
        if double {
            W::F64Const(0.0.into())
        } else {
            W::F32Const(0.0.into())
        },
        if double { W::F64Eq } else { W::F32Eq },
        W::LocalGet(0),
        W::LocalGet(0),
        if double { W::F64Ne } else { W::F32Ne },
        W::I32Or,
        W::Select,
    ]);
}

pub(super) fn exponent(double: bool, code: &mut Vec<W<'static>>) {
    raw_exponent(double, code);
    code.extend([W::I32Const(if double { 1023 } else { 127 }), W::I32Sub]);
}

fn raw_exponent(double: bool, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(0));
    if double {
        code.extend([
            W::I64ReinterpretF64,
            W::I64Const(52),
            W::I64ShrU,
            W::I32WrapI64,
        ]);
    } else {
        code.extend([W::I32ReinterpretF32, W::I32Const(23), W::I32ShrU]);
    }
    code.extend([W::I32Const(if double { 2047 } else { 255 }), W::I32And]);
}

pub(super) fn floating_abs(double: bool, release: u16, code: &mut Vec<W<'static>>) {
    if !double && release <= 17 {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(0),
            W::F32Eq,
            W::If(BlockType::Result(ValType::F32)),
            W::LocalGet(0),
            W::F32Abs,
            W::Else,
            W::LocalGet(0),
            W::End,
        ]);
    } else {
        code.extend([W::LocalGet(0), if double { W::F64Abs } else { W::F32Abs }]);
    }
}

pub(super) fn ulp(double: bool, release: u16, code: &mut Vec<W<'static>>) -> [ValType; 1] {
    let fraction = if double { 52 } else { 23 };
    let exponent = 1;
    raw_exponent(double, code);
    code.extend([
        W::LocalTee(exponent),
        W::I32Const(if double { 2047 } else { 255 }),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    floating_abs(double, release, code);
    code.extend([
        W::Return,
        W::End,
        W::LocalGet(exponent),
        W::I32Const(fraction),
        W::I32GtU,
    ]);
    let bit_type = if double { ValType::I64 } else { ValType::I32 };
    code.extend([
        W::If(BlockType::Result(bit_type)),
        W::LocalGet(exponent),
        W::I32Const(fraction),
        W::I32Sub,
    ]);
    if double {
        code.extend([
            W::I64ExtendI32U,
            W::I64Const(i64::from(fraction)),
            W::I64Shl,
        ]);
    } else {
        code.extend([W::I32Const(fraction), W::I32Shl]);
    }
    code.push(W::Else);
    code.push(if double {
        W::I64Const(1)
    } else {
        W::I32Const(1)
    });
    // A subnormal input has the same spacing as the smallest normal value.
    code.extend([
        W::LocalGet(exponent),
        W::I32Const(1),
        W::I32Sub,
        W::I32Const(0),
        W::LocalGet(exponent),
        W::Select,
    ]);
    if double {
        code.extend([W::I64ExtendI32U, W::I64Shl, W::End, W::F64ReinterpretI64]);
    } else {
        code.extend([W::I32Shl, W::End, W::F32ReinterpretI32]);
    }
    [ValType::I32]
}

pub(super) fn next_after(double: bool, code: &mut Vec<W<'static>>) {
    let compare = |operation, code: &mut Vec<W<'static>>| {
        code.push(W::LocalGet(0));
        if !double {
            code.push(W::F64PromoteF32);
        }
        code.extend([W::LocalGet(1), operation]);
    };
    for (condition, upward) in [(W::F64Gt, false), (W::F64Lt, true)] {
        compare(condition, code);
        code.push(W::If(BlockType::Empty));
        floating_neighbor(double, upward, code);
        code.extend([W::Return, W::End]);
    }
    compare(W::F64Eq, code);
    code.extend([W::If(BlockType::Empty), W::LocalGet(1)]);
    if !double {
        code.push(W::F32DemoteF64);
    }
    code.extend([W::Return, W::End, W::LocalGet(0), W::LocalGet(1)]);
    if double {
        code.push(W::F64Add);
    } else {
        code.extend([W::F32DemoteF64, W::F32Add]);
    }
}

pub(super) fn floating_neighbor(double: bool, upward: bool, code: &mut Vec<W<'static>>) {
    let constant = |value: f64| {
        if double {
            W::F64Const(value.into())
        } else {
            W::F32Const((value as f32).into())
        }
    };
    let infinity = if upward {
        f64::INFINITY
    } else {
        f64::NEG_INFINITY
    };
    let accept = match (double, upward) {
        (true, true) => W::F64Lt,
        (true, false) => W::F64Gt,
        (false, true) => W::F32Lt,
        (false, false) => W::F32Gt,
    };
    // The ordered comparison also leaves a NaN's original bit pattern alone.
    code.extend([
        W::LocalGet(0),
        constant(infinity),
        accept,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        constant(0.0),
        if double { W::F64Eq } else { W::F32Eq },
        W::If(BlockType::Empty),
    ]);
    if double {
        let bits = if upward { 1 } else { 0x8000_0000_0000_0001 };
        code.push(W::F64Const(f64::from_bits(bits).into()));
    } else {
        let bits = if upward { 1 } else { 0x8000_0001 };
        code.push(W::F32Const(f32::from_bits(bits).into()));
    }
    let increase = if upward { 1 } else { -1 };
    let delta = |value: i32| {
        if double {
            W::I64Const(i64::from(value))
        } else {
            W::I32Const(value)
        }
    };
    code.extend([
        W::Return,
        W::End,
        W::LocalGet(0),
        if double {
            W::I64ReinterpretF64
        } else {
            W::I32ReinterpretF32
        },
        delta(increase),
        delta(-increase),
        W::LocalGet(0),
        constant(0.0),
        if double { W::F64Gt } else { W::F32Gt },
        W::Select,
        if double { W::I64Add } else { W::I32Add },
        if double {
            W::F64ReinterpretI64
        } else {
            W::F32ReinterpretI32
        },
        W::Return,
        W::End,
        W::LocalGet(0),
    ]);
}

pub(super) fn round(double: bool, code: &mut Vec<W<'static>>) -> [ValType; 2] {
    let (value, floor) = (1, 2);
    code.push(W::LocalGet(0));
    if !double {
        code.push(W::F64PromoteF32);
    }
    // Compare the fraction after flooring. Adding 0.5 first can round values
    // immediately below the midpoint up to the midpoint itself.
    code.extend([
        W::LocalTee(value),
        W::F64Floor,
        W::LocalTee(floor),
        W::LocalGet(value),
        W::LocalGet(floor),
        W::F64Sub,
        W::F64Const(0.5.into()),
        W::F64Ge,
        W::F64ConvertI32S,
        W::F64Add,
        if double {
            W::I64TruncSatF64S
        } else {
            W::I32TruncSatF64S
        },
    ]);
    [ValType::F64; 2]
}

pub(super) fn multiply_high(signed: bool, code: &mut Vec<W<'static>>) -> [ValType; 3] {
    let (left_low, right_low, cross) = (2, 3, 4);
    code.extend([
        W::LocalGet(0),
        W::I64Const(0xffff_ffff),
        W::I64And,
        W::LocalTee(left_low),
        W::LocalGet(1),
        W::I64Const(0xffff_ffff),
        W::I64And,
        W::LocalTee(right_low),
        W::I64Mul,
        W::I64Const(32),
        W::I64ShrU,
        W::LocalGet(0),
        W::I64Const(32),
        W::I64ShrU,
        W::LocalGet(right_low),
        W::I64Mul,
        W::I64Add,
        W::LocalTee(cross),
        W::I64Const(32),
        W::I64ShrU,
        W::LocalGet(0),
        W::I64Const(32),
        W::I64ShrU,
        W::LocalGet(1),
        W::I64Const(32),
        W::I64ShrU,
        W::I64Mul,
        W::I64Add,
        W::LocalGet(cross),
        W::I64Const(0xffff_ffff),
        W::I64And,
        W::LocalGet(left_low),
        W::LocalGet(1),
        W::I64Const(32),
        W::I64ShrU,
        W::I64Mul,
        W::I64Add,
        W::I64Const(32),
        W::I64ShrU,
        W::I64Add,
    ]);
    if signed {
        for (sign, other) in [(0, 1), (1, 0)] {
            code.extend([
                W::LocalGet(sign),
                W::I64Const(63),
                W::I64ShrS,
                W::LocalGet(other),
                W::I64And,
                W::I64Sub,
            ]);
        }
    }
    [ValType::I64; 3]
}

pub(super) fn clamp<R: std::io::Read + std::io::Seek>(
    ty: super::Primitive,
    class: u32,
    linker: &mut super::Linker<R>,
    code: &mut Vec<W<'static>>,
) -> anyhow::Result<()> {
    use super::{Builtin, MethodRef, Primitive::*, exceptions};
    use crate::wasm::bytecode::concat;
    let error = linker.exception(Builtin::IllegalArgumentException);
    let float = matches!(ty, Float | Double);
    let wrapper = ty.wrapper();
    if float {
        for (slot, message) in [(1, "min is NaN"), (2, "max is NaN")] {
            code.extend([
                W::LocalGet(slot),
                W::LocalGet(slot),
                if ty == Double { W::F64Ne } else { W::F32Ne },
                W::If(BlockType::Empty),
            ]);
            exceptions::throw_new_with_message(error, W::Call(concat::word(message, linker)), code);
            code.push(W::End);
        }
    }
    code.extend([W::LocalGet(1), W::LocalGet(2)]);
    if float {
        // Wrapper.compare also orders negative zero before positive zero.
        let compare = linker.call(
            class,
            &MethodRef {
                class: wrapper.into(),
                name: "compare".into(),
                descriptor: format!("({0}{0})I", ty.descriptor()),
            },
            false,
        )?;
        code.extend([W::Call(compare), W::I32Const(0), W::I32GtS]);
    } else {
        code.push(if ty == Long { W::I64GtS } else { W::I32GtS });
    }
    code.push(W::If(BlockType::Empty));
    let text = linker.call(
        class,
        &MethodRef {
            class: wrapper.into(),
            name: "toString".into(),
            descriptor: format!("({})Ljava/lang/String;", ty.descriptor()),
        },
        false,
    )?;
    exceptions::throw_new_with_detail(
        error,
        [
            W::LocalGet(1),
            W::Call(text),
            W::Call(concat::word(" > ", linker)),
            W::LocalGet(2),
            W::Call(text),
            W::Call(linker.concatenate_strings(3)),
        ],
        code,
    );
    code.push(W::End);
    if float {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            if ty == Double { W::F64Max } else { W::F32Max },
            W::LocalGet(2),
            if ty == Double { W::F64Min } else { W::F32Min },
        ]);
    } else {
        for (slot, op) in [(1, W::I64LtS), (2, W::I64GtS)] {
            code.extend([W::LocalGet(0), W::LocalGet(slot)]);
            if ty == Int {
                code.push(W::I64ExtendI32S);
            }
            code.extend([
                op,
                W::If(BlockType::Empty),
                W::LocalGet(slot),
                W::Return,
                W::End,
            ]);
        }
        code.push(W::LocalGet(0));
        if ty == Int {
            code.push(W::I32WrapI64);
        }
    }
    Ok(())
}
