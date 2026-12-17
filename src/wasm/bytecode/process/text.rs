//! Character views of Process pipes, including application Process subclasses.
use super::*;
use crate::wasm::bytecode::{
    collections::constructor,
    concat::word,
    documents::{self, cast, field, virtual_call},
    exceptions,
    instant::static_call,
    writers,
};
use wasm_encoder::BlockType;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    slot: u32,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let charset = Builtin::Document(documents::Class::Charset);
    let mut locals = vec![PAYLOAD, PAYLOAD];
    if explicit {
        code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::NullPointerException),
            W::Call(word("charset", linker)),
            code,
        );
        code.push(W::End);
    } else {
        // Use the launch encoding, unaffected by later System.setProperty calls.
        locals.push(PAYLOAD);
        code.extend([
            W::I32Const(0),
            W::ArrayNewDefault(linker.classes.load("[C")?),
            W::Call(linker.import(crate::wasm::archive_runtime::Import::ProcessCharset)),
            W::StructNew(linker.runtime_string()),
            W::Call(static_call(
                class,
                charset,
                "forName",
                "(Ljava/lang/String;)Ljava/nio/charset/Charset;",
                linker,
            )?),
            W::LocalSet(1),
        ]);
    }
    let writing = slot == 4;
    let (adapter, buffered, adapter_desc, buffered_desc, message) = if writing {
        (
            Builtin::Writer(writers::Class::OutputStreamWriter),
            Builtin::Writer(writers::Class::BufferedWriter),
            "(Ljava/io/OutputStream;Ljava/nio/charset/Charset;)V",
            "(Ljava/io/Writer;)V",
            "BufferedWriter was created with charset: ",
        )
    } else {
        (
            Builtin::Document(documents::Class::InputStreamReader),
            Builtin::Document(documents::Class::BufferedReader),
            "(Ljava/io/InputStream;Ljava/nio/charset/Charset;)V",
            "(Ljava/io/Reader;)V",
            "BufferedReader was created with charset: ",
        )
    };
    let body = code.len();
    field(class, slot, 0, code);
    code.extend([W::LocalTee(2), W::RefIsNull, W::If(BlockType::Empty)]);
    let (name, desc) = match slot {
        0 => ("getInputStream", INPUT),
        2 => ("getErrorStream", INPUT),
        _ => ("getOutputStream", OUTPUT),
    };
    let get = virtual_call(Builtin::Process(Class::Process), name, desc, linker)?;
    let (adapter, init_adapter) = constructor(class, adapter, adapter_desc, linker)?;
    let (buffered, init_buffered) = constructor(class, buffered, buffered_desc, linker)?;
    code.extend([
        W::StructNewDefault(adapter),
        W::LocalTee(3),
        W::LocalGet(0),
        W::Call(get),
        W::LocalGet(1),
        W::Call(init_adapter),
        W::StructNewDefault(buffered),
        W::LocalTee(2),
        W::LocalGet(3),
        W::Call(init_buffered),
    ]);
    for (field_index, local) in [(slot, 2), (slot + 1, 1)] {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(local),
            W::StructSet {
                struct_type_index: class,
                field_index,
            },
        ]);
    }
    code.push(W::Else);
    field(class, slot + 1, 0, code);
    code.extend([
        W::LocalTee(3),
        W::LocalGet(1),
        W::Call(virtual_call(
            charset,
            "equals",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word(message, linker)),
        W::LocalGet(3),
        W::Call(virtual_call(
            charset,
            "name",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(3),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalStateException),
        W::LocalGet(3),
        code,
    );
    code.extend([W::End, W::End, W::LocalGet(2)]);
    Ok(documents::synchronize_stream(
        body,
        if explicit { 2 } else { 1 },
        Some(PAYLOAD),
        locals,
        [W::LocalGet(0)],
        linker,
        code,
    ))
}
