//! Directory streams using provider dispatch and a lazy one-element iterator.

mod list;
pub(super) use list::owned_stream;
mod walk;
const TREE: &str = "(Ljava/nio/file/Path;Ljava/nio/file/FileVisitor;)Ljava/nio/file/Path;";
const TREE_OPTIONS: &str =
    "(Ljava/nio/file/Path;Ljava/util/Set;ILjava/nio/file/FileVisitor;)Ljava/nio/file/Path;";
const VISIT_OK: &str = "(Ljava/lang/Object;Ljava/nio/file/attribute/BasicFileAttributes;)Ljava/nio/file/FileVisitResult;";
const VISIT_IO: &str = "(Ljava/lang/Object;Ljava/io/IOException;)Ljava/nio/file/FileVisitResult;";
const WALK: &str =
    "(Ljava/nio/file/Path;[Ljava/nio/file/FileVisitOption;)Ljava/util/stream/Stream;";
const WALK_DEPTH: &str =
    "(Ljava/nio/file/Path;I[Ljava/nio/file/FileVisitOption;)Ljava/util/stream/Stream;";
const FIND: &str = "(Ljava/nio/file/Path;ILjava/util/function/BiPredicate;[Ljava/nio/file/FileVisitOption;)Ljava/util/stream/Stream;";
const VISIT: &str = "(Ljava/nio/file/Path;)V";

