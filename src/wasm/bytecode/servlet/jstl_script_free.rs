//! JSTL ScriptFreeTLV checks qualified JSP element names and request-time
//! attribute expressions. Counts belong to one validation, not the validator.
use super::{
    Class,
    Class::JstlScriptFree,
    Op,
    emit::{cast, get, set},
    jstl_permitted::{READER, message, scan},
};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        collections,
        concat::word,
        documents::{nonnull, virtual_call},
        exceptions::{Builtin, PAYLOAD},
        instant::static_call,
        link::{Linker, NULL_REF},
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

runtime_methods! {
    [pub(super) fn] class, name, descriptor => Op;
    (JstlScriptFree, "<init>", "()V") => Op::Noop,
    (JstlScriptFree, "setInitParameters", "(Ljava/util/Map;)V") => Op::JstlScriptFree,
    (JstlScriptFree, "validate", "(Ljava/lang/String;Ljava/lang/String;Ljakarta/servlet/jsp/tagext/PageData;)[Ljakarta/servlet/jsp/tagext/ValidationMessage;") => Op::JstlScriptFree,
}

const PARAMS: [&str; 4] = [
    "allowDeclarations",
    "allowScriptlets",
    "allowExpressions",
    "allowRTExpressions",
];
const LABELS: [&str; 4] = [
    "declaration",
    "scriptlet",
    "expression",
    "request-time attribute value",
];
const TEXT: u32 = 8;
const COUNT: u32 = 9;
const INDEX: u32 = 13;
const TEST: &str = "(Ljava/lang/String;)Z";

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if method.name == "setInitParameters" {
        // Inherited getInitParameters returns the original map. The four
        // options are snapshots, updated together after all casts succeed.
        c.extend([W::LocalGet(0), cast(class), W::LocalGet(1), set(class, 0)]);
        nonnull(1, l, c);
        let lookup = virtual_call(
            Builtin::Collections(collections::Class::Map),
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?;
        let string = l.runtime_string();
        for (i, name) in PARAMS.into_iter().enumerate() {
            let local = 2 + i as u32;
            c.extend([W::LocalGet(1), W::Call(word(name, l)), W::Call(lookup)]);
            l.checked_cast(string, local, c);
            c.push(W::LocalSet(local));
        }
        let equals = virtual_call(Builtin::String, "equalsIgnoreCase", TEST, l)?;
        for i in 0..4 {
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::Call(word("true", l)),
                W::LocalGet(2 + i),
                W::Call(equals),
                set(class, 1 + i),
            ]);
        }
        return Ok(vec![PAYLOAD; 4]);
    }

    scan(class, l, c, |l, c| {
        let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?;
        let string = "()Ljava/lang/String;";
        c.extend([
            W::Call(word("jsp", l)),
            W::LocalGet(4),
            W::Call(virtual_call(READER, "getPrefix", string, l)?),
            W::Call(equals),
            W::If(BlockType::Empty),
            W::LocalGet(4),
            W::Call(virtual_call(READER, "getLocalName", string, l)?),
            W::LocalSet(TEXT),
        ]);
        for (i, label) in LABELS[..3].iter().enumerate() {
            let i = i as u32;
            c.extend(get(class, 1 + i, 0));
            c.extend([
                W::I32Eqz,
                W::LocalGet(TEXT),
                W::Call(word(label, l)),
                W::Call(equals),
                W::I32And,
                W::If(BlockType::Empty),
                W::LocalGet(COUNT + i),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(COUNT + i),
                W::End,
            ]);
        }
        c.push(W::End);

        c.extend(get(class, 4, 0));
        c.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(4),
            W::Call(virtual_call(READER, "getAttributeCount", "()I", l)?),
            W::LocalSet(INDEX),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(4),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Sub,
            W::LocalTee(INDEX),
            W::Call(virtual_call(
                READER,
                "getAttributeValue",
                "(I)Ljava/lang/String;",
                l,
            )?),
            W::LocalTee(TEXT),
            W::Call(word("%=", l)),
            W::Call(virtual_call(Builtin::String, "startsWith", TEST, l)?),
            W::LocalGet(TEXT),
            W::Call(word("%", l)),
            W::Call(virtual_call(Builtin::String, "endsWith", TEST, l)?),
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(COUNT + 3),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(COUNT + 3),
            W::End,
            W::Br(0),
            W::End,
            W::End,
            W::End,
        ]);
        Ok(())
    })?;

    c.extend([W::RefNull(NULL_REF), W::LocalSet(TEXT)]);
    let number = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(I)Ljava/lang/String;",
        l,
    )?;
    for (i, label) in LABELS.into_iter().enumerate() {
        let count = COUNT + i as u32;
        c.extend([
            W::LocalGet(count),
            W::If(BlockType::Empty),
            W::LocalGet(TEXT),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word("JSP page contains ", l)),
            W::Else,
            W::LocalGet(TEXT),
            W::Call(word(", ", l)),
            W::Call(l.concatenate_strings(2)),
            W::End,
            W::LocalGet(count),
            W::Call(number),
            W::LocalGet(count),
            W::I32Const(1),
            W::I32Eq,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word(&format!(" {label}"), l)),
            W::Else,
            W::Call(word(&format!(" {label}s"), l)),
            W::End,
            W::Call(l.concatenate_strings(3)),
            W::LocalSet(TEXT),
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(TEXT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TEXT),
        W::Call(word(".", l)),
        W::Call(l.concatenate_strings(2)),
    ]);
    message(class, l, c)?;
    c.extend([W::End, W::RefNull(NULL_REF)]);
    let mut locals = vec![PAYLOAD; 5];
    locals.extend([ValType::I32; 5]);
    Ok(locals)
}
