//! System property readers on the primitive wrapper classes.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::bytecode::{
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD, TAG},
    instant::static_call,
    link::{Linker, NULL_REF},
};

use super::Primitive;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum DefaultValue {
    Missing,
    Primitive,
    Boxed,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Boolean,
    Number(Primitive, DefaultValue),
}

impl Method {
    pub(super) fn find(primitive: Primitive, name: &str, descriptor: &str) -> Option<Self> {
        use DefaultValue::{Boxed, Missing};
        let default = match (primitive, name, descriptor) {
            (Primitive::Boolean, "getBoolean", "(Ljava/lang/String;)Z") => {
                return Some(Self::Boolean);
            }
            (Primitive::Int, "getInteger", "(Ljava/lang/String;)Ljava/lang/Integer;")
            | (Primitive::Long, "getLong", "(Ljava/lang/String;)Ljava/lang/Long;") => Missing,
            (Primitive::Int, "getInteger", "(Ljava/lang/String;I)Ljava/lang/Integer;")
            | (Primitive::Long, "getLong", "(Ljava/lang/String;J)Ljava/lang/Long;") => {
                DefaultValue::Primitive
            }
            (
                Primitive::Int,
                "getInteger",
                "(Ljava/lang/String;Ljava/lang/Integer;)Ljava/lang/Integer;",
            )
            | (
                Primitive::Long,
                "getLong",
                "(Ljava/lang/String;Ljava/lang/Long;)Ljava/lang/Long;",
            ) => Boxed,
            _ => return None,
        };
        Some(Self::Number(primitive, default))
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Boolean => {
                value(class, linker, code)?;
                let parse = static_call(
                    class,
                    Builtin::Wrapper(Primitive::Boolean),
                    "parseBoolean",
                    "(Ljava/lang/String;)Z",
                    linker,
                )?;
                code.push(W::Call(parse));
                Ok(vec![])
            }
            Self::Number(primitive, default) => {
                let scratch = if matches!(default, DefaultValue::Missing) {
                    1
                } else {
                    2
                };
                let wrapper = Builtin::Wrapper(primitive);
                let descriptor = format!("(Ljava/lang/String;)L{};", primitive.wrapper());
                let decode = static_call(class, wrapper, "decode", &descriptor, linker)?;
                code.push(W::Block(BlockType::Empty));
                value(class, linker, code)?;
                code.extend([W::LocalTee(scratch), W::RefIsNull, W::BrIf(0)]);
                exceptions::open_catch(code);
                code.extend([W::LocalGet(scratch), W::Call(decode), W::Return]);
                exceptions::close_catch(code);
                let failure = linker.exception(Builtin::NumberFormatException);
                code.extend([
                    W::LocalTee(scratch),
                    W::RefTestNonNull(HeapType::Concrete(failure)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(scratch),
                    W::Throw(TAG),
                    W::End,
                    W::End,
                ]);
                match default {
                    DefaultValue::Missing => code.push(W::RefNull(NULL_REF)),
                    DefaultValue::Boxed => code.push(W::LocalGet(1)),
                    DefaultValue::Primitive => {
                        code.extend([W::LocalGet(1), W::Call(linker.wrapper_factory(primitive))])
                    }
                }
                Ok(vec![PAYLOAD])
            }
        }
    }
}

fn value<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let empty = virtual_call(Builtin::String, "isEmpty", "()Z", linker)?;
    let get = static_call(
        class,
        Builtin::System,
        "getProperty",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(0),
        W::Call(empty),
        W::End,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(0),
        W::Call(get),
        W::End,
    ]);
    Ok(())
}
