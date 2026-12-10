//! Charset convenience methods over the existing one-shot coders.

use super::{Builtin, Class, Linker, PAYLOAD, Read, Result, Seek, ValType, W, virtual_call};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        exceptions::{self, TAG, io},
        nio::{self, charset_decoder, charset_encoder},
    },
};
use wasm_encoder::BlockType;

pub(super) const DECODE: &str = "(Ljava/nio/ByteBuffer;)Ljava/nio/CharBuffer;";
pub(super) const ENCODE: &str = "(Ljava/nio/CharBuffer;)Ljava/nio/ByteBuffer;";
pub(super) const ENCODE_STRING: &str = "(Ljava/lang/String;)Ljava/nio/ByteBuffer;";

const CHARSET: Builtin = Builtin::Document(Class::Charset);
const DECODER: Builtin = Builtin::Nio(nio::Class::Decoder(charset_decoder::Class::Decoder));
const ENCODER: Builtin = Builtin::Nio(nio::Class::Encoder(charset_encoder::Kind::Base));
const ACTION: Builtin = Builtin::Nio(nio::Class::Decoder(charset_decoder::Class::Action));

pub(super) fn emit<R: Read + Seek>(
    decode: bool,
    string: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if string {
        let wrapper = MethodRef {
            class: "java/nio/CharBuffer".into(),
            name: "wrap".into(),
            descriptor: "(Ljava/lang/CharSequence;)Ljava/nio/CharBuffer;".into(),
        };
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(linker.call(class, &wrapper, false)?),
            W::Call(virtual_call(CHARSET, "encode", ENCODE, linker)?),
        ]);
        return Ok(vec![]);
    }
    let (coder, factory, make, action, transfer, descriptor) = if decode {
        (
            DECODER,
            "newDecoder",
            "()Ljava/nio/charset/CharsetDecoder;",
            "(Ljava/nio/charset/CodingErrorAction;)Ljava/nio/charset/CharsetDecoder;",
            "decode",
            DECODE,
        )
    } else {
        (
            ENCODER,
            "newEncoder",
            "()Ljava/nio/charset/CharsetEncoder;",
            "(Ljava/nio/charset/CodingErrorAction;)Ljava/nio/charset/CharsetEncoder;",
            "encode",
            ENCODE,
        )
    };
    let replacement = linker.object_constant(ACTION, "REPLACE");
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(CHARSET, factory, make, linker)?),
        W::Call(linker.initialize(replacement.owner)),
        W::GlobalGet(replacement.index),
        W::Call(virtual_call(coder, "onMalformedInput", action, linker)?),
        W::GlobalGet(replacement.index),
        W::Call(virtual_call(
            coder,
            "onUnmappableCharacter",
            action,
            linker,
        )?),
        W::LocalGet(1),
        W::Call(virtual_call(coder, transfer, descriptor, linker)?),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalTee(2));
    let coding = linker
        .classes
        .load_builtin(Builtin::IoException(io::Class::CharacterCoding));
    linker.type_test(coding, code);
    code.push(W::If(BlockType::Empty));
    let error = linker.exception(Builtin::Error);
    let constructor = MethodRef {
        class: Builtin::Error.name().into(),
        name: "<init>".into(),
        descriptor: "(Ljava/lang/Throwable;)V".into(),
    };
    let wrap = linker
        .construct(class, &constructor, error, error)?
        .expect("Error(Throwable)");
    code.extend([
        W::StructNewDefault(error),
        W::LocalTee(3),
        W::LocalGet(2),
        W::Call(wrap),
        W::LocalGet(3),
        W::Throw(TAG),
        W::End,
        W::LocalGet(2),
        W::Throw(TAG),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}
