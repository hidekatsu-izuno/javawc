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
            // Only the last allocation can grow without moving live data.
            // Subtract after checking the order so a wrapped end cannot match.
            W::LocalGet(old),
            W::I32Eqz,
            W::I32Eqz,
            W::LocalGet(old),
            W::GlobalGet(cursor),
            W::I32LtU,
            W::I32And,
            W::GlobalGet(cursor),
            W::LocalGet(old),
            W::I32Sub,
            W::LocalGet(old_size),
            W::I32Eq,
            W::I32And,
            W::LocalGet(old),
            W::LocalGet(align),
            W::I32Const(1),
            W::I32Sub,
            W::I32And,
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(old),
            W::LocalSet(ptr),
            W::I32Const(0),
            W::LocalSet(old), // suppress the copy
            W::Else,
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
            W::GlobalGet(cursor),
            W::I32LtU,
            W::If(BlockType::Empty),
            W::Unreachable,
            W::End,
            W::End,
            W::LocalGet(ptr),
            W::LocalGet(size),
            W::I32Add,
            W::LocalTee(end),
            W::LocalGet(ptr),
            W::I32LtU,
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

#[cfg(test)]
mod tests {
    use super::*;
    use wasm_encoder::{
        CodeSection, ConstExpr, FunctionSection, GlobalSection, GlobalType, TypeSection,
    };

    fn arena() -> Vec<u8> {
        let mut module = Module::new();
        let mut types = TypeSection::new();
        types.ty().function([ValType::I32; 4], [ValType::I32]);
        module.section(&types);
        let mut functions = FunctionSection::new();
        module.section(functions.function(0));
        let mut exports = ExportSection::new();
        growable(&mut module, &mut exports);
        let mut globals = GlobalSection::new();
        globals.global(
            GlobalType {
                val_type: ValType::I32,
                mutable: true,
                shared: false,
            },
            &ConstExpr::i32_const(START),
        );
        module.section(&globals);
        module.section(exports.export("realloc", ExportKind::Func, 0));
        let mut code = CodeSection::new();
        module.section(code.function(&realloc(0)));
        module.finish()
    }

    #[test]
    fn only_the_aligned_tail_can_grow_in_place() -> wasmtime::Result<()> {
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, arena())?;
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = wasmtime::Instance::new(&mut store, &module, &[])?;
        let memory = instance.get_memory(&mut store, "memory").unwrap();
        let alloc = instance.get_typed_func::<(i32, i32, i32, i32), i32>(&mut store, "realloc")?;
        let ptr = alloc.call(&mut store, (0, 0, 8, 4096))?;
        memory.write(&mut store, ptr as usize, &[42])?;
        let mut prev = 4096;
        for size in [8192, 16384, 32768, 61440] {
            assert_eq!(alloc.call(&mut store, (ptr, prev, 8, size))?, ptr);
            prev = size;
        }
        assert_eq!(memory.size(&store), 1);
        let next = alloc.call(&mut store, (0, 0, 1, 1))?;
        assert_eq!(next, ptr + prev);
        memory.write(&mut store, next as usize, &[77])?;
        let moved = alloc.call(&mut store, (ptr, prev, 8, 65536))?;
        assert!(moved > next);
        assert_eq!(memory.data(&store)[moved as usize], 42);
        assert_eq!(memory.data(&store)[next as usize], 77);
        assert_eq!(alloc.call(&mut store, (moved, 65536, 8, 131072))?, moved);
        assert!(alloc.call(&mut store, (moved, 131072, 8, -1)).is_err());
        assert_eq!(alloc.call(&mut store, (0, 0, 1, 1))?, moved + 131072);
        let unaligned = alloc.call(&mut store, (0, 0, 1, 3))?;
        memory.write(&mut store, unaligned as usize, &[9])?;
        let aligned = alloc.call(&mut store, (unaligned, 3, 8, 12))?;
        assert_eq!(aligned % 8, 0);
        assert_eq!(memory.data(&store)[aligned as usize], 9);
        assert_eq!(alloc.call(&mut store, (aligned, 12, 8, 0))?, 0);
        Ok(())
    }
}