use super::Class::*;
use super::{Class, Layout, cast, system::EXTERN, temporary::entry};
use crate::{
    java::classfile::{ABSTRACT, MethodRef, PUBLIC, STATIC, VARARGS},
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
use list::LIST;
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
pub(super) const DELETE: &str = "(Ljava/nio/file/Path;)V";
pub(super) const DELETE_OPTIONAL: &str = "(Ljava/nio/file/Path;)Z";
const RESOLVE: &str = "(Ljava/lang/String;)Ljava/nio/file/Path;";
const READ_LINK: &str = "(Ljava/nio/file/Path;)Ljava/nio/file/Path;";
const ATTRIBUTES: &str = "[Ljava/nio/file/attribute/FileAttribute;";
pub(super) const CREATE: &str =
    "(Ljava/nio/file/Path;[Ljava/nio/file/attribute/FileAttribute;)Ljava/nio/file/Path;";
const PROVIDER_CREATE: &str = "(Ljava/nio/file/Path;[Ljava/nio/file/attribute/FileAttribute;)V";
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
    AbstractVarargs,
    OpenDefault,
    OpenFiltered,
    OpenGlob,
    Open,
    Iterator,
    Close,
    HasNext,
    Next,
    Walk(bool),
    Tree(bool),
    VisitorInit,
    VisitorDefault(&'static str),
    Find,
    Visit,
    WalkNext(bool),
    WalkClose,
    List,
    ListIterator(bool),
    ListClose,
    AcceptAll,
    MatchGlob,
    ReadLink,
    ReadWasiLink,
    UnsupportedLink,
    CreateDirectory(bool),
    CreateInWasi,
    CreateInProvider,
    Delete(bool),
    DeleteInWasi(bool),
    DeleteIfExistsDefault,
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
        (SecureDirectoryStream, "newDirectoryStream", "(Ljava/lang/Object;[Ljava/nio/file/LinkOption;)Ljava/nio/file/SecureDirectoryStream;") => Self::AbstractVarargs,
        (SecureDirectoryStream, "newByteChannel", "(Ljava/lang/Object;Ljava/util/Set;[Ljava/nio/file/attribute/FileAttribute;)Ljava/nio/channels/SeekableByteChannel;") => Self::AbstractVarargs,
        (SecureDirectoryStream, "deleteFile" | "deleteDirectory", "(Ljava/lang/Object;)V") => Self::Abstract,
        (SecureDirectoryStream, "move", "(Ljava/lang/Object;Ljava/nio/file/SecureDirectoryStream;Ljava/lang/Object;)V") => Self::Abstract,
        (SecureDirectoryStream, "getFileAttributeView", "(Ljava/lang/Class;)Ljava/nio/file/attribute/FileAttributeView;") => Self::Abstract,
        (SecureDirectoryStream, "getFileAttributeView", "(Ljava/lang/Object;Ljava/lang/Class;[Ljava/nio/file/LinkOption;)Ljava/nio/file/attribute/FileAttributeView;") => Self::AbstractVarargs,
        (WasiDirectoryStream, "iterator", ITERATOR) => Self::Iterator,
        (WasiDirectoryStream, "close", "()V") => Self::Close,
        (DirectoryIterator, "hasNext", "()Z") => Self::HasNext,
        (DirectoryIterator, "next", "()Ljava/lang/Object;") => Self::Next,
        (Files,"walkFileTree",TREE | TREE_OPTIONS)=>Self::Tree(descriptor==TREE_OPTIONS),
        (FileVisitor,"preVisitDirectory" | "visitFile",VISIT_OK)=>Self::Abstract,
        (FileVisitor,"visitFileFailed" | "postVisitDirectory",VISIT_IO)=>Self::Abstract,
        (SimpleFileVisitor,"<init>","()V")=>Self::VisitorInit,
        (SimpleFileVisitor,"preVisitDirectory" | "visitFile",VISIT_OK)=>Self::VisitorDefault("visitFile"),
        (SimpleFileVisitor,"visitFileFailed",VISIT_IO)=>Self::VisitorDefault("visitFileFailed"),
        (SimpleFileVisitor,"postVisitDirectory",VISIT_IO)=>Self::VisitorDefault("postVisitDirectory"),
        (Files, "find", FIND) => Self::Find,
        (Files, "walk", WALK | WALK_DEPTH) => Self::Walk(descriptor==WALK_DEPTH),
        (WalkIterator, "visit", VISIT) => Self::Visit,
        (WalkIterator,"hasNext","()Z") => Self::WalkNext(false),
        (WalkIterator,"next","()Ljava/lang/Object;") => Self::WalkNext(true),
        (WalkIterator, "run", "()V") => Self::WalkClose,
        (Files, "list", LIST) => Self::List,
        (DirectoryListIterator, "hasNext", "()Z") => Self::ListIterator(false),
        (DirectoryListIterator, "next", "()Ljava/lang/Object;") => Self::ListIterator(true),
        (FileStreamClose, "run", "()V") => Self::ListClose,
        (AcceptAllDirectoryFilter, "accept", FILTER_ACCEPT) => Self::AcceptAll,
        (GlobDirectoryFilter, "accept", FILTER_ACCEPT) => Self::MatchGlob,
        (Files, "readSymbolicLink", READ_LINK) => Self::ReadLink,
        (Provider, "readSymbolicLink", READ_LINK) => Self::UnsupportedLink,
        (WasiProvider, "readSymbolicLink", READ_LINK) => Self::ReadWasiLink,
        (FileAttribute, "name", "()Ljava/lang/String;") => Self::Abstract,
        (FileAttribute, "value", "()Ljava/lang/Object;") => Self::Abstract,
        (Files, "createDirectory" | "createDirectories", CREATE) => Self::CreateDirectory(name == "createDirectories"),
        (Provider, "createDirectory", PROVIDER_CREATE) => Self::CreateInProvider,
        (WasiProvider, "createDirectory", PROVIDER_CREATE) => Self::CreateInWasi,
        (Files, "delete", DELETE) => Self::Delete(false),
        (Files, "deleteIfExists", DELETE_OPTIONAL) => Self::Delete(true),
        (Provider, "delete", DELETE) => Self::Abstract,
        (Provider, "deleteIfExists", DELETE_OPTIONAL) => Self::DeleteIfExistsDefault,
        (WasiProvider, "delete", DELETE) => Self::DeleteInWasi(false),
        (WasiProvider, "deleteIfExists", DELETE_OPTIONAL) => Self::DeleteInWasi(true),
    }

    pub fn access(self) -> u16 {
        if matches!(self, Self::VisitorInit) {
            return crate::java::classfile::PROTECTED;
        }
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::AbstractVarargs => ABSTRACT | VARARGS,
                Self::OpenDefault | Self::OpenFiltered | Self::OpenGlob | Self::ReadLink => STATIC,
                Self::Walk(_) | Self::Find => STATIC | VARARGS,
                Self::List | Self::Tree(_) => STATIC,
                Self::Delete(_) => STATIC,
                Self::CreateDirectory(_) => STATIC | VARARGS,
                Self::CreateInProvider => ABSTRACT | VARARGS,
                Self::CreateInWasi => VARARGS,
                _ => 0,
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Abstract | Self::AbstractVarargs | Self::CreateInProvider => {
                code.push(W::Unreachable);
                vec![]
            }
            Self::OpenDefault | Self::OpenFiltered | Self::OpenGlob => {
                self.open_provider(linker, &mut code)?;
                vec![]
            }
            Self::Open => open(linker, &mut code)?,
            Self::Tree(options) => walk::visitor::tree(options, linker, &mut code)?,
            Self::VisitorInit => Vec::new(),
            Self::VisitorDefault(name) => {
                walk::visitor::default_visit(name, linker, &mut code);
                Vec::new()
            }
            Self::Find => walk::open(true, true, linker, &mut code)?,
            Self::Walk(depth) => walk::open(depth, false, linker, &mut code)?,
            Self::Visit => walk::visit(linker, &mut code)?,
            Self::WalkNext(next) => walk::iterate(next, linker, &mut code)?,
            Self::WalkClose => walk::close(linker, &mut code)?,
            Self::List => list::open(linker, &mut code)?,
            Self::ListIterator(next) => list::iterate(next, linker, &mut code)?,
            Self::ListClose => list::close(linker, &mut code)?,
            Self::Delete(optional) => {
                super::channel::provider_for(0, linker, &mut code)?;
                let (name, descriptor) = if optional {
                    ("deleteIfExists", DELETE_OPTIONAL)
                } else {
                    ("delete", DELETE)
                };
                code.extend([
                    W::LocalGet(0),
                    W::Call(method(Provider, name, descriptor, linker)?),
                ]);
                Vec::new()
            }
            Self::DeleteInWasi(optional) => delete_in_wasi(optional, linker, &mut code)?,
            Self::DeleteIfExistsDefault => {
                let delete = method(Provider, "delete", DELETE, linker)?;
                let missing = linker.exception(Builtin::IoException(io::Class::NoSuchFile));
                exceptions::open_catch(&mut code);
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(delete),
                    W::I32Const(1),
                    W::Return,
                ]);
                exceptions::close_catch(&mut code);
                code.extend([
                    W::LocalTee(2),
                    W::RefTestNonNull(HeapType::Concrete(missing)),
                ]);
                return_if(0, &mut code);
                code.extend([W::LocalGet(2), W::Throw(TAG)]);
                vec![PAYLOAD]
            }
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
            Self::CreateDirectory(parents) => create_directory(parents, linker, &mut code)?,
            Self::CreateInWasi => create_in_wasi(1, 2, false, linker, &mut code)?,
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

