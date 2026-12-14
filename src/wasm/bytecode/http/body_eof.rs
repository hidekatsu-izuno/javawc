//! Throwable construction shared by buffered, Flow, and stream response failures.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::http_body_eof as abi,
        bytecode::{
            classes::OBJECT,
            concat,
            exceptions::{self, Builtin, PAYLOAD},
            link::{Linker, NULL_REF},
        },
    },
};

pub(super) fn throwable<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(0),
        W::I32Const(abi::UNPROCESSED),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(super::super::emit::unprocessed(linker));
    code.extend([W::Return, W::End]);
    let long_text = linker.call(
        OBJECT,
        &MethodRef {
            class: "java/lang/String".into(),
            name: "valueOf".into(),
            descriptor: "(J)Ljava/lang/String;".into(),
        },
        false,
    )?;
    let eof = linker.exception(Builtin::EOFException);
    let cause_message = concat::word("EOF reached while reading", linker);
    code.extend(exceptions::new_throwable(
        eof,
        W::RefNull(NULL_REF),
        W::Call(cause_message),
        false,
    ));
    let class = linker.exception(Builtin::IOException);
    let [_, suppressed, _, flags, trace, make] =
        exceptions::new_throwable(class, W::Nop, W::Nop, true);
    code.extend([
        suppressed,
        W::LocalGet(0),
        W::I32Const(abi::FIXED),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("fixed content-length: ", linker)),
        W::LocalGet(1),
        W::Call(long_text),
        W::Call(concat::word(", bytes received: ", linker)),
        W::LocalGet(2),
        W::Call(long_text),
        W::Call(linker.concatenate_strings(4)),
        W::Else,
        W::Call(concat::word(
            "chunked transfer encoding, state: READING_DATA",
            linker,
        )),
        W::End,
        flags,
        trace,
        make,
    ]);
    Ok(())
}
