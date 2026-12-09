use super::*;

use crate::wasm::{
    archive_runtime::{Import, command_line as protocol},
    bytecode::{
        documents::{Class as Document, nonnull, virtual_call},
        link::NULL_REF,
    },
};
use wasm_encoder::BlockType;

const READER: u32 = 0;
const LOOKAHEAD: u32 = 1;
const JAVA_READER: Builtin = Builtin::Document(Document::CharacterReader);

pub(super) fn init<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        W::StructSet {
            struct_type_index: class,
            field_index: READER,
        },
    ]);
    read_next(class, linker, code)?;
    Ok(Vec::new())
}

pub(super) fn next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BUILDER: u32 = 1;
    const STATE: u32 = 2;
    const ACTION: u32 = 3;
    const VALUE: u32 = 4;

    let (builder, new) = constructor(class, Builtin::StringBuilder, "()V", linker)?;
    let append = virtual_call(
        Builtin::StringBuilder,
        "append",
        "(C)Ljava/lang/StringBuilder;",
        linker,
    )?;
    let finish = virtual_call(
        Builtin::StringBuilder,
        "toString",
        "()Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::I32Const(protocol::START),
        W::LocalSet(STATE),
        W::Loop(BlockType::Empty),
        W::LocalGet(STATE),
    ]);
    field(class, LOOKAHEAD, code);
    code.extend([
        W::Call(linker.import(Import::CommandLineTokenStep)),
        W::LocalSet(VALUE),
        W::LocalSet(ACTION),
        W::LocalSet(STATE),
        W::LocalGet(ACTION),
        W::I32Const(protocol::END_INPUT),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(ACTION),
        W::I32Const(protocol::END_TOKEN),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(BUILDER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(linker.string_literal(&[]).1),
        W::Return,
        W::End,
        W::LocalGet(BUILDER),
        W::Call(finish),
        W::Return,
        W::End,
        W::LocalGet(ACTION),
        W::I32Const(protocol::APPEND),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(BUILDER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(builder),
        W::LocalTee(BUILDER),
        W::Call(new),
        W::End,
        W::LocalGet(BUILDER),
        W::LocalGet(VALUE),
        W::Call(append),
        W::Drop,
        W::End,
    ]);
    read_next(class, linker, code)?;
    code.extend([W::Br(0), W::End, W::Unreachable]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32, ValType::I32])
}

fn field(class: u32, field_index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]);
}

fn read_next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let read = virtual_call(JAVA_READER, "read", "()I", linker)?;
    code.extend([W::LocalGet(0), cast(class)]);
    field(class, READER, code);
    code.extend([
        W::Call(read),
        W::StructSet {
            struct_type_index: class,
            field_index: LOOKAHEAD,
        },
    ]);
    Ok(())
}
