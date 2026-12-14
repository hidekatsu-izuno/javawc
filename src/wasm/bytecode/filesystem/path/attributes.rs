//! Named file attributes, POSIX permission sets and DOS file flags.

mod named;
mod user;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, PUBLIC, STATIC, VARARGS},
    wasm::{
        archive_runtime::{Import, filesystem::path_attributes as abi},
        bytecode::{
            Body,
            boxing::Primitive,
            collections, concat,
            documents::{nonnull, virtual_call},
            exceptions::{self, Builtin, PAYLOAD},
            link::Linker,
        },
    },
};

use super::{
    Class, Layout, basic, basic::Kind::UserView, basic::owner, cast, channel, directory,
    file_store::Kind::User, input,
};

const SET: &str = "(Ljava/nio/file/Path;Ljava/lang/String;Ljava/lang/Object;[Ljava/nio/file/LinkOption;)Ljava/nio/file/Path;";
const PROVIDER_SET: &str =
    "(Ljava/nio/file/Path;Ljava/lang/String;Ljava/lang/Object;[Ljava/nio/file/LinkOption;)V";
const READ: &str =
    "(Ljava/nio/file/Path;Ljava/lang/String;[Ljava/nio/file/LinkOption;)Ljava/util/Map;";
const GET: &str =
    "(Ljava/nio/file/Path;Ljava/lang/String;[Ljava/nio/file/LinkOption;)Ljava/lang/Object;";
const LIST: &str = "()Ljava/util/List;";
const USER_SIZE: &str = "(Ljava/lang/String;)I";
const USER_TRANSFER: &str = "(Ljava/lang/String;Ljava/nio/ByteBuffer;)I";
const DELETE: &str = "(Ljava/lang/String;)V";
const GET_MODE: &str = "(Ljava/nio/file/Path;[Ljava/nio/file/LinkOption;)Ljava/util/Set;";
const SET_MODE: &str = "(Ljava/nio/file/Path;Ljava/util/Set;)Ljava/nio/file/Path;";
const PERMISSION: Builtin = Builtin::NioPath(Class::PosixPermission);
const OPTIONS: &str = "[Ljava/nio/file/LinkOption;";

