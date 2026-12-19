//! Translation-time attributes and validation callbacks for JSP tags.
use super::{
    Class,
    Class::*,
    Op,
    emit::{cast, get, set, virtual_method},
};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        Value, collections,
        concat::word,
        documents::{nonnull, throw, virtual_call},
        exceptions::{Builtin, PAYLOAD},
        link::{Linker, NULL_REF},
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

const TABLE: Builtin = Builtin::Collections(collections::Class::Hashtable);
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const VALID: &str = "(Ljakarta/servlet/jsp/tagext/TagData;)Z";
const STRING_ATTR: &str = "(Ljava/lang/String;)Ljava/lang/String;";

runtime_methods! {
    [pub(super) fn] class, name, descriptor => Op;
    (TagData, "<init>", "([[Ljava/lang/Object;)V") => Op::TagDataCall,
    (TagData, "<init>", "(Ljava/util/Hashtable;)V") => Op::StoreFields { start: 0, count: 1 },
    (TagData, "getId", "()Ljava/lang/String;") => Op::TagDataCall,
    (TagData, "getAttribute", "(Ljava/lang/String;)Ljava/lang/Object;") => Op::TagDataCall,
    (TagData, "setAttribute", "(Ljava/lang/String;Ljava/lang/Object;)V") => Op::TagDataCall,
    (TagData, "getAttributeString", STRING_ATTR) => Op::TagDataCall,
    (TagData, "getAttributes", "()Ljava/util/Enumeration;") => Op::TagDataCall,
    (TagExtraInfo, "<init>", "()V") => Op::Noop,
    (TagExtraInfo, "getVariableInfo", "(Ljakarta/servlet/jsp/tagext/TagData;)[Ljakarta/servlet/jsp/tagext/VariableInfo;") => Op::TagDataCall,
    (TagExtraInfo, "isValid", VALID) => Op::TagDataCall,
    (TagExtraInfo, "validate", "(Ljakarta/servlet/jsp/tagext/TagData;)[Ljakarta/servlet/jsp/tagext/ValidationMessage;") => Op::TagDataCall,
    (TagExtraInfo, "setTagInfo", "(Ljakarta/servlet/jsp/tagext/TagInfo;)V") => Op::StoreFields { start: 0, count: 1 },
    (TagExtraInfo, "getTagInfo", "()Ljakarta/servlet/jsp/tagext/TagInfo;") => Op::Field(0),
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match method.name.as_str() {
        "<init>" => return from_pairs(class, l, c),
        "getId" => c.extend([
            W::LocalGet(0),
            W::Call(word("id", l)),
            W::Call(virtual_method(
                class,
                TagData,
                "getAttributeString",
                STRING_ATTR,
                l,
            )?),
        ]),
        "getAttribute" | "getAttributeString" | "setAttribute" | "getAttributes" => {
            c.extend(get(class, 0, 0));
            match method.name.as_str() {
                "getAttributes" => c.push(W::Call(virtual_call(
                    TABLE,
                    "keys",
                    "()Ljava/util/Enumeration;",
                    l,
                )?)),
                "setAttribute" => c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(TABLE, "put", PUT, l)?),
                    W::Drop,
                ]),
                _ => {
                    c.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            TABLE,
                            "get",
                            "(Ljava/lang/Object;)Ljava/lang/Object;",
                            l,
                        )?),
                    ]);
                    if method.name == "getAttributeString" {
                        let string = l.runtime_string();
                        l.checked_cast(string, 2, c);
                        return Ok(vec![PAYLOAD]);
                    }
                }
            }
        }
        "isValid" => c.push(W::I32Const(1)),
        "getVariableInfo" => {
            let array = l
                .classes
                .load("[Ljakarta/servlet/jsp/tagext/VariableInfo;")?;
            let empty = l.builtin_global(
                "jakarta/servlet/jsp/tagext/TagExtraInfo/empty",
                Value::Ref(array),
            );
            c.extend([
                W::GlobalGet(empty),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::ArrayNewDefault(array),
                W::GlobalSet(empty),
                W::End,
                W::GlobalGet(empty),
            ]);
        }
        "validate" => {
            let (message, init) = collections::constructor(
                class,
                Builtin::Servlet(ValidationMessage),
                "(Ljava/lang/String;Ljava/lang/String;)V",
                l,
            )?;
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_method(class, TagExtraInfo, "isValid", VALID, l)?),
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::Return,
                W::End,
                W::StructNewDefault(message),
                W::LocalTee(2),
                W::LocalGet(1),
                W::Call(virtual_method(
                    class,
                    TagData,
                    "getId",
                    "()Ljava/lang/String;",
                    l,
                )?),
                W::Call(word("isValid() == false", l)),
                W::Call(init),
                W::LocalGet(2),
                W::ArrayNewFixed {
                    array_type_index: l
                        .classes
                        .load("[Ljakarta/servlet/jsp/tagext/ValidationMessage;")?,
                    array_size: 1,
                },
            ]);
            return Ok(vec![PAYLOAD]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn from_pairs<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MAP: u32 = 2;
    const INDEX: u32 = 3;
    const ROW: u32 = 4;
    const KEY: u32 = 5;
    let rows = l.classes.load("[[Ljava/lang/Object;")?;
    let row = l.classes.load("[Ljava/lang/Object;")?;
    let (table, empty) = collections::constructor(class, TABLE, "()V", l)?;
    let (_, sized) = collections::constructor(class, TABLE, "(I)V", l)?;
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::StructNewDefault(table),
        W::LocalTee(MAP),
        set(class, 0),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(MAP),
        W::Call(empty),
        W::Return,
        W::End,
        W::LocalGet(MAP),
        W::LocalGet(1),
        cast(rows),
        W::ArrayLen,
        W::Call(sized),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(1),
        cast(rows),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        cast(rows),
        W::LocalGet(INDEX),
        W::ArrayGet(rows),
        W::LocalSet(ROW),
    ]);
    nonnull(ROW, l, c);
    c.push(W::LocalGet(MAP));
    for index in [0, 1] {
        c.extend([
            W::LocalGet(ROW),
            cast(row),
            W::ArrayLen,
            W::I32Const(index),
            W::I32LeU,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
        c.extend([
            W::End,
            W::LocalGet(ROW),
            cast(row),
            W::I32Const(index),
            W::ArrayGet(row),
        ]);
        if index == 0 {
            let string = l.runtime_string();
            l.checked_cast(string, KEY, c);
        }
    }
    c.extend([
        W::Call(virtual_call(TABLE, "put", PUT, l)?),
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
}
