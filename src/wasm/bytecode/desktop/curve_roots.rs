//! Read all coefficients before writing any roots so the arrays can alias.
use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::documents::{cast, nonnull, throw},
};

pub(super) fn emit<R: Read + Seek>(
    cubic: bool,
    inplace: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[D")?;
    let dst = u32::from(!inplace);
    let count = dst + 1;
    let check = |local, index, linker: &mut Linker<R>, code: &mut Vec<W<'static>>| {
        nonnull(local, linker, code);
        code.extend([
            W::LocalGet(local),
            cast(array),
            W::ArrayLen,
            W::I32Const(index),
            W::I32LeU,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::ArrayIndexOutOfBoundsException, linker, code);
        code.push(W::End);
    };
    let degree = if cubic { 3 } else { 2 };
    check(0, degree, linker, code);
    for i in 0..=degree {
        code.extend([
            W::LocalGet(0),
            cast(array),
            W::I32Const(i),
            W::ArrayGet(array),
        ]);
    }
    if !cubic {
        code.push(W::F64Const(0.0.into()));
    }
    code.extend([
        W::Call(linker.import(Import::CurveRoots)),
        W::LocalSet(count),
        W::LocalSet(count + 3),
        W::LocalSet(count + 2),
        W::LocalSet(count + 1),
    ]);
    for i in 0..degree {
        code.extend([
            W::LocalGet(count),
            W::I32Const(i),
            W::I32GtS,
            W::If(BlockType::Empty),
        ]);
        if !inplace {
            check(dst, i, linker, code);
        }
        code.extend([
            W::LocalGet(dst),
            cast(array),
            W::I32Const(i),
            W::LocalGet(count + 1 + i as u32),
            W::ArraySet(array),
            W::End,
        ]);
    }
    code.push(W::LocalGet(count));
    Ok(vec![ValType::I32, ValType::F64, ValType::F64, ValType::F64])
}
