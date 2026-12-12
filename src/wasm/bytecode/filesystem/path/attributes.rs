//! POSIX permission sets and DOS file flags for the default provider.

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

use super::{Class, Layout, basic, basic::owner, cast, channel, directory, input};

const SET: &str = "(Ljava/nio/file/Path;Ljava/lang/String;Ljava/lang/Object;[Ljava/nio/file/LinkOption;)Ljava/nio/file/Path;";
const PROVIDER_SET: &str =
    "(Ljava/nio/file/Path;Ljava/lang/String;Ljava/lang/Object;[Ljava/nio/file/LinkOption;)V";
const GET: &str =
    "(Ljava/nio/file/Path;Ljava/lang/String;[Ljava/nio/file/LinkOption;)Ljava/lang/Object;";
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
    ("dos:readonly", 0x01),
    ("dos:hidden", 0x02),
    ("dos:system", 0x04),
    ("dos:archive", 0x20),
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Set,
    Get,
    AbstractSet,
    WasiSet,
    GetPermissions,
    SetPermissions,
    Enum(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Files, "setAttribute", SET) => Self::Set,
        (Class::Files, "getAttribute", GET) => Self::Get,
        (Class::Provider, "setAttribute", PROVIDER_SET) => Self::AbstractSet,
        (Class::WasiProvider, "setAttribute", PROVIDER_SET) => Self::WasiSet,
        (Class::Files, "getPosixFilePermissions", GET_MODE) => Self::GetPermissions,
        (Class::Files, "setPosixFilePermissions", SET_MODE) => Self::SetPermissions,
        (Class::PosixPermission, "values", "()[Ljava/nio/file/attribute/PosixFilePermission;") => Self::Enum(false),
        (Class::PosixPermission, "valueOf", "(Ljava/lang/String;)Ljava/nio/file/attribute/PosixFilePermission;") => Self::Enum(true),
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Set | Self::Get | Self::GetPermissions => STATIC | VARARGS,
                Self::SetPermissions | Self::Enum(_) => STATIC,
                Self::AbstractSet => ABSTRACT | VARARGS,
                Self::WasiSet => VARARGS,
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
            Self::AbstractSet => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::WasiSet => set_attribute(linker, &mut code)?,
            Self::Get => get_attribute(linker, &mut code)?,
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
    const TEMP: u32 = 6;
    const STATUS: u32 = 7;
    const ERROR: u32 = 8;
    const ITERATOR: u32 = 9;
    const ELEMENT: u32 = 10;
    const MASK: u32 = 11;

    let layout = Layout::new(linker)?;
    directory::check_wasi_path(&layout, PATH, linker, code);
    nonnull(NAME, linker, code);
    follows(OPTIONS_ARG, FOLLOW, TEMP, linker, code)?;
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    if_owner(NAME, equals, linker, code);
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
    if_group(NAME, equals, linker, code);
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
    for (attribute, operation) in [
        ("unix:uid", Import::FileOwnerSet),
        ("unix:gid", Import::FileGroupSet),
    ] {
        if_attribute(NAME, attribute, equals, linker, code);
        nonnull(VALUE, linker, code);
        let integer = Builtin::Wrapper(Primitive::Int);
        layout.path_units(PATH, code);
        code.push(W::LocalGet(FOLLOW));
        checked_value(VALUE, ELEMENT, integer, linker, code)?;
        code.extend([
            W::Call(virtual_call(integer, "intValue", "()I", linker)?),
            W::Call(linker.import(operation)),
            W::LocalSet(STATUS),
        ]);
        super::access::normalize_missing(STATUS, linker.classes.target_release(), code);
        directory::path_errors(&layout, PATH, STATUS, ERROR, linker, code)?;
        code.extend([W::Return, W::End]);
    }
    for &(name, mask) in DOS {
        if_attribute(NAME, name, equals, linker, code);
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
    if_attribute(NAME, "posix:permissions", equals, linker, code);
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
    if_attribute(NAME, "unix:mode", equals, linker, code);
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

fn get_attribute<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PATH: u32 = 0;
    const NAME: u32 = 1;
    const FOLLOW: u32 = 3;
    const TEMP: u32 = 4;
    const STATUS: u32 = 5;
    const ERROR: u32 = 6;

    let layout = Layout::new(linker)?;
    directory::check_wasi_path(&layout, PATH, linker, code);
    nonnull(NAME, linker, code);
    follows(2, FOLLOW, TEMP, linker, code)?;
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    if_owner(NAME, equals, linker, code);
    let get_owner = input::call(
        Builtin::NioPath(Class::Files),
        "getOwner",
        owner::GET,
        linker,
    )?;
    code.extend([
        W::LocalGet(PATH),
        W::LocalGet(2),
        W::Call(get_owner),
        W::Return,
        W::End,
    ]);
    let posix = Builtin::NioPath(Class::BasicFile(basic::Kind::UnixPosix));
    let api = Builtin::NioPath(Class::BasicFile(basic::Kind::PosixAttributes));
    let read = input::call(
        Builtin::NioPath(Class::Files),
        "readAttributes",
        basic::QUERY,
        linker,
    )?;
    let class = linker.classes.load_builtin(api);
    let mirror = linker.class_mirror(class).1;
    if_group(NAME, equals, linker, code);
    code.extend([
        W::LocalGet(PATH),
        W::Call(mirror),
        W::LocalGet(2),
        W::Call(read),
        W::Call(virtual_call(api, "group", basic::posix::GROUP, linker)?),
        W::Return,
        W::End,
    ]);
    if_attribute(NAME, "unix:gid", equals, linker, code);
    code.extend([
        W::LocalGet(PATH),
        W::Call(mirror),
        W::LocalGet(2),
        W::Call(read),
        cast(linker.classes.load_builtin(posix)),
        W::StructGet {
            struct_type_index: linker.classes.load_builtin(posix),
            field_index: 0,
        },
        W::RefAsNonNull,
        W::I32Const(crate::wasm::archive_runtime::filesystem::basic::GID),
        W::Call(linker.import(Import::FileBasicNumber)),
        W::I32WrapI64,
        W::Call(linker.wrapper_factory(Primitive::Int)),
        W::Return,
        W::End,
    ]);
    if_attribute(NAME, "unix:uid", equals, linker, code);
    layout.path_units(PATH, code);
    code.extend([
        W::LocalGet(FOLLOW),
        W::I32Const(0), // Only request the numeric uid.
        W::Call(linker.import(Import::FileOwnerGet)),
        W::LocalSet(STATUS),
        W::LocalSet(TEMP),
        W::Drop,
    ]);
    super::access::normalize_missing(STATUS, linker.classes.target_release(), code);
    directory::path_errors(&layout, PATH, STATUS, ERROR, linker, code)?;
    code.extend([
        W::LocalGet(TEMP),
        W::Call(linker.wrapper_factory(Primitive::Int)),
        W::Return,
        W::End,
    ]);
    for &(name, mask) in DOS {
        if_attribute(NAME, name, equals, linker, code);
        let boxed = linker.wrapper_factory(Primitive::Boolean);
        layout.path_units(PATH, code);
        code.extend([
            W::I32Const(abi::GET_DOS),
            W::LocalGet(FOLLOW),
            W::I32Const(0),
            W::Call(linker.import(Import::FileAttributeValue)),
        ]);
        outcome(&layout, PATH, STATUS, ERROR, linker, code)?;
        code.extend([
            W::LocalGet(STATUS),
            W::I32Const(mask),
            W::I32And,
            W::I32Eqz,
            W::I32Eqz,
            W::Call(boxed),
            W::Return,
            W::End,
        ]);
    }
    if_attribute(NAME, "unix:mode", equals, linker, code);
    let boxed = linker.wrapper_factory(Primitive::Int);
    layout.path_units(PATH, code);
    code.extend([
        W::I32Const(abi::GET_MODE),
        W::LocalGet(FOLLOW),
        W::I32Const(0),
        W::Call(linker.import(Import::FileAttributeValue)),
    ]);
    outcome(&layout, PATH, STATUS, ERROR, linker, code)?;
    code.extend([W::LocalGet(STATUS), W::Call(boxed), W::Return, W::End]);
    if_attribute(NAME, "posix:permissions", equals, linker, code);
    let permissions = input::call(
        Builtin::NioPath(Class::Files),
        "getPosixFilePermissions",
        GET_MODE,
        linker,
    )?;
    code.extend([
        W::LocalGet(PATH),
        W::LocalGet(2),
        W::Call(permissions),
        W::Return,
        W::End,
    ]);
    unsupported(NAME, ERROR, linker, code)?;
    Ok(vec![ValType::I32, ValType::I32, ValType::I32, PAYLOAD])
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

fn if_group<R: Read + Seek>(
    local: u32,
    equals: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(local),
        W::Call(concat::word("posix:group", linker)),
        W::Call(equals),
        W::LocalGet(local),
        W::Call(concat::word("unix:group", linker)),
        W::Call(equals),
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
}

fn if_owner<R: Read + Seek>(
    local: u32,
    equals: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    for (index, name) in ["owner:owner", "posix:owner", "unix:owner"]
        .into_iter()
        .enumerate()
    {
        code.extend([
            W::LocalGet(local),
            W::Call(concat::word(name, linker)),
            W::Call(equals),
        ]);
        if index != 0 {
            code.push(W::I32Or);
        }
    }
    code.push(W::If(BlockType::Empty));
}

fn if_attribute<R: Read + Seek>(
    local: u32,
    name: &str,
    equals: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let name = concat::word(name, linker);
    code.extend([
        W::LocalGet(local),
        W::Call(name),
        W::Call(equals),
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
        ("java/nio/file/Files", "setAttribute", SET)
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
        ("java/nio/file/Files", "getPosixFilePermissions", GET_MODE) => Some(
            "(Ljava/nio/file/Path;[Ljava/nio/file/LinkOption;)Ljava/util/Set<Ljava/nio/file/attribute/PosixFilePermission;>;",
        ),
        ("java/nio/file/Files", "setPosixFilePermissions", SET_MODE) => Some(
            "(Ljava/nio/file/Path;Ljava/util/Set<Ljava/nio/file/attribute/PosixFilePermission;>;)Ljava/nio/file/Path;",
        ),
        _ => None,
    }
}
