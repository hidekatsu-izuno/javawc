//! User-supplied language aliases. Keep collection calls and the identity of
//! unmapped LanguageRange objects in the guest.
use super::super::{constructor, sorted_set::invoke};
use super::*;
use crate::wasm::bytecode::documents::virtual_call;
use Class::{ArrayList, Collection, Iterator, List, Map};

const RANGES: u32 = 0;
const MAP: u32 = 1;
const KEYS: u32 = 2;
const INDICES: u32 = 3;
const RESULT: u32 = 4;
const ORIGINAL: u32 = 5;
const KEY: u32 = 6;
const SUFFIX: u32 = 7;
const ITER: u32 = 8;
const ALIAS: u32 = 9;
const NEW: u32 = 10;
const TEMP: u32 = 11;
const INDEX: u32 = 12;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    parse: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if parse {
        let owner = Builtin::Collections(LanguageRange);
        let mut call = |name: &str, descriptor: &str| {
            linker.call(
                class,
                &MethodRef {
                    class: owner.name().into(),
                    name: name.into(),
                    descriptor: descriptor.into(),
                },
                false,
            )
        };
        code.extend([
            W::LocalGet(0),
            W::Call(call("parse", "(Ljava/lang/String;)Ljava/util/List;")?),
            W::LocalGet(1),
            W::Call(call(
                "mapEquivalents",
                "(Ljava/util/List;Ljava/util/Map;)Ljava/util/List;",
            )?),
        ]);
        return Ok(Vec::new());
    }

    let string = linker.runtime_string();
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let ints = linker.classes.load("[I")?;
    let (range, init) = constructor(
        class,
        Builtin::Collections(LanguageRange),
        "(Ljava/lang/String;D)V",
        linker,
    )?;
    let (list, copy) = constructor(
        class,
        Builtin::Collections(ArrayList),
        "(Ljava/util/Collection;)V",
        linker,
    )?;
    let add = invoke(ArrayList, "add", "(Ljava/lang/Object;)Z", linker)?;
    nonnull(RANGES, linker, code);
    code.extend([
        W::I32Const(0),
        W::I32Const(0),
        W::ArrayNewDefault(objects),
        W::I32Const(0),
        W::StructNew(list),
        W::LocalSet(RESULT),
        W::LocalGet(RANGES),
        W::Call(invoke(Collection, "isEmpty", "()Z", linker)?),
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        W::Return,
        W::End,
        W::LocalGet(MAP),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(MAP),
        W::Call(invoke(Map, "isEmpty", "()Z", linker)?),
        W::End,
        W::If(BlockType::Empty),
        W::StructNewDefault(list),
        W::LocalTee(RESULT),
        W::LocalGet(RANGES),
        W::Call(copy),
        W::LocalGet(RESULT),
        W::Return,
        W::End,
        W::LocalGet(MAP),
        W::Call(invoke(Map, "keySet", "()Ljava/util/Set;", linker)?),
        W::LocalSet(KEYS),
    ]);
    matching::snapshot(KEYS, string, TEMP, linker, code)?;
    matching::snapshot(RANGES, range, TEMP, linker, code)?;
    code.extend([
        W::LocalGet(KEYS),
        cast(objects),
        W::LocalGet(RANGES),
        cast(objects),
        W::LocalGet(RANGES),
        cast(objects),
        W::ArrayLen,
        W::ArrayNewDefault(ints),
        W::LocalTee(INDICES),
        cast(ints),
        W::Call(linker.import(Import::LocaleRangeKeys)),
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(RANGES),
        cast(objects),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(RANGES),
        cast(objects),
        W::LocalGet(INDEX),
        W::ArrayGet(objects),
        W::LocalSet(ORIGINAL),
        W::LocalGet(INDICES),
        cast(ints),
        W::LocalGet(INDEX),
        W::ArrayGet(ints),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        W::LocalGet(ORIGINAL),
        W::Call(add),
        W::Drop,
        W::Else,
        W::LocalGet(KEYS),
        cast(objects),
        W::LocalGet(INDICES),
        cast(ints),
        W::LocalGet(INDEX),
        W::ArrayGet(ints),
        W::ArrayGet(objects),
        W::LocalSet(KEY),
        W::LocalGet(MAP),
        W::LocalGet(KEY),
        W::Call(invoke(
            Map,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?),
    ]);
    let aliases = linker.classes.load_builtin(Builtin::Collections(List));
    linker.checked_cast(aliases, TEMP, code);
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(get(range, 0, ORIGINAL));
    code.extend([
        W::LocalGet(KEY),
        W::Call(virtual_call(Builtin::String, "length", "()I", linker)?),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(SUFFIX),
        W::LocalGet(TEMP),
        W::Call(invoke(
            Collection,
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?),
        W::LocalSet(ITER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(invoke(Iterator, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(invoke(Iterator, "next", "()Ljava/lang/Object;", linker)?),
    ]);
    linker.checked_cast(string, ALIAS, code);
    code.push(W::Drop);
    nonnull(ALIAS, linker, code);
    // Reuse the constructor's lowercase conversion and validation. Range
    // suffixes are already normalized, and aliases are never remapped.
    code.extend([
        W::StructNewDefault(range),
        W::LocalTee(NEW),
        W::LocalGet(ALIAS),
        W::LocalGet(SUFFIX),
        W::Call(linker.concatenate_strings(2)),
    ]);
    code.extend(get(range, 1, ORIGINAL));
    code.extend([
        W::Call(init),
        W::LocalGet(RESULT),
        W::LocalGet(NEW),
        W::Call(add),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(RESULT),
    ]);
    let mut locals = vec![PAYLOAD; (INDEX - KEYS) as usize];
    locals.push(ValType::I32);
    Ok(locals)
}
