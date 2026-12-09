//! Default filesystem paths in WasmGC and the Path API's host calls.

mod directory;
mod output;
pub(in crate::wasm::bytecode) mod system;
pub(in crate::wasm::bytecode) use output::open_file_channel;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, ENUM, FINAL, INTERFACE, MethodRef, PUBLIC, STATIC},
    wasm::archive_runtime::{
        Import,
        filesystem::{attribute, path as abi},
    },
};

use super::{cast, nonnull};
use crate::wasm::bytecode::{
    Body, collections, concat,
    exceptions::{self, Builtin, DETAIL_FIELD, PAYLOAD, TAG, THROWABLE_FIELDS},
    link::{Linker, NULL_REF},
    sam, standard,
};

const PATH: &str = "()Ljava/nio/file/Path;";
const PATH_ARG: &str = "(Ljava/nio/file/Path;)Ljava/nio/file/Path;";
const STRING_ARG: &str = "(Ljava/lang/String;)Ljava/nio/file/Path;";
const INPUT: u32 = THROWABLE_FIELDS.len() as u32;
const INDEX: u32 = INPUT + 1;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Class {
    Path,
    UnixPath,
    Paths,
    Iterator,
    Watchable,
    InvalidPath,
    ProviderMismatch,
    FileSystem,
    FileSystems,
    Provider,
    WasiFileSystem,
    WasiProvider,
    PathMatcher,
    WasiMatcher,
    FileSystemNotFound,
    FileSystemAlreadyExists,
    ClosedFileSystem,
    ProviderNotFound,
    PatternSyntax,
    Files,
    LinkOption,
    StandardOpenOption,
    WasiOutput,
    FileOutput,
    OpenOption,
    CopyOption,
    DirectoryStream,
    DirectoryFilter,
    WasiDirectoryStream,
    DirectoryIterator,
    AcceptAllDirectoryFilter,
    GlobDirectoryFilter,
}

