//! The CharSequence default range copy through virtual charAt calls.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W};

use crate::java::classfile::MethodRef;

use super::{
    super::{
        documents::{cast, nonnull, virtual_call},
        exceptions::Builtin,
        link::Linker,
    },
    Class,
};

pub(super) fn get_chars<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let sequence = Builtin::Language(Class::CharSequence);
    let length = virtual_call(sequence, "length", "()I", linker)?;
    let at = virtual_call(sequence, "charAt", "(I)C", linker)?;
    let chars = linker.classes.load("[C")?;
    let check_from_to = check(caller, "checkFromToIndex", "(III)I", linker)?;
    let check_index = check(caller, "checkIndex", "(II)I", linker)?;
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(0),
        W::Call(length),
        W::Call(check_from_to),
        W::Drop,
    ]);
    nonnull(3, linker, code);
    code.extend([
        W::LocalGet(4),
        W::LocalGet(3),
        cast(chars),
        W::ArrayLen,
        W::LocalGet(2),
        W::LocalGet(1),
        W::I32Sub,
        W::I32Sub,
        W::I32Const(1),
        W::I32Add,
        W::Call(check_index),
        W::Drop,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(2),
        W::I32GeS,
        W::BrIf(1),
        W::LocalGet(3),
        cast(chars),
        W::LocalGet(4),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(at),
        W::ArraySet(chars),
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(1),
        W::LocalGet(4),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(4),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn check<R: Read + Seek>(
    caller: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        caller,
        &MethodRef {
            class: Builtin::Objects.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}