pub(in crate::wasm::bytecode) fn class_signature(owner: &str) -> Option<&'static str> {
    match owner {
        "java/nio/file/FileVisitor" | "java/nio/file/attribute/FileAttribute" => {
            Some("<T:Ljava/lang/Object;>Ljava/lang/Object;")
        }
        "java/nio/file/SimpleFileVisitor" => {
            Some("<T:Ljava/lang/Object;>Ljava/lang/Object;Ljava/nio/file/FileVisitor<TT;>;")
        }
        _ => None,
    }
}

pub(in crate::wasm::bytecode) fn signature(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static str> {
    match (owner, name, descriptor) {
        ("java/nio/file/Files", "walkFileTree", TREE) => Some(
            "(Ljava/nio/file/Path;Ljava/nio/file/FileVisitor<-Ljava/nio/file/Path;>;)Ljava/nio/file/Path;",
        ),
        ("java/nio/file/Files", "walkFileTree", TREE_OPTIONS) => Some(
            "(Ljava/nio/file/Path;Ljava/util/Set<Ljava/nio/file/FileVisitOption;>;ILjava/nio/file/FileVisitor<-Ljava/nio/file/Path;>;)Ljava/nio/file/Path;",
        ),
        (
            "java/nio/file/FileVisitor" | "java/nio/file/SimpleFileVisitor",
            "preVisitDirectory" | "visitFile",
            VISIT_OK,
        ) => Some(
            "(TT;Ljava/nio/file/attribute/BasicFileAttributes;)Ljava/nio/file/FileVisitResult;",
        ),
        (
            "java/nio/file/FileVisitor" | "java/nio/file/SimpleFileVisitor",
            "visitFileFailed" | "postVisitDirectory",
            VISIT_IO,
        ) => Some("(TT;Ljava/io/IOException;)Ljava/nio/file/FileVisitResult;"),
        ("java/nio/file/attribute/FileAttribute", "value", "()Ljava/lang/Object;") => Some("()TT;"),
        ("java/nio/file/Files", "find", FIND) => Some(
            "(Ljava/nio/file/Path;ILjava/util/function/BiPredicate<Ljava/nio/file/Path;Ljava/nio/file/attribute/BasicFileAttributes;>;[Ljava/nio/file/FileVisitOption;)Ljava/util/stream/Stream<Ljava/nio/file/Path;>;",
        ),
        ("java/nio/file/Files", "walk", WALK) => Some(
            "(Ljava/nio/file/Path;[Ljava/nio/file/FileVisitOption;)Ljava/util/stream/Stream<Ljava/nio/file/Path;>;",
        ),
        ("java/nio/file/Files", "walk", WALK_DEPTH) => Some(
            "(Ljava/nio/file/Path;I[Ljava/nio/file/FileVisitOption;)Ljava/util/stream/Stream<Ljava/nio/file/Path;>;",
        ),
        ("java/nio/file/Files", "list", LIST) => {
            Some("(Ljava/nio/file/Path;)Ljava/util/stream/Stream<Ljava/nio/file/Path;>;")
        }
        ("java/nio/file/Files", "createDirectory" | "createDirectories", CREATE) => Some(
            "(Ljava/nio/file/Path;[Ljava/nio/file/attribute/FileAttribute<*>;)Ljava/nio/file/Path;",
        ),
        ("java/nio/file/spi/FileSystemProvider", "createDirectory", PROVIDER_CREATE) => {
            Some("(Ljava/nio/file/Path;[Ljava/nio/file/attribute/FileAttribute<*>;)V")
        }
        _ => None,
    }
}

pub(in crate::wasm::bytecode) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    match (owner, name, descriptor) {
        ("java/nio/file/Files", "walkFileTree", TREE | TREE_OPTIONS)
        | (
            "java/nio/file/FileVisitor" | "java/nio/file/SimpleFileVisitor",
            _,
            VISIT_OK | VISIT_IO,
        )
        | ("java/nio/file/Files", "find", FIND)
        | ("java/nio/file/Files", "walk", WALK | WALK_DEPTH)
        | ("java/nio/file/Files", "list", LIST) => Some(&["java/io/IOException"]),
        ("java/nio/file/Path" | "sun/nio/fs/UnixPath", "toRealPath", super::REAL_PATH) => {
            Some(&["java/io/IOException"])
        }
        ("java/nio/file/Files", "createDirectory" | "createDirectories", CREATE)
        | ("java/nio/file/spi/FileSystemProvider", "createDirectory", PROVIDER_CREATE) => {
            Some(&["java/io/IOException"])
        }
        (
            "java/nio/file/Files"
            | "java/nio/file/spi/FileSystemProvider"
            | "javawc/internal/WasiFileSystemProvider",
            "readSymbolicLink",
            READ_LINK,
        ) => Some(&["java/io/IOException"]),
        ("java/nio/file/Files" | "java/nio/file/spi/FileSystemProvider", "delete", DELETE)
        | (
            "java/nio/file/Files" | "java/nio/file/spi/FileSystemProvider",
            "deleteIfExists",
            DELETE_OPTIONAL,
        ) => Some(&["java/io/IOException"]),
        _ => None,
    }
}

