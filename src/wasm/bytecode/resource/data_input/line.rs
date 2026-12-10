//! Byte-oriented legacy line reading, including CR lookahead and pushback.

use super::{pushback::PUSHBACK, *};
use crate::wasm::bytecode::link::NULL_REF;

pub(super) const BUFFER: u32 = UTF_BUFFER + 1;
const INITIAL_CAPACITY: i32 = 128;
const LINE: u32 = 1;
const LENGTH: u32 = 2;
const BYTE: u32 = 3;
const LOOKAHEAD: u32 = 4;
const COPY: u32 = 5;

pub(super) fn read_line<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    let bytes = linker.classes.load("[B")?;
    let pushback = linker.builtin_instance(PUSHBACK);
    let read = virtual_call(SOURCE, "read", SINGLE, linker)?;
    let unread = virtual_call(PUSHBACK, "unread", "(I)V", linker)?;

    field(class, BUFFER, 0, code);
    code.extend([W::LocalTee(LINE), W::RefIsNull, W::If(BlockType::Empty)]);
    store(
        class,
        0,
        BUFFER,
        [
            W::I32Const(INITIAL_CAPACITY),
            W::ArrayNewDefault(chars),
            W::LocalTee(LINE),
        ],
        code,
    );
    code.extend([
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    field(class, IN, 0, code);
    code.extend([W::Call(read), W::LocalTee(BYTE), W::I32Const(-1), W::I32Eq]);
    code.extend([
        W::LocalGet(BYTE),
        W::I32Const(10),
        W::I32Eq,
        W::I32Or,
        W::BrIf(1),
    ]);

    code.extend([
        W::LocalGet(BYTE),
        W::I32Const(13),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    field(class, IN, 0, code);
    code.extend([
        W::Call(read),
        W::LocalTee(LOOKAHEAD),
        W::I32Const(-1),
        W::I32Ne,
        W::LocalGet(LOOKAHEAD),
        W::I32Const(10),
        W::I32Ne,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    field(class, IN, 0, code);
    code.extend([
        W::RefTestNonNull(HeapType::Concrete(pushback)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let mut wrapper = Vec::new();
    field(class, IN, 0, &mut wrapper);
    wrapper.extend([
        W::I32Const(1),
        W::ArrayNewDefault(bytes),
        W::I32Const(1),
        W::StructNew(pushback),
    ]);
    store(class, 0, IN, wrapper, code);
    code.push(W::End);
    field(class, IN, 0, code);
    code.extend([
        W::LocalGet(LOOKAHEAD),
        W::Call(unread),
        W::End,
        W::Br(2),
        W::End,
    ]);

    code.extend([
        W::LocalGet(LINE),
        cast(chars),
        W::ArrayLen,
        W::LocalGet(LENGTH),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(LENGTH),
        W::I32Const(1),
        W::I32Shl,
        W::ArrayNewDefault(chars),
        W::LocalTee(COPY),
        cast(chars),
        W::I32Const(0),
    ]);
    field(class, BUFFER, 0, code);
    code.extend([
        cast(chars),
        W::I32Const(0),
        W::LocalGet(LENGTH),
        W::ArrayCopy {
            array_type_index_dst: chars,
            array_type_index_src: chars,
        },
    ]);
    store(
        class,
        0,
        BUFFER,
        [W::LocalGet(COPY), W::LocalTee(LINE)],
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(LINE),
        cast(chars),
        W::LocalGet(LENGTH),
        W::LocalGet(BYTE),
        W::ArraySet(chars),
        W::LocalGet(LENGTH),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(LENGTH),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(BYTE),
        W::I32Const(-1),
        W::I32Eq,
        W::LocalGet(LENGTH),
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(LENGTH),
        W::ArrayNewDefault(chars),
        W::LocalTee(COPY),
        cast(chars),
        W::I32Const(0),
        W::LocalGet(LINE),
        cast(chars),
        W::I32Const(0),
        W::LocalGet(LENGTH),
        W::ArrayCopy {
            array_type_index_dst: chars,
            array_type_index_src: chars,
        },
        W::LocalGet(COPY),
        W::StructNew(linker.runtime_string()),
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}
