use wasm_encoder::{BlockType, HeapType, Instruction as W};

/// Emits a transient bitmap for a stable scan followed by in-place compaction.
pub(super) struct RemovalMarks {
    pub array: u32,
    pub first: u32,
    pub bits: u32,
    pub offset: u32,
    pub word: u32,
}

impl RemovalMarks {
    pub(super) fn mark(&self, index: u32, end: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(self.bits),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(index),
            W::LocalSet(self.first),
            W::LocalGet(end),
            W::LocalGet(index),
            W::I32Sub,
            W::I32Const(1),
            W::I32Sub,
            W::I32Const(6),
            W::I32ShrU,
            W::I32Const(1),
            W::I32Add,
            W::ArrayNewDefault(self.array),
            W::LocalSet(self.bits),
            W::End,
        ]);
        self.slot(index, code);
        self.word_address(code);
        self.word_address(code);
        code.push(W::ArrayGet(self.array));
        self.mask(code);
        code.extend([W::I64Or, W::ArraySet(self.array)]);
    }

    pub(super) fn is_clear(&self, index: u32, code: &mut Vec<W<'static>>) {
        self.slot(index, code);
        self.word_address(code);
        code.push(W::ArrayGet(self.array));
        self.mask(code);
        code.extend([W::I64And, W::I64Eqz]);
    }

    fn slot(&self, index: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(index),
            W::LocalGet(self.first),
            W::I32Sub,
            W::LocalTee(self.offset),
            W::I32Const(6),
            W::I32ShrU,
            W::LocalSet(self.word),
        ]);
    }

    fn word_address(&self, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(self.bits),
            W::RefCastNonNull(HeapType::Concrete(self.array)),
            W::LocalGet(self.word),
        ]);
    }

    fn mask(&self, code: &mut Vec<W<'static>>) {
        code.extend([
            W::I64Const(1),
            W::LocalGet(self.offset),
            W::I64ExtendI32U,
            W::I64Shl,
        ]);
    }
}