fn create_directory<R: Read + Seek>(
    parents: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(0, linker, code);
    let locals = if parents {
        let unix = linked(UnixPath, linker);
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(unix)),
            W::If(BlockType::Empty),
        ]);
        let locals = create_in_wasi(0, 1, true, linker, code)?;
        code.extend([W::Return, W::End]);
        let zip = linked(ZipPath, linker);
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(zip)),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(method(Path, "getFileSystem", FILE_SYSTEM, linker)?),
            W::Call(method(FileSystem, "provider", PROVIDER, linker)?),
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(crate::wasm::bytecode::documents::virtual_call_from(
                zip,
                Builtin::NioPath(ZipProvider),
                "javawcCreateDirectories",
                PROVIDER_CREATE,
                linker,
            )?),
            W::LocalGet(0),
            W::Return,
            W::End,
        ]);
        locals
    } else {
        Vec::new()
    };
    code.extend([
        W::LocalGet(0),
        W::Call(method(Path, "getFileSystem", FILE_SYSTEM, linker)?),
        W::Call(method(FileSystem, "provider", PROVIDER, linker)?),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(method(
            Provider,
            "createDirectory",
            PROVIDER_CREATE,
            linker,
        )?),
        W::LocalGet(0),
    ]);
    Ok(locals)
}

