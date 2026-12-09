use super::*;
use crate::wasm::bytecode::{documents::nonnull, link::NULL_REF};

use crate::wasm::bytecode::collections::{ITERATOR, set::call};

const SET: u32 = 0;
const ITER: u32 = 1;
const PARENT_KEYS: u32 = 2;
const PEEKED: u32 = 3;

pub(super) fn key_set<R: Read + Seek>(
    class: u32,
    contains: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let here = if contains { 2 } else { 1 };
    if contains {
        nonnull(1, linker, code);
    } else {
        new_set(class, 2, linker, code)?;
    }
    code.extend([
        W::LocalGet(0),
        W::LocalSet(here),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(here),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    if !contains {
        code.push(W::LocalGet(2));
    }
    code.extend([
        W::LocalGet(here),
        W::Call(bundle_call(
            class,
            ResourceBundle,
            "handleKeySet",
            KEYSET,
            linker,
        )?),
    ]);
    if contains {
        code.extend([
            W::LocalGet(1),
            W::Call(call(linker, Set, "contains", ADD)?),
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::Return,
            W::End,
        ]);
    } else {
        code.extend([W::Call(call(linker, Set, "addAll", ADD_ALL)?), W::Drop]);
    }
    code.extend(get(class, BUNDLE_PARENT, here));
    code.extend([W::LocalSet(here), W::Br(0), W::End, W::End]);
    if contains {
        code.push(W::I32Const(0));
        Ok(vec![PAYLOAD])
    } else {
        code.push(W::LocalGet(2));
        Ok(vec![PAYLOAD; 2])
    }
}

pub(super) fn local_keys<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CACHED: u32 = 1;
    const KEYS: u32 = 2;
    const KEY: u32 = 3;
    code.extend(get(class, KEY_SET, 0));
    code.extend([
        W::LocalTee(CACHED),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CACHED),
        W::Return,
        W::End,
    ]);
    new_set(class, CACHED, linker, code)?;
    code.extend([
        W::LocalGet(0),
        W::Call(bundle_call(
            class,
            ResourceBundle,
            "getKeys",
            ENUMERATION,
            linker,
        )?),
        W::LocalSet(KEYS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(KEYS),
        W::Call(call(linker, Enumeration, "hasMoreElements", HAS_NEXT)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(KEYS),
        W::Call(call(linker, Enumeration, "nextElement", NEXT)?),
    ]);
    let string = linker.runtime_string();
    linker.checked_cast(string, KEY, code);
    code.extend([
        W::LocalSet(KEY),
        W::LocalGet(0),
        W::LocalGet(KEY),
        W::Call(bundle_call(
            class,
            ResourceBundle,
            "handleGetObject",
            GET_OBJECT,
            linker,
        )?),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CACHED),
        W::LocalGet(KEY),
        W::Call(call(linker, Set, "add", ADD)?),
        W::Drop,
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    store(class, KEY_SET, CACHED, code);
    code.push(W::LocalGet(CACHED));
    Ok(vec![PAYLOAD; 3])
}

fn new_set<R: Read + Seek>(
    class: u32,
    dest: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (set, init) = constructor(class, Builtin::Collections(HashSet), "()V", linker)?;
    code.extend([W::StructNewDefault(set), W::LocalTee(dest), W::Call(init)]);
    Ok(())
}

pub(super) fn init_enumeration<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    store(class, SET, 1, code);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        W::Call(call(linker, Set, "iterator", ITERATOR)?),
        set(class, ITER),
    ]);
    store(class, PARENT_KEYS, 2, code);
    Ok(Vec::new())
}

pub(super) fn has_more<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const VALUE: u32 = 1;
    code.extend(get(class, PEEKED, 0));
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    code.extend(get(class, ITER, 0));
    code.extend([
        W::Call(call(linker, Iterator, "hasNext", HAS_NEXT)?),
        W::If(BlockType::Empty),
    ]);
    code.extend(get(class, ITER, 0));
    code.push(W::Call(call(linker, Iterator, "next", NEXT)?));
    let string = linker.runtime_string();
    linker.checked_cast(string, VALUE, code);
    code.push(W::LocalSet(VALUE));
    store(class, PEEKED, VALUE, code);
    code.extend([
        W::LocalGet(VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::Return,
        W::End,
    ]);
    code.extend(get(class, PARENT_KEYS, 0));
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    code.extend(get(class, PARENT_KEYS, 0));
    code.extend([
        W::Call(call(linker, Enumeration, "hasMoreElements", HAS_NEXT)?),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    code.extend(get(class, PARENT_KEYS, 0));
    code.push(W::Call(call(linker, Enumeration, "nextElement", NEXT)?));
    linker.checked_cast(string, VALUE, code);
    code.extend([W::RefIsNull, W::BrIf(0)]);
    code.extend(get(class, SET, 0));
    code.extend([
        W::LocalGet(VALUE),
        W::Call(call(linker, Set, "contains", ADD)?),
        W::BrIf(0),
    ]);
    store(class, PEEKED, VALUE, code);
    code.extend([W::I32Const(1), W::Return, W::End, W::End, W::I32Const(0)]);
    Ok(vec![PAYLOAD])
}

pub(super) fn next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let has_more = bundle_call(
        class,
        ResourceBundleEnumeration,
        "hasMoreElements",
        HAS_NEXT,
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(has_more),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NoSuchElementException),
    ));
    code.push(W::End);
    code.extend(get(class, PEEKED, 0));
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::RefNull(NULL_REF),
        set(class, PEEKED),
    ]);
    Ok(Vec::new())
}
