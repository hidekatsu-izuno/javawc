//! FileStore mirrors over a live capability-backed filesystem descriptor.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, INTERFACE, PROTECTED, PUBLIC},
    wasm::{
        archive_runtime::{Import, filesystem::store as abi},
        bytecode::{
            Body,
            boxing::Primitive,
            concat,
            documents::{field, nonnull, throw, virtual_call},
            exceptions::{self, Builtin, PAYLOAD},
            link::{Linker, NULL_REF},
        },
    },
};

use super::{Class, Layout, channel, directory, input, system::EXTERN};

const OPEN: &str = "(Ljava/nio/file/Path;)Ljava/nio/file/FileStore;";
const STRING: &str = "()Ljava/lang/String;";
const QUERY_TYPE: &str = "(Ljava/lang/Class;)Z";
const QUERY_NAME: &str = "(Ljava/lang/String;)Z";
const STORE_VIEW: &str = "(Ljava/lang/Class;)Ljava/nio/file/attribute/FileStoreAttributeView;";
const ATTRIBUTE: &str = "(Ljava/lang/String;)Ljava/lang/Object;";
const HANDLE_FIELD: u32 = 0;
const PATH_FIELD: u32 = 1;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Kind {
    Store,
    Linux,
    Attribute,
    FileAttribute,
    StoreAttribute,
    Basic,
    Owner,
    Acl,
    Posix,
    Dos,
    User,
}

use Kind::*;

impl Kind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Store => "java/nio/file/FileStore",
            Linux => "sun/nio/fs/LinuxFileStore",
            Attribute => "java/nio/file/attribute/AttributeView",
            FileAttribute => "java/nio/file/attribute/FileAttributeView",
            StoreAttribute => "java/nio/file/attribute/FileStoreAttributeView",
            Basic => "java/nio/file/attribute/BasicFileAttributeView",
            Acl => "java/nio/file/attribute/AclFileAttributeView",
            Owner => "java/nio/file/attribute/FileOwnerAttributeView",
            Posix => "java/nio/file/attribute/PosixFileAttributeView",
            Dos => "java/nio/file/attribute/DosFileAttributeView",
            User => "java/nio/file/attribute/UserDefinedFileAttributeView",
        }
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Store => PUBLIC | ABSTRACT,
            Linux => 0,
            _ => PUBLIC | ABSTRACT | INTERFACE,
        }
    }

    pub(super) fn parent(self) -> Builtin {
        if self == Linux {
            builtin(Store)
        } else {
            Builtin::Object
        }
    }

    pub(super) fn interfaces(self) -> &'static [Builtin] {
        use Builtin::NioPath;
        use Class::FileStore;
        match self {
            FileAttribute | StoreAttribute => &[NioPath(FileStore(Attribute))],
            Basic | Owner | User => &[NioPath(FileStore(FileAttribute))],
            Acl => &[NioPath(FileStore(Owner))],
            Posix => &[NioPath(FileStore(Basic)), NioPath(FileStore(Owner))],
            Dos => &[NioPath(FileStore(Basic))],
            _ => &[],
        }
    }

    pub(super) fn fields(self) -> &'static [ValType] {
        if self == Linux {
            &[EXTERN, PAYLOAD]
        } else {
            &[]
        }
    }
}

