//! Named attribute queries share one pinned metadata snapshot.
use super::super::{file_time, system::EXTERN};
use super::*;
use crate::wasm::{
    archive_runtime::filesystem::{basic as prop, path},
    bytecode::{documents::throw, standard},
};
use wasm_encoder::HeapType;

pub(super) fn dispatch<R: Read + Seek>(
    single: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if single {
        nonnull(1, linker, code);
        let find = virtual_call(Builtin::String, "indexOf", "(I)I", linker)?;
        for c in [',', '*'] {
            code.extend([
                W::LocalGet(1),
                W::I32Const(c as i32),
                W::Call(find),
                W::I32Const(0),
                W::I32GeS,
                W::If(BlockType::Empty),
            ]);
            throw(Builtin::IllegalArgumentException, linker, code);
            code.push(W::End);
        }
    }
    channel::provider_for(0, linker, code)?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::NioPath(Class::Provider),
            "readAttributes",
            READ,
            linker,
        )?),
    ]);
    if single {
        for (class, method, desc) in [
            (
                collections::Class::Map,
                "values",
                "()Ljava/util/Collection;",
            ),
            (
                collections::Class::Collection,
                "iterator",
                "()Ljava/util/Iterator;",
            ),
            (collections::Class::Iterator, "next", "()Ljava/lang/Object;"),
        ] {
            code.push(W::Call(virtual_call(
                Builtin::Collections(class),
                method,
                desc,
                linker,
            )?));
        }
    }
    Ok(())
}