impl Class {
    pub const ALL: &[Self] = &[
        Self::Path,
        Self::UnixPath,
        Self::Paths,
        Self::Iterator,
        Self::Watchable,
        Self::InvalidPath,
        Self::ProviderMismatch,
        Self::FileSystem,
        Self::FileSystems,
        Self::Provider,
        Self::WasiFileSystem,
        Self::WasiProvider,
        Self::PathMatcher,
        Self::WasiMatcher,
        Self::FileSystemNotFound,
        Self::FileSystemAlreadyExists,
        Self::ClosedFileSystem,
        Self::ProviderNotFound,
        Self::PatternSyntax,
        Self::Files,
        Self::LinkOption,
        Self::StandardOpenOption,
        Self::WasiOutput,
        Self::FileOutput,
        Self::OpenOption,
        Self::CopyOption,
        Self::DirectoryStream,
        Self::DirectoryFilter,
        Self::WasiDirectoryStream,
        Self::DirectoryIterator,
        Self::AcceptAllDirectoryFilter,
        Self::GlobDirectoryFilter,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Path => "java/nio/file/Path",
            Self::UnixPath => "sun/nio/fs/UnixPath",
            Self::Paths => "java/nio/file/Paths",
            Self::Iterator => "javawc/internal/PathIterator",
            Self::Watchable => "java/nio/file/Watchable",
            Self::InvalidPath => "java/nio/file/InvalidPathException",
            Self::ProviderMismatch => "java/nio/file/ProviderMismatchException",
            Self::FileSystem => "java/nio/file/FileSystem",
            Self::FileSystems => "java/nio/file/FileSystems",
            Self::Provider => "java/nio/file/spi/FileSystemProvider",
            Self::WasiFileSystem => "javawc/internal/WasiFileSystem",
            Self::WasiProvider => "javawc/internal/WasiFileSystemProvider",
            Self::PathMatcher => "java/nio/file/PathMatcher",
            Self::WasiMatcher => "javawc/internal/WasiPathMatcher",
            Self::FileSystemNotFound => "java/nio/file/FileSystemNotFoundException",
            Self::FileSystemAlreadyExists => "java/nio/file/FileSystemAlreadyExistsException",
            Self::ClosedFileSystem => "java/nio/file/ClosedFileSystemException",
            Self::ProviderNotFound => "java/nio/file/ProviderNotFoundException",
            Self::PatternSyntax => "java/util/regex/PatternSyntaxException",
            Self::Files => "java/nio/file/Files",
            Self::LinkOption => "java/nio/file/LinkOption",
            Self::StandardOpenOption => "java/nio/file/StandardOpenOption",
            Self::WasiOutput => "javawc/internal/WasiFileOutputStream",
            Self::FileOutput => "java/io/FileOutputStream",
            Self::OpenOption => "java/nio/file/OpenOption",
            Self::CopyOption => "java/nio/file/CopyOption",
            Self::DirectoryStream => "java/nio/file/DirectoryStream",
            Self::DirectoryFilter => "java/nio/file/DirectoryStream$Filter",
            Self::WasiDirectoryStream => "javawc/internal/WasiDirectoryStream",
            Self::DirectoryIterator => "javawc/internal/DirectoryIterator",
            Self::AcceptAllDirectoryFilter => "javawc/internal/AcceptAllDirectoryFilter",
            Self::GlobDirectoryFilter => "javawc/internal/GlobDirectoryFilter",
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Path
            | Self::Watchable
            | Self::PathMatcher
            | Self::OpenOption
            | Self::CopyOption
            | Self::DirectoryStream
            | Self::DirectoryFilter => PUBLIC | INTERFACE | ABSTRACT,
            Self::LinkOption | Self::StandardOpenOption => PUBLIC | FINAL | ENUM,
            Self::UnixPath => 0,
            Self::WasiOutput => FINAL,
            Self::Iterator
            | Self::WasiFileSystem
            | Self::WasiProvider
            | Self::WasiMatcher
            | Self::WasiDirectoryStream
            | Self::DirectoryIterator
            | Self::AcceptAllDirectoryFilter
            | Self::GlobDirectoryFilter => FINAL,
            Self::Paths | Self::FileSystems | Self::Files => PUBLIC | FINAL,
            Self::FileSystem | Self::Provider => PUBLIC | ABSTRACT,
            Self::InvalidPath
            | Self::FileOutput
            | Self::ProviderMismatch
            | Self::FileSystemNotFound
            | Self::FileSystemAlreadyExists
            | Self::ClosedFileSystem
            | Self::ProviderNotFound
            | Self::PatternSyntax => PUBLIC,
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Self::LinkOption | Self::StandardOpenOption => Builtin::Enum,
            Self::WasiOutput | Self::FileOutput => Builtin::OutputStream,
            Self::InvalidPath | Self::ProviderMismatch | Self::PatternSyntax => {
                Builtin::IllegalArgumentException
            }
            Self::FileSystemNotFound | Self::FileSystemAlreadyExists | Self::ProviderNotFound => {
                Builtin::RuntimeException
            }
            Self::ClosedFileSystem => Builtin::IllegalStateException,
            Self::WasiFileSystem => Builtin::NioPath(Self::FileSystem),
            Self::WasiProvider => Builtin::NioPath(Self::Provider),
            _ => Builtin::Object,
        }
    }

    pub fn interfaces(self) -> &'static [Builtin] {
        match self {
            Self::Path => &[
                Builtin::Sam(sam::COMPARABLE),
                Builtin::Collections(collections::Class::Iterable),
                Builtin::NioPath(Self::Watchable),
            ],
            Self::UnixPath => &[Builtin::NioPath(Self::Path)],
            Self::Iterator | Self::DirectoryIterator => {
                &[Builtin::Collections(collections::Class::Iterator)]
            }
            Self::DirectoryStream => &[
                Builtin::Closeable,
                Builtin::Collections(collections::Class::Iterable),
            ],
            Self::WasiDirectoryStream => &[Builtin::NioPath(Self::DirectoryStream)],
            Self::AcceptAllDirectoryFilter | Self::GlobDirectoryFilter => {
                &[Builtin::NioPath(Self::DirectoryFilter)]
            }
            Self::FileSystem => &[Builtin::Closeable],
            Self::LinkOption => &[
                Builtin::NioPath(Self::OpenOption),
                Builtin::NioPath(Self::CopyOption),
            ],
            Self::WasiMatcher => &[Builtin::NioPath(Self::PathMatcher)],
            Self::StandardOpenOption => &[Builtin::NioPath(Self::OpenOption)],
            _ => &[],
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::UnixPath => &[PAYLOAD],
            Self::Iterator | Self::InvalidPath => &[PAYLOAD, ValType::I32],
            Self::PatternSyntax => &[PAYLOAD, PAYLOAD, ValType::I32],
            Self::WasiMatcher | Self::WasiOutput | Self::FileOutput => &[system::EXTERN],
            Self::WasiDirectoryStream => directory::STREAM_FIELDS,
            Self::DirectoryIterator => &[PAYLOAD, PAYLOAD, ValType::I32],
            Self::GlobDirectoryFilter => &[PAYLOAD],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Make(u16),
    String,
    ToFile,
    Iter,
    HasNext,
    Next,
    Text(i32),
    TextWithPath(i32, bool),
    Number(i32),
    NumberWithPath(i32, bool, bool),
    InvalidConstructor(bool),
    InvalidField(u32),
    InvalidMessage,
    System(system::Method),
    FileTest(i32),
    Options(Class, bool),
    Output(output::Method),
    Directory(directory::Method),
}