fn builtin(kind: Kind) -> Builtin {
    Builtin::NioPath(Class::FileStore(kind))
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Query,
    Enumerate,
    Open,
    Abstract,
    Init,
    Unsupported,
    Text(i32),
    Space(i32),
    Supports(bool),
    ReadOnly,
    View,
    Attribute,
    Equals,
    Hash,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::WasiFileSystem, "getFileStores", "()Ljava/lang/Iterable;") => Self::Enumerate,
        (Class::Files, "getFileStore", OPEN) => Self::Query,
        (Class::Provider, "getFileStore", OPEN) => Self::Abstract,
        (Class::WasiProvider, "getFileStore", OPEN) => Self::Open,
        (Class::FileStore(Store), "<init>", "()V") => Self::Init,
        (Class::FileStore(Store), "name" | "type", STRING) => Self::Abstract,
        (Class::FileStore(Store), "getTotalSpace" | "getUnallocatedSpace" | "getUsableSpace", "()J") => Self::Abstract,
        (Class::FileStore(Store), "getBlockSize", "()J") => Self::Unsupported,
        (Class::FileStore(Store), "isReadOnly", "()Z") => Self::Abstract,
        (Class::FileStore(Store), "supportsFileAttributeView", QUERY_TYPE | QUERY_NAME) => Self::Abstract,
        (Class::FileStore(Store), "getFileStoreAttributeView", STORE_VIEW) => Self::Abstract,
        (Class::FileStore(Store), "getAttribute", ATTRIBUTE) => Self::Abstract,
        (Class::FileStore(Attribute | Basic | Owner | Posix | Dos | User | Acl), "name", STRING) => Self::Abstract,
        (Class::FileStore(Acl), "getAcl", "()Ljava/util/List;") => Self::Abstract,
        (Class::FileStore(Acl), "setAcl", "(Ljava/util/List;)V") => Self::Abstract,
        (Class::FileStore(Linux), "name", STRING) => Self::Text(abi::NAME),
        (Class::FileStore(Linux), "type", STRING) => Self::Text(abi::TYPE),
        (Class::FileStore(Linux), "toString", STRING) => Self::Text(abi::DISPLAY),
        (Class::FileStore(Linux), "getTotalSpace", "()J") => Self::Space(abi::TOTAL),
        (Class::FileStore(Linux), "getUnallocatedSpace", "()J") => Self::Space(abi::FREE),
        (Class::FileStore(Linux), "getUsableSpace", "()J") => Self::Space(abi::USABLE),
        (Class::FileStore(Linux), "getBlockSize", "()J") => Self::Space(abi::BLOCK),
        (Class::FileStore(Linux), "isReadOnly", "()Z") => Self::ReadOnly,
        (Class::FileStore(Linux), "supportsFileAttributeView", QUERY_TYPE | QUERY_NAME) => Self::Supports(descriptor == QUERY_TYPE),
        (Class::FileStore(Linux), "getFileStoreAttributeView", STORE_VIEW) => Self::View,
        (Class::FileStore(Linux), "getAttribute", ATTRIBUTE) => Self::Attribute,
        (Class::FileStore(Linux), "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (Class::FileStore(Linux), "hashCode", "()I") => Self::Hash,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Query => PUBLIC | crate::java::classfile::STATIC,
            Self::Init => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Unsupported | Self::Space(abi::BLOCK)) {
            10
        } else {
            8
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Query => {
                channel::provider_for(0, linker, &mut code)?;
                let call = virtual_call(
                    Builtin::NioPath(Class::Provider),
                    "getFileStore",
                    OPEN,
                    linker,
                )?;
                code.extend([W::LocalGet(0), W::Call(call)]);
                Vec::new()
            }
            Self::Enumerate => enumerate(linker, &mut code)?,
            Self::Open => open(linker, &mut code)?,
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Init => Vec::new(),
            Self::Unsupported => {
                throw(Builtin::UnsupportedOperationException, linker, &mut code);
                Vec::new()
            }
            Self::Text(key) => {
                emit_text(key, linker, &mut code)?;
                Vec::new()
            }
            Self::Space(key) => space(key, linker, &mut code)?,
            Self::ReadOnly | Self::Hash => {
                let key = if matches!(self, Self::Hash) {
                    abi::HASH
                } else {
                    abi::READ_ONLY
                };
                value(0, key, linker, &mut code);
                code.push(W::I32WrapI64);
                Vec::new()
            }
            Self::Supports(by_type) => {
                supports(by_type, linker, &mut code)?;
                Vec::new()
            }
            Self::View => {
                nonnull(1, linker, &mut code);
                code.push(W::RefNull(NULL_REF));
                Vec::new()
            }
            Self::Attribute => {
                attribute(linker, &mut code)?;
                Vec::new()
            }
            Self::Equals => {
                let store = linker.classes.load_builtin(builtin(Linux));
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(store)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                value(0, abi::IDENTITY, linker, &mut code);
                value(1, abi::IDENTITY, linker, &mut code);
                code.extend([W::I64Eq, W::Else, W::I32Const(0), W::End]);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn enumerate<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::collections::Class::{Collections, LinkedHashSet};
    const STORES: u32 = 1;
    const INDEX: u32 = 2;
    const HANDLE: u32 = 3;
    const NAME: u32 = 4;
    // Several guest directories may share a mount. Keep the first occurrence
    // of each FileStore in preopen order, using the usual FileStore equality.
    let set = Builtin::Collections(LinkedHashSet);
    let (class, init) = input::construct(set, "()V", linker)?;
    let add = virtual_call(set, "add", "(Ljava/lang/Object;)Z", linker)?;
    let wrap = input::call(
        Builtin::Collections(Collections),
        "unmodifiableSet",
        "(Ljava/util/Set;)Ljava/util/Set;",
        linker,
    )?;
    let layout = Layout::new(linker)?;
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(STORES),
        W::Call(init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::I32Const(0),
        W::ArrayNewDefault(layout.chars),
        W::LocalGet(INDEX),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::FileStoreNext)),
        W::LocalSet(INDEX),
        W::LocalSet(NAME),
        W::LocalTee(HANDLE),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(STORES),
        W::LocalGet(HANDLE),
        W::RefAsNonNull,
        W::LocalGet(NAME),
        super::cast(layout.chars),
        W::StructNew(layout.string),
        W::StructNew(layout.path),
        W::StructNew(linker.builtin_instance(builtin(Linux))),
        W::Call(add),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(STORES),
        W::Call(wrap),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, EXTERN, PAYLOAD])
}

