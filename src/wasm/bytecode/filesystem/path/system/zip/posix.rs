//! POSIX defaults are properties of the mount. Stored ZIP permissions
//! override them for individual entries without modifying the source file.
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, filesystem::path::basic};

pub(super) const DEFAULTS: u32 = 5;
pub(super) const ATTRS: Builtin = Builtin::NioPath(ZipPosixAttributes);
pub(super) const API: Builtin = Builtin::NioPath(Class::BasicFile(basic::Kind::PosixAttributes));
pub(super) const OWNER_GET: &str = "()Ljava/nio/file/attribute/UserPrincipal;";
pub(super) const GROUP_GET: &str = "()Ljava/nio/file/attribute/GroupPrincipal;";
pub(super) const POSIX_GET: &str = "()Ljava/nio/file/attribute/PosixFileAttributes;";
pub(super) const DEFAULT_LOCAL: u32 = 10;
const VALUE: u32 = 11;
const SOURCE_ATTR: u32 = 12;

pub(super) fn defaults<R: Read + Seek>(
    source: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let get = virtual_call(
        Builtin::Collections(collections::Class::Map),
        "get",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    let option = |key: &'static str, l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
        c.extend([W::LocalGet(2), W::Call(concat::word(key, l)), W::Call(get)]);
    };
    option("enablePosixFileAttributes", l, c);
    // ZipFS accepts Boolean.TRUE and exactly the lower-case string "true".
    // Avoid toString() on arbitrary user-supplied option values.
    let boolean = Builtin::Wrapper(Primitive::Boolean);
    c.extend([
        W::LocalSet(VALUE),
        W::Call(concat::word("true", l)),
        W::LocalGet(VALUE),
        W::Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::I32Const(1),
        W::Call(static_call(
            boolean,
            "valueOf",
            "(Z)Ljava/lang/Boolean;",
            l,
        )?),
        W::LocalGet(VALUE),
        W::Call(virtual_call(boolean, "equals", "(Ljava/lang/Object;)Z", l)?),
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    let api = l.classes.load_builtin(API);
    c.extend([
        W::LocalGet(source),
        W::Call(l.class_mirror(api).1),
        W::I32Const(0),
        W::ArrayNewDefault(l.classes.load(basic::LINK_OPTIONS)?),
        W::Call(static_call(
            Builtin::NioPath(Files),
            "readAttributes",
            basic::QUERY,
            l,
        )?),
        W::LocalSet(SOURCE_ATTR),
        W::RefNull(NULL_REF),
    ]);
    for (key, method, descriptor, interface, kind) in [
        ("defaultOwner", "owner", OWNER_GET, UserPrincipal, WasiUser),
        (
            "defaultGroup",
            "group",
            GROUP_GET,
            GroupPrincipal,
            WasiGroup,
        ),
    ] {
        option(key, l, c);
        c.extend([
            W::LocalTee(VALUE),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(SOURCE_ATTR),
            W::Call(virtual_call(API, method, descriptor, l)?),
            W::Else,
            W::LocalGet(VALUE),
        ]);
        let string = l.runtime_string();
        l.type_test(string, c);
        c.extend([
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(VALUE),
            W::I32Const(-1),
            W::StructNew(l.builtin_instance(Builtin::NioPath(kind))),
            W::Else,
            W::LocalGet(VALUE),
        ]);
        let principal = l.classes.load_builtin(Builtin::NioPath(interface));
        l.type_test(principal, c);
        c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        throw(Builtin::IllegalArgumentException, l, c);
        c.extend([W::End, W::LocalGet(VALUE), W::End, W::End]);
    }
    option("defaultPermissions", l, c);
    c.extend([
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(concat::word("rwxrwxrwx", l)),
        W::LocalSet(VALUE),
        W::End,
        W::LocalGet(VALUE),
    ]);
    let string = l.runtime_string();
    l.type_test(string, c);
    c.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(VALUE),
        W::Call(static_call(
            Builtin::NioPath(PosixPermissions),
            "fromString",
            "(Ljava/lang/String;)Ljava/util/Set;",
            l,
        )?),
        W::Else,
        W::LocalGet(VALUE),
    ]);
    let set = l
        .classes
        .load_builtin(Builtin::Collections(collections::Class::Set));
    l.type_test(set, c);
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    throw(Builtin::IllegalArgumentException, l, c);
    let set_api = Builtin::Collections(collections::Class::Set);
    let iter = Builtin::Collections(collections::Class::Iterator);
    let permission = l.classes.load_builtin(Builtin::NioPath(PosixPermission));
    // SOURCE_ATTR is dead after both principals have been selected.
    c.extend([
        W::End,
        W::LocalGet(VALUE),
        W::Call(virtual_call(
            set_api,
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::LocalSet(SOURCE_ATTR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(SOURCE_ATTR),
        W::Call(virtual_call(iter, "hasNext", BOOL, l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(SOURCE_ATTR),
        W::Call(virtual_call(iter, "next", "()Ljava/lang/Object;", l)?),
    ]);
    l.type_test(permission, c);
    c.extend([W::BrIf(0)]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.extend([
        W::End,
        W::End,
        W::LocalGet(VALUE),
        W::End,
        W::Call(static_call(
            set_api,
            "copyOf",
            "(Ljava/util/Collection;)Ljava/util/Set;",
            l,
        )?),
        W::StructNew(l.builtin_instance(ATTRS)),
        W::LocalSet(DEFAULT_LOCAL),
        W::End,
    ]);
    Ok(())
}

pub(super) fn read<R: Read + Seek>(l: &mut Linker<R>) -> Result<u32> {
    let caller = l.classes.load_builtin(MEMBER);
    crate::wasm::bytecode::documents::virtual_call_from(
        caller,
        MEMBER,
        "javawcZipPosix",
        POSIX_GET,
        l,
    )
}

pub(super) fn snapshot<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const DEFAULT: u32 = 1;
    const ITEM: u32 = 2;
    const TEMP: u32 = 3;
    const MODE: u32 = 4;
    const OVERRIDE: u32 = 5;
    let attr = l.builtin_instance(ATTRS);
    let path = l.builtin_instance(MEMBER);
    field(path, MOUNT, 0, c);
    c.push(W::LocalSet(TEMP));
    field(l.builtin_instance(FILE), DEFAULTS, TEMP, c);
    c.extend([W::LocalTee(DEFAULT), W::RefIsNull, W::If(BlockType::Empty)]);
    throw(Builtin::UnsupportedOperationException, l, c);
    c.push(W::End);
    field(l.builtin_instance(FILE), PRINCIPALS, TEMP, c);
    c.extend([
        W::LocalTee(OVERRIDE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Else,
        W::LocalGet(OVERRIDE),
    ]);
    key(0, l, c)?;
    c.extend([
        W::Call(virtual_call(MAP, "get", OBJECT_KEY, l)?),
        W::LocalSet(OVERRIDE),
        W::End,
        W::LocalGet(0),
        W::Call(attributes::snapshot_call(l)?),
        W::LocalSet(TEMP),
    ]);
    field(
        l.builtin_instance(Builtin::NioPath(ZipAttributes)),
        0,
        TEMP,
        c,
    );
    c.push(W::LocalTee(ITEM));
    c.extend([
        W::LocalGet(OVERRIDE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(DEFAULT),
        W::LocalSet(OVERRIDE),
        W::End,
    ]);
    field(attr, 1, OVERRIDE, c);
    field(attr, 2, OVERRIDE, c);
    c.push(W::LocalGet(ITEM));
    attributes::has_entry(l, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    stored(0, ITEM, TEMP, MODE, l, c)?;
    c.extend([
        W::End,
        W::LocalTee(TEMP),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(attr, 3, DEFAULT, c);
    c.extend([W::Else, W::LocalGet(TEMP), W::End, W::StructNew(attr)]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

pub(super) fn stored<R: Read + Seek>(
    path: u32,
    item: u32,
    temp: u32,
    mode: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(l.builtin_instance(MEMBER), MOUNT, path, c);
    c.push(W::LocalSet(temp));
    field(l.builtin_instance(FILE), ARCHIVE, temp, c);
    c.push(W::LocalSet(temp));
    field(l.builtin_instance(ZIP), zip_reader::ZIP_HANDLE, temp, c);
    c.extend([
        W::RefAsNonNull,
        W::LocalGet(item),
        W::Call(virtual_call(ENTRY, "getName", STRING, l)?),
        W::LocalSet(temp),
    ]);
    field(l.runtime_string(), 0, temp, c);
    c.extend([
        cast(l.classes.load("[C")?),
        W::Call(l.import(Import::ZipFsPermissions)),
        W::LocalTee(mode),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    basic::posix::permission_set(mode, temp, l, c)?;
    c.extend([W::Else, W::RefNull(NULL_REF), W::End]);
    Ok(())
}

pub(super) fn if_enabled<R: Read + Seek>(
    path: u32,
    mount: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    field(l.builtin_instance(MEMBER), MOUNT, path, c);
    c.push(W::LocalSet(mount));
    field(l.builtin_instance(FILE), DEFAULTS, mount, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
}

pub(super) fn query<R: Read + Seek>(
    view: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if l.classes.target_release() < 13 {
        return Ok(());
    }
    if_enabled(1, 3, l, c);
    let candidates = if view {
        &[
            (basic::posix::VIEW_TYPE, ZipPosixView),
            (basic::owner::VIEW_TYPE, ZipOwnerView),
        ][..]
    } else {
        // Both typed queries return the same POSIX snapshot on this mount.
        &[
            (API, ZipPosixAttributes),
            (attributes::BASIC, ZipPosixAttributes),
        ][..]
    };
    for &(ty, kind) in candidates {
        let class = l.classes.load_builtin(ty);
        c.extend([
            W::LocalGet(2),
            W::Call(l.class_mirror(class).1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::LocalGet(1),
        ]);
        if view {
            c.push(W::StructNew(l.builtin_instance(Builtin::NioPath(kind))));
        } else {
            c.push(W::Call(read(l)?));
        }
        c.extend([W::Return, W::End]);
    }
    c.push(W::End);
    Ok(())
}

// Keep arbitrary application principals in the guest heap, so even a principal
// referencing its own mount can be collected. Keys match the mutation paths.
const OBJECT_KEY: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";

fn key<R: Read + Seek>(path: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(path),
        W::Call(virtual_call(PATH, "toAbsolutePath", TO_PATH, l)?),
        W::Call(virtual_call(PATH, "normalize", TO_PATH, l)?),
        W::Call(virtual_call(PATH, "toString", STRING, l)?),
    ]);
    Ok(())
}

pub(super) fn set_principal<R: Read + Seek>(
    view: Class,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FILE_PATH: u32 = 2;
    const FS: u32 = 3;
    const DATA: u32 = 4;
    const TABLE: u32 = 5;
    let fs = l.builtin_instance(FILE);
    field(l.builtin_instance(Builtin::NioPath(view)), 0, 0, c);
    c.push(W::LocalSet(FILE_PATH));
    field(l.builtin_instance(MEMBER), MOUNT, FILE_PATH, c);
    c.push(W::LocalSet(FS));
    check(FS, l, c);
    field(fs, READ_ONLY, FS, c);
    c.push(W::If(BlockType::Empty));
    throw(Builtin::ReadOnlyFileSystemException, l, c);
    let attr = l.builtin_instance(ATTRS);
    // A fresh snapshot checks existence and retains the other principal.
    c.extend([
        W::End,
        W::LocalGet(FILE_PATH),
        W::Call(read(l)?),
        W::LocalTee(DATA),
        cast(attr),
        W::LocalGet(1),
        W::StructSet {
            struct_type_index: attr,
            field_index: slot,
        },
    ]);
    field(fs, PRINCIPALS, FS, c);
    let (ty, init) = constructor(MAP, "()V", l)?;
    c.extend([
        W::LocalTee(TABLE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(ty),
        W::LocalTee(TABLE),
        W::Call(init),
        W::LocalGet(FS),
        cast(fs),
        W::LocalGet(TABLE),
        W::StructSet {
            struct_type_index: fs,
            field_index: PRINCIPALS,
        },
        W::End,
        W::LocalGet(TABLE),
    ]);
    key(FILE_PATH, l, c)?;
    c.extend([
        W::LocalGet(DATA),
        W::Call(virtual_call(MAP, "put", PUT, l)?),
        W::Drop,
    ]);
    Ok(vec![PAYLOAD; 4])
}

pub(super) fn forget<R: Read + Seek>(
    mount: u32,
    name: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let fs = l.builtin_instance(FILE);
    field(fs, PRINCIPALS, mount, c);
    c.extend([W::RefIsNull, W::If(BlockType::Empty), W::Else]);
    field(fs, PRINCIPALS, mount, c);
    c.extend([
        W::LocalGet(name),
        W::Call(virtual_call(MAP, "remove", OBJECT_KEY, l)?),
        W::Drop,
        W::End,
    ]);
    Ok(())
}

// Same-mount file copies inherit the principals even without COPY_ATTRIBUTES.
// Snapshots are replaced on assignment, so copies can share the old pair.
pub(super) fn transfer<R: Read + Seek>(
    moving: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    // Locals in edit::transfer. The archive handles are no longer needed.
    const SOURCE: u32 = 4;
    const TABLE: u32 = 5;
    const FROM: u32 = 6;
    const TARGET: u32 = 7;
    const VALUE: u32 = 8;
    const TO: u32 = 9;
    let fs = l.builtin_instance(FILE);
    c.extend([
        W::LocalGet(SOURCE),
        W::LocalGet(TARGET),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    field(fs, PRINCIPALS, SOURCE, c);
    c.extend([
        W::LocalTee(TABLE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Else,
        W::LocalGet(TABLE),
        W::LocalGet(FROM),
        W::Call(virtual_call(
            MAP,
            if moving { "remove" } else { "get" },
            OBJECT_KEY,
            l,
        )?),
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(TABLE),
        W::LocalGet(TO),
        W::Call(virtual_call(MAP, "remove", OBJECT_KEY, l)?),
        W::Drop,
        W::Else,
        W::LocalGet(TABLE),
        W::LocalGet(TO),
        W::LocalGet(VALUE),
        W::Call(virtual_call(MAP, "put", PUT, l)?),
        W::Drop,
        W::End,
        W::End,
        W::Else,
    ]);
    forget(TARGET, TO, l, c)?;
    if moving {
        forget(SOURCE, FROM, l, c)?;
    }
    c.push(W::End);
    Ok(())
}

// ZipFS accepts posix:permissions, ignores unrelated initial attributes and
// uses the last occurrence. Encode zero permissions separately from absence.
pub(super) const MODE_LOCALS: [ValType; 5] =
    [ValType::I32, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD];

pub(super) fn initial<R: Read + Seek>(
    attrs: u32,
    first: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let index = first;
    let mode = first + 1;
    let value = first + 2;
    let iter = first + 3;
    let element = first + 4;
    let array = l.classes.load("[Ljava/nio/file/attribute/FileAttribute;")?;
    let kind = Builtin::NioPath(FileAttribute);
    let set = l
        .classes
        .load_builtin(Builtin::Collections(collections::Class::Set));
    nonnull(attrs, l, c);
    c.extend([
        W::I32Const(-1),
        W::LocalSet(mode),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(attrs),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(attrs),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalSet(value),
    ]);
    nonnull(value, l, c);
    c.extend([
        W::LocalGet(value),
        W::Call(virtual_call(kind, "name", STRING, l)?),
        W::Call(concat::word("posix:permissions", l)),
        W::Call(l.string_equals()),
        W::If(BlockType::Empty),
        W::LocalGet(value),
        W::Call(virtual_call(kind, "value", "()Ljava/lang/Object;", l)?),
    ]);
    l.checked_cast(set, value, c);
    c.push(W::LocalSet(value));
    nonnull(value, l, c);
    crate::wasm::bytecode::filesystem::path::attributes::permissions_mask(
        value, iter, element, mode, l, c,
    )?;
    c.extend([
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(mode),
        W::I32Const(1),
        W::I32Add,
        W::I32Const(abi::FS_MODE_SHIFT),
        W::I32Shl,
    ]);
    Ok(())
}
