//! The request's mutually exclusive byte and character body views.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{self as abi, Import},
        bytecode::{
            arrays::ARRAY_HEAP,
            concat,
            documents::{self, virtual_call},
            exceptions::{self, Builtin, PAYLOAD, TAG},
            link::Linker,
        },
    },
};

use super::{
    Class,
    emit::{cast, get, set},
    parameters::ENCODING_ERROR,
};

pub(super) const GET_READER: &str = "()Ljava/io/BufferedReader;";
const BODY_VIEW: u32 = 1;
const STATUS: u32 = 1;
const ENCODING: u32 = 2;
const DECODER: u32 = 3;
const INPUT_READER: u32 = 4;
const BUFFERED: u32 = 5;
const CHARSET: Builtin = Builtin::Document(documents::Class::Charset);

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    reader: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    select(class, reader, linker, code);
    code.extend(get(class, BODY_VIEW, 0));
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);

    let stream = linker.builtin_instance(Builtin::Servlet(Class::InputImpl));
    if reader {
        decoder(class, linker, code)?;
        let (input_reader, init_input) = construct(
            class,
            Builtin::Document(documents::Class::InputStreamReader),
            "(Ljava/io/InputStream;Ljava/nio/charset/CharsetDecoder;)V",
            linker,
        )?;
        let (buffered, init_buffered) = construct(
            class,
            Builtin::Document(documents::Class::BufferedReader),
            "(Ljava/io/Reader;)V",
            linker,
        )?;
        code.extend([W::StructNewDefault(input_reader), W::LocalTee(INPUT_READER)]);
        code.extend(get(class, 0, 0));
        code.extend([
            W::StructNew(stream),
            W::LocalGet(DECODER),
            W::Call(init_input),
            W::StructNewDefault(buffered),
            W::LocalTee(BUFFERED),
            W::LocalGet(INPUT_READER),
            W::Call(init_buffered),
            W::LocalGet(0),
            cast(class),
            W::LocalGet(BUFFERED),
        ]);
    } else {
        code.extend([W::LocalGet(0), cast(class)]);
        code.extend(get(class, 0, 0));
        code.push(W::StructNew(stream));
    }
    code.extend([set(class, BODY_VIEW), W::End]);
    code.extend(get(class, BODY_VIEW, 0));
    let mut locals = vec![ValType::I32];
    if reader {
        locals.extend([PAYLOAD; 4]);
    }
    Ok(locals)
}

fn select<R: Read + Seek>(
    class: u32,
    reader: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let (operation, message) = if reader {
        (
            abi::SERVLET_BODY_SELECT_READER,
            "getInputStream() has already been called for this request",
        )
    } else {
        (
            abi::SERVLET_BODY_SELECT,
            "getReader() has already been called for this request",
        )
    };
    code.extend(get(class, 0, 0));
    code.extend([
        W::I32Const(operation),
        W::Call(linker.import(Import::ServletBodyState)),
        W::LocalTee(STATUS),
        W::If(BlockType::Empty),
        W::LocalGet(STATUS),
        W::I32Const(abi::servlet_parameters::BODY_ACCESS_CONFLICT),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    let error = linker.exception(Builtin::IllegalStateException);
    let text = concat::word(message, linker);
    exceptions::throw_new_with_message(error, W::Call(text), code);
    code.push(W::End);
    code.extend(exceptions::throw_new(error));
    code.push(W::End);
}

fn decoder<R: Read + Seek>(
    request: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let new_decoder = virtual_call(
        CHARSET,
        "newDecoder",
        "()Ljava/nio/charset/CharsetDecoder;",
        linker,
    )?;
    let by_name = linker.call(
        request,
        &MethodRef {
            class: CHARSET.name().into(),
            name: "forName".into(),
            descriptor: "(Ljava/lang/String;)Ljava/nio/charset/Charset;".into(),
        },
        false,
    )?;
    code.extend(get(request, 0, 0));
    code.extend([
        W::I32Const(abi::SERVLET_REQUEST_READER_ENCODING),
        W::RefNull(ARRAY_HEAP),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::ServletText)),
        W::StructNew(string),
        W::LocalSet(ENCODING),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(ENCODING),
        W::Call(by_name),
        W::LocalSet(DECODER),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    let unavailable = linker
        .classes
        .load_builtin(Builtin::IllegalArgumentException);
    code.extend([
        W::LocalTee(DECODER),
        W::RefTestNonNull(HeapType::Concrete(unavailable)),
        W::If(BlockType::Empty),
    ]);
    let error = linker.exception(ENCODING_ERROR);
    exceptions::throw_new_with_message(error, W::LocalGet(ENCODING), code);
    code.extend([
        W::End,
        W::LocalGet(DECODER),
        W::Throw(TAG),
        W::End,
        W::LocalGet(DECODER),
        W::Call(new_decoder),
        W::LocalSet(DECODER),
    ]);
    Ok(())
}

fn construct<R: Read + Seek>(
    caller: u32,
    kind: Builtin,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<(u32, u32)> {
    let class = linker.builtin_instance(kind);
    let init = linker
        .construct(
            caller,
            &MethodRef {
                class: kind.name().into(),
                name: "<init>".into(),
                descriptor: descriptor.into(),
            },
            class,
            class,
        )?
        .expect("request reader constructor");
    Ok((class, init))
}
