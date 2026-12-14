//! Files.writeString encodes before opening the path. Files.write(Iterable)
//! streams complete lines and closes the writer even if iteration fails.

use super::*;
use crate::wasm::bytecode::{documents, language, nio};

const FILES: Builtin = Builtin::NioPath(Class::Files);

pub(super) fn write<R: Read + Seek>(
    charset: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let options = 2 + u32::from(charset);
    let buffer = options + 1;
    let bytes = buffer + 1;
    let error = bytes + 1;
    let chars = Builtin::Nio(nio::Class::CharBuffer);
    let byte_buffer = Builtin::Nio(nio::Class::ByteBuffer);
    let encoder = Builtin::Nio(nio::Class::Encoder(nio::charset_encoder::Kind::Base));
    let new_encoder = virtual_call(
        Builtin::Document(documents::Class::Charset),
        "newEncoder",
        "()Ljava/nio/charset/CharsetEncoder;",
        linker,
    )?;
    let string = virtual_call(Builtin::Object, "toString", "()Ljava/lang/String;", linker)?;
    let wrap = input::call(
        chars,
        "wrap",
        "(Ljava/lang/CharSequence;)Ljava/nio/CharBuffer;",
        linker,
    )?;
    let encode = virtual_call(
        encoder,
        "encode",
        "(Ljava/nio/CharBuffer;)Ljava/nio/ByteBuffer;",
        linker,
    )?;
    let get = virtual_call(byte_buffer, "get", "([B)Ljava/nio/ByteBuffer;", linker)?;
    nonnull(0, linker, code);
    nonnull(1, linker, code);
    if charset {
        nonnull(2, linker, code);
    }
    // Capture the sequence before calling any user-provided charset code.
    code.extend([W::LocalGet(1), W::Call(string), W::LocalSet(1)]);
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    if charset {
        code.push(W::LocalGet(2));
    } else {
        input::load_charset(false, linker, code);
    }
    code.extend([
        W::Call(new_encoder),
        W::LocalGet(1),
        W::Call(wrap),
        W::Call(encode),
        W::LocalSet(buffer),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalTee(error));
    // OpenJDK's UTF-8 and Latin-1 string fast paths report an isolated
    // surrogate as an unmappable character, unlike CharsetEncoder.encode.
    let malformed = linker
        .classes
        .load_builtin(Builtin::IoException(io::Class::MalformedInput));
    linker.type_test(malformed, code);
    if charset {
        for name in ["UTF_8", "ISO_8859_1"] {
            let known =
                linker.object_constant(Builtin::Document(documents::Class::StandardCharsets), name);
            code.extend([
                W::Call(linker.initialize(known.owner)),
                W::GlobalGet(known.index),
                W::LocalGet(2),
                W::RefEq,
            ]);
        }
        code.extend([W::I32Or, W::I32And]);
    }
    code.push(W::If(BlockType::Empty));
    let (unmappable, init) = input::construct(
        Builtin::IoException(io::Class::UnmappableCharacter),
        "(I)V",
        linker,
    )?;
    code.extend([
        W::StructNewDefault(unmappable),
        W::LocalTee(error),
        W::I32Const(1),
        W::Call(init),
        W::End,
        W::LocalGet(error),
        W::Throw(TAG),
        W::End,
    ]);
    let offset = error + 1;
    let end = offset + 1;
    let layout = nio::Layout::load(linker)?;
    layout.remaining(buffer, code);
    code.push(W::LocalSet(end));
    // Only trusted providers and built-in charsets may share the buffer.
    // A custom encoder can retain its array and a provider can inspect or
    // mutate bytes outside the submitted range, so isolate either endpoint.
    let mut exact = |local, kind| {
        let class = linker.classes.load_builtin(kind);
        code.extend([
            W::LocalGet(local),
            W::Call(linker.object_class_function()),
            W::Call(linker.class_mirror(class).1),
            W::RefEq,
        ]);
    };
    exact(0, Builtin::NioPath(Class::UnixPath));
    if charset {
        exact(2, Builtin::Document(documents::Class::Charset));
        code.push(W::I32And);
    }
    let heap = linker
        .classes
        .load_builtin(Builtin::Nio(nio::Class::HeapByteBuffer));
    code.push(W::LocalGet(buffer));
    linker.type_test(heap, code);
    code.extend([W::I32And, W::If(BlockType::Empty)]);
    layout.positioned_backing(buffer, code);
    code.extend([W::LocalSet(offset), W::LocalSet(bytes), W::Else]);
    code.extend([
        W::LocalGet(end),
        W::ArrayNewDefault(linker.classes.load("[B")?),
        W::LocalSet(bytes),
        W::LocalGet(buffer),
        W::LocalGet(bytes),
        W::Call(get),
        W::Drop,
        W::End,
    ]);
    code.extend([
        W::LocalGet(offset),
        W::LocalGet(end),
        W::I32Add,
        W::LocalSet(end),
    ]);
    let mut locals = vec![PAYLOAD; 3];
    locals.extend(write_range(bytes, options, offset, linker, code)?);
    Ok(locals)
}

pub(super) fn lines<R: Read + Seek>(
    charset: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let options = 2 + u32::from(charset);
    let writer = options + 1;
    let cursor = writer + 1;
    let item = cursor + 1;
    let buffered = Builtin::Writer(writers::Class::BufferedWriter);
    let iterator = Builtin::Collections(collections::Class::Iterator);
    let create = input::call(
        FILES,
        "newBufferedWriter",
        if charset { BUFFER_CHARSET } else { BUFFER },
        linker,
    )?;
    let iter = virtual_call(
        Builtin::Collections(collections::Class::Iterable),
        "iterator",
        "()Ljava/util/Iterator;",
        linker,
    )?;
    let has_next = virtual_call(iterator, "hasNext", "()Z", linker)?;
    let next = virtual_call(iterator, "next", "()Ljava/lang/Object;", linker)?;
    let append = virtual_call(
        Builtin::Writer(writers::Class::Writer),
        "append",
        "(Ljava/lang/CharSequence;)Ljava/io/Writer;",
        linker,
    )?;
    let newline = virtual_call(buffered, "newLine", "()V", linker)?;
    let sequence = linker
        .classes
        .load_builtin(Builtin::Language(language::Class::CharSequence));
    let cleanup = Cleanup::new(writer, item + 1, item + 2, buffered, linker)?;
    nonnull(1, linker, code);
    code.push(W::LocalGet(0));
    if charset {
        nonnull(2, linker, code);
        code.push(W::LocalGet(2));
    }
    code.extend([W::LocalGet(options), W::Call(create), W::LocalSet(writer)]);
    Cleanup::begin(code);
    code.extend([
        W::LocalGet(1),
        W::Call(iter),
        W::LocalSet(cursor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(writer),
        W::LocalGet(cursor),
        W::Call(next),
    ]);
    linker.checked_cast(sequence, item, code);
    code.extend([
        W::Call(append),
        W::Drop,
        W::LocalGet(writer),
        W::Call(newline),
        W::Br(0),
        W::End,
        W::End,
    ]);
    cleanup.end(code);
    code.push(W::LocalGet(0));
    Ok(vec![PAYLOAD; 5])
}