impl Method {
    const PATH_METHODS: &[(&str, &str, Self)] = &[
        ("toString", "()Ljava/lang/String;", Self::String),
        ("toFile", "()Ljava/io/File;", Self::ToFile),
        ("getFileName", PATH, Self::Text(abi::NAME)),
        ("getParent", PATH, Self::Text(abi::PARENT)),
        ("getRoot", PATH, Self::Text(abi::ROOT)),
        (
            "getName",
            "(I)Ljava/nio/file/Path;",
            Self::Text(abi::ELEMENT),
        ),
        (
            "subpath",
            "(II)Ljava/nio/file/Path;",
            Self::Text(abi::SUBPATH),
        ),
        ("toAbsolutePath", PATH, Self::Text(abi::ABSOLUTE)),
        ("normalize", PATH, Self::Text(abi::NORMALIZE)),
        ("resolve", PATH_ARG, Self::TextWithPath(abi::RESOLVE, false)),
        (
            "resolve",
            STRING_ARG,
            Self::TextWithPath(abi::RESOLVE, true),
        ),
        (
            "resolveSibling",
            PATH_ARG,
            Self::TextWithPath(abi::SIBLING, false),
        ),
        (
            "resolveSibling",
            STRING_ARG,
            Self::TextWithPath(abi::SIBLING, true),
        ),
        (
            "relativize",
            PATH_ARG,
            Self::TextWithPath(abi::RELATIVIZE, false),
        ),
        ("isAbsolute", "()Z", Self::Number(abi::IS_ABSOLUTE)),
        ("getNameCount", "()I", Self::Number(abi::COUNT)),
        ("hashCode", "()I", Self::Number(abi::HASH)),
        (
            "equals",
            "(Ljava/lang/Object;)Z",
            Self::NumberWithPath(abi::COMPARE, false, true),
        ),
        (
            "compareTo",
            "(Ljava/nio/file/Path;)I",
            Self::NumberWithPath(abi::COMPARE, false, false),
        ),
        (
            "compareTo",
            "(Ljava/lang/Object;)I",
            Self::NumberWithPath(abi::COMPARE, false, false),
        ),
        (
            "startsWith",
            "(Ljava/nio/file/Path;)Z",
            Self::NumberWithPath(abi::STARTS_WITH, false, true),
        ),
        (
            "startsWith",
            "(Ljava/lang/String;)Z",
            Self::NumberWithPath(abi::STARTS_WITH, true, true),
        ),
        (
            "endsWith",
            "(Ljava/nio/file/Path;)Z",
            Self::NumberWithPath(abi::ENDS_WITH, false, true),
        ),
        (
            "endsWith",
            "(Ljava/lang/String;)Z",
            Self::NumberWithPath(abi::ENDS_WITH, true, true),
        ),
        ("iterator", "()Ljava/util/Iterator;", Self::Iter),
    ];

