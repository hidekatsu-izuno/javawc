//! A path cursor holds a host snapshot, winding rule, length, and index.
use super::*;
use crate::wasm::bytecode::documents::{nonnull, throw};

pub(super) fn create<R: Read + Seek>(
    class: u32,
    rect: bool,
    flat: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if flat && !rect {
        code.extend([
            W::LocalGet(2),
            W::F64Const(0.0.into()),
            W::F64Lt,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IllegalArgumentException, linker, code);
        code.push(W::End);
    }
    if rect {
        for name in ["getX", "getY", "getWidth", "getHeight"] {
            code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Desktop(RectangularShape),
                    name,
                    "()D",
                    linker,
                )?),
            ]);
        }
        code.push(W::I32Const(i32::from(linker.classes.target_release() == 8)));
        code.push(W::Call(linker.import(Import::GraphicsRectanglePath)));
    } else {
        rectangle::get(class, 0, HANDLE, code);
        code.push(W::RefAsNonNull);
    }
    let tx = linker
        .classes
        .load_builtin(Builtin::Desktop(AffineTransform));
    for i in 0..6 {
        code.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::F64)),
            W::F64Const(if i == 0 || i == 3 { 1.0 } else { 0.0 }.into()),
            W::Else,
        ]);
        rectangle::get(tx, 1, i, code);
        code.push(W::End);
    }
    code.extend([
        if flat && !rect {
            W::LocalGet(2)
        } else {
            W::F64Const((-1.0).into())
        },
        W::Call(linker.import(Import::GraphicsPathIterator)),
        W::I32Const(0),
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::StructNew(linker.builtin_instance(Builtin::Desktop(PathCursor))),
    ]);
    Ok(())
}
pub(super) fn done(class: u32, code: &mut Vec<W<'static>>) {
    rectangle::get(class, 0, 3, code);
    rectangle::get(class, 0, 2, code);
    code.push(W::I32GeU);
}
pub(super) fn next(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))]);
    rectangle::get(class, 0, 3, code);
    code.extend([
        W::I32Const(1),
        W::I32Add,
        W::StructSet {
            struct_type_index: class,
            field_index: 3,
        },
    ]);
}
pub(super) fn read<R: Read + Seek>(
    class: u32,
    float: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load(if float { "[F" } else { "[D" })?;
    done(class, code);
    code.push(W::If(BlockType::Empty));
    throw(Builtin::NoSuchElementException, linker, code);
    code.push(W::End);
    rectangle::get(class, 0, 0, code);
    code.push(W::RefAsNonNull);
    rectangle::get(class, 0, 3, code);
    code.push(W::Call(linker.import(Import::GraphicsReadSegment)));
    // Keep the segment kind on the stack. CLOSE leaves the array untouched.
    for i in (2..=8).rev() {
        code.push(W::LocalSet(i));
    }
    code.extend([W::LocalGet(2), W::If(BlockType::Empty)]);
    nonnull(1, linker, code);
    // Apply the current transform at read time. Keep source coordinates
    // in double precision even when the destination is a float array.
    rectangle::get(class, 0, 4, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    for i in 0..6 {
        code.extend([
            W::LocalGet(2),
            W::I32Const(i),
            W::I32GtU,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::ArrayLen,
            W::I32Const(i),
            W::I32LeU,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::ArrayIndexOutOfBoundsException, linker, code);
        code.extend([
            W::End,
            W::LocalGet(1),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::I32Const(i),
            W::LocalGet(3 + i as u32),
        ]);
        if float {
            code.push(W::F32DemoteF64);
        }
        code.extend([W::ArraySet(array), W::End]);
    }
    code.push(W::Else);
    let doubles = linker.classes.load("[D")?;
    for i in 0..6 {
        rectangle::get(class, 0, 5, code);
        code.extend([
            W::RefCastNonNull(HeapType::Concrete(doubles)),
            W::I32Const(i),
            W::LocalGet(3 + i as u32),
            W::ArraySet(doubles),
        ]);
    }
    rectangle::get(class, 0, 4, code);
    rectangle::get(class, 0, 5, code);
    let descriptor = if float { "([DI[FII)V" } else { "([DI[DII)V" };
    code.extend([
        W::I32Const(0),
        W::LocalGet(1),
        W::I32Const(0),
        W::LocalGet(2),
        W::I32Const(1),
        W::I32ShrU,
        W::Call(virtual_call(
            Builtin::Desktop(AffineTransform),
            "transform",
            descriptor,
            linker,
        )?),
        W::End,
        W::End,
    ]);
    let mut locals = vec![ValType::I32];
    locals.extend([ValType::F64; 6]);
    Ok(locals)
}