pub(in crate::wasm::bytecode) const PERMISSIONS: &[&str] = &[
    "OWNER_READ",
    "OWNER_WRITE",
    "OWNER_EXECUTE",
    "GROUP_READ",
    "GROUP_WRITE",
    "GROUP_EXECUTE",
    "OTHERS_READ",
    "OTHERS_WRITE",
    "OTHERS_EXECUTE",
];
const DOS: &[(&str, i32)] = &[
    ("readonly", 0x01),
    ("hidden", 0x02),
    ("system", 0x04),
    ("archive", 0x20),
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Set,
    Get,
    Read,
    WasiRead,
    AbstractOptions,
    Abstract,
    UserView(user::Method),
    WasiSet,
    GetPermissions,
    SetPermissions,
    Enum(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::FileStore(User), "list", LIST) => Self::Abstract,
        (Class::FileStore(User), "size", USER_SIZE) => Self::Abstract,
        (Class::FileStore(User), "read" | "write", USER_TRANSFER) => Self::Abstract,
        (Class::FileStore(User), "delete", DELETE) => Self::Abstract,
        (Class::BasicFile(UserView), "list", LIST) => Self::UserView(user::Method::List),
        (Class::BasicFile(UserView), "size", USER_SIZE) => Self::UserView(user::Method::Size),
        (Class::BasicFile(UserView), "read", USER_TRANSFER) => Self::UserView(user::Method::Read),
        (Class::BasicFile(UserView), "write", USER_TRANSFER) => Self::UserView(user::Method::Write),
        (Class::BasicFile(UserView), "delete", DELETE) => Self::UserView(user::Method::Delete),
        (Class::Files, "readAttributes", READ) => Self::Read,
        (Class::Provider, "readAttributes", READ) => Self::AbstractOptions,
        (Class::WasiProvider, "readAttributes", READ) => Self::WasiRead,
        (Class::Files, "setAttribute", SET) => Self::Set,
        (Class::Files, "getAttribute", GET) => Self::Get,
        (Class::Provider, "setAttribute", PROVIDER_SET) => Self::AbstractOptions,
        (Class::WasiProvider, "setAttribute", PROVIDER_SET) => Self::WasiSet,
        (Class::Files, "getPosixFilePermissions", GET_MODE) => Self::GetPermissions,
        (Class::Files, "setPosixFilePermissions", SET_MODE) => Self::SetPermissions,
        (Class::PosixPermission, "values", "()[Ljava/nio/file/attribute/PosixFilePermission;") => Self::Enum(false),
        (Class::PosixPermission, "valueOf", "(Ljava/lang/String;)Ljava/nio/file/attribute/PosixFilePermission;") => Self::Enum(true),
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Read | Self::Set | Self::Get | Self::GetPermissions => STATIC | VARARGS,
                Self::SetPermissions | Self::Enum(_) => STATIC,
                Self::AbstractOptions => ABSTRACT | VARARGS,
                Self::Abstract => ABSTRACT,
                Self::UserView(_) => 0,
                Self::WasiRead | Self::WasiSet => VARARGS,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Set => {
                channel::provider_for(0, linker, &mut code)?;
                let store = virtual_call(
                    Builtin::NioPath(Class::Provider),
                    "setAttribute",
                    PROVIDER_SET,
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(store),
                    W::LocalGet(0),
                ]);
                Vec::new()
            }
            Self::UserView(method) => method.emit(linker, &mut code)?,
            Self::Abstract | Self::AbstractOptions => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::WasiSet => set_attribute(linker, &mut code)?,
            Self::WasiRead => named::read(linker, &mut code)?,
            Self::Get | Self::Read => {
                named::dispatch(matches!(self, Self::Get), linker, &mut code)?;
                Vec::new()
            }
            Self::GetPermissions => basic::posix::files(false, linker, &mut code)?,
            Self::SetPermissions => basic::posix::files(true, linker, &mut code)?,
            Self::Enum(by_name) => {
                if by_name {
                    super::super::super::enums::value_of(PERMISSION, linker, &mut code);
                } else {
                    super::super::super::enums::values(PERMISSION, linker, &mut code)?;
                }
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn set_attribute<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PATH: u32 = 1;
    const NAME: u32 = 2;
    const VALUE: u32 = 3;
    const OPTIONS_ARG: u32 = 4;
    const FOLLOW: u32 = 5;
    const FIELD: u32 = 6;
    const STATUS: u32 = 7;
    const ERROR: u32 = 8;
    const ITERATOR: u32 = 9;
    const ELEMENT: u32 = 10;
    const MASK: u32 = 11;

    let layout = Layout::new(linker)?;
    directory::check_wasi_path(&layout, PATH, linker, code);
    named::query_mask(&layout, NAME, FIELD, ERROR, true, linker, code)?;
    follows(OPTIONS_ARG, FOLLOW, STATUS, linker, code)?;
    user::if_requested(FIELD, code);
    user::write(&layout, FOLLOW, STATUS, ERROR, ELEMENT, linker, code)?;
    code.extend([W::Return, W::End]);
    for (slot, name) in ["lastModifiedTime", "lastAccessTime", "creationTime"]
        .iter()
        .enumerate()
    {
        if_attribute(FIELD, name, code);
        basic::set_named_time(PATH, FOLLOW, VALUE, ELEMENT, slot, linker, code)?;
        code.extend([W::Return, W::End]);
    }
    if_attribute(FIELD, "owner", code);
    let view = linker.builtin_instance(Builtin::NioPath(Class::BasicFile(basic::Kind::OwnerView)));
    code.extend([W::LocalGet(PATH), W::LocalGet(FOLLOW), W::StructNew(view)]);
    checked_value(
        VALUE,
        ELEMENT,
        Builtin::NioPath(Class::UserPrincipal),
        linker,
        code,
    )?;
    code.extend([
        W::Call(virtual_call(
            owner::VIEW_TYPE,
            "setOwner",
            owner::WRITE,
            linker,
        )?),
        W::Return,
        W::End,
    ]);
    if_attribute(FIELD, "group", code);
    let view = linker.builtin_instance(Builtin::NioPath(Class::BasicFile(basic::Kind::PosixView)));
    code.extend([W::LocalGet(PATH), W::LocalGet(FOLLOW), W::StructNew(view)]);
    checked_value(
        VALUE,
        ELEMENT,
        Builtin::NioPath(Class::GroupPrincipal),
        linker,
        code,
    )?;
    code.extend([
        W::Call(virtual_call(
            basic::posix::VIEW_TYPE,
            "setGroup",
            basic::posix::SET_GROUP,
            linker,
        )?),
        W::Return,
        W::End,
    ]);
    for (attribute, group) in [("uid", false), ("gid", true)] {
        if_attribute(FIELD, attribute, code);
        nonnull(VALUE, linker, code);
        let integer = Builtin::Wrapper(Primitive::Int);
        layout.path_units(PATH, code);
        code.push(W::LocalGet(FOLLOW));
        checked_value(VALUE, ELEMENT, integer, linker, code)?;
        code.extend([
            W::Call(virtual_call(integer, "intValue", "()I", linker)?),
            W::I32Const(i32::from(group)),
            W::Call(linker.import(Import::FilePrincipalSet)),
            W::LocalSet(STATUS),
        ]);
        super::access::normalize_missing(STATUS, linker.classes.target_release(), code);
        directory::principal_errors(&layout, PATH, STATUS, ERROR, linker, code)?;
        code.extend([W::Return, W::End]);
    }
    for &(name, mask) in DOS {
        if_attribute(FIELD, name, code);
        nonnull(VALUE, linker, code);
        let wrapper = Builtin::Wrapper(Primitive::Boolean);
        let unbox = virtual_call(wrapper, "booleanValue", "()Z", linker)?;
        layout.path_units(PATH, code);
        code.extend([
            W::I32Const(abi::SET_DOS),
            W::LocalGet(FOLLOW),
            W::I32Const(mask << 1),
        ]);
        checked_value(VALUE, ELEMENT, wrapper, linker, code)?;
        code.extend([
            W::Call(unbox),
            W::I32Or,
            W::Call(linker.import(Import::FileAttributeValue)),
        ]);
        outcome(&layout, PATH, STATUS, ERROR, linker, code)?;
        code.extend([W::Return, W::End]);
    }
    if_attribute(FIELD, "permissions", code);
    nonnull(VALUE, linker, code);
    let set = Builtin::Collections(collections::Class::Set);
    checked_value(VALUE, ELEMENT, set, linker, code)?;
    code.push(W::LocalSet(VALUE));
    permissions_mask(VALUE, ITERATOR, ELEMENT, MASK, linker, code)?;
    layout.path_units(PATH, code);
    code.extend([
        W::I32Const(abi::SET_MODE),
        W::LocalGet(FOLLOW),
        W::LocalGet(MASK),
    ]);
    code.push(W::Call(linker.import(Import::FileAttributeValue)));
    outcome(&layout, PATH, STATUS, ERROR, linker, code)?;
    code.extend([W::Return, W::End]);
    if_attribute(FIELD, "mode", code);
    nonnull(VALUE, linker, code);
    let wrapper = Builtin::Wrapper(Primitive::Int);
    let unbox = virtual_call(wrapper, "intValue", "()I", linker)?;
    layout.path_units(PATH, code);
    code.extend([W::I32Const(abi::SET_MODE), W::LocalGet(FOLLOW)]);
    checked_value(VALUE, ELEMENT, wrapper, linker, code)?;
    code.extend([
        W::Call(unbox),
        W::Call(linker.import(Import::FileAttributeValue)),
    ]);
    outcome(&layout, PATH, STATUS, ERROR, linker, code)?;
    code.extend([W::Return, W::End]);
    unsupported(NAME, ERROR, linker, code)?;
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

pub(super) fn permissions_mask<R: Read + Seek>(
    set: u32,
    iterator: u32,
    element: u32,
    mask: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let set_type = Builtin::Collections(collections::Class::Set);
    let iter_type = Builtin::Collections(collections::Class::Iterator);
    let iter = virtual_call(set_type, "iterator", "()Ljava/util/Iterator;", linker)?;
    let has = virtual_call(iter_type, "hasNext", "()Z", linker)?;
    let next = virtual_call(iter_type, "next", "()Ljava/lang/Object;", linker)?;
    let ordinal = virtual_call(Builtin::Enum, "ordinal", "()I", linker)?;
    code.extend([
        W::LocalGet(set),
        W::Call(iter),
        W::LocalSet(iterator),
        W::I32Const(0),
        W::LocalSet(mask),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(iterator),
        W::Call(has),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(iterator),
        W::Call(next),
        W::LocalSet(element),
        W::I32Const(0o400),
    ]);
    checked_value(element, element, PERMISSION, linker, code)?;
    code.extend([
        W::Call(ordinal),
        W::I32ShrU,
        W::LocalGet(mask),
        W::I32Or,
        W::LocalSet(mask),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn checked_value<R: Read + Seek>(
    value: u32,
    scratch: u32,
    kind: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.classes.load_builtin(kind);
    code.push(W::LocalGet(value));
    linker.checked_cast(class, scratch, code);
    Ok(())
}

pub(super) fn follows<R: Read + Seek>(
    options: u32,
    follow: u32,
    index: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load(OPTIONS)?;
    nonnull(options, linker, code);
    code.extend([
        W::LocalGet(options),
        cast(array),
        W::ArrayLen,
        W::I32Eqz,
        W::LocalSet(follow),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(options),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(options),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NullPointerException),
    ));
    code.extend([
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

pub(super) fn outcome<R: Read + Seek>(
    layout: &Layout,
    path: u32,
    status: u32,
    failure: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalTee(status),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalGet(status),
        W::I32Sub,
        W::LocalSet(status),
    ]);
    directory::path_errors(layout, path, status, failure, linker, code)?;
    code.extend([W::Unreachable, W::End]);
    Ok(())
}

fn if_attribute(local: u32, name: &str, code: &mut Vec<W<'static>>) {
    let bit = abi::NAMES
        .iter()
        .position(|&key| key == name)
        .expect("known writable attribute");
    code.extend([
        W::LocalGet(local),
        W::I32Const(1 << bit),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
}

fn unsupported<R: Read + Seek>(
    name: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let quote = concat::word("'", linker);
    let suffix = concat::word("' not recognized", linker);
    code.extend([
        W::Call(quote),
        W::LocalGet(name),
        W::Call(suffix),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(scratch),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(scratch),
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
        (
            "java/nio/file/attribute/UserDefinedFileAttributeView"
            | "sun/nio/fs/LinuxUserDefinedFileAttributeView",
            "list" | "read" | "size" | "write" | "delete",
            LIST | USER_TRANSFER | USER_SIZE | DELETE,
        ) => Some(&["java/io/IOException"]),
        (
            "java/nio/file/Files" | "java/nio/file/spi/FileSystemProvider",
            "readAttributes",
            READ,
        )
        | ("java/nio/file/Files", "setAttribute", SET)
        | ("java/nio/file/Files", "getAttribute", GET)
        | ("java/nio/file/spi/FileSystemProvider", "setAttribute", PROVIDER_SET)
        | ("java/nio/file/Files", "getPosixFilePermissions", GET_MODE)
        | ("java/nio/file/Files", "setPosixFilePermissions", SET_MODE) => {
            Some(&["java/io/IOException"])
        }
        _ => None,
    }
}

pub(super) fn signature(owner: &str, name: &str, descriptor: &str) -> Option<&'static str> {
    match (owner, name, descriptor) {
        (
            "java/nio/file/attribute/UserDefinedFileAttributeView"
            | "sun/nio/fs/LinuxUserDefinedFileAttributeView",
            "list",
            LIST,
        ) => Some("()Ljava/util/List<Ljava/lang/String;>;"),
        (
            "java/nio/file/Files" | "java/nio/file/spi/FileSystemProvider",
            "readAttributes",
            READ,
        ) => Some(
            "(Ljava/nio/file/Path;Ljava/lang/String;[Ljava/nio/file/LinkOption;)Ljava/util/Map<Ljava/lang/String;Ljava/lang/Object;>;",
        ),
        ("java/nio/file/Files", "getPosixFilePermissions", GET_MODE) => Some(
            "(Ljava/nio/file/Path;[Ljava/nio/file/LinkOption;)Ljava/util/Set<Ljava/nio/file/attribute/PosixFilePermission;>;",
        ),
        ("java/nio/file/Files", "setPosixFilePermissions", SET_MODE) => Some(
            "(Ljava/nio/file/Path;Ljava/util/Set<Ljava/nio/file/attribute/PosixFilePermission;>;)Ljava/nio/file/Path;",
        ),
        _ => None,
    }
}