    const INVALID_METHODS: &[(&str, &str, Self)] = &[
        (
            "<init>",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            Self::InvalidConstructor(false),
        ),
        (
            "<init>",
            "(Ljava/lang/String;Ljava/lang/String;I)V",
            Self::InvalidConstructor(true),
        ),
        (
            "getInput",
            "()Ljava/lang/String;",
            Self::InvalidField(INPUT),
        ),
        (
            "getReason",
            "()Ljava/lang/String;",
            Self::InvalidField(DETAIL_FIELD),
        ),
        ("getIndex", "()I", Self::InvalidField(INDEX)),
        ("getMessage", "()Ljava/lang/String;", Self::InvalidMessage),
    ];

    const ITER_METHODS: &[(&str, &str, Self)] = &[
        ("hasNext", "()Z", Self::HasNext),
        ("next", "()Ljava/lang/Object;", Self::Next),
    ];

    const FACTORY: &str = "(Ljava/lang/String;[Ljava/lang/String;)Ljava/nio/file/Path;";

    const FILE_TEST: &str = "(Ljava/nio/file/Path;[Ljava/nio/file/LinkOption;)Z";
    const FILE_TESTS: &[(&str, &str, Self)] = &[
        ("exists", Self::FILE_TEST, Self::FileTest(attribute::EXISTS)),
        (
            "notExists",
            Self::FILE_TEST,
            Self::FileTest(attribute::NOT_EXISTS),
        ),
        (
            "isRegularFile",
            Self::FILE_TEST,
            Self::FileTest(attribute::IS_FILE),
        ),
        (
            "isDirectory",
            Self::FILE_TEST,
            Self::FileTest(attribute::IS_DIRECTORY),
        ),
        (
            "isSymbolicLink",
            "(Ljava/nio/file/Path;)Z",
            Self::FileTest(attribute::IS_SYMBOLIC_LINK),
        ),
    ];
    const LINK_OPTIONS: &[(&str, &str, Self)] = &[
        (
            "values",
            "()[Ljava/nio/file/LinkOption;",
            Self::Options(Class::LinkOption, false),
        ),
        (
            "valueOf",
            "(Ljava/lang/String;)Ljava/nio/file/LinkOption;",
            Self::Options(Class::LinkOption, true),
        ),
    ];

