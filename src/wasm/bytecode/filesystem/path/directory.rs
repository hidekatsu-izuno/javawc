//! Directory streams using provider dispatch and a lazy one-element iterator.

use super::Class::*;
use super::{Class, Layout, cast, system::EXTERN};
use crate::{
    java::classfile::{ABSTRACT, MethodRef, PUBLIC, STATIC},
    wasm::{
        archive_runtime::{Import, filesystem::path_io as abi},
        bytecode::{
            Body, collections, concat,
            documents::{field, nonnull, throw, virtual_call},
            exceptions::{self, Builtin, PAYLOAD, TAG, io},
            link::{Linker, NULL_REF},
        },
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

const ITERATOR: &str = "()Ljava/util/Iterator;";
const PROVIDER_OPEN: &str =
    "(Ljava/nio/file/Path;Ljava/nio/file/DirectoryStream$Filter;)Ljava/nio/file/DirectoryStream;";
const FILTER_ACCEPT: &str = "(Ljava/lang/Object;)Z";
const FILE_SYSTEM: &str = "()Ljava/nio/file/FileSystem;";
const PROVIDER: &str = "()Ljava/nio/file/spi/FileSystemProvider;";
const PATH_MATCHER: &str = "(Ljava/lang/String;)Ljava/nio/file/PathMatcher;";
const PATH: &str = "()Ljava/nio/file/Path;";
const RESOLVE: &str = "(Ljava/lang/String;)Ljava/nio/file/Path;";
const READ_LINK: &str = "(Ljava/nio/file/Path;)Ljava/nio/file/Path;";
const DIRECTORY: u32 = 0;
const FILTER: u32 = 1;
const HANDLE: u32 = 2;
const ITERATED: u32 = 3;
const STREAM: u32 = 0;
const PENDING: u32 = 1;
const EXHAUSTED: u32 = 2;

pub(super) const STREAM_FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, EXTERN, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    OpenDefault,
    OpenFiltered,
    OpenGlob,
    Open,
    Iterator,
    Close,
    HasNext,
    Next,
    AcceptAll,
    MatchGlob,
    ReadLink,
    ReadWasiLink,
    UnsupportedLink,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Files, "newDirectoryStream", "(Ljava/nio/file/Path;)Ljava/nio/file/DirectoryStream;") => Self::OpenDefault,
        (Files, "newDirectoryStream", PROVIDER_OPEN) => Self::OpenFiltered,
        (Files, "newDirectoryStream", "(Ljava/nio/file/Path;Ljava/lang/String;)Ljava/nio/file/DirectoryStream;") => Self::OpenGlob,
        (Provider, "newDirectoryStream", PROVIDER_OPEN) => Self::Abstract,
        (WasiProvider, "newDirectoryStream", PROVIDER_OPEN) => Self::Open,
        (DirectoryFilter, "accept", FILTER_ACCEPT) => Self::Abstract,
        (DirectoryStream, "iterator", ITERATOR) => Self::Abstract,
        (WasiDirectoryStream, "iterator", ITERATOR) => Self::Iterator,
        (WasiDirectoryStream, "close", "()V") => Self::Close,
        (DirectoryIterator, "hasNext", "()Z") => Self::HasNext,
        (DirectoryIterator, "next", "()Ljava/lang/Object;") => Self::Next,
        (AcceptAllDirectoryFilter, "accept", FILTER_ACCEPT) => Self::AcceptAll,
        (GlobDirectoryFilter, "accept", FILTER_ACCEPT) => Self::MatchGlob,
        (Files, "readSymbolicLink", READ_LINK) => Self::ReadLink,
        (Provider, "readSymbolicLink", READ_LINK) => Self::UnsupportedLink,
        (WasiProvider, "readSymbolicLink", READ_LINK) => Self::ReadWasiLink,
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::OpenDefault | Self::OpenFiltered | Self::OpenGlob | Self::ReadLink => STATIC,
                _ => 0,
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                vec![]
            }
            Self::OpenDefault | Self::OpenFiltered | Self::OpenGlob => {
                self.open_provider(linker, &mut code)?;
                vec![]
            }
            Self::Open => open(linker, &mut code)?,
            Self::Iterator => {
                let stream = linked(WasiDirectoryStream, linker);
                field(stream, HANDLE, 0, &mut code);
                code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                throw(Builtin::IllegalStateException, linker, &mut code);
                code.push(W::End);
                field(stream, ITERATED, 0, &mut code);
                code.push(W::If(BlockType::Empty));
                throw(Builtin::IllegalStateException, linker, &mut code);
                code.push(W::End);
                store(stream, 0, ITERATED, W::I32Const(1), &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::RefNull(NULL_REF),
                    W::I32Const(0),
                    W::StructNew(instance(DirectoryIterator, linker)),
                ]);
                vec![]
            }
            Self::Close => {
                let stream = linked(WasiDirectoryStream, linker);
                field(stream, HANDLE, 0, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                store(stream, 0, HANDLE, W::RefNull(HeapType::EXTERN), &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::RefAsNonNull,
                    W::Call(linker.import(Import::DirectoryClose)),
                ]);
                vec![EXTERN]
            }
            Self::HasNext => has_next(linker, &mut code)?,
            Self::Next => {
                let iterator = linked(DirectoryIterator, linker);
                let has_next = virtual_call(
                    Builtin::Collections(collections::Class::Iterator),
                    "hasNext",
                    "()Z",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(has_next),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::NoSuchElementException, linker, &mut code);
                code.push(W::End);
                field(iterator, PENDING, 0, &mut code);
                store(iterator, 0, PENDING, W::RefNull(NULL_REF), &mut code);
                vec![]
            }
            Self::AcceptAll => {
                code.push(W::I32Const(1));
                vec![]
            }
            Self::MatchGlob => {
                let path_id = linked(Path, linker);
                code.push(W::LocalGet(1));
                linker.checked_cast(path_id, 1, &mut code);
                code.push(W::LocalSet(1));
                field(linked(GlobDirectoryFilter, linker), 0, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(method(Path, "getFileName", PATH, linker)?),
                    W::Call(method(
                        PathMatcher,
                        "matches",
                        "(Ljava/nio/file/Path;)Z",
                        linker,
                    )?),
                ]);
                vec![]
            }
            Self::ReadLink => {
                nonnull(0, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::Call(method(Path, "getFileSystem", FILE_SYSTEM, linker)?),
                    W::Call(method(FileSystem, "provider", PROVIDER, linker)?),
                    W::LocalGet(0),
                    W::Call(method(Provider, "readSymbolicLink", READ_LINK, linker)?),
                ]);
                vec![]
            }
            Self::ReadWasiLink => read_link(linker, &mut code)?,
            Self::UnsupportedLink => {
                throw(Builtin::UnsupportedOperationException, linker, &mut code);
                vec![]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }

    fn open_provider<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        nonnull(0, linker, code);
        let get_file_system = method(Path, "getFileSystem", FILE_SYSTEM, linker)?;
        code.extend([
            W::LocalGet(0),
            W::Call(get_file_system),
            W::Call(method(FileSystem, "provider", PROVIDER, linker)?),
            W::LocalGet(0),
        ]);
        match self {
            Self::OpenDefault => code.push(W::StructNewDefault(instance(
                AcceptAllDirectoryFilter,
                linker,
            ))),
            Self::OpenFiltered => {
                nonnull(1, linker, code);
                code.push(W::LocalGet(1));
            }
            Self::OpenGlob => {
                nonnull(1, linker, code);
                let star = concat::word("*", linker);
                let equals =
                    virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
                code.extend([
                    W::LocalGet(1),
                    W::Call(star),
                    W::Call(equals),
                    W::If(BlockType::Result(PAYLOAD)),
                    W::StructNewDefault(instance(AcceptAllDirectoryFilter, linker)),
                    W::Else,
                    W::LocalGet(0),
                    W::Call(get_file_system),
                    W::Call(concat::word("glob:", linker)),
                    W::LocalGet(1),
                    W::Call(linker.concatenate_strings(2)),
                    W::Call(method(FileSystem, "getPathMatcher", PATH_MATCHER, linker)?),
                    W::StructNew(instance(GlobDirectoryFilter, linker)),
                    W::End,
                ]);
            }
            _ => unreachable!(),
        }
        code.push(W::Call(method(
            Provider,
            "newDirectoryStream",
            PROVIDER_OPEN,
            linker,
        )?));
        Ok(())
    }
}

