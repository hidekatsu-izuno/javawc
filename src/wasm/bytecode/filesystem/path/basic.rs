//! BasicFileAttributes and provider-backed file timestamp views.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, INTERFACE, PRIVATE, PUBLIC, STATIC, VARARGS},
    wasm::{
        archive_runtime::{Import, filesystem::basic as abi},
        bytecode::{
            Body,
            boxing::Primitive,
            builder::TextBuilder,
            concat,
            documents::{field, nonnull, throw, virtual_call},
            exceptions::{Builtin, PAYLOAD},
            link::{Linker, NULL_REF},
        },
    },
};

use super::{
    Class, Layout, attributes, cast, channel, directory, file_store, file_time, input,
    system::EXTERN,
};

const QUERY: &str = "(Ljava/nio/file/Path;Ljava/lang/Class;[Ljava/nio/file/LinkOption;)Ljava/nio/file/attribute/BasicFileAttributes;";
const VIEW: &str = "(Ljava/nio/file/Path;Ljava/lang/Class;[Ljava/nio/file/LinkOption;)Ljava/nio/file/attribute/FileAttributeView;";
const READ: &str = "()Ljava/nio/file/attribute/BasicFileAttributes;";
const SET: &str = "(Ljava/nio/file/attribute/FileTime;Ljava/nio/file/attribute/FileTime;Ljava/nio/file/attribute/FileTime;)V";
const SIZE: &str = "(Ljava/nio/file/Path;)J";
const LAST_MODIFIED: &str =
    "(Ljava/nio/file/Path;[Ljava/nio/file/LinkOption;)Ljava/nio/file/attribute/FileTime;";
const SET_MODIFIED: &str =
    "(Ljava/nio/file/Path;Ljava/nio/file/attribute/FileTime;)Ljava/nio/file/Path;";
const TIME: &str = "()Ljava/nio/file/attribute/FileTime;";
const LINK_OPTIONS: &str = "[Ljava/nio/file/LinkOption;";
const LONG_TEXT: &str = "(J)Ljava/lang/String;";
const BASIC_VIEW: Builtin = Builtin::NioPath(Class::FileStore(file_store::Kind::Basic));
const FILE_TIME: Builtin = Builtin::NioPath(Class::FileTime);
const FILESYSTEM_PROVIDER: Builtin = Builtin::NioPath(Class::Provider);
const CACHED_KEY: u32 = 1;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Kind {
    Attributes,
    UnixAttributes,
    UnixView,
    Key,
}

use Kind::*;

fn builtin(kind: Kind) -> Builtin {
    Builtin::NioPath(Class::BasicFile(kind))
}

