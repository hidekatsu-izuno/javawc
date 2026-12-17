use super::*;
use crate::wasm::bytecode::standard;

pub(super) const SIGNATURE: &str = "()Ljava/nio/charset/Charset;";

pub(super) fn select<R: Read + Seek>(
    class: u32,
    destination: Destination,
    charset: CharsetArg,
    param: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    match charset {
        CharsetArg::Default => {
            let inherit = matches!(destination, Destination::Stream { .. })
                && linker.classes.target_release() >= 18;
            if inherit {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(1),
                    W::Call(call(Builtin::PrintStream, "charset", SIGNATURE, linker)?),
                    W::Else,
                ]);
            }
            code.push(W::Call(super::super::instant::static_call(
                class,
                Builtin::Document(documents::Class::Charset),
                "defaultCharset",
                SIGNATURE,
                linker,
            )?));
            if inherit {
                code.push(W::End);
            }
        }
        CharsetArg::Name => {
            let string = linker.runtime_string();
            let chars = linker.classes.load("[C")?;
            let charset = linker.builtin_instance(Builtin::Document(documents::Class::Charset));
            documents::nonnull(param, linker, code);
            code.extend(standard::text(param, string, chars));
            code.extend([
                W::I32Const(0),
                W::ArrayNewDefault(chars),
                W::Call(linker.import(Import::TextCharsetName)),
                W::LocalTee(scratch),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            exceptions::throw_new_with_message(
                linker.exception(Builtin::Document(documents::Class::UnsupportedEncoding)),
                W::LocalGet(param),
                code,
            );
            code.extend([
                W::End,
                W::LocalGet(scratch),
                W::StructNew(string),
                W::RefNull(crate::wasm::bytecode::link::NULL_REF),
                W::StructNew(charset),
            ]);
        }
        CharsetArg::Object => {
            documents::nonnull(param, linker, code);
            code.push(W::LocalGet(param));
        }
    }
    Ok(())
}

pub(super) fn get_charset<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    get(class, CHARSET, code);
    code.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
    get(class, CONSOLE, code);
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load("[C")?),
        W::Call(linker.import(Import::ConsoleCharset)),
        W::StructNew(linker.runtime_string()),
        W::Call(super::super::instant::static_call(
            class,
            Builtin::Document(documents::Class::Charset),
            "forName",
            "(Ljava/lang/String;)Ljava/nio/charset/Charset;",
            linker,
        )?),
        W::Else,
    ]);
    get(class, CHARSET, code);
    code.push(W::End);
    Ok(())
}