    const OPEN_OPTIONS: &[(&str, &str, Self)] = &[
        (
            "values",
            "()[Ljava/nio/file/StandardOpenOption;",
            Self::Options(Class::StandardOpenOption, false),
        ),
        (
            "valueOf",
            "(Ljava/lang/String;)Ljava/nio/file/StandardOpenOption;",
            Self::Options(Class::StandardOpenOption, true),
        ),
    ];

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        if let Some(method) = directory::Method::operation(class, name, descriptor) {
            return Some(Self::Directory(method));
        }
        if let Some(method) = output::Method::operation(class, name, descriptor) {
            return Some(Self::Output(method));
        }
        if let Some(method) = system::Method::find(class, name, descriptor) {
            return Some(Self::System(method));
        }
        if descriptor == Self::FACTORY
            && (class == Class::Path && name == "of" || class == Class::Paths && name == "get")
        {
            return Some(Self::Make(if class == Class::Path { 11 } else { 8 }));
        }
        Self::operations(class)
            .iter()
            .find(|&&(method, signature, _)| (method, signature) == (name, descriptor))
            .map(|&(_, _, method)| {
                if class == Class::Path {
                    Self::Abstract
                } else {
                    method
                }
            })
    }

    fn operations(class: Class) -> &'static [(&'static str, &'static str, Self)] {
        match class {
            Class::Path | Class::UnixPath => Self::PATH_METHODS,
            Class::Iterator => Self::ITER_METHODS,
            Class::InvalidPath => Self::INVALID_METHODS,
            Class::Files => Self::FILE_TESTS,
            Class::LinkOption => Self::LINK_OPTIONS,
            Class::StandardOpenOption => Self::OPEN_OPTIONS,
            _ => &[],
        }
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        let factory = match class {
            Class::Path => Some(("of", Self::FACTORY)),
            Class::Paths => Some(("get", Self::FACTORY)),
            _ => None,
        };
        Self::operations(class)
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
            .chain(factory)
            .chain(output::Method::operation_signatures(class))
            .chain(directory::Method::operation_signatures(class))
            .chain(system::Method::operation_signatures(class))
            .chain(system::pattern_error_signatures(class))
    }

    pub fn access(self) -> u16 {
        if let Self::Directory(method) = self {
            return method.access();
        }
        if let Self::Output(method) = self {
            return method.access();
        }
        if let Self::System(method) = self {
            return method.access();
        }
        PUBLIC
            | match self {
                Self::Make(_) | Self::FileTest(_) | Self::Options(_, _) => STATIC,
                Self::Abstract => ABSTRACT,
                _ => 0,
            }
    }

    pub fn since(self) -> u16 {
        match self {
            Self::Make(release) => release,
            Self::System(method) => method.since(),
            _ => 8,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        if let Self::Output(method) = self {
            return method.emit(linker, code);
        }
        if let Self::Directory(method) = self {
            return method.emit(linker, code);
        }
        if let Self::System(method) = self {
            return method.emit(linker, code);
        }
        let mut locals = Vec::new();
        if matches!(self, Self::Abstract) {
            code.extend([W::Unreachable, W::End]);
            return Ok(Body::new(locals, code));
        }
        let layout = Layout::new(linker)?;
        match self {
            Self::Abstract | Self::Output(_) | Self::System(_) | Self::Directory(_) => {
                unreachable!("method is emitted separately")
            }
            Self::Options(class, by_name) => {
                let option = Builtin::NioPath(class);
                if by_name {
                    super::super::enums::value_of(option, linker, &mut code);
                } else {
                    super::super::enums::values(option, linker, &mut code)?;
                }
            }
            Self::FileTest(operation) => {
                nonnull(0, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(HeapType::Concrete(layout.path)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NioPath(Class::ProviderMismatch)),
                ));
                code.push(W::End);
                if operation != attribute::IS_SYMBOLIC_LINK {
                    nonnull(1, linker, &mut code);
                    let option_array = linker.classes.load("[Ljava/nio/file/LinkOption;")?;
                    code.extend([
                        W::LocalGet(1),
                        cast(option_array),
                        W::ArrayLen,
                        W::LocalSet(3),
                    ]);
                    code.extend([
                        W::Block(BlockType::Empty),
                        W::Loop(BlockType::Empty),
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::I32GeU,
                        W::BrIf(1),
                        W::LocalGet(1),
                        cast(linker.classes.reference_array().unwrap()),
                        W::LocalGet(2),
                        W::ArrayGet(linker.classes.reference_array().unwrap()),
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                    ]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::NullPointerException),
                    ));
                    code.extend([
                        W::End,
                        W::LocalGet(2),
                        W::I32Const(1),
                        W::I32Add,
                        W::LocalSet(2),
                        W::Br(0),
                        W::End,
                        W::End,
                    ]);
                    locals.extend([ValType::I32; 2]);
                }
                layout.path_units(0, &mut code);
                code.push(W::I32Const(operation));
                if operation == attribute::IS_SYMBOLIC_LINK {
                    code.push(W::I32Const(0));
                } else {
                    code.extend([W::LocalGet(3), W::I32Eqz]);
                }
                code.push(W::Call(linker.import(Import::NioFileTest)));
            }
            Self::Make(_) => {
                nonnull(0, linker, &mut code);
                nonnull(1, linker, &mut code);
                let args = linker.classes.load("[Ljava/lang/String;")?;
                code.extend([W::LocalGet(0), W::LocalGet(1), cast(args)]);
                layout.new_path(2, 3, linker, &mut code);
                locals.extend([PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD]);
            }
            Self::String => code.extend(field(layout.path, 0, 0)),
            Self::ToFile => {
                let file = linker.builtin_instance(Builtin::File);
                code.extend(field(layout.path, 0, 0));
                code.extend([W::RefNull(NULL_REF), W::StructNew(file)]);
            }
            Self::Text(operation) => {
                layout.path_units(0, &mut code);
                code.push(W::RefNull(HeapType::Concrete(layout.chars)));
                let arguments = match operation {
                    abi::ELEMENT => (W::LocalGet(1), W::I32Const(0), 2),
                    abi::SUBPATH => (W::LocalGet(1), W::LocalGet(2), 3),
                    _ => (W::I32Const(0), W::I32Const(0), 1),
                };
                code.extend([
                    W::I32Const(operation),
                    arguments.0,
                    arguments.1,
                    W::Call(linker.import(Import::NioPathText)),
                ]);
                if matches!(operation, abi::ABSOLUTE | abi::NORMALIZE) {
                    code.push(W::LocalTee(arguments.2));
                    layout.path_units(0, &mut code);
                    code.extend([
                        W::RefEq,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::Return,
                        W::End,
                        W::LocalGet(arguments.2),
                    ]);
                }
                layout.finish_path(
                    arguments.2,
                    match operation {
                        abi::ELEMENT | abi::SUBPATH => Some(Builtin::IllegalArgumentException),
                        _ => None,
                    },
                    linker,
                    &mut code,
                );
                locals.push(PAYLOAD);
            }
            Self::TextWithPath(operation, string) => {
                layout.other_path(
                    string,
                    Some(Builtin::NioPath(Class::ProviderMismatch)),
                    false,
                    linker,
                    &mut code,
                    &mut locals,
                );
                if matches!(operation, abi::RESOLVE | abi::SIBLING) {
                    layout.path_units(1, &mut code);
                    code.extend([
                        W::RefNull(HeapType::Concrete(layout.chars)),
                        W::I32Const(abi::IS_ABSOLUTE),
                        W::Call(linker.import(Import::NioPathNumber)),
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                        W::Return,
                        W::End,
                    ]);
                }
                layout.path_units(0, &mut code);
                layout.path_units(1, &mut code);
                code.extend([
                    W::I32Const(operation),
                    W::I32Const(0),
                    W::I32Const(0),
                    W::Call(linker.import(Import::NioPathText)),
                ]);
                layout.finish_path(
                    2,
                    Some(Builtin::IllegalArgumentException),
                    linker,
                    &mut code,
                );
                if !string {
                    locals.push(PAYLOAD);
                }
            }
            Self::Number(operation) => {
                layout.path_units(0, &mut code);
                code.extend([
                    W::RefNull(HeapType::Concrete(layout.chars)),
                    W::I32Const(operation),
                    W::Call(linker.import(Import::NioPathNumber)),
                ]);
            }
            Self::NumberWithPath(operation, string, boolean) => {
                let equality = operation == abi::COMPARE && boolean;
                layout.other_path(
                    string,
                    (!boolean).then_some(Builtin::ClassCastException),
                    equality,
                    linker,
                    &mut code,
                    &mut locals,
                );
                layout.path_units(0, &mut code);
                layout.path_units(1, &mut code);
                code.extend([
                    W::I32Const(operation),
                    W::Call(linker.import(Import::NioPathNumber)),
                ]);
                if equality {
                    code.push(W::I32Eqz);
                }
            }
            Self::Iter => {
                let iterator = linker.builtin_instance(Builtin::NioPath(Class::Iterator));
                code.extend([W::LocalGet(0), W::I32Const(0), W::StructNew(iterator)]);
            }
            Self::HasNext | Self::Next => {
                let iterator = linker
                    .classes
                    .load_builtin(Builtin::NioPath(Class::Iterator));
                code.extend(field(iterator, 0, 0));
                code.extend(field_ops(layout.path, 0));
                code.extend(standard::backing(layout.string, layout.chars));
                code.push(W::RefNull(HeapType::Concrete(layout.chars)));
                if matches!(self, Self::HasNext) {
                    code.extend([
                        W::I32Const(abi::COUNT),
                        W::Call(linker.import(Import::NioPathNumber)),
                    ]);
                    code.extend(field(iterator, 0, 1));
                    code.push(W::I32GtU);
                } else {
                    code.push(W::I32Const(abi::ELEMENT));
                    code.extend(field(iterator, 0, 1));
                    code.extend([W::I32Const(0), W::Call(linker.import(Import::NioPathText))]);
                    layout.finish_path(1, Some(Builtin::NoSuchElementException), linker, &mut code);
                    code.extend([W::LocalGet(0), cast(iterator)]);
                    code.extend(field(iterator, 0, 1));
                    code.extend([
                        W::I32Const(1),
                        W::I32Add,
                        W::StructSet {
                            struct_type_index: iterator,
                            field_index: 1,
                        },
                    ]);
                    locals.push(PAYLOAD);
                }
            }
            Self::InvalidConstructor(index) => {
                nonnull(1, linker, &mut code);
                nonnull(2, linker, &mut code);
                if index {
                    code.extend([
                        W::LocalGet(3),
                        W::I32Const(-1),
                        W::I32LtS,
                        W::If(BlockType::Empty),
                    ]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::IllegalArgumentException),
                    ));
                    code.push(W::End);
                }
                layout.invalid_fields(
                    0,
                    W::LocalGet(1),
                    W::LocalGet(2),
                    if index {
                        W::LocalGet(3)
                    } else {
                        W::I32Const(-1)
                    },
                    &mut code,
                );
            }
            Self::InvalidField(index) => code.extend(field(layout.invalid, 0, index)),
            Self::InvalidMessage => {
                code.extend(field(layout.invalid, 0, INDEX));
                code.extend([W::I32Const(-1), W::I32Ne, W::If(BlockType::Empty)]);
                code.extend(field(layout.invalid, 0, DETAIL_FIELD));
                code.push(W::Call(concat::word(" at index ", linker)));
                code.extend(field(layout.invalid, 0, INDEX));
                let method = MethodRef {
                    class: "java/lang/String".into(),
                    name: "valueOf".into(),
                    descriptor: "(I)Ljava/lang/String;".into(),
                };
                code.push(W::Call(linker.call(layout.invalid, &method, false)?));
                code.push(W::Call(concat::word(": ", linker)));
                code.extend(field(layout.invalid, 0, INPUT));
                code.extend([W::Call(linker.concatenate_strings(5)), W::Return, W::End]);
                code.extend(field(layout.invalid, 0, DETAIL_FIELD));
                code.push(W::Call(concat::word(": ", linker)));
                code.extend(field(layout.invalid, 0, INPUT));
                code.push(W::Call(linker.concatenate_strings(3)));
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) struct Layout {
    path: u32,
    string: u32,
    pub(super) chars: u32,
    invalid: u32,
}