impl Kind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Attributes => "java/nio/file/attribute/BasicFileAttributes",
            UnixAttributes => "sun/nio/fs/UnixFileAttributes$UnixAsBasicFileAttributes",
            UnixView => "sun/nio/fs/UnixFileAttributeViews$Basic",
            Key => "sun/nio/fs/UnixFileKey",
        }
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Attributes => PUBLIC | ABSTRACT | INTERFACE,
            UnixAttributes => PRIVATE,
            UnixView | Key => 0,
        }
    }

    pub(super) fn interfaces(self) -> &'static [Builtin] {
        match self {
            UnixAttributes => &[Builtin::NioPath(Class::BasicFile(Attributes))],
            UnixView => &[BASIC_VIEW],
            _ => &[],
        }
    }

    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            Attributes => &[],
            UnixAttributes => &[EXTERN, PAYLOAD],
            UnixView => &[PAYLOAD, ValType::I32],
            Key => &[ValType::I64, ValType::I64],
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    AbstractOptions,
    Query(bool),
    WasiQuery(bool),
    SizeOrModified(bool),
    SetModified,
    ViewName,
    Read,
    Set,
    Time(i32),
    Kind(i32),
    Size,
    FileKey,
    KeyEquals,
    KeyHash,
    KeyText,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Files, "readAttributes", QUERY) => Self::Query(false),
        (Class::Files, "getFileAttributeView", VIEW) => Self::Query(true),
        (Class::Provider, "readAttributes", QUERY) => Self::AbstractOptions,
        (Class::Provider, "getFileAttributeView", VIEW) => Self::AbstractOptions,
        (Class::WasiProvider, "readAttributes", QUERY) => Self::WasiQuery(false),
        (Class::WasiProvider, "getFileAttributeView", VIEW) => Self::WasiQuery(true),
        (Class::Files, "size", SIZE) => Self::SizeOrModified(false),
        (Class::Files, "getLastModifiedTime", LAST_MODIFIED) => Self::SizeOrModified(true),
        (Class::Files, "setLastModifiedTime", SET_MODIFIED) => Self::SetModified,
        (Class::FileStore(file_store::Kind::Basic), "readAttributes", READ) => Self::Abstract,
        (Class::FileStore(file_store::Kind::Basic), "setTimes", SET) => Self::Abstract,
        (Class::BasicFile(UnixView), "name", "()Ljava/lang/String;") => Self::ViewName,
        (Class::BasicFile(UnixView), "readAttributes", READ) => Self::Read,
        (Class::BasicFile(UnixView), "setTimes", SET) => Self::Set,
        (Class::BasicFile(Attributes), "lastModifiedTime" | "lastAccessTime" | "creationTime", TIME) => Self::Abstract,
        (Class::BasicFile(Attributes), "isRegularFile" | "isDirectory" | "isSymbolicLink" | "isOther", "()Z") => Self::Abstract,
        (Class::BasicFile(Attributes), "size", "()J") => Self::Abstract,
        (Class::BasicFile(Attributes), "fileKey", "()Ljava/lang/Object;") => Self::Abstract,
        (Class::BasicFile(UnixAttributes), "lastModifiedTime", TIME) => Self::Time(abi::MODIFIED),
        (Class::BasicFile(UnixAttributes), "lastAccessTime", TIME) => Self::Time(abi::ACCESS),
        (Class::BasicFile(UnixAttributes), "creationTime", TIME) => Self::Time(abi::CREATED),
        (Class::BasicFile(UnixAttributes), "isRegularFile", "()Z") => Self::Kind(abi::REGULAR),
        (Class::BasicFile(UnixAttributes), "isDirectory", "()Z") => Self::Kind(abi::DIRECTORY),
        (Class::BasicFile(UnixAttributes), "isSymbolicLink", "()Z") => Self::Kind(abi::SYMLINK),
        (Class::BasicFile(UnixAttributes), "isOther", "()Z") => Self::Kind(abi::OTHER),
        (Class::BasicFile(UnixAttributes), "size", "()J") => Self::Size,
        (Class::BasicFile(UnixAttributes), "fileKey", "()Ljava/lang/Object;") => Self::FileKey,
        (Class::BasicFile(Key), "equals", "(Ljava/lang/Object;)Z") => Self::KeyEquals,
        (Class::BasicFile(Key), "hashCode", "()I") => Self::KeyHash,
        (Class::BasicFile(Key), "toString", "()Ljava/lang/String;") => Self::KeyText,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::AbstractOptions => ABSTRACT | VARARGS,
                Self::Query(_) | Self::SizeOrModified(true) => STATIC | VARARGS,
                Self::SizeOrModified(false) | Self::SetModified => STATIC,
                Self::WasiQuery(_) => VARARGS,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Abstract | Self::AbstractOptions => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Query(view) => {
                let (name, descriptor) = if view {
                    ("getFileAttributeView", VIEW)
                } else {
                    ("readAttributes", QUERY)
                };
                let call = virtual_call(FILESYSTEM_PROVIDER, name, descriptor, linker)?;
                channel::provider_for(0, linker, &mut code)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(call),
                ]);
                Vec::new()
            }
            Self::WasiQuery(view) => wasi_query(view, linker, &mut code)?,
            Self::SizeOrModified(modified) => {
                let query = virtual_call(FILESYSTEM_PROVIDER, "readAttributes", QUERY, linker)?;
                let getter = if modified {
                    ("lastModifiedTime", TIME)
                } else {
                    ("size", "()J")
                };
                let field = virtual_call(builtin(Attributes), getter.0, getter.1, linker)?;
                channel::provider_for(0, linker, &mut code)?;
                let attributes = linker.classes.load_builtin(builtin(Attributes));
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.class_mirror(attributes).1),
                    if modified {
                        W::LocalGet(1)
                    } else {
                        empty_options(linker)?
                    },
                    W::Call(query),
                    W::Call(field),
                ]);
                Vec::new()
            }
            Self::SetModified => {
                if linker.classes.target_release() >= 11 {
                    nonnull(1, linker, &mut code);
                }
                let view = virtual_call(FILESYSTEM_PROVIDER, "getFileAttributeView", VIEW, linker)?;
                let set = virtual_call(BASIC_VIEW, "setTimes", SET, linker)?;
                channel::provider_for(0, linker, &mut code)?;
                let basic = linker.classes.load_builtin(BASIC_VIEW);
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.class_mirror(basic).1),
                    empty_options(linker)?,
                    W::Call(view),
                    W::LocalGet(1),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::Call(set),
                    W::LocalGet(0),
                ]);
                Vec::new()
            }
            Self::ViewName => {
                code.push(W::Call(concat::word("basic", linker)));
                Vec::new()
            }
            Self::Read => {
                let view = linker.classes.load_builtin(builtin(UnixView));
                field(view, 0, 0, &mut code);
                code.push(W::LocalSet(1));
                field(view, 1, 0, &mut code);
                code.push(W::LocalSet(2));
                open_snapshot(1, 2, 3, 4, 5, linker, &mut code)?;
                vec![PAYLOAD, ValType::I32, EXTERN, ValType::I32, PAYLOAD]
            }
            Self::Set => set_times(linker, &mut code)?,
            Self::Time(property) => {
                let attributes = linker.classes.load_builtin(builtin(UnixAttributes));
                field(attributes, 0, 0, &mut code);
                code.extend([
                    W::RefAsNonNull,
                    W::I32Const(property),
                    W::Call(linker.import(Import::FileBasicTime)),
                ]);
                file_time::new(linker.builtin_instance(FILE_TIME), &mut code);
                Vec::new()
            }
            Self::Kind(kind) => {
                attribute_number(abi::KIND, linker, &mut code);
                code.extend([W::I64Const(i64::from(kind)), W::I64Eq]);
                Vec::new()
            }
            Self::Size => {
                attribute_number(abi::SIZE, linker, &mut code);
                Vec::new()
            }
            Self::FileKey => file_key(linker, &mut code),
            Self::KeyEquals | Self::KeyHash | Self::KeyText => key_method(self, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn empty_options<R: Read + Seek>(linker: &mut Linker<R>) -> Result<W<'static>> {
    Ok(W::ArrayNewFixed {
        array_type_index: linker.classes.load(LINK_OPTIONS)?,
        array_size: 0,
    })
}