pub(super) fn query_mask<R: Read + Seek>(
    layout: &Layout,
    query: u32,
    mask: u32,
    error: u32,
    write: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(query, linker, code);
    code.push(W::LocalGet(query));
    code.extend(standard::backing(layout.string, layout.chars));
    code.extend([
        W::RefNull(HeapType::Concrete(layout.chars)),
        W::I32Const(if write {
            path::WRITE_ATTRIBUTE
        } else {
            path::ATTRIBUTE_MASK
        }),
        W::Call(linker.import(Import::NioPathNumber)),
        W::LocalTee(mask),
        W::I32Const(abi::UNKNOWN_VIEW),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::UnsupportedOperationException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(mask),
        W::I32Const(abi::BAD_NAME),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    unsupported(query, error, linker, code)?;
    code.push(W::End);
    Ok(())
}

pub(super) fn read<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PATH: u32 = 1;
    const QUERY: u32 = 2;
    const MASK: u32 = 4;
    const FOLLOW: u32 = 5;
    const STATUS: u32 = 6;
    const ERROR: u32 = 7;
    const HANDLE: u32 = 8;
    const ATTR: u32 = 9;
    const MAP: u32 = 10;

    let layout = Layout::new(linker)?;
    directory::check_wasi_path(&layout, PATH, linker, code);
    query_mask(&layout, QUERY, MASK, ERROR, false, linker, code)?;
    follows(3, FOLLOW, STATUS, linker, code)?;
    let map = Builtin::Collections(collections::Class::HashMap);
    let (class, init) = input::construct(map, "()V", linker)?;
    let put = virtual_call(
        map,
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    code.extend([W::StructNewDefault(class), W::LocalTee(MAP), W::Call(init)]);
    user::if_requested(MASK, code);
    user::read(
        &layout, FOLLOW, STATUS, ERROR, HANDLE, ATTR, MAP, put, true, linker, code,
    )?;
    code.extend([W::LocalGet(MAP), W::Return, W::End]);
    code.extend([
        W::LocalGet(MASK),
        W::I32Const(abi::DOS_VIEW),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(FOLLOW),
        W::I32Const(prop::READ_DOS),
        W::I32Or,
        W::LocalSet(FOLLOW),
        W::End,
    ]);
    basic::open_snapshot(
        basic::Kind::UnixPosix,
        PATH,
        FOLLOW,
        HANDLE,
        STATUS,
        ERROR,
        linker,
        code,
    )?;
    code.extend([
        W::LocalSet(ATTR),
        W::LocalGet(MASK),
        W::I32Const(abi::DOS_FLAGS),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(HANDLE),
        W::RefAsNonNull,
        W::I32Const(prop::DOS),
        W::Call(linker.import(Import::FileBasicNumber)),
        W::I32WrapI64,
        W::LocalSet(STATUS),
        W::End,
    ]);
    for (index, &name) in abi::NAMES.iter().enumerate() {
        code.extend([
            W::LocalGet(MASK),
            W::I32Const(1 << index),
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(MAP),
            W::Call(concat::word(name, linker)),
        ]);
        match name {
            "uid" | "gid" | "mode" | "ino" | "dev" | "rdev" | "nlink" => {
                let (key, wide) = match name {
                    "uid" => (prop::UID, false),
                    "gid" => (prop::GID, false),
                    "mode" => (prop::MODE, false),
                    "ino" => (prop::INODE, true),
                    "dev" => (prop::DEVICE, true),
                    "rdev" => (prop::RDEV, true),
                    _ => (prop::NLINK, false),
                };
                code.extend([
                    W::LocalGet(HANDLE),
                    W::RefAsNonNull,
                    W::I32Const(key),
                    W::Call(linker.import(Import::FileBasicNumber)),
                ]);
                if wide {
                    code.push(W::Call(linker.wrapper_factory(Primitive::Long)))
                } else {
                    code.extend([
                        W::I32WrapI64,
                        W::Call(linker.wrapper_factory(Primitive::Int)),
                    ])
                }
            }
            "ctime" => {
                code.extend([
                    W::LocalGet(HANDLE),
                    W::RefAsNonNull,
                    W::I32Const(prop::CTIME),
                    W::Call(linker.import(Import::FileBasicTime)),
                ]);
                file_time::new(
                    linker.builtin_instance(Builtin::NioPath(Class::FileTime)),
                    code,
                );
            }
            "readonly" | "hidden" | "archive" | "system" => {
                let flag = DOS.iter().find(|(key, _)| *key == name).unwrap().1;
                code.extend([
                    W::LocalGet(STATUS),
                    W::I32Const(flag),
                    W::I32And,
                    W::I32Eqz,
                    W::I32Eqz,
                    W::Call(linker.wrapper_factory(Primitive::Boolean)),
                ]);
            }
            _ => {
                let descriptor = match name {
                    "owner" => "()Ljava/nio/file/attribute/UserPrincipal;",
                    "group" => basic::posix::GROUP,
                    "permissions" => "()Ljava/util/Set;",
                    "fileKey" => "()Ljava/lang/Object;",
                    "size" => "()J",
                    "lastModifiedTime" | "lastAccessTime" | "creationTime" => {
                        "()Ljava/nio/file/attribute/FileTime;"
                    }
                    _ => "()Z",
                };
                let interface = match name {
                    "owner" | "group" | "permissions" => basic::Kind::PosixAttributes,
                    _ => basic::Kind::Attributes,
                };
                let ty = Builtin::NioPath(Class::BasicFile(interface));
                code.extend([
                    W::LocalGet(ATTR),
                    W::Call(virtual_call(ty, name, descriptor, linker)?),
                ]);
                match descriptor {
                    "()J" => code.push(W::Call(linker.wrapper_factory(Primitive::Long))),
                    "()Z" => code.push(W::Call(linker.wrapper_factory(Primitive::Boolean))),
                    _ => {}
                }
            }
        }
        code.extend([W::Call(put), W::Drop, W::End]);
    }
    code.extend([
        W::LocalGet(MAP),
        W::Call(input::call(
            Builtin::Collections(collections::Class::Collections),
            "unmodifiableMap",
            "(Ljava/util/Map;)Ljava/util/Map;",
            linker,
        )?),
    ]);
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        EXTERN,
        PAYLOAD,
        PAYLOAD,
    ])
}
