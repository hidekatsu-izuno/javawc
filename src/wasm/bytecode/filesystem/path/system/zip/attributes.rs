//! ZipFS metadata stays backed by the central directory. Directories without
//! their own record are synthesized on demand from the entry-name prefix.
use super::*;
use crate::wasm::bytecode::filesystem::path::{access, basic};
use access::CHECK;
use basic::{QUERY, TIME, VIEW};
use posix::{GROUP_GET, OWNER_GET, POSIX_GET};
const ATTRS: Builtin = Builtin::NioPath(ZipAttributes);
const BASIC: Builtin = Builtin::NioPath(Class::BasicFile(basic::Kind::Attributes));
const GET: &str = "()Ljava/nio/file/attribute/BasicFileAttributes;";
const SET_TIMES: &str = "(Ljava/nio/file/attribute/FileTime;Ljava/nio/file/attribute/FileTime;Ljava/nio/file/attribute/FileTime;)V";
const READ: &str =
    "(Ljava/nio/file/Path;Ljava/lang/String;[Ljava/nio/file/LinkOption;)Ljava/util/Map;";
const SNAPSHOT: &str = "javawcZipAttributes";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Check,
    Named,
    Snapshot,
    Posix,
    PosixValue(u32),
    PosixView(Class, bool),
    Query(bool),
    ViewRead,
    SetTimes,
    Size,
    Directory(bool),
    FileKey,
    Timestamp(&'static str),
}
impl Operation {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (ZipProvider,"checkAccess",CHECK)=>Self::Check,
        (ZipProvider,"getFileAttributeView",VIEW)=>Self::Query(true),
        (ZipProvider,"readAttributes",QUERY)=>Self::Query(false),
        (ZipProvider,"readAttributes",READ)=>Self::Named,
        (ZipPath,"javawcZipAttributes",GET)=>Self::Snapshot,
        (ZipView,"readAttributes",GET)=>Self::ViewRead,
        (ZipPath,"javawcZipPosix",POSIX_GET)=>Self::Posix,
        (ZipPosixAttributes,"owner",OWNER_GET)=>Self::PosixValue(1),
        (ZipPosixAttributes,"group",GROUP_GET)=>Self::PosixValue(2),
        (ZipPosixAttributes,"permissions",SET)=>Self::PosixValue(3),
        (ZipPosixView,"readAttributes",GET|POSIX_GET)=>Self::PosixView(class,false),
        (ZipPosixView|ZipOwnerView,"getOwner",OWNER_GET)=>Self::PosixView(class,true),
        (ZipPosixView|ZipOwnerView,"setOwner","(Ljava/nio/file/attribute/UserPrincipal;)V")=>Self::SetTimes,
        (ZipPosixView,"setGroup","(Ljava/nio/file/attribute/GroupPrincipal;)V")=>Self::SetTimes,
        (ZipPosixView,"setPermissions","(Ljava/util/Set;)V")=>Self::SetTimes,
        (ZipPosixView,"setTimes",SET_TIMES)=>Self::SetTimes,
        (ZipView,"setTimes",SET_TIMES)=>Self::SetTimes,
        (ZipAttributes,"size","()J")=>Self::Size,
        (ZipAttributes,"isRegularFile"|"isDirectory",BOOL)=>Self::Directory(name=="isDirectory"),
        (ZipAttributes,"fileKey","()Ljava/lang/Object;")=>Self::FileKey,
        (ZipAttributes,"creationTime",TIME)=>Self::Timestamp("getCreationTime"),
        (ZipAttributes,"lastAccessTime",TIME)=>Self::Timestamp("getLastAccessTime"),
        (ZipAttributes,"lastModifiedTime",TIME)=>Self::Timestamp("getLastModifiedTime"),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let attr = l.builtin_instance(ATTRS);
        match self {
            Self::Snapshot => return snapshot(l, c),
            Self::Posix => return posix::snapshot(l, c),
            Self::PosixValue(index) => field(l.builtin_instance(posix::ATTRS), index, 0, c),
            Self::PosixView(class, owner) => {
                field(l.builtin_instance(Builtin::NioPath(class)), 0, 0, c);
                c.push(W::Call(posix::read(l)?));
                if owner {
                    c.push(W::Call(virtual_call(posix::API, "owner", OWNER_GET, l)?));
                }
            }
            Self::Named => return named(l, c),
            Self::ViewRead => {
                field(l.builtin_instance(Builtin::NioPath(ZipView)), 0, 0, c);
                c.push(W::Call(snapshot_call(l)?));
            }
            Self::Check | Self::Query(_) => {
                nonnull(1, l, c);
                nonnull(2, l, c);
                let path = l.builtin_instance(MEMBER);
                c.push(W::LocalGet(1));
                l.type_test(path, c);
                c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                throw(Builtin::NioPath(ProviderMismatch), l, c);
                c.push(W::End);
                if let Self::Query(view) = self {
                    posix::query(view, l, c)?;
                    let ty = l
                        .classes
                        .load_builtin(if view { basic::BASIC_VIEW } else { BASIC });
                    c.extend([
                        W::LocalGet(2),
                        W::Call(l.class_mirror(ty).1),
                        W::RefEq,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    if view {
                        c.extend([W::RefNull(NULL_REF), W::Return]);
                    } else {
                        throw(Builtin::UnsupportedOperationException, l, c);
                    }
                    c.push(W::End);
                    if view {
                        c.extend([
                            W::LocalGet(1),
                            W::StructNew(l.builtin_instance(Builtin::NioPath(ZipView))),
                        ]);
                        return Ok(vec![]);
                    }
                }
                c.extend([W::LocalGet(1), W::Call(snapshot_call(l)?)]);
                if matches!(self, Self::Check) {
                    c.push(W::Drop);
                    check_modes(3, l, c)?;
                    return Ok(vec![ValType::I32]);
                }
            }
            Self::SetTimes => throw(Builtin::ReadOnlyFileSystemException, l, c),
            Self::FileKey => c.push(W::RefNull(NULL_REF)),
            Self::Size | Self::Directory(_) | Self::Timestamp(_) => {
                field(attr, 0, 0, c);
                c.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
                match self {
                    Self::Size => c.push(W::I64Const(0)),
                    Self::Directory(dir) => c.push(W::I32Const(i32::from(dir))),
                    _ => c.extend([
                        W::I64Const(0),
                        W::Call(static_call(
                            Builtin::NioPath(FileTime),
                            "fromMillis",
                            "(J)Ljava/nio/file/attribute/FileTime;",
                            l,
                        )?),
                    ]),
                }
                c.extend([W::Return, W::End, W::LocalGet(1)]);
                match self {
                    Self::Size => c.push(W::Call(virtual_call(ENTRY, "getSize", "()J", l)?)),
                    Self::Directory(dir) => {
                        c.push(W::Call(virtual_call(ENTRY, "isDirectory", BOOL, l)?));
                        if !dir {
                            c.push(W::I32Eqz);
                        }
                    }
                    Self::Timestamp(name) => {
                        c.push(W::Call(virtual_call(ENTRY, name, TIME, l)?));
                        if name != "getLastModifiedTime" && l.classes.target_release() >= 9 {
                            c.extend([
                                W::LocalTee(2),
                                W::RefIsNull,
                                W::If(BlockType::Result(PAYLOAD)),
                                W::LocalGet(1),
                                W::Call(virtual_call(ENTRY, "getLastModifiedTime", TIME, l)?),
                                W::Else,
                                W::LocalGet(2),
                                W::End,
                            ]);
                        }
                    }
                    _ => unreachable!(),
                }
                return Ok(vec![PAYLOAD; 2]);
            }
        }
        Ok(vec![])
    }
}

fn snapshot<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<Vec<ValType>> {
    const FS_LOCAL: u32 = 1;
    const NAME: u32 = 2;
    const ARCH: u32 = 3;
    const ITEM: u32 = 4;
    let attrs = l.builtin_instance(ATTRS);
    field(l.builtin_instance(MEMBER), MOUNT, 0, c);
    c.push(W::LocalSet(FS_LOCAL));
    check(FS_LOCAL, l, c);
    field(l.builtin_instance(FILE), ARCHIVE, FS_LOCAL, c);
    c.extend([
        W::LocalSet(ARCH),
        W::LocalGet(0),
        W::Call(virtual_call(PATH, "toAbsolutePath", TO_PATH, l)?),
        W::Call(virtual_call(PATH, "normalize", TO_PATH, l)?),
        W::Call(virtual_call(PATH, "toString", STRING, l)?),
        W::I32Const(1),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::LocalTee(NAME),
        W::Call(virtual_call(Builtin::String, "isEmpty", BOOL, l)?),
        W::If(BlockType::Empty),
        W::StructNewDefault(attrs),
        W::Return,
        W::End,
        W::LocalGet(ARCH),
        W::LocalGet(NAME),
        W::Call(virtual_call(
            ZIP,
            "getEntry",
            "(Ljava/lang/String;)Ljava/util/zip/ZipEntry;",
            l,
        )?),
        W::LocalTee(ITEM),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ITEM),
        W::StructNew(attrs),
        W::Return,
        W::End,
        W::LocalGet(FS_LOCAL),
        W::LocalGet(NAME),
        W::Call(directory::children(l)?),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::StructNewDefault(attrs),
        W::Return,
        W::End,
    ]);
    let (missing, init) = constructor(
        Builtin::IoException(io::Class::NoSuchFile),
        "(Ljava/lang/String;)V",
        l,
    )?;
    c.extend([
        W::StructNewDefault(missing),
        W::LocalTee(ITEM),
        W::LocalGet(0),
        W::Call(virtual_call(PATH, "toString", STRING, l)?),
        W::Call(init),
        W::LocalGet(ITEM),
        W::Throw(exceptions::TAG),
    ]);
    Ok(vec![PAYLOAD; 4])
}

