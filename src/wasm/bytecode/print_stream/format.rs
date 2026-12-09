//! Formatting and Appendable methods for PrintStream.

use super::*;
use crate::wasm::bytecode::{formatter, language};

const PRINT_STREAM: Builtin = Builtin::PrintStream;
const SEQUENCE: Builtin = Builtin::Language(language::Class::CharSequence);
const STRING_ARG: &str = "(Ljava/lang/String;)V";
const SEQUENCE_ARG: &str = "(Ljava/lang/CharSequence;)Ljava/io/PrintStream;";
pub(super) const FORMAT: &str = "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/io/PrintStream;";
pub(super) const LOCAL_FORMAT: &str =
    "(Ljava/util/Locale;Ljava/lang/String;[Ljava/lang/Object;)Ljava/io/PrintStream;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Append {
    Char,
    Sequence,
    Range,
}

pub(super) fn append<R: Read + Seek>(
    part: Append,
    bridge: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::LocalGet(0));
    if bridge {
        code.push(W::LocalGet(1));
        let descriptor = match part {
            Append::Char => "(C)Ljava/io/PrintStream;",
            Append::Sequence => SEQUENCE_ARG,
            Append::Range => {
                code.extend([W::LocalGet(2), W::LocalGet(3)]);
                "(Ljava/lang/CharSequence;II)Ljava/io/PrintStream;"
            }
        };
        code.push(W::Call(call(PRINT_STREAM, "append", descriptor, linker)?));
        return Ok(());
    }
    match part {
        Append::Char => {
            code.push(W::LocalGet(1));
            code.push(W::Call(call(PRINT_STREAM, "print", "(C)V", linker)?));
            code.push(W::LocalGet(0));
        }
        Append::Sequence => {
            concat::object_string(1, linker, code)?;
            code.push(W::Call(call(PRINT_STREAM, "print", STRING_ARG, linker)?));
            code.push(W::LocalGet(0));
        }
        Append::Range => {
            code.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::Call(concat::word("null", linker)),
                W::Else,
                W::LocalGet(1),
                W::End,
                W::LocalGet(2),
                W::LocalGet(3),
                W::Call(call(
                    SEQUENCE,
                    "subSequence",
                    "(II)Ljava/lang/CharSequence;",
                    linker,
                )?),
            ]);
            if linker.classes.target_release() == 8 {
                let to_string = call(SEQUENCE, "toString", "()Ljava/lang/String;", linker)?;
                let stream = linker.classes.load_builtin(PRINT_STREAM);
                let (print, _) = linker.special_call(
                    stream,
                    &MethodRef {
                        class: PRINT_STREAM.name().into(),
                        name: "print".into(),
                        descriptor: STRING_ARG.into(),
                    },
                    false,
                )?;
                code.extend([W::Call(to_string), W::LocalTee(1)]);
                documents::nonnull(1, linker, code);
                code.extend([W::Call(print), W::LocalGet(0)]);
            } else {
                code.push(W::Call(call(PRINT_STREAM, "append", SEQUENCE_ARG, linker)?));
            }
        }
    }
    Ok(())
}

pub(super) fn format<R: Read + Seek>(
    class: u32,
    locale: bool,
    alias: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if alias {
        code.extend((0..3 + u32::from(locale)).map(W::LocalGet));
        let descriptor = if locale { LOCAL_FORMAT } else { FORMAT };
        code.push(W::Call(call(PRINT_STREAM, "format", descriptor, linker)?));
        return Ok(Vec::new());
    }

    exceptions::open_catch(code);
    ensure_open(class, linker, code);
    let params = 3 + u32::from(locale);
    let (selected, current) = (params, params + 1);
    if locale {
        code.push(W::LocalGet(1));
    } else {
        code.push(W::Call(linker.format_locale()));
    }
    code.push(W::LocalSet(selected));
    let builtin = formatter::Class::Formatter.builtin();
    let formatter = linker.builtin_instance(builtin);
    let locale_call = call(builtin, "locale", "()Ljava/util/Locale;", linker)?;
    get(class, FORMATTER, code);
    code.extend([
        W::LocalTee(current),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(selected),
    ]);
    formatter::make(formatter, code);
    code.extend([
        W::LocalSet(current),
        W::Else,
        W::LocalGet(current),
        W::Call(locale_call),
        W::LocalGet(selected),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(selected),
    ]);
    formatter::make(formatter, code);
    code.extend([W::LocalSet(current), W::End, W::End]);
    put(class, FORMATTER, W::LocalGet(current), code);
    let format = call(builtin, "format", formatter::FORMAT, linker)?;
    code.extend([
        W::LocalGet(current),
        W::LocalGet(params - 2),
        W::LocalGet(params - 1),
        W::Call(format),
        W::Drop,
        W::LocalGet(0),
        W::Return,
    ]);
    exceptions::close_catch(code);
    record_error(class, params + 2, true, linker, code)?;
    code.push(W::LocalGet(0));
    Ok(vec![PAYLOAD; 3])
}
