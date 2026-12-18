//! EnumMap compares ordinal slots directly, including the sentinel for a mapped null.
use super::super::map::raw_hash;
use super::*;

const INDEX: u32 = 2;
const VALUE: u32 = 3;
const KEY: u32 = 4;

fn scan(layout: Layout, code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
    ]);
    layout.length(0, code);
    code.extend([W::I32GeU, W::BrIf(1)]);
    layout.element(0, VALUES, INDEX, code);
    code.push(W::LocalSet(VALUE));
}

fn next(code: &mut Vec<W<'static>>) {
    advance(INDEX, code);
    code.extend([W::Br(0), W::End, W::End]);
}

fn reject_if(code: &mut Vec<W<'static>>) {
    code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
}

pub(super) fn hash<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const HASH: u32 = 1;
    scan(layout, code);
    code.extend([
        W::LocalGet(VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    layout.element(0, UNIVERSE, INDEX, code);
    code.extend([W::LocalSet(KEY), W::LocalGet(HASH)]);
    raw_hash(KEY, linker, code)?;
    unmask(VALUE, linker, code);
    code.push(W::LocalSet(VALUE));
    raw_hash(VALUE, linker, code)?;
    code.extend([W::I32Xor, W::I32Add, W::LocalSet(HASH), W::End]);
    next(code);
    code.push(W::LocalGet(HASH));
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD, PAYLOAD])
}

pub(super) fn equals<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(layout.map)),
        W::If(BlockType::Empty),
    ]);
    code.extend(get(layout.map, SIZE, 0));
    code.extend(get(layout.map, SIZE, 1));
    code.push(W::I32Ne);
    reject_if(code);
    code.extend(get(layout.map, KEY_CLASS, 0));
    code.extend(get(layout.map, KEY_CLASS, 1));
    code.extend([W::RefEq, W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(get(layout.map, SIZE, 0));
    code.extend([W::I32Eqz, W::Return, W::End]);
    scan(layout, code);
    layout.element(1, VALUES, INDEX, code);
    code.extend([
        W::LocalGet(VALUE),
        W::Call(objects_equal(layout.map, linker)?),
        W::I32Eqz,
    ]);
    reject_if(code);
    next(code);
    code.push(W::Else);
    let map = linker.classes.load_builtin(Builtin::Collections(Map));
    code.push(W::LocalGet(1));
    linker.type_test(map, code);
    code.push(W::I32Eqz);
    reject_if(code);
    code.extend(get(layout.map, SIZE, 0));
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_method(layout.map, Map, "size", "()I", linker)?),
        W::I32Ne,
    ]);
    reject_if(code);
    let get_value = virtual_method(layout.map, Map, "get", LOOKUP, linker)?;
    let contains = virtual_method(layout.map, Map, "containsKey", QUERY, linker)?;
    let equal = virtual_call(Builtin::Object, "equals", QUERY, linker)?;
    scan(layout, code);
    code.extend([
        W::LocalGet(VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    layout.element(0, UNIVERSE, INDEX, code);
    code.push(W::LocalSet(KEY));
    unmask(VALUE, linker, code);
    code.extend([
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(KEY),
        W::Call(get_value),
        W::RefIsNull,
        W::I32Eqz,
    ]);
    reject_if(code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(KEY),
        W::Call(contains),
        W::I32Eqz,
    ]);
    reject_if(code);
    code.extend([
        W::Else,
        W::LocalGet(VALUE),
        W::LocalGet(1),
        W::LocalGet(KEY),
        W::Call(get_value),
        W::Call(equal),
        W::I32Eqz,
    ]);
    reject_if(code);
    code.extend([W::End, W::End]);
    next(code);
    code.extend([W::End, W::I32Const(1)]);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}