fn wasi_query<R: Read + Seek>(
    view: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FOLLOW: u32 = 4;
    const INDEX: u32 = 5;
    let layout = Layout::new(linker)?;
    directory::check_wasi_path(&layout, 1, linker, code);
    nonnull(2, linker, code);
    attributes::follows(3, FOLLOW, INDEX, linker, code)?;
    let expected = linker.classes.load_builtin(if view {
        BASIC_VIEW
    } else {
        builtin(Attributes)
    });
    code.extend([
        W::LocalGet(2),
        W::Call(linker.class_mirror(expected).1),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    if view {
        code.extend([W::RefNull(NULL_REF), W::Return]);
    } else {
        throw(Builtin::UnsupportedOperationException, linker, code);
    }
    code.push(W::End);
    let mut locals = vec![ValType::I32; 2];
    if view {
        let view = linker.builtin_instance(builtin(UnixView));
        code.extend([W::LocalGet(1), W::LocalGet(FOLLOW), W::StructNew(view)]);
    } else {
        open_snapshot(1, FOLLOW, 6, 7, 8, linker, code)?;
        locals.extend([EXTERN, ValType::I32, PAYLOAD]);
    }
    Ok(locals)
}

fn open_snapshot<R: Read + Seek>(
    path: u32,
    follow: u32,
    handle: u32,
    status: u32,
    failure: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let layout = Layout::new(linker)?;
    layout.path_units(path, code);
    code.extend([
        W::LocalGet(follow),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::FileBasicOpen)),
        W::LocalSet(status),
        W::LocalSet(handle),
    ]);
    super::access::normalize_missing(status, linker.classes.target_release(), code);
    directory::path_errors(&layout, path, status, failure, linker, code)?;
    let attributes = linker.builtin_instance(builtin(UnixAttributes));
    code.extend([
        W::LocalGet(handle),
        W::RefNull(NULL_REF),
        W::StructNew(attributes),
    ]);
    Ok(())
}

fn set_times<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PATH: u32 = 4;
    const MASK: u32 = 5;
    const MODIFIED: u32 = 6;
    const ACCESS: u32 = 7;
    const STATUS: u32 = 8;
    const FAILURE: u32 = 9;
    let nanos = linker
        .object_constant(
            Builtin::Concurrent(crate::wasm::bytecode::concurrent::Class::TimeUnit),
            "NANOSECONDS",
        )
        .index;
    let to = virtual_call(
        FILE_TIME,
        "to",
        "(Ljava/util/concurrent/TimeUnit;)J",
        linker,
    )?;
    let unit = linker.classes.load("java/util/concurrent/TimeUnit")?;
    let init = linker.initialize(unit);
    for (parameter, local, bit) in [
        (1, MODIFIED, abi::CHANGE_MODIFIED),
        (2, ACCESS, abi::CHANGE_ACCESS),
    ] {
        code.extend([
            W::LocalGet(parameter),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(parameter),
            W::Call(init),
            W::GlobalGet(nanos),
            W::Call(to),
            W::LocalSet(local),
            W::LocalGet(MASK),
            W::I32Const(bit),
            W::I32Or,
            W::LocalSet(MASK),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(MASK),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    let view = linker.classes.load_builtin(builtin(UnixView));
    field(view, 0, 0, code);
    code.push(W::LocalSet(PATH));
    let layout = Layout::new(linker)?;
    layout.path_units(PATH, code);
    field(view, 1, 0, code);
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::LocalGet(MASK),
        W::LocalGet(MODIFIED),
        W::LocalGet(ACCESS),
        W::Call(linker.import(Import::FileBasicSetTimes)),
        W::LocalSet(STATUS),
    ]);
    directory::path_errors(&layout, PATH, STATUS, FAILURE, linker, code)?;
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I64,
        ValType::I64,
        ValType::I32,
        PAYLOAD,
    ])
}

