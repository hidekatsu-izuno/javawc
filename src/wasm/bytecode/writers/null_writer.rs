//! Writer.nullWriter() validates its arguments without materializing text.

use super::*;
use crate::{
    java::classfile::{BRIDGE, STATIC, SYNTHETIC},
    wasm::bytecode::{instant::static_call, language},
};

const CLOSED: u32 = LOCK + 1;

#[derive(Clone, Copy)]
pub(super) enum Method {
    Factory,
    CheckOpen,
    Write(Input),
    Append { range: bool, bridge: bool },
    Close,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Writer, "nullWriter", "()Ljava/io/Writer;") => Self::Factory,
        (NullWriter, "write", CHAR) => Self::CheckOpen,
        (NullWriter, "write", TEXT) => Self::Write(Input::Text),
        (NullWriter, "write", TEXT_RANGE) => Self::Write(Input::TextRange),
        (NullWriter, "write", CHAR_RANGE) => Self::Write(Input::CharRange),
        (NullWriter, "append", "(C)Ljava/io/Writer;" | "(C)Ljava/lang/Appendable;" |
            "(Ljava/lang/CharSequence;)Ljava/io/Writer;" | "(Ljava/lang/CharSequence;)Ljava/lang/Appendable;" |
            "(Ljava/lang/CharSequence;II)Ljava/io/Writer;" | "(Ljava/lang/CharSequence;II)Ljava/lang/Appendable;") =>
            Self::Append { range: descriptor.contains(";II)"), bridge: descriptor.ends_with("Ljava/lang/Appendable;") },
        (NullWriter, "flush", "()V") => Self::CheckOpen,
        (NullWriter, "close", "()V") => Self::Close,
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Factory => PUBLIC | STATIC,
            Self::Append { bridge: true, .. } => PUBLIC | BRIDGE | SYNTHETIC,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Factory => {
                let writer = linker.builtin_instance(Builtin::Writer(NullWriter));
                code.extend([W::StructNewDefault(writer), W::LocalSet(0)]);
                init_lock(writer, 0, code);
                code.push(W::LocalGet(0));
                return Ok(vec![PAYLOAD]);
            }
            Self::Close => {
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(1),
                    set(class, CLOSED),
                ]);
                return Ok(Vec::new());
            }
            Self::Write(Input::Text) => documents::nonnull(1, linker, code),
            Self::Write(input) => {
                let chars = linker.classes.load("[C")?;
                code.extend([W::LocalGet(2), W::LocalGet(3)]);
                if matches!(input, Input::CharRange) {
                    check_nonnull(1, "Cannot read the array length", "cbuf", linker, code);
                    code.extend([W::LocalGet(1), cast(chars)]);
                } else {
                    check_nonnull(1, "Cannot invoke \"String.length()\"", "str", linker, code);
                    code.extend(standard::text(1, linker.runtime_string(), chars));
                }
                let check = static_call(
                    class,
                    Builtin::Objects,
                    "checkFromIndexSize",
                    "(III)I",
                    linker,
                )?;
                code.extend([W::ArrayLen, W::Call(check), W::Drop]);
            }
            Self::Append { .. } | Self::CheckOpen => {}
        }
        // write checks the range before the closed state. append checks it after.
        code.extend(get(class, CLOSED, 0));
        code.push(W::If(BlockType::Empty));
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IOException),
            W::Call(concat::word("Stream closed", linker)),
            code,
        );
        code.push(W::End);
        if let Self::Append { range, .. } = self {
            if range {
                let sequence = Builtin::Language(language::Class::CharSequence);
                let length = call(class, sequence, "length", "()I", linker)?;
                let check = static_call(
                    class,
                    Builtin::Objects,
                    "checkFromToIndex",
                    "(III)I",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::LocalGet(1),
                    W::Call(length),
                    W::Call(check),
                    W::Drop,
                    W::End,
                ]);
            }
            code.push(W::LocalGet(0));
        }
        Ok(Vec::new())
    }
}
