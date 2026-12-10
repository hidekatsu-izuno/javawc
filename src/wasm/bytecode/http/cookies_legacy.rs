//! The immutable, case-sensitive header map passed to URLConnection cookie handlers.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W};

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{collections, link::Linker},
};

use super::{cast, new_collection, virtual_call};

pub(super) fn map<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    // The legacy callback receives alternating Java String keys and immutable
    // lists, including the null key used for the HTTP status line.
    const ENTRIES: u32 = 2;
    const INDEX: u32 = 12;
    const MAP: u32 = 5;
    let (map, constructor) = new_collection(0, collections::Class::LinkedHashMap, linker)?;
    let wrap = linker.call(
        0,
        &MethodRef {
            class: collections::Class::Collections.name().into(),
            name: "unmodifiableMap".into(),
            descriptor: "(Ljava/util/Map;)Ljava/util/Map;".into(),
        },
        false,
    )?;
    let put = virtual_call(
        linker,
        "java/util/Map",
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        true,
    )?;
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    code.extend([
        W::StructNewDefault(map),
        W::LocalTee(MAP),
        W::Call(constructor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(ENTRIES),
        cast(objects),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(MAP),
        W::LocalGet(ENTRIES),
        cast(objects),
        W::LocalGet(INDEX),
        W::ArrayGet(objects),
        W::LocalGet(ENTRIES),
        cast(objects),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::ArrayGet(objects),
        W::Call(put),
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(MAP),
        W::Call(wrap),
    ]);
    Ok(())
}