fn attribute_number<R: Read + Seek>(kind: i32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let attributes = linker.classes.load_builtin(builtin(UnixAttributes));
    field(attributes, 0, 0, code);
    code.extend([
        W::RefAsNonNull,
        W::I32Const(kind),
        W::Call(linker.import(Import::FileBasicNumber)),
    ]);
}

fn file_key<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    let attributes = linker.classes.load_builtin(builtin(UnixAttributes));
    field(attributes, CACHED_KEY, 0, code);
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(attributes),
    ]);
    attribute_number(abi::DEVICE, linker, code);
    attribute_number(abi::INODE, linker, code);
    let key = linker.builtin_instance(builtin(Key));
    code.extend([
        W::StructNew(key),
        W::LocalTee(1),
        W::StructSet {
            struct_type_index: attributes,
            field_index: CACHED_KEY,
        },
        W::End,
        W::LocalGet(1),
    ]);
    vec![PAYLOAD]
}

fn key_method<R: Read + Seek>(
    operation: Method,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let key = linker.classes.load_builtin(builtin(Key));
    let long = Builtin::Wrapper(Primitive::Long);
    match operation {
        Method::KeyEquals => {
            code.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(key)),
                W::If(BlockType::Result(ValType::I32)),
            ]);
            for member in [0, 1] {
                field(key, member, 0, code);
                field(key, member, 1, code);
                code.push(W::I64Eq);
            }
            code.extend([W::I32And, W::Else, W::I32Const(0), W::End]);
        }
        Method::KeyHash => {
            let hash = input::call(long, "hashCode", "(J)I", linker)?;
            for member in [0, 1] {
                field(key, member, 0, code);
                code.push(W::Call(hash));
            }
            code.push(W::I32Add);
        }
        Method::KeyText => {
            let hexa = input::call(long, "toHexString", LONG_TEXT, linker)?;
            let decimal = input::call(long, "toString", LONG_TEXT, linker)?;
            let builder = TextBuilder::start(1, linker, code)?;
            for (member, prefix, render) in [(0, "(dev=", hexa), (1, ",ino=", decimal)] {
                builder.append([W::Call(concat::word(prefix, linker))], code);
                let mut value = Vec::new();
                field(key, member, 0, &mut value);
                value.push(W::Call(render));
                builder.append(value, code);
            }
            builder.append([W::Call(concat::word(")", linker))], code);
            builder.finish(code);
            return Ok(vec![PAYLOAD]);
        }
        _ => unreachable!("file key operation"),
    }
    Ok(Vec::new())
}

pub(super) fn signature(owner: &str, name: &str, descriptor: &str) -> Option<&'static str> {
    match (owner, name, descriptor) {
        (
            "java/nio/file/Files" | "java/nio/file/spi/FileSystemProvider",
            "readAttributes",
            QUERY,
        ) => Some(
            "<A::Ljava/nio/file/attribute/BasicFileAttributes;>(Ljava/nio/file/Path;Ljava/lang/Class<TA;>;[Ljava/nio/file/LinkOption;)TA;",
        ),
        (
            "java/nio/file/Files" | "java/nio/file/spi/FileSystemProvider",
            "getFileAttributeView",
            VIEW,
        ) => Some(
            "<V::Ljava/nio/file/attribute/FileAttributeView;>(Ljava/nio/file/Path;Ljava/lang/Class<TV;>;[Ljava/nio/file/LinkOption;)TV;",
        ),
        _ => None,
    }
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    match (owner, name, descriptor) {
        (
            "java/nio/file/Files" | "java/nio/file/spi/FileSystemProvider",
            "readAttributes",
            QUERY,
        )
        | (
            "java/nio/file/attribute/BasicFileAttributeView"
            | "sun/nio/fs/UnixFileAttributeViews$Basic",
            "readAttributes",
            READ,
        )
        | (
            "java/nio/file/attribute/BasicFileAttributeView"
            | "sun/nio/fs/UnixFileAttributeViews$Basic",
            "setTimes",
            SET,
        )
        | ("java/nio/file/Files", "size", SIZE)
        | ("java/nio/file/Files", "getLastModifiedTime", LAST_MODIFIED)
        | ("java/nio/file/Files", "setLastModifiedTime", SET_MODIFIED) => {
            Some(&["java/io/IOException"])
        }
        _ => None,
    }
}
