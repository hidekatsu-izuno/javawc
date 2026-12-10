//! ArrayList removeAll and retainAll compact survivors, including on Java exceptions.

use super::*;

const ROOT: u32 = 0;
const COLLECTION: u32 = 1;
const READ: u32 = 2;
const END: u32 = 3;
const STORAGE: u32 = 4;
const WRITE: u32 = 5;
const CURRENT: u32 = 6;
const FAILURE: u32 = 7;
const CAPACITY: u32 = 8;

pub(in crate::wasm::bytecode::collections::list) fn emit_range<R: Read + Seek>(
    layout: Layout,
    retain: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Layout { class, array } = layout;
    let java8 = linker.classes.target_release() == 8;
    let contains = call(linker, Collection, "contains", ADD)?;
    nonnull(COLLECTION, linker, code);
    code.extend(get(class, ELEMENTS, ROOT));
    code.push(W::LocalSet(STORAGE));
    if java8 {
        capacity(array, STORAGE, 0, code);
        code.push(W::LocalSet(CAPACITY));
        code.extend([W::LocalGet(READ), W::LocalSet(WRITE)]);
    } else {
        // Skip the unchanged prefix before starting the in-place compaction.
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(READ),
            W::LocalGet(END),
            W::I32GeU,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
        test(array, contains, retain, code);
        code.extend([W::I32Eqz, W::BrIf(1)]);
        advance(code);
        code.extend([
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(READ),
            W::LocalSet(WRITE),
        ]);
        advance(code);
    }

    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    code.push(W::LocalGet(READ));
    if java8 {
        code.extend(get(class, SIZE, ROOT));
    } else {
        code.push(W::LocalGet(END));
    }
    code.extend([W::I32GeU, W::BrIf(1)]);
    if java8 {
        code.extend([
            W::LocalGet(READ),
            W::LocalGet(CAPACITY),
            W::I32GeU,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ArrayIndexOutOfBoundsException),
        ));
        code.push(W::End);
    }
    test(array, contains, retain, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(STORAGE),
        cast(array),
        W::LocalGet(WRITE),
    ]);
    if java8 {
        code.extend(element(array));
    } else {
        code.push(W::LocalGet(CURRENT));
    }
    code.extend([
        W::ArraySet(array),
        W::LocalGet(WRITE),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(WRITE),
        W::End,
    ]);
    advance(code);
    code.extend([W::Br(0), W::End, W::End, W::Br(2)]);
    exceptions::close_catch(code);
    code.extend([W::LocalSet(FAILURE), W::End]);

    // The unread suffix includes the failing element if contains threw.
    // Preserve it while committing the removals that preceded the failure.
    code.extend([
        W::LocalGet(READ),
        W::LocalGet(WRITE),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    if !java8 {
        mark_changed(class, code);
    }
    code.extend([
        W::LocalGet(ROOT),
        W::LocalGet(STORAGE),
        W::LocalGet(WRITE),
        W::LocalGet(READ),
        W::Call(linker.list_helper(Helper::CloseGap)),
    ]);
    if java8 {
        mark_changed(class, code);
    }
    code.extend([
        W::End,
        W::LocalGet(FAILURE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(TAG),
        W::End,
        W::LocalGet(WRITE),
        W::LocalGet(READ),
        W::I32Sub,
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, ValType::I32])
}

fn test(array: u32, contains: u32, retain: bool, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(COLLECTION));
    code.extend(element(array));
    code.extend([W::LocalTee(CURRENT), W::Call(contains)]);
    if !retain {
        code.push(W::I32Eqz);
    }
}

fn element(array: u32) -> [W<'static>; 4] {
    [
        W::LocalGet(STORAGE),
        cast(array),
        W::LocalGet(READ),
        W::ArrayGet(array),
    ]
}

fn advance(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(READ),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(READ),
    ]);
}

fn mark_changed(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(ROOT), cast(class)]);
    code.extend(get(class, MOD_COUNT, ROOT));
    code.extend([
        W::LocalGet(READ),
        W::LocalGet(WRITE),
        W::I32Sub,
        W::I32Add,
        set(class, MOD_COUNT),
    ]);
}