fn open<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PATH_ARG: u32 = 1;
    const FILTER_ARG: u32 = 2;
    const CURSOR: u32 = 3;
    const STATUS: u32 = 4;
    const FAILURE: u32 = 5;
    let layout = Layout::new(linker)?;
    nonnull(FILTER_ARG, linker, code);
    check_wasi_path(&layout, PATH_ARG, linker, code);
    layout.path_units(PATH_ARG, code);
    code.extend([
        W::Call(linker.import(Import::DirectoryOpen)),
        W::LocalSet(STATUS),
        W::LocalSet(CURSOR),
    ]);
    path_errors(&layout, PATH_ARG, STATUS, FAILURE, linker, code)?;
    code.extend([
        W::LocalGet(PATH_ARG),
        W::LocalGet(FILTER_ARG),
        W::LocalGet(CURSOR),
        W::I32Const(0),
        W::StructNew(instance(WasiDirectoryStream, linker)),
    ]);
    Ok(vec![EXTERN, ValType::I32, PAYLOAD])
}

fn read_link<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PATH_ARG: u32 = 1;
    const STATUS: u32 = 2;
    const TARGET: u32 = 3;
    const FAILURE: u32 = 4;
    let layout = Layout::new(linker)?;
    check_wasi_path(&layout, PATH_ARG, linker, code);
    layout.path_units(PATH_ARG, code);
    code.extend([
        W::Call(linker.import(Import::ReadSymbolicLink)),
        W::LocalSet(TARGET),
        W::LocalSet(STATUS),
    ]);
    path_errors(&layout, PATH_ARG, STATUS, FAILURE, linker, code)?;
    code.extend([
        W::LocalGet(TARGET),
        cast(layout.chars),
        W::StructNew(layout.string),
        W::StructNew(layout.path),
    ]);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}

