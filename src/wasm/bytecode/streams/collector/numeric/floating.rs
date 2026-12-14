//! Double collectors keep a compensated sum, residual, optional count and plain sum.
use super::*;
use crate::wasm::bytecode::streams::double_statistics::{compensated_total, compensation};

const SUM: i32 = 0;
const RESIDUAL: i32 = 1;
const COUNT: i32 = 2;

fn load(array: u32, local: u32, slot: i32) -> [W<'static>; 4] {
    [
        W::LocalGet(local),
        cast(array),
        W::I32Const(slot),
        W::ArrayGet(array),
    ]
}

fn plain(array: u32, local: u32) -> [W<'static>; 6] {
    [
        W::LocalGet(local),
        cast(array),
        W::I32Const(2),
        W::LocalGet(AVERAGE),
        W::I32Add,
        W::ArrayGet(array),
    ]
}

// The callback arguments occupy locals 0..=2, except for supplier and finisher.
const AVERAGE: u32 = 3;
const TEMP: u32 = 4;
const VALUE: u32 = 5;
const ADJUSTED: u32 = 6;
const NEXT: u32 = 7;

pub(super) fn callback<R: Read + Seek>(
    callback: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = instance(callback, linker);
    let array = linker.classes.load("[D")?;
    let modern = linker.classes.target_release() >= 9;
    is(class, Kind::AverageDouble, code);
    if callback == FloatingSupplier {
        code.extend([W::I32Const(3), W::I32Add, W::ArrayNewDefault(array)]);
        return Ok(vec![]);
    }
    code.push(W::LocalSet(AVERAGE));
    let combining = callback == FloatingCombiner;
    for local in 1..=if combining { 2 } else { 1 } {
        nonnull(local, linker, code);
        code.push(W::LocalGet(local));
        linker.checked_cast(array, TEMP, code);
        code.extend([
            cast(array),
            W::ArrayLen,
            W::I32Const(3),
            W::LocalGet(AVERAGE),
            W::I32Add,
            W::I32LtU,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ArrayIndexOutOfBoundsException),
        ));
        code.push(W::End);
    }
    if callback == FloatingFinisher {
        code.push(W::LocalGet(AVERAGE));
        code.extend(load(array, 1, COUNT));
        code.extend([
            W::F64Const(0.0.into()),
            W::F64Eq,
            W::I32And,
            W::If(BlockType::Result(ValType::F64)),
            W::F64Const(0.0.into()),
            W::Else,
        ]);
        compensated_total(
            load(array, 1, SUM),
            load(array, 1, RESIDUAL),
            plain(array, 1),
            VALUE,
            modern,
            code,
        );
        code.extend([
            W::LocalSet(VALUE),
            W::LocalGet(AVERAGE),
            W::If(BlockType::Result(ValType::F64)),
            W::LocalGet(VALUE),
        ]);
        code.extend(load(array, 1, COUNT));
        code.extend([
            W::F64Div,
            W::Else,
            W::LocalGet(VALUE),
            W::End,
            W::End,
            W::Call(boxed(Primitive::Double, linker)?),
        ]);
        return Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, ValType::F64]);
    }

    let mapper = if combining {
        None
    } else {
        code.extend(field(class, 0, 1));
        code.push(W::LocalSet(TEMP));
        nonnull(TEMP, linker, code);
        let apply = call(
            "java/util/function/ToDoubleFunction",
            "applyAsDouble",
            "(Ljava/lang/Object;)D",
            linker,
        )?;
        code.extend([
            W::LocalGet(TEMP),
            W::LocalGet(2),
            W::Call(apply),
            W::LocalSet(VALUE),
        ]);
        Some(apply)
    };
    for slot in [SUM, RESIDUAL] {
        if !combining && slot == RESIDUAL {
            break;
        }
        code.extend([W::LocalGet(1), cast(array), W::I32Const(RESIDUAL)]);
        if combining {
            code.extend(load(array, 2, slot));
            if modern && slot == RESIDUAL {
                code.push(W::F64Neg);
            }
        } else {
            code.push(W::LocalGet(VALUE));
        }
        compensation(
            load(array, 1, SUM),
            load(array, 1, RESIDUAL),
            ADJUSTED,
            NEXT,
            code,
        );
        code.extend([
            W::ArraySet(array),
            W::LocalGet(1),
            cast(array),
            W::I32Const(SUM),
            W::LocalGet(NEXT),
            W::ArraySet(array),
        ]);
    }
    code.extend([W::LocalGet(AVERAGE), W::If(BlockType::Empty)]);
    update(array, COUNT, code);
    if combining {
        code.extend(load(array, 2, COUNT));
    } else {
        code.push(W::F64Const(1.0.into()));
    }
    code.extend([W::F64Add, W::ArraySet(array), W::End]);
    code.extend([
        W::LocalGet(1),
        cast(array),
        W::I32Const(2),
        W::LocalGet(AVERAGE),
        W::I32Add,
    ]);
    code.extend(plain(array, 1));
    match mapper {
        None => code.extend(plain(array, 2)),
        // Java 8 invokes the mapper again for the uncompensated sum.
        Some(apply) if !modern => code.extend([W::LocalGet(TEMP), W::LocalGet(2), W::Call(apply)]),
        Some(_) => code.push(W::LocalGet(VALUE)),
    }
    code.extend([W::F64Add, W::ArraySet(array)]);
    if combining {
        code.push(W::LocalGet(1));
    }
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        ValType::F64,
        ValType::F64,
        ValType::F64,
    ])
}
