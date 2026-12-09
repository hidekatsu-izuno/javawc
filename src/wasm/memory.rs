//! Temporary linear memory for host arguments and canonical ABI values.

use wasm_encoder::{
    BlockType, ExportKind, ExportSection, Function, Instruction as W, MemorySection, MemoryType,
    Module, ValType,
};

pub(super) const START: i32 = 256;

pub(super) fn emit(function: &mut Function, instructions: &[W<'_>]) {
    for instruction in instructions {
        function.instruction(instruction);
    }
}

pub(super) fn reset(function: &mut Function, cursor: u32) {
    emit(function, &[W::I32Const(START), W::GlobalSet(cursor)]);
}

/// Grow to include the byte at `index`. The caller retains all pointers.
pub(super) fn grow_to(function: &mut Function, index: u32) {
    emit(function, &grow_to_in(index, 0));
}

pub(super) fn grow_to_in(index: u32, memory: u32) -> [W<'static>; 20] {
    [
        W::LocalGet(index),
        W::I32Const(16),
        W::I32ShrU,
        W::MemorySize(memory),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::LocalGet(index),
        W::I32Const(16),
        W::I32ShrU,
        W::MemorySize(memory),
        W::I32Sub,
        W::I32Const(1),
        W::I32Add,
        W::MemoryGrow(memory),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Unreachable,
        W::End,
        W::End,
    ]
}

/// The caller resets the arena after consuming the complete returned value.
/// A returned list may allocate its container and each of its strings.
pub(super) fn realloc(cursor: u32) -> Function {
    let [old, old_size, align, size, ptr, end, last] = [0, 1, 2, 3, 4, 5, 6];
    let mut function = Function::new_with_locals_types([ValType::I32; 3]);
    emit(
        &mut function,
        &[
            W::LocalGet(size),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
            W::LocalGet(old),
            W::I32Eqz,
            W::I32Eqz,
            W::LocalGet(size),
            W::LocalGet(old_size),
            W::I32LeU,
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(old),
            W::Return,
            W::End,
            W::GlobalGet(cursor),
            W::LocalGet(align),
            W::I32Const(1),
            W::I32Sub,
            W::I32Add,
            W::I32Const(0),
            W::LocalGet(align),
            W::I32Sub,
            W::I32And,
            W::LocalTee(ptr),
            W::LocalGet(size),
            W::I32Add,
            W::LocalTee(end),
            W::LocalGet(ptr),
            W::I32LtU,
            W::LocalGet(ptr),
            W::GlobalGet(cursor),
            W::I32LtU,
            W::I32Or,
            W::If(BlockType::Empty),
            W::Unreachable,
            W::End,
            W::LocalGet(end),
            W::I32Const(1),
            W::I32Sub,
            W::LocalSet(last),
        ],
    );
    grow_to(&mut function, last);
    emit(
        &mut function,
        &[
            W::LocalGet(old),
            W::If(BlockType::Empty),
            W::LocalGet(ptr),
            W::LocalGet(old),
            W::LocalGet(old_size),
            W::MemoryCopy {
                src_mem: 0,
                dst_mem: 0,
            },
            W::End,
            W::LocalGet(end),
            W::GlobalSet(cursor),
            W::LocalGet(ptr),
            W::End,
        ],
    );
    function
}

pub(super) fn growable(module: &mut Module, exports: &mut ExportSection) {
    let mut memory = MemorySection::new();
    memory.memory(MemoryType {
        minimum: 1,
        maximum: None,
        memory64: false,
        shared: false,
        page_size_log2: None,
    });
    module.section(&memory);
    exports.export("memory", ExportKind::Memory, 0);
}
