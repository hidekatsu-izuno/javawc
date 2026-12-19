//! JSTL conditional tags inherit the first four fields from TagSupport.
use super::{
    Class,
    Class::{JspContext, JstlConditional, TagSupport},
    Op,
    emit::{cast, get, set, virtual_method},
};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        boxing::Primitive,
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

const PAGE_CONTEXT: u32 = 1;
const RESULT: u32 = 4;
const VAR: u32 = 5;
const SCOPE: u32 = 6;

runtime_methods! {
    [pub(super) fn] class, name, descriptor => Op;
    (JstlConditional, "condition", "()Z") => Op::Abstract,
    (JstlConditional, "<init>" | "release", "()V") => Op::JstlConditional,
    (JstlConditional, "doStartTag", "()I") => Op::JstlConditional,
    (JstlConditional, "setVar", "(Ljava/lang/String;)V") => Op::StoreFields {start:VAR,count:1},
    (JstlConditional, "setScope", "(Ljava/lang/String;)V") => Op::JstlConditional,
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match method.name.as_str() {
        "<init>" | "release" => {
            if method.name == "release" {
                let parent = MethodRef {
                    class: TagSupport.name().into(),
                    name: "release".into(),
                    descriptor: "()V".into(),
                };
                c.extend([
                    W::LocalGet(0),
                    W::Call(l.special_call(class, &parent, false)?.0),
                ]);
            }
            for (slot, value) in [
                (RESULT, W::I32Const(0)),
                (VAR, W::RefNull(NULL_REF)),
                (SCOPE, W::I32Const(1)),
            ] {
                c.extend([W::LocalGet(0), cast(class), value, set(class, slot)]);
            }
        }
        "setScope" => {
            nonnull(1, l, c);
            let equals = virtual_call(
                Builtin::String,
                "equalsIgnoreCase",
                "(Ljava/lang/String;)Z",
                l,
            )?;
            // An unknown name leaves the previous scope intact.
            for (i, scope) in ["page", "request", "session", "application"]
                .into_iter()
                .enumerate()
            {
                c.extend([
                    W::LocalGet(1),
                    W::Call(word(scope, l)),
                    W::Call(equals),
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(1 + i as i32),
                    set(class, SCOPE),
                    W::Return,
                    W::End,
                ]);
            }
        }
        "doStartTag" => {
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(0),
                W::Call(virtual_method(
                    class,
                    JstlConditional,
                    "condition",
                    "()Z",
                    l,
                )?),
                set(class, RESULT),
            ]);
            c.extend(get(class, VAR, 0));
            c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
            c.extend(get(class, PAGE_CONTEXT, 0));
            c.push(W::LocalSet(1));
            nonnull(1, l, c);
            c.push(W::LocalGet(1));
            c.extend(get(class, VAR, 0));
            c.extend(get(class, RESULT, 0));
            c.push(W::Call(static_call(
                class,
                Builtin::Wrapper(Primitive::Boolean),
                "valueOf",
                "(Z)Ljava/lang/Boolean;",
                l,
            )?));
            c.extend(get(class, SCOPE, 0));
            c.extend([
                W::Call(virtual_method(
                    class,
                    JspContext,
                    "setAttribute",
                    "(Ljava/lang/String;Ljava/lang/Object;I)V",
                    l,
                )?),
                W::End,
            ]);
            // Re-read the field after any application callback. The Tag
            // constants EVAL_BODY_INCLUDE and SKIP_BODY are 1 and 0.
            c.extend(get(class, RESULT, 0));
            return Ok(vec![PAYLOAD]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