fn open<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PATH: u32 = 1;
    const HANDLE: u32 = 2;
    const STATUS: u32 = 3;
    const ERROR: u32 = 4;
    let layout = Layout::new(linker)?;
    directory::check_wasi_path(&layout, PATH, linker, code);
    layout.path_units(PATH, code);
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::FileStoreOpen)),
        W::LocalSet(STATUS),
        W::LocalSet(HANDLE),
    ]);
    directory::path_errors(&layout, PATH, STATUS, ERROR, linker, code)?;
    let class = linker.builtin_instance(builtin(Linux));
    code.extend([
        W::LocalGet(HANDLE),
        W::RefAsNonNull,
        W::LocalGet(PATH),
        W::StructNew(class),
    ]);
    Ok(vec![EXTERN, ValType::I32, PAYLOAD])
}

fn emit_text<R: Read + Seek>(
    key: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.classes.load_builtin(builtin(Linux));
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    field(class, HANDLE_FIELD, 0, code);
    code.extend([
        W::RefAsNonNull,
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::I32Const(key),
        W::Call(linker.import(Import::FileStoreText)),
        W::StructNew(string),
    ]);
    Ok(())
}

fn value<R: Read + Seek>(local: u32, key: i32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let class = linker.classes.load_builtin(builtin(Linux));
    field(class, HANDLE_FIELD, local, code);
    code.extend([
        W::RefAsNonNull,
        W::I32Const(key),
        W::Call(linker.import(Import::FileStoreValue)),
    ]);
}

fn space<R: Read + Seek>(
    key: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const VALUE: u32 = 1;
    const STATUS: u32 = 2;
    const PATH: u32 = 3;
    const ERROR: u32 = 4;
    let class = linker.classes.load_builtin(builtin(Linux));
    let layout = Layout::new(linker)?;
    field(class, PATH_FIELD, 0, code);
    code.push(W::LocalSet(PATH));
    field(class, HANDLE_FIELD, 0, code);
    code.extend([
        W::RefAsNonNull,
        W::I32Const(key),
        W::Call(linker.import(Import::FileStoreSpace)),
        W::LocalSet(STATUS),
        W::LocalSet(VALUE),
    ]);
    directory::path_errors(&layout, PATH, STATUS, ERROR, linker, code)?;
    code.push(W::LocalGet(VALUE));
    Ok(vec![ValType::I64, ValType::I32, PAYLOAD, PAYLOAD])
}

