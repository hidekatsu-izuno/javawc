//! Shared artifact startup timestamp.

use wasm_encoder::{BlockType, ConstExpr, GlobalSection, GlobalType, Instruction as W, ValType};

const INITIAL: i64 = -1;

pub(super) fn cache_timestamp(
    slot: u32,
    read: impl FnOnce(&mut Vec<W<'static>>),
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::GlobalGet(slot),
        W::I64Const(INITIAL),
        W::I64Eq,
        W::If(BlockType::Empty),
    ]);
    read(code);
    code.extend([W::GlobalSet(slot), W::End, W::GlobalGet(slot)]);
}

pub(super) fn time_global(globals: &mut GlobalSection) {
    globals.global(
        GlobalType {
            val_type: ValType::I64,
            mutable: true,
            shared: false,
        },
        &ConstExpr::i64_const(INITIAL),
    );
}
