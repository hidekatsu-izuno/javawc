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

pub(super) fn compare<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<wasm_encoder::ValType>> {
    use crate::wasm::bytecode::sam::COMPARABLE;
    let sequence = Builtin::Language(Class::CharSequence);
    let length = virtual_call(sequence, "length", "()I", l)?;
    let at = virtual_call(sequence, "charAt", "(I)C", l)?;
    let class = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", l)?;
    let comparable = Builtin::Sam(COMPARABLE);
    nonnull(0, l, c);
    nonnull(1, l, c);
    c.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(class),
        W::LocalGet(1),
        W::Call(class),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
    ]);
    let ty = l.classes.load_builtin(comparable);
    l.type_test(ty, c);
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(
            comparable,
            COMPARABLE.method,
            COMPARABLE.descriptor,
            l,
        )?),
        W::Return,
        W::End,
        W::End,
    ]);
    for i in 0..2 {
        c.extend([W::LocalGet(i), W::Call(length), W::LocalSet(i + 2)]);
    }
    c.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    for i in 0..2 {
        c.extend([W::LocalGet(4), W::LocalGet(2 + i), W::I32GeS, W::BrIf(1)]);
    }
    for i in 0..2 {
        c.extend([W::LocalGet(i), W::LocalGet(4), W::Call(at)]);
    }
    c.extend([
        W::I32Sub,
        W::LocalTee(5),
        W::If(BlockType::Empty),
        W::LocalGet(5),
        W::Return,
        W::End,
        W::LocalGet(4),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(4),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        W::Call(length),
        W::LocalGet(1),
        W::Call(length),
        W::I32Sub,
    ]);
    Ok(vec![wasm_encoder::ValType::I32; 4])
}