fn supports<R: Read + Seek>(
    by_type: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    nonnull(1, linker, code);
    for (name, class, key) in [
        ("basic", Some(Basic), None),
        ("unix", None, None),
        ("posix", Some(Posix), Some(abi::POSIX)),
        ("owner", Some(Owner), Some(abi::OWNER)),
        ("dos", Some(Dos), Some(abi::XATTR)),
        ("user", Some(User), Some(abi::XATTR)),
    ] {
        if by_type {
            let Some(kind) = class else { continue };
            let class = linker.classes.load_builtin(builtin(kind));
            let mirror = linker.class_mirror(class).1;
            code.extend([W::LocalGet(1), W::Call(mirror), W::RefEq]);
        } else {
            let name = concat::word(name, linker);
            code.extend([W::LocalGet(1), W::Call(name), W::Call(equals)]);
        }
        code.push(W::If(BlockType::Empty));
        if let Some(key) = key {
            value(0, key, linker, code);
            code.push(W::I32WrapI64);
        } else {
            code.push(W::I32Const(1));
        }
        code.extend([W::Return, W::End]);
    }
    code.push(W::I32Const(0));
    Ok(())
}

fn attribute<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    let boxed = input::call(
        Builtin::Wrapper(Primitive::Long),
        "valueOf",
        "(J)Ljava/lang/Long;",
        linker,
    )?;
    nonnull(1, linker, code);
    for (name, method) in [
        ("totalSpace", "getTotalSpace"),
        ("usableSpace", "getUsableSpace"),
        ("unallocatedSpace", "getUnallocatedSpace"),
    ] {
        let word = concat::word(name, linker);
        let get = virtual_call(builtin(Store), method, "()J", linker)?;
        code.extend([
            W::LocalGet(1),
            W::Call(word),
            W::Call(equals),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(get),
            W::Call(boxed),
            W::Return,
            W::End,
        ]);
    }
    let quote = concat::word("'", linker);
    let reason = concat::word("' not recognized", linker);
    code.extend([
        W::Call(quote),
        W::LocalGet(1),
        W::Call(reason),
        W::Call(linker.concatenate_strings(3)),
    ]);
    code.push(W::LocalSet(1));
    exceptions::throw_new_with_message(
        linker.exception(Builtin::UnsupportedOperationException),
        W::LocalGet(1),
        code,
    );
    Ok(())
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    match (owner, name, descriptor) {
        ("java/nio/file/attribute/AclFileAttributeView", "getAcl", "()Ljava/util/List;")
        | ("java/nio/file/attribute/AclFileAttributeView", "setAcl", "(Ljava/util/List;)V")
        | ("java/nio/file/Files" | "java/nio/file/spi/FileSystemProvider", "getFileStore", OPEN)
        | (
            "java/nio/file/FileStore" | "sun/nio/fs/LinuxFileStore",
            "getTotalSpace" | "getUsableSpace" | "getUnallocatedSpace" | "getBlockSize",
            "()J",
        )
        | ("java/nio/file/FileStore" | "sun/nio/fs/LinuxFileStore", "getAttribute", ATTRIBUTE) => {
            Some(&["java/io/IOException"])
        }
        _ => None,
    }
}

pub(super) fn signature(owner: &str, name: &str, descriptor: &str) -> Option<&'static str> {
    match (owner, name, descriptor) {
        ("java/nio/file/FileSystem", "getFileStores", "()Ljava/lang/Iterable;") => {
            Some("()Ljava/lang/Iterable<Ljava/nio/file/FileStore;>;")
        }
        (
            "java/nio/file/FileStore" | "sun/nio/fs/LinuxFileStore",
            "supportsFileAttributeView",
            QUERY_TYPE,
        ) => Some("(Ljava/lang/Class<+Ljava/nio/file/attribute/FileAttributeView;>;)Z"),
        (
            "java/nio/file/FileStore" | "sun/nio/fs/LinuxFileStore",
            "getFileStoreAttributeView",
            STORE_VIEW,
        ) => {
            Some("<V::Ljava/nio/file/attribute/FileStoreAttributeView;>(Ljava/lang/Class<TV;>;)TV;")
        }
        _ => None,
    }
}
