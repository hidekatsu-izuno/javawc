//! Each graphics context keeps a private transform. Changes replace it so
//! create() can share both the old matrix and its immutable raster handle.
use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::documents::{cast, field, nonnull},
};
use wasm_encoder::RefType;

const TX: Builtin = Builtin::Desktop(AffineTransform);

pub(super) fn copy<R: Read + Seek>(
    class: u32,
    linear: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let tx = linker.builtin_instance(TX);
    for i in 0..6 {
        if linear && i >= 4 {
            code.push(W::F64Const(0.0.into()));
            continue;
        }
        get(class, TRANSFORM, code);
        code.extend([
            cast(tx),
            W::StructGet {
                struct_type_index: tx,
                field_index: i,
            },
        ]);
    }
    code.extend([W::I32Const(-1), W::StructNew(tx)]);
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    name: &str,
    desc: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    copy(class, false, linker, code);
    if name == "getTransform" {
        return Ok(vec![]);
    }
    let object = desc.starts_with("(L");
    if object {
        nonnull(1, linker, code)
    }
    let n = if object { 1 } else { desc.len() as u32 - 3 };
    let local = n + 1;
    code.push(W::LocalTee(local));
    for i in 1..=n {
        code.push(W::LocalGet(i));
        if desc == "(II)V" {
            code.push(W::F64ConvertI32S)
        }
    }
    let method = if name == "transform" {
        "concatenate"
    } else {
        name
    };
    let signature = if desc == "(II)V" { "(DD)V" } else { desc };
    code.push(W::Call(virtual_call(TX, method, signature, linker)?));
    let tx = linker.classes.load_builtin(TX);
    for i in 0..6 {
        field(tx, i, local, code)
    }
    code.extend([
        W::Call(linker.import(Import::GraphicsTransform)),
        W::LocalSet(local + 3),
        W::LocalSet(local + 2),
        W::LocalSet(local + 1),
    ]);
    // Integer translations leave font metrics unchanged.
    get(class, RASTER_TRANSFORM, code);
    code.extend([
        W::RefIsNull,
        W::LocalGet(local + 1),
        W::RefIsNull,
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    hints::invalidate(class, code);
    code.push(W::End);
    for (index, offset) in [
        (TRANSFORM, 0),
        (RASTER_TRANSFORM, 1),
        (TRANSLATE_X, 2),
        (TRANSLATE_Y, 3),
    ] {
        set(class, index, [W::LocalGet(local + offset)], code)
    }
    Ok(vec![
        PAYLOAD,
        ValType::Ref(RefType::EXTERNREF),
        ValType::I32,
        ValType::I32,
    ])
}
