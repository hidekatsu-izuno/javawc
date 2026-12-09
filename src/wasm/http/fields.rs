//! Bridge between Java header bytes and WASI fields resources.

use wasm_encoder::{BlockType, Function, Instruction as W, ValType};

use super::{mem, memory::emit};

// The canonical wasm32 layout of tuple<string, list<u8>> consists of two
// pointer/length pairs. Field values retain their original octets.
pub(super) const ENTRY_SIZE: i32 = 16;

/// Append fields encoded as alternating little-endian lengths and payloads:
/// [key length, value length, key bytes, value bytes], repeated once per entry.
/// Parameters are the fields handle, pointer, byte length and a strict flag.
pub(super) fn append(append_field: u32) -> Function {
    let [
        fields,
        position,
        length,
        strict,
        end,
        key,
        key_len,
        value,
        value_len,
    ] = [0, 1, 2, 3, 4, 5, 6, 7, 8];
    let result = 192;
    let mut function = Function::new_with_locals_types([ValType::I32; 5]);
    emit(
        &mut function,
        &[
            W::LocalGet(position),
            W::LocalGet(length),
            W::I32Add,
            W::LocalSet(end),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(position),
            W::LocalGet(end),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(position),
            W::I32Load(mem(0, 0)),
            W::LocalSet(key_len),
            W::LocalGet(position),
            W::I32Load(mem(4, 0)),
            W::LocalSet(value_len),
            W::LocalGet(position),
            W::I32Const(8),
            W::I32Add,
            W::LocalTee(key),
            W::LocalGet(key_len),
            W::I32Add,
            W::LocalSet(value),
            W::LocalGet(fields),
            W::LocalGet(key),
            W::LocalGet(key_len),
            W::LocalGet(value),
            W::LocalGet(value_len),
            W::I32Const(result),
            W::Call(append_field),
            W::LocalGet(strict),
            W::I32Const(result),
            W::I32Load8U(mem(0, 0)),
            W::I32And,
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::Return,
            W::End,
            W::LocalGet(value),
            W::LocalGet(value_len),
            W::I32Add,
            W::LocalSet(position),
            W::Br(0),
            W::End,
            W::End,
            W::I32Const(0),
            W::End,
        ],
    );
    function
}
