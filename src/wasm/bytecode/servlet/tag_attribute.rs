//! JSP 4.0 tag attribute metadata. Short constructors leave the optional
//! trailing fields at their Java defaults.
use super::{
    Class,
    Class::TagAttributeInfo,
    Op,
    emit::{cast, get},
};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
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

const STRING: &str = "()Ljava/lang/String;";
const FIND_ID: &str =
    "([Ljakarta/servlet/jsp/tagext/TagAttributeInfo;)Ljakarta/servlet/jsp/tagext/TagAttributeInfo;";
const FULL: &str = "(Ljava/lang/String;ZLjava/lang/String;ZZLjava/lang/String;ZZLjava/lang/String;Ljava/lang/String;)V";

runtime_methods! {
    [pub(super) fn] class, name, descriptor => Op;
    (TagAttributeInfo, "<init>", "(Ljava/lang/String;ZLjava/lang/String;Z)V") => Op::StoreFields { start: 0, count: 4 },
    (TagAttributeInfo, "<init>", "(Ljava/lang/String;ZLjava/lang/String;ZZ)V") => Op::StoreFields { start: 0, count: 5 },
    (TagAttributeInfo, "<init>", FULL) => Op::StoreFields { start: 0, count: 10 },
    (TagAttributeInfo, "getName", STRING) => Op::Field(0),
    (TagAttributeInfo, "isRequired", "()Z") => Op::Field(1),
    (TagAttributeInfo, "getTypeName", STRING) => Op::Field(2),
    (TagAttributeInfo, "canBeRequestTime", "()Z") => Op::Field(3),
    (TagAttributeInfo, "isFragment", "()Z") => Op::Field(4),
    (TagAttributeInfo, "getDescription", STRING) => Op::Field(5),
    (TagAttributeInfo, "isDeferredValue", "()Z") => Op::Field(6),
    (TagAttributeInfo, "isDeferredMethod", "()Z") => Op::Field(7),
    (TagAttributeInfo, "getExpectedTypeName", STRING) => Op::Field(8),
    (TagAttributeInfo, "getMethodSignature", STRING) => Op::Field(9),
    (TagAttributeInfo, "getIdAttribute", FIND_ID) => Op::TagAttributeCall,
    (TagAttributeInfo, "toString", STRING) => Op::TagAttributeCall,
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if method.name == "toString" {
        // The API uses the stored fields (not overridden getters) and
        // excludes description. Its last field also has a trailing space.
        for (index, label) in [
            (0, "name = "),
            (2, "type = "),
            (3, "reqTime = "),
            (1, "required = "),
            (4, "fragment = "),
            (6, "deferredValue = "),
            (7, "deferredMethod = "),
            (8, "expectedTypeName = "),
            (9, "methodSignature = "),
        ] {
            let descriptor = match index {
                0 | 2 | 8 | 9 => "(Ljava/lang/Object;)Ljava/lang/String;",
                _ => "(Z)Ljava/lang/String;",
            };
            c.push(W::Call(word(label, l)));
            c.extend(get(class, index, 0));
            c.extend([
                W::Call(static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    descriptor,
                    l,
                )?),
                W::Call(word(" ", l)),
            ]);
        }
        c.push(W::Call(l.concatenate_strings(27)));
        return Ok(vec![]);
    }

    let array = l
        .classes
        .load("[Ljakarta/servlet/jsp/tagext/TagAttributeInfo;")?;
    nonnull(0, l, c);
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(0),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        cast(array),
        W::LocalGet(1),
        W::ArrayGet(array),
        W::LocalSet(2),
    ]);
    nonnull(2, l, c);
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Servlet(TagAttributeInfo),
            "getName",
            STRING,
            l,
        )?),
        W::LocalSet(2),
    ]);
    nonnull(2, l, c);
    c.extend([
        W::LocalGet(2),
        W::Call(word("id", l)),
        W::Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(array),
        W::LocalGet(1),
        W::ArrayGet(array),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(1),
        W::Br(0),
        W::End,
        W::End,
        W::RefNull(NULL_REF),
    ]);
    Ok(vec![ValType::I32, PAYLOAD])
}
