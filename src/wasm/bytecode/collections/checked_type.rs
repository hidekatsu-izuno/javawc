//! Runtime Class checks shared by dynamically checked collection views.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W};

use crate::wasm::bytecode::{
    concat,
    documents::virtual_call,
    exceptions::{self, Builtin, TAG},
    link::{Linker, NULL_REF},
};

const CLASS: &str = "()Ljava/lang/Class;";
const TEXT: &str = "()Ljava/lang/String;";
const TYPE_TEST: &str = "(Ljava/lang/Object;)Z";

pub(super) fn insert<R: Read + Seek>(
    value: u32,
    expected: u32,
    location: &'static str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(value),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(expected),
        W::LocalGet(value),
        W::Call(virtual_call(
            Builtin::Class,
            "isInstance",
            TYPE_TEST,
            linker,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let class_text = virtual_call(Builtin::Class, "toString", TEXT, linker)?;
    code.extend([
        W::Call(concat::word("Attempt to insert ", linker)),
        W::LocalGet(value),
        W::Call(virtual_call(Builtin::Object, "getClass", CLASS, linker)?),
        W::Call(class_text),
        W::Call(concat::word(location, linker)),
        W::LocalGet(expected),
        W::Call(class_text),
        W::Call(linker.concatenate_strings(4)),
        W::LocalSet(expected + 1),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::ClassCastException),
        W::RefNull(NULL_REF),
        W::LocalGet(expected + 1),
        false,
    ));
    code.extend([W::Throw(TAG), W::End, W::End]);
    Ok(())
}