pub(super) fn check_attributes<R: Read + Seek>(
    attrs: u32,
    attribute: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(attrs, linker, code);
    let attributes = linker.classes.load(ATTRIBUTES)?;
    let name = method(FileAttribute, "name", "()Ljava/lang/String;", linker)?;
    code.extend([
        W::LocalGet(attrs),
        cast(attributes),
        W::ArrayLen,
        W::If(BlockType::Empty),
        W::LocalGet(attrs),
        cast(attributes),
        W::I32Const(0),
        W::ArrayGet(attributes),
        W::LocalSet(attribute),
    ]);
    nonnull(attribute, linker, code);
    code.extend([
        W::LocalGet(attribute),
        W::Call(name),
        W::LocalSet(attribute),
    ]);
    nonnull(attribute, linker, code);
    code.extend([
        W::Call(concat::word("'", linker)),
        W::LocalGet(attribute),
        W::Call(concat::word("' not supported as initial attribute", linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(attribute),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::UnsupportedOperationException),
        W::LocalGet(attribute),
        code,
    );
    code.push(W::End);
    Ok(())
}

fn create_in_wasi<R: Read + Seek>(
    path: u32,
    attrs: u32,
    parents: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (status, failure, attribute, error_path) = (attrs + 1, attrs + 2, attrs + 3, attrs + 4);
    let layout = Layout::new(linker)?;
    check_wasi_path(&layout, path, linker, code);
    if parents {
        check_attributes(attrs, attribute, linker, code)?;
    } else {
        nonnull(attrs, linker, code);
        let attributes = linker.classes.load(ATTRIBUTES)?;
        code.extend([
            W::LocalGet(attrs),
            cast(attributes),
            W::ArrayLen,
            W::If(BlockType::Empty),
        ]);
        entry::native(path, attrs, true, false, error_path, &layout, linker, code)?;
        code.extend([W::Return, W::End]);
    }
    layout.path_units(path, code);
    code.extend([
        W::I32Const(i32::from(parents)),
        W::Call(linker.import(Import::DirectoryCreate)),
        W::LocalSet(status),
    ]);
    let mut locals = vec![ValType::I32, PAYLOAD, PAYLOAD];
    if parents {
        let absolute = method(Path, "toAbsolutePath", PATH, linker)?;
        code.extend([
            W::LocalGet(path),
            W::LocalSet(error_path),
            W::LocalGet(status),
            W::I32Const(abi::OK),
            W::I32Ne,
            W::LocalGet(status),
            W::I32Const(abi::CREATED_PARENTS),
            W::I32Ne,
            W::I32And,
            W::LocalGet(status),
            W::I32Const(abi::ALREADY_EXISTS),
            W::I32Ne,
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(path),
            W::Call(absolute),
            W::LocalSet(error_path),
            W::End,
        ]);
        path_errors(&layout, error_path, status, failure, linker, code)?;
        if linker.classes.target_release() < 21 {
            code.extend([
                W::LocalGet(status),
                W::I32Const(abi::CREATED_PARENTS),
                W::I32Eq,
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(path),
                W::Call(absolute),
                W::Else,
                W::LocalGet(path),
                W::End,
            ]);
        } else {
            code.push(W::LocalGet(path));
        }
        locals.push(PAYLOAD);
    } else {
        path_errors(&layout, path, status, failure, linker, code)?;
        locals.extend(entry::LOCALS);
    }
    Ok(locals)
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

pub(super) fn real_path<R: Read + Seek>(
    layout: &Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PATH_ARG: u32 = 0;
    const FOLLOW: u32 = 2;
    const INDEX: u32 = 3;
    const STATUS: u32 = 4;
    const FAILURE: u32 = 5;
    super::attributes::follows(1, FOLLOW, INDEX, linker, code)?;
    layout.path_units(PATH_ARG, code);
    code.extend([
        W::LocalGet(FOLLOW),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::PathReal)),
        cast(layout.chars),
        W::StructNew(layout.string),
        W::StructNew(layout.path),
        W::LocalSet(PATH_ARG),
        W::LocalSet(STATUS),
    ]);
    path_errors(layout, PATH_ARG, STATUS, FAILURE, linker, code)?;
    code.push(W::LocalGet(PATH_ARG));
    Ok(vec![ValType::I32, ValType::I32, ValType::I32, PAYLOAD])
}

pub(super) fn check_wasi_path<R: Read + Seek>(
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

fn delete_in_wasi<R: Read + Seek>(
    optional: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PATH: u32 = 1;
    const STATUS: u32 = 2;
    const FAILURE: u32 = 3;
    let layout = Layout::new(linker)?;
    check_wasi_path(&layout, PATH, linker, code);
    layout.path_units(PATH, code);
    code.extend([
        W::Call(linker.import(Import::PathDelete)),
        W::LocalSet(STATUS),
    ]);
    if optional {
        code.extend([W::LocalGet(STATUS), W::I32Const(abi::MISSING), W::I32Eq]);
        return_if(0, code);
    }
    path_errors(&layout, PATH, STATUS, FAILURE, linker, code)?;
    if optional {
        code.push(W::I32Const(1));
    }
    Ok(vec![ValType::I32, PAYLOAD])
}

pub(super) fn path_errors<R: Read + Seek>(
    layout: &Layout,
    path: u32,
    outcome: u32,
    failure: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    emit_path_errors(layout, path, outcome, failure, false, linker, code)
}

pub(super) fn principal_errors<R: Read + Seek>(
    layout: &Layout,
    path: u32,
    outcome: u32,
    failure: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    emit_path_errors(layout, path, outcome, failure, true, linker, code)
}

fn emit_path_errors<R: Read + Seek>(
    layout: &Layout,
    path: u32,
    outcome: u32,
    failure: u32,
    principal: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    // The Linux DOS view treats malformed metadata as an unqualified IOException.
    code.extend([
        W::LocalGet(outcome),
        W::I32Const(abi::INVALID_DOS),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    let message = concat::word("Value of user.DOSATTRIB attribute is invalid", linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IOException),
        W::Call(message),
        code,
    );
    code.push(W::End);
    for (status, kind, reason) in [
        (
            abi::INVALID_ARGUMENT,
            io::Class::FileSystem,
            Some("Invalid argument"),
        ),
        (
            abi::OPERATION_NOT_PERMITTED,
            io::Class::FileSystem,
            Some("Operation not permitted"),
        ),
        (abi::MISSING, io::Class::NoSuchFile, None),
        (abi::DENIED, io::Class::AccessDenied, None),
        (abi::NOT_DIRECTORY, io::Class::NotDirectory, None),
        (abi::DIRECTORY_NOT_EMPTY, io::Class::DirectoryNotEmpty, None),
        (
            abi::UNSAFE_LINK,
            io::Class::FileSystem,
            Some(
                "Too many levels of symbolic links or unable to access attributes of symbolic link",
            ),
        ),
        (
            abi::SYMLINK_LOOP,
            io::Class::FileSystem,
            Some("Too many levels of symbolic links"),
        ),
        (
            abi::READ_ONLY,
            io::Class::FileSystem,
            Some("Read-only file system"),
        ),
        (
            abi::UNSUPPORTED_OPERATION,
            io::Class::FileSystem,
            Some("Operation not supported"),
        ),
        (abi::NOT_LINK, io::Class::NotLink, None),
        (
            abi::NAME_TOO_LONG,
            io::Class::FileSystem,
            Some("File name too long"),
        ),
        (abi::FAILED, io::Class::FileSystem, None),
        (abi::ALREADY_EXISTS, io::Class::AlreadyExists, None),
        (
            abi::NOT_DIRECTORY_COMPONENT,
            io::Class::FileSystem,
            Some("Not a directory"),
        ),
    ] {
        if !principal && matches!(status, abi::INVALID_ARGUMENT | abi::OPERATION_NOT_PERMITTED) {
            continue;
        }
        let builtin = Builtin::IoException(kind);
        let exception = linker.exception(builtin);
        let init = linker
            .construct(
                exception,
                &MethodRef {
                    class: builtin.name().into(),
                    name: "<init>".into(),
                    descriptor: if reason.is_some() {
                        io::FILES_REASON
                    } else {
                        io::SINGLE_FILE
                    }
                    .into(),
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
        if let Some(reason) = reason {
            code.extend([W::RefNull(NULL_REF), W::Call(concat::word(reason, linker))]);
        }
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
