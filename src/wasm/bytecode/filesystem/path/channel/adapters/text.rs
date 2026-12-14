//! Character channel adapters reuse the streaming Reader/Writer codecs.

use super::super::super::input::{call, construct};
use super::*;
use crate::wasm::bytecode::{
    documents,
    nio::{Class as Nio, charset_decoder, charset_encoder},
};

pub(super) fn create<R: Read + Seek>(
    read: bool,
    encoding: Encoding,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CHARSET: Builtin = Builtin::Document(documents::Class::Charset);
    let (coder, factory, descriptor, owner, constructor) = if read {
        (
            Builtin::Nio(Nio::Decoder(charset_decoder::Class::Decoder)),
            "newDecoder",
            "()Ljava/nio/charset/CharsetDecoder;",
            Builtin::Document(documents::Class::InputStreamReader),
            "(Ljava/io/InputStream;Ljava/nio/charset/CharsetDecoder;)V",
        )
    } else {
        (
            Builtin::Nio(Nio::Encoder(charset_encoder::Kind::Base)),
            "newEncoder",
            "()Ljava/nio/charset/CharsetEncoder;",
            Builtin::Writer(writers::Class::OutputStreamWriter),
            "(Ljava/io/OutputStream;Ljava/nio/charset/CharsetEncoder;)V",
        )
    };
    let release = linker.classes.target_release();
    let supplied = matches!(encoding, Encoding::Coder);
    if !supplied {
        let named = matches!(encoding, Encoding::Name);
        require(1, if named { "csName" } else { "charset" }, linker, code);
        code.push(W::LocalGet(1));
        if named {
            code.push(W::Call(call(
                CHARSET,
                "forName",
                "(Ljava/lang/String;)Ljava/nio/charset/Charset;",
                linker,
            )?));
        }
        code.extend([
            W::Call(virtual_call(CHARSET, factory, descriptor, linker)?),
            W::LocalSet(1),
        ]);
    }
    require(0, "ch", linker, code);
    if !read && release >= 25 {
        require(1, "enc", linker, code);
    } else if release >= 17 {
        let label = if release == 17 {
            "<parameter2>"
        } else if read {
            "dec"
        } else {
            "enc"
        };
        let kind = if read {
            "CharsetDecoder"
        } else {
            "CharsetEncoder"
        };
        let message = format!(
            "Cannot invoke \"java.nio.charset.{kind}.reset()\" because \"{label}\" is null"
        );
        code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
        output::throw_message(Builtin::NullPointerException, &message, linker, code);
        code.push(W::End);
    } else {
        nonnull(1, linker, code);
    }
    let result = if supplied { 3 } else { 2 };
    let (class, init) = construct(owner, constructor, linker)?;
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(coder, "reset", descriptor, linker)?),
        W::LocalSet(1),
        W::StructNewDefault(class),
        W::LocalTee(result),
        W::LocalGet(0),
        W::StructNew(linker.builtin_instance(adapter(read))),
        W::LocalGet(1),
        W::Call(init),
    ]);
    let mut locals = vec![PAYLOAD];
    if read && supplied {
        documents::channel_reader_buffer(class, result, 2, linker, code)?;
    } else if !read && release <= 21 {
        let capacity = if supplied {
            2
        } else {
            locals.push(ValType::I32);
            code.extend([W::I32Const(-1), W::LocalSet(3)]);
            3
        };
        writers::channel_writer_buffer(class, result, capacity, linker, code)?;
    }
    code.push(W::LocalGet(result));
    Ok(locals)
}
