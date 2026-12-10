//! ConcurrentMap defaults built on the implementation's atomic conditional updates.

use super::*;
use crate::wasm::bytecode::{
    documents::virtual_call,
    sam::{BI_CONSUMER, BI_FUNCTION, FUNCTION, Sam},
};

const KEY: u32 = 1;
const VALUE: u32 = 2;
const ACTION_MAP: u32 = 0;
const ACTION_FUNCTION: u32 = 1;

pub(super) fn get_or_default<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CURRENT: u32 = 3;
    let get = method(class, "get", GET, linker)?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(KEY),
        W::Call(get),
        W::LocalTee(CURRENT),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(VALUE),
        W::Else,
        W::LocalGet(CURRENT),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

pub(super) fn compute<R: Read + Seek>(
    class: u32,
    operation: Compute,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let merge = operation == Compute::Merge;
    let callback = if merge { 3 } else { 2 };
    let current = callback + 1;
    let result = current + 1;
    let java8_compute = operation == Compute::Always && linker.classes.target_release() == 8;
    if operation != Compute::Always || java8_compute {
        nonnull(callback, linker, code);
    }
    if merge {
        nonnull(VALUE, linker, code);
    }
    let get = method(class, "get", GET, linker)?;
    let insert = method(class, "putIfAbsent", PAIR, linker)?;
    code.extend([W::LocalGet(0), W::LocalGet(KEY), W::Call(get)]);
    if operation == Compute::Absent {
        let apply = callback_call(FUNCTION, linker)?;
        code.extend([
            W::LocalTee(current),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(callback),
            W::LocalGet(KEY),
            W::Call(apply),
            W::LocalTee(result),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(result),
            W::Return,
            W::End,
            W::LocalGet(0),
            W::LocalGet(KEY),
            W::LocalGet(result),
            W::Call(insert),
            W::LocalTee(current),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(result),
            W::Return,
            W::End,
            W::End,
            W::LocalGet(current),
        ]);
        return Ok(vec![PAYLOAD; 2]);
    }

    let apply = callback_call(BI_FUNCTION, linker)?;
    let remove = method(class, "remove", MATCH, linker)?;
    let replace = method(class, "replace", REPLACE, linker)?;
    code.extend([W::LocalSet(current), W::Loop(BlockType::Empty)]);
    if operation == Compute::Present {
        code.extend([
            W::LocalGet(current),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
    }
    if merge {
        code.extend([
            W::LocalGet(current),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(VALUE),
            W::Else,
            W::LocalGet(callback),
            W::LocalGet(current),
            W::LocalGet(VALUE),
            W::Call(apply),
            W::End,
        ]);
    } else {
        code.extend([
            W::LocalGet(callback),
            W::LocalGet(KEY),
            W::LocalGet(current),
            W::Call(apply),
        ]);
    }
    code.push(W::LocalSet(result));

    if operation != Compute::Present {
        code.extend([
            W::LocalGet(current),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(result),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        if java8_compute {
            let contains = method(class, "containsKey", HAS, linker)?;
            code.extend([
                W::LocalGet(0),
                W::LocalGet(KEY),
                W::Call(contains),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::Return,
                W::End,
            ]);
        } else {
            code.extend([W::RefNull(NULL_REF), W::Return]);
        }
        code.extend([
            W::Else,
            W::LocalGet(0),
            W::LocalGet(KEY),
            W::LocalGet(result),
            W::Call(insert),
            W::LocalTee(current),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(result),
            W::Return,
            W::End,
            // putIfAbsent returned the competing value. Use it in the next
            // callback without another get.
            W::Br(2),
            W::End,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(result),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(0),
        W::LocalGet(KEY),
        W::LocalGet(current),
        W::Call(remove),
        W::Else,
        W::LocalGet(0),
        W::LocalGet(KEY),
        W::LocalGet(current),
        W::LocalGet(result),
        W::Call(replace),
        W::End,
        W::If(BlockType::Empty),
        W::LocalGet(result),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::LocalGet(KEY),
        W::Call(get),
        W::LocalSet(current),
        W::Br(0),
        W::End,
        W::Unreachable,
    ]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn for_each<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITER: u32 = 2;
    const ENTRY: u32 = 3;
    const ENTRY_KEY: u32 = 4;
    const ENTRY_VALUE: u32 = 5;
    const ERROR: u32 = 6;
    nonnull(1, linker, code);
    let (has_next, next) = views::iter_entries(class, ITER, linker, code)?;
    let entry = linker.classes.load_builtin(Builtin::Collections(MapEntry));
    let get_key = virtual_method(class, MapEntry, "getKey", NEXT, linker)?;
    let get_value = virtual_method(class, MapEntry, "getValue", NEXT, linker)?;
    let accept = callback_call(BI_CONSUMER, linker)?;
    let stale = linker.exception(Builtin::IllegalStateException);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(next),
    ]);
    linker.checked_cast(entry, ENTRY, code);
    code.extend([W::LocalSet(ENTRY), W::Block(BlockType::Empty)]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(ENTRY),
        W::Call(get_key),
        W::LocalSet(ENTRY_KEY),
        W::LocalGet(ENTRY),
        W::Call(get_value),
        W::LocalSet(ENTRY_VALUE),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(ERROR),
        W::RefTestNonNull(HeapType::Concrete(stale)),
        W::BrIf(1),
        W::LocalGet(ERROR),
        W::Throw(TAG),
        W::End,
        W::LocalGet(1),
        W::LocalGet(ENTRY_KEY),
        W::LocalGet(ENTRY_VALUE),
        W::Call(accept),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![PAYLOAD; 5])
}

pub(super) fn replace_all<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    let action = linker.builtin_instance(Builtin::Collections(ConcurrentReplaceAllAction));
    let visit = method(class, "forEach", FOR_EACH, linker)?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(0),
        W::LocalGet(1),
        W::StructNew(action),
        W::Call(visit),
    ]);
    Ok(Vec::new())
}

pub(super) fn replace_entry<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MAP: u32 = 3;
    const FUNCTION: u32 = 4;
    let apply = callback_call(BI_FUNCTION, linker)?;
    let replace = method(class, "replace", REPLACE, linker)?;
    let get = method(class, "get", GET, linker)?;
    read(class, ACTION_MAP, 0, code);
    code.push(W::LocalSet(MAP));
    read(class, ACTION_FUNCTION, 0, code);
    code.extend([
        W::LocalSet(FUNCTION),
        W::Loop(BlockType::Empty),
        W::LocalGet(MAP),
        W::LocalGet(KEY),
        W::LocalGet(VALUE),
        W::LocalGet(FUNCTION),
        W::LocalGet(KEY),
        W::LocalGet(VALUE),
        W::Call(apply),
        W::Call(replace),
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(MAP),
        W::LocalGet(KEY),
        W::Call(get),
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
    ]);
    Ok(vec![PAYLOAD; 2])
}

fn method<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    virtual_method(class, ConcurrentMap, name, descriptor, linker)
}

fn callback_call<R: Read + Seek>(sam: Sam, linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(Builtin::Sam(sam), sam.method, sam.descriptor, linker)
}