impl Layout {
    pub(super) fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        Ok(Self {
            path: linker.builtin_instance(Builtin::NioPath(Class::UnixPath)),
            string: linker.runtime_string(),
            chars: linker.classes.load("[C")?,
            invalid: linker.exception(Builtin::NioPath(Class::InvalidPath)),
        })
    }

    pub(super) fn new_path<R: Read + Seek>(
        &self,
        array: u32,
        status: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        // The stack holds the first String and a nullable array of additional pieces.
        code.extend([W::LocalSet(array)]);
        code.extend(standard::backing(self.string, self.chars));
        code.extend([
            W::LocalGet(array),
            W::RefCastNullable(HeapType::Abstract {
                shared: false,
                ty: wasm_encoder::AbstractHeapType::Array,
            }),
            W::Call(linker.import(Import::NioPathNew)),
            W::LocalSet(array),
            W::LocalTee(status),
            W::I32Const(abi::NULL),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::NullPointerException),
        ));
        code.extend([
            W::End,
            W::LocalGet(status),
            W::If(BlockType::Empty),
            W::StructNewDefault(self.invalid),
            W::LocalSet(status + 1),
            W::LocalGet(array),
            W::StructNew(self.string),
            W::LocalSet(array),
            W::LocalGet(status),
            W::I32Const(abi::NUL),
            W::I32Eq,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(concat::word("Nul character not allowed", linker)),
            W::Else,
            W::Call(concat::word(
                "Malformed input or input contains unmappable characters",
                linker,
            )),
            W::End,
            W::LocalSet(status + 2),
        ]);
        self.invalid_fields(
            status + 1,
            W::LocalGet(array),
            W::LocalGet(status + 2),
            W::I32Const(-1),
            code,
        );
        code.extend([
            W::LocalGet(status + 1),
            W::Throw(TAG),
            W::End,
            W::LocalGet(array),
            W::StructNew(self.string),
            W::StructNew(self.path),
        ]);
    }

    fn invalid_fields(
        &self,
        target: u32,
        input: W<'static>,
        reason: W<'static>,
        index: W<'static>,
        code: &mut Vec<W<'static>>,
    ) {
        for (slot, value) in [(INPUT, input), (DETAIL_FIELD, reason), (INDEX, index)] {
            code.extend([
                W::LocalGet(target),
                cast(self.invalid),
                value,
                W::StructSet {
                    struct_type_index: self.invalid,
                    field_index: slot,
                },
            ]);
        }
    }

    fn path_units(&self, local: u32, code: &mut Vec<W<'static>>) {
        code.extend(field(self.path, local, 0));
        code.extend(standard::backing(self.string, self.chars));
    }

    fn other_path<R: Read + Seek>(
        &self,
        string: bool,
        mismatch: Option<Builtin>,
        equality: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
        locals: &mut Vec<ValType>,
    ) {
        if !equality {
            nonnull(1, linker, code);
        }
        if string {
            code.extend([W::LocalGet(1), W::RefNull(HeapType::Concrete(self.chars))]);
            self.new_path(2, 3, linker, code);
            code.push(W::LocalSet(1));
            locals.extend([PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD]);
        } else {
            code.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(self.path)),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            if let Some(error) = mismatch {
                code.extend(exceptions::throw_new(linker.exception(error)));
            } else {
                code.extend([W::I32Const(0), W::Return]);
            }
            code.push(W::End);
        }
    }

    fn finish_path<R: Read + Seek>(
        &self,
        temporary: u32,
        error: Option<Builtin>,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        code.extend([
            W::LocalTee(temporary),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        if let Some(error) = error {
            code.extend(exceptions::throw_new(linker.exception(error)));
        } else {
            code.extend([W::RefNull(NULL_REF), W::Return]);
        }
        code.extend([
            W::End,
            W::LocalGet(temporary),
            W::StructNew(self.string),
            W::StructNew(self.path),
        ]);
    }
}

fn field(class: u32, local: u32, slot: u32) -> [W<'static>; 3] {
    let [cast, get] = field_ops(class, slot);
    [W::LocalGet(local), cast, get]
}

fn field_ops(class: u32, slot: u32) -> [W<'static>; 2] {
    [
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index: slot,
        },
    ]
}
