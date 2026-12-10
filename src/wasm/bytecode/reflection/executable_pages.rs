use std::ops::Range;

use wasm_encoder::{BlockType, Instruction as W};

const MAX_PAGE_OPERATORS: usize = 4096;

pub(super) struct Page {
    pub last_member: u32,
    pub function: u32,
}

impl Page {
    pub fn branch(&self, member: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(member),
            W::I32Const(self.last_member as i32),
            W::I32LeU,
            W::If(BlockType::Empty),
        ]);
    }
}

pub(in crate::wasm::bytecode) fn ranges(
    row_operators: impl IntoIterator<Item = usize>,
) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut start = 0;
    let mut end = 0;
    let mut operators = 0;
    for size in row_operators {
        if operators != 0 && size != 0 && operators + size > MAX_PAGE_OPERATORS {
            ranges.push(start..end);
            start = end;
            operators = 0;
        }
        operators += size;
        end += 1;
    }
    if !ranges.is_empty() {
        ranges.push(start..end);
    }
    ranges
}
