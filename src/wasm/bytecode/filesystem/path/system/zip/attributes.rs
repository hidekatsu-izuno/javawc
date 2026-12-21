//! ZipFS metadata stays backed by the central directory. Directories without
//! their own record are synthesized on demand from the entry-name prefix.
mod update;
use super::*;
use crate::wasm::bytecode::filesystem::path::{access, basic};
use access::CHECK;
use basic::{QUERY, TIME, VIEW};
use named::{DATA, EXTENDED as ZIP_VIEW};
use posix::{GROUP_GET, OWNER_GET, POSIX_GET};
const ATTRS: Builtin = Builtin::NioPath(ZipAttributes);
pub(super) const BASIC: Builtin = Builtin::NioPath(Class::BasicFile(basic::Kind::Attributes));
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
    SetTimes(Class),
    SetPermissions(Class),
    SetNamed,
    SetPrincipal(Class, u32),
    Size,
    Directory(bool),
    FileKey,
    Timestamp(&'static str),
}
impl Operation {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (ZipProvider,"setAttribute","(Ljava/nio/file/Path;Ljava/lang/String;Ljava/lang/Object;[Ljava/nio/file/LinkOption;)V")=>Self::SetNamed,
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
        (ZipPosixView|ZipOwnerView,"readAttributes",GET|POSIX_GET)=>Self::PosixView(class,false),
        (ZipPosixView|ZipOwnerView,"getOwner",OWNER_GET)=>Self::PosixView(class,true),
        (ZipPosixView|ZipOwnerView,"setOwner","(Ljava/nio/file/attribute/UserPrincipal;)V")=>Self::SetPrincipal(class, 1),
        (ZipPosixView|ZipOwnerView,"setGroup","(Ljava/nio/file/attribute/GroupPrincipal;)V")=>Self::SetPrincipal(class, 2),
        (ZipPosixView|ZipOwnerView,"setPermissions","(Ljava/util/Set;)V")=>Self::SetPermissions(class),
        (ZipPosixView|ZipOwnerView,"setTimes",SET_TIMES)=>Self::SetTimes(class),
        (ZipView,"setTimes",SET_TIMES)=>Self::SetTimes(class),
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
                if l.classes.target_release() >= 13 {
                    c.push(W::LocalSet(1));
                    posix::if_enabled(1, 2, l, c);
                    c.extend([
                        W::LocalGet(1),
                        W::Call(posix::read(l)?),
                        W::Return,
                        W::End,
                        W::LocalGet(1),
                        W::Call(snapshot_call(l)?),
                    ]);
                    return Ok(vec![PAYLOAD, PAYLOAD]);
                }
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
                    field(path, MOUNT, 1, c);
                    c.push(W::LocalSet(4));
                    check_modes(3, Some(4), l, c)?;
                    return Ok(vec![ValType::I32, PAYLOAD]);
                }
            }
            Self::SetTimes(_) | Self::SetPermissions(_) | Self::SetNamed => {
                return update::emit(self, l, c);
            }
            Self::SetPrincipal(view, slot) => return posix::set_principal(view, slot, l, c),
            Self::FileKey => c.push(W::RefNull(NULL_REF)),
            Self::Size | Self::Directory(_) | Self::Timestamp(_) => {
                field(attr, 0, 0, c);
                c.push(W::LocalTee(1));
                has_entry(l, c);
                c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                match self {
                    Self::Size => c.push(W::I64Const(0)),
                    Self::Directory(dir) => c.push(W::I32Const(i32::from(dir))),
                    Self::Timestamp("getCreationTime" | "getLastAccessTime")
                        if l.classes.target_release() == 8 =>
                    {
                        c.push(W::RefNull(NULL_REF))
                    }
                    _ => c.push(W::LocalGet(1)),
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

// A real entry carries its ZipEntry. Root and implicit directories share
// one immutable snapshot backed by the mount time instead.
pub(super) fn has_entry<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let entry = l.builtin_instance(ENTRY);
    l.type_test(entry, c);
}

pub(super) fn implicit<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    if l.classes.target_release() == 8 {
        c.push(W::I64Const(-1));
    } else {
        c.push(W::Call(static_call(
            Builtin::System,
            "currentTimeMillis",
            "()J",
            l,
        )?));
    }
    c.extend([
        W::Call(static_call(
            Builtin::NioPath(FileTime),
            "fromMillis",
            "(J)Ljava/nio/file/attribute/FileTime;",
            l,
        )?),
        W::StructNew(l.builtin_instance(ATTRS)),
    ]);
    Ok(())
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
    ]);
    field(l.builtin_instance(FILE), IMPLICIT, FS_LOCAL, c);
    c.extend([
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
    ]);
    field(l.builtin_instance(FILE), IMPLICIT, FS_LOCAL, c);
    c.extend([W::Return, W::End]);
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

const ZIP_ITEM: u32 = 10;
const MODE: u32 = 11;
const TEMP: u32 = 12;
const POSIX_VIEW: u32 = 13;
const NAMES: [&str; 15] = [
    "size",
    "creationTime",
    "lastAccessTime",
    "lastModifiedTime",
    "isDirectory",
    "isRegularFile",
    "isSymbolicLink",
    "isOther",
    "fileKey",
    "compressedSize",
    "crc",
    "method",
    "owner",
    "group",
    "permissions",
];

fn named<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    nonnull(2, l, c);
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
            // POSIX and owner views also expose the ZIP entry fields.
            W::I32Const(i32::from(prefix != "basic:")),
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
    c.extend([W::End, W::End]);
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
    let names = if l.classes.target_release() < 13 {
        &NAMES[..12]
    } else {
        &NAMES
    };
    named::collect(names, false, value, l, c)?;
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
    ])
}

fn value<R: Read + Seek>(
    name: &'static str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::boxing::Primitive;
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
            c.extend([W::Else, W::LocalGet(ZIP_VIEW), W::LocalGet(ZIP_ITEM)]);
            has_entry(l, c);
            c.extend([W::I32And, W::If(BlockType::Result(PAYLOAD))]);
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
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(ZIP_ITEM),
                ]);
                has_entry(l, c);
                let ty = if desc == "()I" {
                    ValType::I32
                } else {
                    ValType::I64
                };
                c.push(W::If(BlockType::Result(ty)));
            }
            c.extend([
                W::LocalGet(if ext { ZIP_ITEM } else { DATA }),
                W::Call(virtual_call(owner, method, desc, l)?),
            ]);
            if ext {
                // A synthetic directory is stored, with zero CRC and length.
                let zero = if desc == "()I" {
                    W::I32Const(0)
                } else {
                    W::I64Const(0)
                };
                c.extend([W::Else, zero, W::End]);
            }
            c.push(W::Call(static_call(
                Builtin::Wrapper(prim),
                "valueOf",
                &prim.factory_descriptor(),
                l,
            )?));
            if ext {
                c.extend([W::Else, W::RefNull(NULL_REF), W::End]);
            }
        }
    }
    Ok(())
}

pub(super) fn check_modes<R: Read + Seek>(
    index: u32,
    mount: Option<u32>,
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
    ]);
    if let Some(mount) = mount {
        let write = l.object_constant(access::MODE, "WRITE");
        c.extend([
            W::LocalGet(2),
            cast(modes),
            W::LocalGet(index),
            W::ArrayGet(modes),
            W::GlobalGet(write.index),
            W::RefEq,
        ]);
        field(l.builtin_instance(FILE), READ_ONLY, mount, c);
        c.extend([W::I32Eqz, W::I32And, W::I32Or]);
    }
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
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
