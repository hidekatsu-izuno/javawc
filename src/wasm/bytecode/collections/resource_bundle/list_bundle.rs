use super::*;
use crate::wasm::bytecode::{arrays, documents::nonnull, link::NULL_REF};

use crate::wasm::bytecode::collections::{list, set::call};

const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";

pub(super) fn lookup<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    ensure_lookup(class, linker, code)?;
    nonnull(1, linker, code);
    code.extend(get(class, LIST_LOOKUP, 0));
    code.extend([W::LocalGet(1), W::Call(call(linker, Map, "get", GET)?)]);
    Ok(Vec::new())
}

pub(super) fn keys<R: Read + Seek>(
    class: u32,
    enumerate: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    ensure_lookup(class, linker, code)?;
    let key_set = call(linker, Map, "keySet", KEYSET)?;
    if !enumerate {
        code.extend(get(class, LIST_LOOKUP, 0));
        code.push(W::Call(key_set));
        return Ok(Vec::new());
    }
    let (enumeration, init) = constructor(
        class,
        Builtin::Collections(ResourceBundleEnumeration),
        ENUM_INIT,
        linker,
    )?;
    let bundle = linker
        .classes
        .load_builtin(Builtin::Collections(ResourceBundle));
    const RESULT: u32 = 1;
    const PARENT: u32 = 2;
    code.extend([W::StructNewDefault(enumeration), W::LocalTee(RESULT)]);
    code.extend(get(class, LIST_LOOKUP, 0));
    code.push(W::Call(key_set));
    code.extend(get(bundle, BUNDLE_PARENT, 0));
    code.extend([
        W::LocalTee(PARENT),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(PARENT),
        W::Call(bundle_call(
            class,
            ResourceBundle,
            "getKeys",
            ENUMERATION,
            linker,
        )?),
        W::End,
        W::Call(init),
        W::LocalGet(RESULT),
    ]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn populate<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ROWS: u32 = 1;
    const TABLE: u32 = 2;
    const PAIR: u32 = 3;
    const KEY: u32 = 4;
    const VALUE: u32 = 5;
    const INDEX: u32 = 6;
    const COLUMN: u32 = 7;

    let references = list::arrays(linker)?;
    let contents = bundle_call(class, ListResourceBundle, "getContents", CONTENTS, linker)?;
    let (map, init) = constructor(class, Builtin::Collections(HashMap), "(I)V", linker)?;
    code.extend(get(class, LIST_LOOKUP, 0));
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(contents),
        W::LocalSet(ROWS),
    ]);
    nonnull(ROWS, linker, code);
    code.extend([
        W::StructNewDefault(map),
        W::LocalTee(TABLE),
        W::LocalGet(ROWS),
        cast(references),
        W::ArrayLen,
        W::Call(init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(ROWS),
        cast(references),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ROWS),
        cast(references),
        W::LocalGet(INDEX),
        W::ArrayGet(references),
        W::LocalSet(PAIR),
    ]);
    nonnull(PAIR, linker, code);
    let bounds = linker.exception(Builtin::ArrayIndexOutOfBoundsException);
    arrays::check_index(PAIR, COLUMN, bounds, code);
    code.extend([
        W::LocalGet(PAIR),
        cast(references),
        W::I32Const(0),
        W::ArrayGet(references),
    ]);
    let string = linker.runtime_string();
    linker.checked_cast(string, KEY, code);
    code.extend([W::Drop, W::I32Const(1), W::LocalSet(COLUMN)]);
    arrays::check_index(PAIR, COLUMN, bounds, code);
    code.extend([
        W::LocalGet(PAIR),
        cast(references),
        W::I32Const(1),
        W::ArrayGet(references),
        W::LocalSet(VALUE),
    ]);
    nonnull(KEY, linker, code);
    nonnull(VALUE, linker, code);
    code.extend([
        W::LocalGet(TABLE),
        W::LocalGet(KEY),
        W::LocalGet(VALUE),
        W::Call(call(linker, Map, "put", PUT)?),
        W::Drop,
        W::I32Const(0),
        W::LocalSet(COLUMN),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    store(class, LIST_LOOKUP, TABLE, code);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}

fn ensure_lookup<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if linker.classes.builtin(class) == Some(Builtin::Collections(PropertyResourceBundle)) {
        return Ok(());
    }
    let method = MethodRef {
        class: ListResourceBundle.name().into(),
        name: "loadLookup".into(),
        descriptor: "()V".into(),
    };
    let (load, _) = linker.special_call(class, &method, false)?;
    code.extend([W::LocalGet(0), W::Call(load)]);
    Ok(())
}