fn check_wasi_path<R: Read + Seek>(
    layout: &Layout,
    path: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    nonnull(path, linker, code);
    code.extend([
        W::LocalGet(path),
        W::RefTestNonNull(HeapType::Concrete(layout.path)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::NioPath(ProviderMismatch), linker, code);
    code.push(W::End);
}

fn path_errors<R: Read + Seek>(
    layout: &Layout,
    path: u32,
    outcome: u32,
    failure: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    for (status, kind) in [
        (abi::MISSING, io::Class::NoSuchFile),
        (abi::DENIED, io::Class::AccessDenied),
        (abi::NOT_DIRECTORY, io::Class::NotDirectory),
        (abi::NOT_LINK, io::Class::NotLink),
        (abi::FAILED, io::Class::FileSystem),
    ] {
        let builtin = Builtin::IoException(kind);
        let exception = linker.exception(builtin);
        let init = linker
            .construct(
                exception,
                &MethodRef {
                    class: builtin.name().into(),
                    name: "<init>".into(),
                    descriptor: io::SINGLE_FILE.into(),
                },
                exception,
                exception,
            )?
            .expect("filesystem exception constructor");
        code.extend([
            W::LocalGet(outcome),
            W::I32Const(status),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::StructNewDefault(exception),
            W::LocalTee(failure),
        ]);
        field(layout.path, 0, path, code);
        code.extend([W::Call(init), W::LocalGet(failure), W::Throw(TAG), W::End]);
    }
    Ok(())
}

fn has_next<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OWNER: u32 = 1;
    const CHILD: u32 = 2;
    const CURSOR: u32 = 3;
    const NAME_OR_FAILURE: u32 = 4;
    const STATUS: u32 = 5;
    const MESSAGE: u32 = 6;
    let stream = linked(WasiDirectoryStream, linker);
    let iterator = linked(DirectoryIterator, linker);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    field(iterator, PENDING, 0, code);
    code.extend([W::RefIsNull, W::I32Eqz]);
    return_if(1, code);
    field(iterator, EXHAUSTED, 0, code);
    return_if(0, code);
    field(iterator, STREAM, 0, code);
    code.extend([W::LocalSet(OWNER), W::Loop(BlockType::Empty)]);
    field(stream, HANDLE, OWNER, code);
    code.extend([W::LocalTee(CURSOR), W::RefIsNull]);
    return_if(0, code);
    code.extend([
        W::LocalGet(CURSOR),
        W::RefAsNonNull,
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::DirectoryNext)),
        W::LocalSet(NAME_OR_FAILURE),
        W::LocalSet(STATUS),
        W::LocalGet(STATUS),
        W::If(BlockType::Empty),
    ]);
    let io = linker.exception(Builtin::IOException);
    let failure = concat::word("Directory iteration failed", linker);
    code.extend(exceptions::new_throwable(
        io,
        W::RefNull(NULL_REF),
        W::Call(failure),
        false,
    ));
    code.push(W::LocalSet(NAME_OR_FAILURE));
    throw_iterator(NAME_OR_FAILURE, MESSAGE, linker, code)?;
    code.extend([
        W::End,
        W::LocalGet(NAME_OR_FAILURE),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    store(iterator, 0, EXHAUSTED, W::I32Const(1), code);
    code.extend([W::I32Const(0), W::Return, W::End]);
    field(stream, DIRECTORY, OWNER, code);
    code.extend([
        W::LocalGet(NAME_OR_FAILURE),
        cast(chars),
        W::StructNew(string),
        W::Call(method(Path, "resolve", RESOLVE, linker)?),
        W::LocalSet(CHILD),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    field(stream, FILTER, OWNER, code);
    code.extend([
        W::LocalGet(CHILD),
        W::Call(method(DirectoryFilter, "accept", FILTER_ACCEPT, linker)?),
        W::LocalSet(STATUS),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(NAME_OR_FAILURE),
        W::RefTestNonNull(HeapType::Concrete(io)),
        W::If(BlockType::Empty),
    ]);
    throw_iterator(NAME_OR_FAILURE, MESSAGE, linker, code)?;
    code.extend([
        W::End,
        W::LocalGet(NAME_OR_FAILURE),
        W::Throw(TAG),
        W::End,
        W::LocalGet(STATUS),
        W::I32Eqz,
        W::BrIf(0),
    ]);
    store(iterator, 0, PENDING, W::LocalGet(CHILD), code);
    code.extend([W::I32Const(1), W::Return, W::End, W::Unreachable]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        EXTERN,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}

fn throw_iterator<R: Read + Seek>(
    cause: u32,
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let text = virtual_call(
        Builtin::Throwable,
        "toString",
        "()Ljava/lang/String;",
        linker,
    )?;
    let wrapper = linker.exception(Builtin::IoException(io::Class::DirectoryIterator));
    code.extend([W::LocalGet(cause), W::Call(text), W::LocalSet(message)]);
    code.extend(exceptions::new_throwable(
        wrapper,
        W::LocalGet(cause),
        W::LocalGet(message),
        true,
    ));
    code.push(W::Throw(TAG));
    Ok(())
}

fn method<R: Read + Seek>(
    class: Class,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    virtual_call(Builtin::NioPath(class), name, descriptor, linker)
}

fn linked<R: Read + Seek>(class: Class, linker: &mut Linker<R>) -> u32 {
    linker.classes.load_builtin(Builtin::NioPath(class))
}

fn instance<R: Read + Seek>(class: Class, linker: &mut Linker<R>) -> u32 {
    linker.builtin_instance(Builtin::NioPath(class))
}

fn store(class: u32, local: u32, index: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: index,
        },
    ]);
}

fn return_if(value: i32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::If(BlockType::Empty),
        W::I32Const(value),
        W::Return,
        W::End,
    ]);
}
