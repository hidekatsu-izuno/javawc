//! The Files.list stream owns a provider's open DirectoryStream.

use super::*;
use crate::wasm::bytecode::{classes::OBJECT, streams};

pub(super) const LIST: &str = "(Ljava/nio/file/Path;)Ljava/util/stream/Stream;";
pub(super) const OPEN: &str = "(Ljava/nio/file/Path;)Ljava/nio/file/DirectoryStream;";
pub(super) const JAVA_ITERATOR: Builtin = Builtin::Collections(collections::Class::Iterator);
pub(super) const SPLITERATORS: Builtin = Builtin::Collections(collections::Class::Spliterators);
pub(super) const STREAM_SUPPORT: Builtin = Builtin::Streams(streams::Class::StreamSupport);
pub(super) const BASE_STREAM: Builtin = Builtin::Streams(streams::Class::Base);
const WRAPPED: Builtin = Builtin::UncheckedIOException;

pub(super) fn open<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SOURCE: u32 = 1;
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
    code.extend([W::LocalGet(0), W::Call(new_directory), W::LocalSet(SOURCE)]);
    let build = [
        W::LocalGet(SOURCE),
        W::Call(iterator),
        W::StructNew(instance(DirectoryListIterator, linker)),
        W::I32Const(1), // Spliterator.DISTINCT
        W::Call(split),
        W::I32Const(0),
        W::Call(stream),
    ];
    owned_stream(SOURCE, build, linker, code)
}

// Files.list and Files.lines open a Closeable immediately and defer iteration.
// Transfer ownership to the pipeline only after installing the close action.
pub(in crate::wasm::bytecode::filesystem::path) fn owned_stream<R: Read + Seek>(
    source: u32,
    build: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let failure = source + 1;
    let close_failure = source + 2;
    let on_close = virtual_call(
        BASE_STREAM,
        "onClose",
        "(Ljava/lang/Runnable;)Ljava/util/stream/BaseStream;",
        linker,
    )?;
    let close = virtual_call(Builtin::Closeable, "close", "()V", linker)?;
    exceptions::open_catch(code);
    code.extend(build);
    code.extend([
        W::LocalGet(source),
        W::StructNew(instance(FileStreamClose, linker)),
        W::Call(on_close),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(failure));
    let error = linker.classes.load_builtin(Builtin::Error);
    let runtime = linker.classes.load_builtin(Builtin::RuntimeException);
    code.extend([
        W::LocalGet(failure),
        W::RefTestNonNull(HeapType::Concrete(error)),
        W::LocalGet(failure),
        W::RefTestNonNull(HeapType::Concrete(runtime)),
        W::I32Or,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([W::LocalGet(source), W::Call(close), W::Br(2)]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(close_failure));
    rethrow_unless(close_failure, Builtin::IOException, linker, code);
    let suppress = virtual_call(
        Builtin::Throwable,
        "addSuppressed",
        "(Ljava/lang/Throwable;)V",
        linker,
    )?;
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(failure),
        W::LocalGet(close_failure),
        W::Call(suppress),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([W::Drop, W::End, W::End, W::LocalGet(failure), W::Throw(TAG)]);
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
    let class = linked(FileStreamClose, linker);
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

pub(super) fn static_method<R: Read + Seek>(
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

pub(super) fn rethrow_unless<R: Read + Seek>(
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

pub(super) fn throw_unchecked<R: Read + Seek>(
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
