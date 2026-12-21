//! Kernel coefficients never alias the caller's input or output arrays.
use super::*;
use crate::wasm::bytecode::documents::{cast, nonnull, throw};

pub(super) fn copy<R: Read + Seek>(
    class: u32,
    init: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let floats = linker.classes.load("[F")?;
    let (size, src, dst) = if init { (4, 3, 5) } else { (2, 3, 1) };
    if init {
        nonnull(src, linker, code);
        code.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::I32Mul,
            W::LocalTee(size),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::NegativeArraySizeException, linker, code);
        code.extend([
            W::End,
            W::LocalGet(src),
            cast(floats),
            W::ArrayLen,
            W::LocalGet(size),
            W::I32LtU,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IllegalArgumentException, linker, code);
        code.extend([
            W::End,
            W::LocalGet(size),
            W::ArrayNewDefault(floats),
            W::LocalSet(dst),
        ]);
        for (field_index, slot) in [1, 2, dst].into_iter().enumerate() {
            code.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(slot),
                W::StructSet {
                    struct_type_index: class,
                    field_index: field_index as u32,
                },
            ]);
        }
    } else {
        read(class, 2, code);
        code.extend([
            W::LocalTee(src),
            cast(floats),
            W::ArrayLen,
            W::LocalSet(size),
            W::LocalGet(dst),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(size),
            W::ArrayNewDefault(floats),
            W::LocalSet(dst),
            W::Else,
            W::LocalGet(dst),
            cast(floats),
            W::ArrayLen,
            W::LocalGet(size),
            W::I32LtU,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IllegalArgumentException, linker, code);
        code.extend([W::End, W::End]);
    }
    code.extend([
        W::LocalGet(dst),
        cast(floats),
        W::I32Const(0),
        W::LocalGet(src),
        cast(floats),
        W::I32Const(0),
        W::LocalGet(size),
        W::ArrayCopy {
            array_type_index_dst: floats,
            array_type_index_src: floats,
        },
    ]);
    if !init {
        code.push(W::LocalGet(dst));
    }
    Ok(vec![ValType::I32, PAYLOAD])
}
