//! Java exceptions for observed HTTP/1 chunk control failures.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::http_chunk_control as abi,
        bytecode::{
            classes::OBJECT,
            concat,
            exceptions::{self, Builtin},
            link::{Linker, NULL_REF},
        },
    },
};

pub(super) fn throwable<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    for (kind, exception, message) in [
        (
            abi::LENGTH_EOF,
            Builtin::IOException,
            "chunked transfer encoding, state: READING_LENGTH",
        ),
        (
            abi::INVALID_HEADER,
            Builtin::IOException,
            "invalid chunk header",
        ),
        (abi::EXPECTED_CR, Builtin::ProtocolException, "CR expected"),
        (abi::EXPECTED_LF, Builtin::ProtocolException, "LF expected"),
    ] {
        code.extend([
            W::LocalGet(0),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        let cause = if kind == abi::LENGTH_EOF {
            let eof = linker.exception(Builtin::EOFException);
            let message = concat::word("EOF reached while reading", linker);
            code.extend(exceptions::new_throwable(
                eof,
                W::RefNull(NULL_REF),
                W::Call(message),
                false,
            ));
            W::Nop
        } else {
            W::RefNull(NULL_REF)
        };
        let class = linker.exception(exception);
        let text = concat::word(message, linker);
        code.extend(exceptions::new_throwable(
            class,
            cause,
            W::Call(text),
            kind == abi::LENGTH_EOF,
        ));
        code.extend([W::Return, W::End]);
    }
    let int_text = linker.call(
        OBJECT,
        &MethodRef {
            class: Builtin::String.name().into(),
            name: "valueOf".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        },
        false,
    )?;
    let class = linker.exception(Builtin::IOException);
    let [cause, suppressed, _, flags, trace, create] =
        exceptions::new_throwable(class, W::RefNull(NULL_REF), W::Nop, false);
    code.extend([
        cause,
        suppressed,
        W::Call(concat::word("Illegal character in chunk size: ", linker)),
        W::LocalGet(1),
        W::Call(int_text),
        W::Call(linker.concatenate_strings(2)),
        flags,
        trace,
        create,
    ]);
    Ok(())
}
