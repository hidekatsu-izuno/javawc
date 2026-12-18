//! Scan with Java predicates before changing the ArrayList backing array.

use super::*;
use crate::wasm::bytecode::collections::removal_marks::RemovalMarks;

const ROOT: u32 = 0;
const PREDICATE: u32 = 1;
const READ: u32 = 2;
const END: u32 = 3;
const EXPECTED: u32 = 4;
const STORAGE: u32 = 5;
const FIRST_REMOVED: u32 = 6;
const OFFSET: u32 = 7;
const WORD: u32 = 8;
const MARKS: u32 = 9;
const WRITE: u32 = 10;

pub(in crate::wasm::bytecode::collections::list) fn emit_range<R: Read + Seek>(
    layout: Layout,
    membership: Option<bool>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Layout { class, array } = layout;
    let marks = RemovalMarks {
        array: linker.classes.load("[J")?,
        first: FIRST_REMOVED,
        bits: MARKS,
        offset: OFFSET,
        word: WORD,
    };
    let test = if membership.is_some() {
        call(linker, Collection, "contains", ADD)?
    } else {
        invoke(linker, "java/util/function/Predicate", "test", ADD, true)?
    };
    let java8 = linker.classes.target_release() == 8;
    nonnull(PREDICATE, linker, code);
    code.extend(get(class, MOD_COUNT, ROOT));
    code.push(W::LocalSet(EXPECTED));
    code.extend(get(class, ELEMENTS, ROOT));
    code.push(W::LocalSet(STORAGE));

    // Evaluate in the original range. Allocate one bit per remaining element
    // when the predicate first matches.
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    end_of_range(code);
    if java8 {
        code.extend(get(class, MOD_COUNT, ROOT));
        code.extend([W::LocalGet(EXPECTED), W::I32Ne, W::BrIf(1)]);
    }
    code.extend([
        W::LocalGet(PREDICATE),
        W::LocalGet(STORAGE),
        cast(array),
        W::LocalGet(READ),
        W::ArrayGet(array),
        W::Call(test),
    ]);
    if membership == Some(true) {
        code.push(W::I32Eqz);
    }
    code.push(W::If(BlockType::Empty));
    marks.mark(READ, END, code);
    code.push(W::End);
    advance(READ, code);
    code.extend([W::Br(0), W::End, W::End]);
    check_modification(class, ROOT, EXPECTED, linker, code);
    code.extend([
        W::LocalGet(MARKS),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    if !java8 {
        increment(class, MOD_COUNT, ROOT, code);
    }

    // Keep the surviving elements in order, then copy the suffix once.
    code.extend([
        W::LocalGet(FIRST_REMOVED),
        W::LocalTee(READ),
        W::LocalSet(WRITE),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    end_of_range(code);
    marks.is_clear(READ, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(STORAGE),
        cast(array),
        W::LocalGet(WRITE),
        W::LocalGet(STORAGE),
        cast(array),
        W::LocalGet(READ),
        W::ArrayGet(array),
        W::ArraySet(array),
    ]);
    advance(WRITE, code);
    code.push(W::End);
    advance(READ, code);
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(ROOT),
        W::LocalGet(STORAGE),
        W::LocalGet(WRITE),
        W::LocalGet(END),
        W::Call(linker.list_helper(
            if linker.classes.builtin(class) == Some(Builtin::Collections(Vector)) {
                Helper::VectorCloseGap
            } else {
                Helper::CloseGap
            },
        )),
    ]);
    if java8 {
        increment(class, MOD_COUNT, ROOT, code);
    }
    code.extend([W::LocalGet(WRITE), W::LocalGet(END), W::I32Sub]);
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
    ])
}

fn end_of_range(code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(READ), W::LocalGet(END), W::I32GeU, W::BrIf(1)]);
}

fn advance(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
    ]);
}
