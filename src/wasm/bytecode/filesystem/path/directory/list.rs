//! The Files.list stream owns a provider's open DirectoryStream.

use super::*;
use crate::wasm::bytecode::{classes::OBJECT, streams};

pub(super) const LIST: &str = "(Ljava/nio/file/Path;)Ljava/util/stream/Stream;";
const OPEN: &str = "(Ljava/nio/file/Path;)Ljava/nio/file/DirectoryStream;";
const JAVA_ITERATOR: Builtin = Builtin::Collections(collections::Class::Iterator);
const SPLITERATORS: Builtin = Builtin::Collections(collections::Class::Spliterators);
const STREAM_SUPPORT: Builtin = Builtin::Streams(streams::Class::StreamSupport);
const BASE_STREAM: Builtin = Builtin::Streams(streams::Class::Base);
const WRAPPED: Builtin = Builtin::UncheckedIOException;

pub(super) fn open<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SOURCE: u32 = 1;
    const FAILURE: u32 = 2;
    const CLOSE_FAILURE: u32 = 3;
    let new_directory = static_method(Builtin::NioPath(Files), "newDirectoryStream", OPEN, linker)?;
    let iterator = method(DirectoryStream, "iterator", ITERATOR, linker)?;
    let split = static_method(
        SPLITERATORS,
        "spliteratorUnknownSize",
        "(Ljava/util/Iterator;I)Ljava/util/Spliterator;",
        linker,
    )?;
    let stream = static_method(
        STREAM_SUPPORT,
        "stream",
        "(Ljava/util/Spliterator;Z)Ljava/util/stream/Stream;",
        linker,
    )?;
    let on_close = virtual_call(
        BASE_STREAM,
        "onClose",
        "(Ljava/lang/Runnable;)Ljava/util/stream/BaseStream;",
        linker,
    )?;
    let close = virtual_call(Builtin::Closeable, "close", "()V", linker)?;
    code.extend([W::LocalGet(0), W::Call(new_directory), W::LocalSet(SOURCE)]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(SOURCE),
        W::Call(iterator),
        W::StructNew(instance(DirectoryListIterator, linker)),
        W::I32Const(1), // Spliterator.DISTINCT
        W::Call(split),
        W::I32Const(0),
        W::Call(stream),
        W::LocalGet(SOURCE),
        W::StructNew(instance(DirectoryListClose, linker)),
        W::Call(on_close),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(FAILURE));
    let error = linker.classes.load_builtin(Builtin::Error);
    let runtime = linker.classes.load_builtin(Builtin::RuntimeException);
    code.extend([
        W::LocalGet(FAILURE),
        W::RefTestNonNull(HeapType::Concrete(error)),
        W::LocalGet(FAILURE),
        W::RefTestNonNull(HeapType::Concrete(runtime)),
        W::I32Or,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([W::LocalGet(SOURCE), W::Call(close), W::Br(2)]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(CLOSE_FAILURE));
    rethrow_unless(CLOSE_FAILURE, Builtin::IOException, linker, code);
    let suppress = virtual_call(
        Builtin::Throwable,
        "addSuppressed",
        "(Ljava/lang/Throwable;)V",
        linker,
    )?;
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(FAILURE),
        W::LocalGet(CLOSE_FAILURE),
        W::Call(suppress),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([W::Drop, W::End, W::End, W::LocalGet(FAILURE), W::Throw(TAG)]);
    Ok(vec![PAYLOAD; 3])
}

pub(super) fn iterate<R: Read + Seek>(
    next: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FAILURE: u32 = 1;
    let class = linked(DirectoryListIterator, linker);
    let (name, descriptor) = if next {
        ("next", "()Ljava/lang/Object;")
    } else {
        ("hasNext", "()Z")
    };
    let forward = virtual_call(JAVA_ITERATOR, name, descriptor, linker)?;
    exceptions::open_catch(code);
    field(class, 0, 0, code);
    code.extend([W::Call(forward), W::Return]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(FAILURE));
    let directory_error = Builtin::IoException(io::Class::DirectoryIterator);
    rethrow_unless(FAILURE, directory_error, linker, code);
    let cause = virtual_call(
        directory_error,
        "getCause",
        "()Ljava/io/IOException;",
        linker,
    )?;
    code.extend([W::LocalGet(FAILURE), W::Call(cause), W::LocalSet(FAILURE)]);
    throw_unchecked(FAILURE, linker, code)?;
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn close<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FAILURE: u32 = 1;
    let class = linked(DirectoryListClose, linker);
    let close = virtual_call(Builtin::Closeable, "close", "()V", linker)?;
    exceptions::open_catch(code);
    field(class, 0, 0, code);
    code.extend([W::Call(close), W::Return]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(FAILURE));
    rethrow_unless(FAILURE, Builtin::IOException, linker, code);
    throw_unchecked(FAILURE, linker, code)?;
    Ok(vec![PAYLOAD; 2])
}

fn static_method<R: Read + Seek>(
    class: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        OBJECT,
        &MethodRef {
            class: class.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        class.is_interface(),
    )
}

fn rethrow_unless<R: Read + Seek>(
    error: u32,
    kind: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let exception = linker.classes.load_builtin(kind);
    code.extend([
        W::LocalGet(error),
        W::RefTestNonNull(HeapType::Concrete(exception)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(error),
        W::Throw(TAG),
        W::End,
    ]);
}

fn throw_unchecked<R: Read + Seek>(
    error: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.exception(WRAPPED);
    let constructor = linker
        .construct(
            OBJECT,
            &MethodRef {
                class: WRAPPED.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/io/IOException;)V".into(),
            },
            class,
            class,
        )?
        .expect("UncheckedIOException constructor");
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(2),
        W::LocalGet(error),
        W::Call(constructor),
        W::LocalGet(2),
        W::Throw(TAG),
    ]);
    Ok(())
}
