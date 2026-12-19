//! The protected arrays are live. Tag and tag-file lookups use overridable
//! getters, whereas function lookup consults the field directly.
use super::{
    Class,
    Class::*,
    Op,
    emit::{cast, get},
};
use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{
    concat::word,
    documents::{nonnull, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

runtime_methods! {
    [pub(super) fn] class, name, descriptor => Op;
    (TagLibraryInfo, "<init>", "(Ljava/lang/String;Ljava/lang/String;)V") => Op::StoreFields { start: 0, count: 2 },
    (TagLibraryInfo, "getPrefixString", "()Ljava/lang/String;") => Op::Field(0),
    (TagLibraryInfo, "getURI", "()Ljava/lang/String;") => Op::Field(1),
    (TagLibraryInfo, "getTags", "()[Ljakarta/servlet/jsp/tagext/TagInfo;") => Op::Field(2),
    (TagLibraryInfo, "getTagFiles", "()[Ljakarta/servlet/jsp/tagext/TagFileInfo;") => Op::Field(3),
    (TagLibraryInfo, "getFunctions", "()[Ljakarta/servlet/jsp/tagext/FunctionInfo;") => Op::Field(4),
    (TagLibraryInfo, "getRequiredVersion", "()Ljava/lang/String;") => Op::Field(6),
    (TagLibraryInfo, "getShortName", "()Ljava/lang/String;") => Op::Field(7),
    (TagLibraryInfo, "getReliableURN", "()Ljava/lang/String;") => Op::Field(8),
    (TagLibraryInfo, "getInfoString", "()Ljava/lang/String;") => Op::Field(9),
    (TagLibraryInfo, "getTag", "(Ljava/lang/String;)Ljakarta/servlet/jsp/tagext/TagInfo;") => Op::TagLibraryCall,
    (TagLibraryInfo, "getTagFile", "(Ljava/lang/String;)Ljakarta/servlet/jsp/tagext/TagFileInfo;") => Op::TagLibraryCall,
    (TagLibraryInfo, "getFunction", "(Ljava/lang/String;)Ljakarta/servlet/jsp/tagext/FunctionInfo;") => Op::TagLibraryCall,
    (TagLibraryInfo, "getTagLibraryInfos", "()[Ljakarta/servlet/jsp/tagext/TagLibraryInfo;") => Op::Abstract,
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (item, accessor, name) = match method.name.as_str() {
        "getTag" => (TagInfo, "getTags", "getTagName"),
        "getTagFile" => (TagFileInfo, "getTagFiles", "getName"),
        "getFunction" => (FunctionInfo, "getFunctions", "getName"),
        _ => unreachable!(),
    };
    let descriptor = format!("[L{};", item.name());
    let array = l.classes.load(&descriptor)?;
    if item == FunctionInfo {
        c.extend(get(class, 4, 0));
    } else {
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Servlet(TagLibraryInfo),
                accessor,
                &format!("(){descriptor}"),
                l,
            )?),
        ]);
    }
    c.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(2),
        cast(array),
        W::ArrayLen,
        W::I32Eqz,
        W::End,
        W::If(BlockType::Empty),
    ]);
    if item == FunctionInfo {
        let (init, err) = l.standard_error();
        c.extend([
            W::Call(init),
            W::GlobalGet(err),
            W::Call(word("No functions", l)),
            W::Call(virtual_call(
                Builtin::PrintStream,
                "println",
                "(Ljava/lang/String;)V",
                l,
            )?),
        ]);
    }
    c.extend([
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::Loop(BlockType::Empty),
    ]);
    let element = || {
        [
            W::LocalGet(2),
            cast(array),
            W::LocalGet(3),
            W::ArrayGet(array),
        ]
    };
    c.extend(element());
    c.push(W::LocalSet(4));
    nonnull(4, l, c);
    c.extend([
        W::LocalGet(4),
        W::Call(virtual_call(
            Builtin::Servlet(item),
            name,
            "()Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(4),
    ]);
    nonnull(4, l, c);
    c.extend([
        W::LocalGet(4),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::If(BlockType::Empty),
    ]);
    c.extend(element());
    c.extend([
        W::Return,
        W::End,
        W::LocalGet(3),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(3),
        W::LocalGet(2),
        cast(array),
        W::ArrayLen,
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::RefNull(NULL_REF),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}
