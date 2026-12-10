//! Guest-side InputStream reads for the shared incremental text decoder.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::wasm::{
    archive_runtime::{Import, text_decoder::NEED_BYTES},
    bytecode::{
        documents::{READER_FIELDS, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
    },
};

const INPUT: u32 = READER_FIELDS;
const BUFFER: u32 = INPUT + 1;
const DECODER: u32 = INPUT + 2;
const CAPACITY: i32 = 8192;

pub(in crate::wasm::bytecode) const FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, ValType::Ref(RefType::EXTERNREF)];

pub(in crate::wasm::bytecode) fn new<R: Read + Seek>(
    input: u32,
    decoder: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let bytes = linker.classes.load("[B")?;
    let reader = linker.builtin_instance(Builtin::DecodedInput);
    code.extend([
        W::LocalGet(input),
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::LocalGet(input),
        W::I32Const(CAPACITY),
        W::ArrayNewDefault(bytes),
    ]);
    code.extend(decoder);
    code.push(W::StructNew(reader));
    Ok(())
}

pub(in crate::wasm::bytecode) fn read<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.push(W::Loop(BlockType::Empty));
    state(class, 0, code);
    code.extend([
        W::Call(linker.import(Import::Utf8DecoderRead)),
        W::LocalTee(1),
        W::I32Const(NEED_BYTES),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
    ]);
    refill(class, 0, 1, linker, code)?;
    code.extend([W::Br(0), W::End, W::Unreachable]);
    Ok(vec![ValType::I32])
}

pub(in crate::wasm::bytecode) fn state(reader: u32, local: u32, code: &mut Vec<W<'static>>) {
    field(reader, DECODER, local, code);
    code.push(W::RefAsNonNull);
}

pub(in crate::wasm::bytecode) fn refill<R: Read + Seek>(
    reader: u32,
    local: u32,
    count: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let bytes = linker.classes.load("[B")?;
    let read = virtual_call(Builtin::InputStream, "read", "([BII)I", linker)?;
    field(reader, INPUT, local, code);
    field(reader, BUFFER, local, code);
    code.extend([
        W::I32Const(0),
        W::I32Const(CAPACITY),
        W::Call(read),
        W::LocalTee(count),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let message =
        crate::wasm::bytecode::concat::word("Underlying input stream returned zero bytes", linker);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IOException),
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::Call(message),
        true,
    ));
    code.extend([
        W::Call(linker.stack_capture(crate::wasm::bytecode::stack_trace::Capture::Ensure)),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    state(reader, local, code);
    field(reader, BUFFER, local, code);
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(bytes)),
        W::LocalGet(count),
        W::Call(linker.import(Import::Utf8DecoderPush)),
    ]);
    Ok(())
}

fn field(class: u32, field_index: u32, local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]);
}
