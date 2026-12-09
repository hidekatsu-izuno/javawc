use super::*;
use crate::wasm::bytecode::{documents::nonnull, exceptions::TAG, link::NULL_REF};

pub(super) fn emit<R: Read + Seek>(
    sequence: bool,
    string: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if sequence {
        return replace_sequence(string, chars, linker, code);
    }
    const START: u32 = 3;
    const SOURCE: u32 = 4;
    const LENGTH: u32 = 5;
    const TARGET: u32 = 6;
    const UNIT: u32 = 7;
    let cast = W::RefCastNonNull(HeapType::Concrete(chars));
    let find = MethodRef {
        class: Builtin::String.name().into(),
        name: "indexOf".into(),
        descriptor: "(I)I".into(),
    };
    let find = linker.virtual_call(string, &find, false)?.0;
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(find),
        W::LocalTee(START),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    code.extend(text(0, string, chars));
    code.extend([
        W::LocalTee(SOURCE),
        cast.clone(),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::ArrayNewDefault(chars),
        W::LocalTee(TARGET),
        cast.clone(),
        W::I32Const(0),
        W::LocalGet(SOURCE),
        cast.clone(),
        W::I32Const(0),
        W::LocalGet(START),
        W::ArrayCopy {
            array_type_index_dst: chars,
            array_type_index_src: chars,
        },
        W::Loop(BlockType::Empty),
        W::LocalGet(TARGET),
        cast.clone(),
        W::LocalGet(START),
        W::LocalGet(SOURCE),
        cast,
        W::LocalGet(START),
        W::ArrayGetU(chars),
        W::LocalSet(UNIT),
        W::LocalGet(2),
        W::LocalGet(UNIT),
        W::LocalGet(UNIT),
        W::LocalGet(1),
        W::I32Eq,
        W::Select,
        W::ArraySet(chars),
        W::LocalGet(START),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(START),
        W::LocalGet(LENGTH),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::LocalGet(TARGET),
        W::StructNew(string),
    ]);
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
    ])
}

fn replace_sequence<R: Read + Seek>(
    string: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let release = linker.classes.target_release();
    let stringify = linker.object_to_string()?;
    for local in [1, 2] {
        nonnull(local, linker, code);
        code.extend([W::LocalGet(local), W::Call(stringify), W::LocalSet(local)]);
        if release == 8 && local == 1 {
            nonnull(local, linker, code);
        }
    }
    for local in [1, 2] {
        nonnull(local, linker, code);
    }
    for local in [0, 1, 2] {
        code.extend(text(local, string, chars));
    }
    code.extend([
        W::I32Const(i32::from(release)),
        W::Call(linker.import(Import::ReplaceSequence)),
        W::If(BlockType::Empty),
    ]);
    let error = linker.exception(Builtin::OutOfMemoryError);
    let message = concat::word("Required length exceeds implementation limit", linker);
    code.extend(exceptions::new_throwable(
        error,
        W::RefNull(NULL_REF),
        W::Call(message),
        true,
    ));
    code.extend([
        W::Throw(TAG),
        W::End,
        W::LocalTee(3),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(0),
        W::Else,
        W::LocalGet(3),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}