pub(super) fn snapshot_call<R: Read + Seek>(l: &mut Linker<R>) -> Result<u32> {
    let owner = l.classes.load_builtin(MEMBER);
    crate::wasm::bytecode::documents::virtual_call_from(owner, MEMBER, SNAPSHOT, GET, l)
}

fn named<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::boxing::Primitive;
    const DATA: u32 = 4;
    const ZIP_ITEM: u32 = 5;
    const RESULT: u32 = 6;
    const MASK: u32 = 7;
    const ZIP_VIEW: u32 = 8;
    const ALL: u32 = 9;
    const MODE: u32 = 10;
    const TEMP: u32 = 11;
    const POSIX_VIEW: u32 = 12;
    nonnull(1, l, c);
    nonnull(2, l, c);
    let (map, new) = constructor(MAP, "()V", l)?;
    let put = virtual_call(
        MAP,
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    let starts = virtual_call(Builtin::String, "startsWith", "(Ljava/lang/String;)Z", l)?;
    let contains = virtual_call(Builtin::String, "indexOf", "(Ljava/lang/String;)I", l)?;
    let substring = virtual_call(Builtin::String, "substring", "(I)Ljava/lang/String;", l)?;
    c.extend([W::Block(BlockType::Empty)]);
    for prefix in ["zip:", "basic:", "posix:", "owner:"] {
        if matches!(prefix, "posix:" | "owner:") && l.classes.target_release() < 13 {
            continue;
        }
        c.extend([
            W::LocalGet(2),
            W::Call(concat::word(prefix, l)),
            W::Call(starts),
            W::If(BlockType::Empty),
            W::I32Const(i32::from(prefix == "zip:")),
            W::LocalSet(ZIP_VIEW),
            W::I32Const(match prefix {
                "posix:" => 1,
                "owner:" => 2,
                _ => 0,
            }),
            W::LocalSet(POSIX_VIEW),
            W::LocalGet(2),
            W::I32Const(prefix.len() as i32),
            W::Call(substring),
            W::LocalSet(2),
            W::Br(1),
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(2),
        W::Call(concat::word(":", l)),
        W::Call(contains),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::UnsupportedOperationException, l, c);
    c.extend([
        W::End,
        W::End,
        W::LocalGet(2),
        W::Call(concat::word("*", l)),
        W::Call(l.string_equals()),
        W::LocalSet(ALL),
        W::Call(concat::word(",", l)),
        W::LocalGet(2),
        W::Call(concat::word(",", l)),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(MASK),
        W::StructNewDefault(map),
        W::LocalTee(RESULT),
        W::Call(new),
    ]);
    let member = l.builtin_instance(MEMBER);
    c.push(W::LocalGet(1));
    l.type_test(member, c);
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    throw(Builtin::NioPath(ProviderMismatch), l, c);
    c.extend([
        W::End,
        W::LocalGet(POSIX_VIEW),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(1),
        W::Call(posix::read(l)?),
        W::Else,
        W::LocalGet(1),
        W::Call(snapshot_call(l)?),
        W::End,
        W::LocalSet(DATA),
    ]);
    field(l.builtin_instance(ATTRS), 0, DATA, c);
    c.push(W::LocalSet(ZIP_ITEM));
    for name in [
        "size",
        "creationTime",
        "lastAccessTime",
        "lastModifiedTime",
        "fileKey",
        "isRegularFile",
        "isDirectory",
        "isSymbolicLink",
        "isOther",
        "compressedSize",
        "crc",
        "method",
        "owner",
        "group",
        "permissions",
    ] {
        if matches!(name, "owner" | "group" | "permissions") && l.classes.target_release() < 13 {
            continue;
        }
        c.extend([
            W::LocalGet(ALL),
            W::LocalGet(MASK),
            W::Call(concat::word(&format!(",{name},"), l)),
            W::Call(contains),
            W::I32Const(0),
            W::I32GeS,
            W::I32Or,
            W::If(BlockType::Empty),
            W::LocalGet(RESULT),
            W::Call(concat::word(name, l)),
        ]);
        match name {
            "fileKey" => c.push(W::RefNull(NULL_REF)),
            "owner" | "group" => {
                c.extend([W::LocalGet(POSIX_VIEW), W::If(BlockType::Result(PAYLOAD))]);
                field(
                    l.builtin_instance(posix::ATTRS),
                    if name == "owner" { 1 } else { 2 },
                    DATA,
                    c,
                );
                c.extend([W::Else, W::RefNull(NULL_REF), W::End]);
            }
            "permissions" => {
                c.extend([
                    W::LocalGet(POSIX_VIEW),
                    W::I32Const(1),
                    W::I32Eq,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                field(l.builtin_instance(posix::ATTRS), 3, DATA, c);
                c.extend([
                    W::Else,
                    W::LocalGet(ZIP_VIEW),
                    W::LocalGet(ZIP_ITEM),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::I32And,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                posix::stored(1, ZIP_ITEM, TEMP, MODE, l, c)?;
                c.extend([W::Else, W::RefNull(NULL_REF), W::End, W::End]);
            }
            "creationTime" | "lastAccessTime" | "lastModifiedTime" => c.extend([
                W::LocalGet(DATA),
                W::Call(virtual_call(BASIC, name, TIME, l)?),
            ]),
            _ => {
                let ext = matches!(name, "compressedSize" | "crc" | "method");
                let (owner, method, desc, prim) = match name {
                    "compressedSize" => (ENTRY, "getCompressedSize", "()J", Primitive::Long),
                    "crc" => (ENTRY, "getCrc", "()J", Primitive::Long),
                    "method" => (ENTRY, "getMethod", "()I", Primitive::Int),
                    "size" => (BASIC, name, "()J", Primitive::Long),
                    _ => (BASIC, name, BOOL, Primitive::Boolean),
                };
                if ext {
                    c.extend([
                        W::LocalGet(ZIP_VIEW),
                        W::LocalGet(ZIP_ITEM),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::I32And,
                        W::If(BlockType::Result(PAYLOAD)),
                    ]);
                }
                c.extend([
                    W::LocalGet(if ext { ZIP_ITEM } else { DATA }),
                    W::Call(virtual_call(owner, method, desc, l)?),
                    W::Call(static_call(
                        Builtin::Wrapper(prim),
                        "valueOf",
                        &prim.factory_descriptor(),
                        l,
                    )?),
                ]);
                if ext {
                    c.extend([W::Else, W::RefNull(NULL_REF), W::End]);
                }
            }
        }
        c.extend([W::Call(put), W::Drop, W::End]);
    }
    c.push(W::LocalGet(RESULT));
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
    ])
}

pub(super) fn check_modes<R: Read + Seek>(
    index: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let modes = l.classes.load(access::MODES)?;
    let read = l.object_constant(access::MODE, "READ");
    c.extend([
        W::Call(l.initialize(read.owner)),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(2),
        cast(modes),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(2),
        cast(modes),
        W::LocalGet(index),
        W::ArrayGet(modes),
        W::GlobalGet(read.index),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IoException(io::Class::AccessDenied), l, c);
    c.extend([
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
