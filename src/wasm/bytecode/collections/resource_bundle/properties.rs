use super::*;
use wasm_encoder::RefType;

use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        collections::{list, set::call},
        documents::{nonnull, read_stream},
        exceptions::io,
        link::NULL_REF,
    },
};

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    characters: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INPUT: u32 = 1;
    const BUFFER: u32 = 2;
    const PAIRS: u32 = 5;
    const STATUS: u32 = 6;
    const ERROR: u32 = 9;

    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let array = list::arrays(linker)?;
    // Archive and loader factories also call this constructor directly.
    if linker.classes.target_release() >= 9 {
        code.push(W::Call(linker.initialize(class)));
    }
    nonnull(INPUT, linker, code);
    read_stream(INPUT, BUFFER, characters, linker, code)?;
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(concat::word("", linker)),
        cast(string),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::I32Const(i32::from(characters)),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::PropertyBundleEntries)),
        W::LocalSet(PAIRS),
        W::LocalTee(STATUS),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::Call(concat::word("Malformed \\uxxxx encoding.", linker)),
        W::LocalSet(ERROR),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IllegalArgumentException),
        W::RefNull(NULL_REF),
        W::LocalGet(ERROR),
        false,
    ));
    code.extend([
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(STATUS),
        W::If(BlockType::Empty),
    ]);
    let (exception, init) = constructor(
        class,
        Builtin::IoException(io::Class::MalformedInput),
        "(I)V",
        linker,
    )?;
    code.extend([
        W::StructNewDefault(exception),
        W::LocalTee(ERROR),
        W::LocalGet(STATUS),
        W::Call(init),
        W::LocalGet(ERROR),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    populate(class, 0, PAIRS, 7, 8, linker, code)?;
    Ok(vec![
        PAYLOAD,
        ValType::Ref(RefType::EXTERNREF),
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}

pub(super) fn populate<R: Read + Seek>(
    class: u32,
    receiver: u32,
    pairs: u32,
    table: u32,
    index: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = list::arrays(linker)?;
    let (map, init) = constructor(class, Builtin::Collections(HashMap), "()V", linker)?;
    let put = call(
        linker,
        Map,
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
    )?;
    code.extend([
        W::StructNewDefault(map),
        W::LocalTee(table),
        W::Call(init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(pairs),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(table),
        W::LocalGet(pairs),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalGet(pairs),
        cast(array),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::ArrayGet(array),
        W::Call(put),
        W::Drop,
        W::LocalGet(index),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    code.extend([
        W::LocalGet(receiver),
        cast(class),
        W::LocalGet(table),
        set(class, LIST_LOOKUP),
    ]);
    Ok(())
}
