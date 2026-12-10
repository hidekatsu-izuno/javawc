//! Lazy lines backed by the reader's virtual readLine operation.

use super::*;
use crate::wasm::bytecode::{collections, streams};

const SOURCE: u32 = 0;
const PENDING: u32 = 1;
const ITERATOR: Builtin = Builtin::Collections(collections::Class::Iterator);
const SPLITERATORS: Builtin = Builtin::Collections(collections::Class::Spliterators);
const STREAM_SUPPORT: Builtin = Builtin::Streams(streams::Class::StreamSupport);

pub(super) fn stream<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let lines = linker.builtin_instance(Builtin::Document(BufferedReaderLines));
    let split = linker.call(
        OBJECT,
        &reference(
            SPLITERATORS,
            "spliteratorUnknownSize",
            "(Ljava/util/Iterator;I)Ljava/util/Spliterator;",
        ),
        false,
    )?;
    let stream = linker.call(
        OBJECT,
        &reference(
            STREAM_SUPPORT,
            "stream",
            "(Ljava/util/Spliterator;Z)Ljava/util/stream/Stream;",
        ),
        false,
    )?;
    code.extend([
        W::LocalGet(0),
        W::RefNull(NULL_REF),
        W::StructNew(lines),
        W::I32Const(0x10 | 0x100), // Spliterator.ORDERED | Spliterator.NONNULL
        W::Call(split),
        W::I32Const(0),
        W::Call(stream),
    ]);
    Ok(Vec::new())
}

pub(super) fn has_next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FAILURE: u32 = 1;
    const WRAPPER: u32 = 2;
    field(class, PENDING, 0, code);
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    let read = virtual_call(BUFFERED, "readLine", "()Ljava/lang/String;", linker)?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([W::LocalGet(0), cast(class)]);
    field(class, SOURCE, 0, code);
    code.extend([
        W::Call(read),
        W::StructSet {
            struct_type_index: class,
            field_index: PENDING,
        },
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    let io = linker.exception(Builtin::IOException);
    code.extend([
        W::LocalTee(FAILURE),
        W::RefTestNonNull(HeapType::Concrete(io)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    let builtin = Builtin::UncheckedIOException;
    let unchecked = linker.exception(builtin);
    let constructor = linker
        .construct(
            class,
            &reference(builtin, "<init>", "(Ljava/io/IOException;)V"),
            unchecked,
            unchecked,
        )?
        .expect("UncheckedIOException constructor");
    code.extend([
        W::StructNewDefault(unchecked),
        W::LocalTee(WRAPPER),
        W::LocalGet(FAILURE),
        W::Call(constructor),
        W::LocalGet(WRAPPER),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    field(class, PENDING, 0, code);
    code.extend([W::RefIsNull, W::I32Eqz]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let has_next = virtual_call(ITERATOR, "hasNext", "()Z", linker)?;
    code.extend([
        W::LocalGet(0),
        W::Call(has_next),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::NoSuchElementException, linker, code);
    code.push(W::End);
    field(class, PENDING, 0, code);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::RefNull(NULL_REF),
        W::StructSet {
            struct_type_index: class,
            field_index: PENDING,
        },
    ]);
    Ok(Vec::new())
}
