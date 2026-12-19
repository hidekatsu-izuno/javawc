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
    let attr = l.builtin_instance(ATTRS);
    let path = l.builtin_instance(MEMBER);
    field(path, MOUNT, 0, c);
    c.push(W::LocalSet(TEMP));
    field(l.builtin_instance(FILE), DEFAULTS, TEMP, c);
    c.extend([W::LocalTee(DEFAULT), W::RefIsNull, W::If(BlockType::Empty)]);
    throw(Builtin::UnsupportedOperationException, l, c);
    c.extend([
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
    field(attr, 1, DEFAULT, c);
    field(attr, 2, DEFAULT, c);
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
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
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

pub(super) fn query<R: Read + Seek>(
    view: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if l.classes.target_release() < 13 {
        return Ok(());
    }
    field(l.builtin_instance(MEMBER), MOUNT, 1, c);
    c.push(W::LocalSet(3));
    field(l.builtin_instance(FILE), DEFAULTS, 3, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    let candidates = if view {
        &[
            (basic::posix::VIEW_TYPE, ZipPosixView),
            (basic::owner::VIEW_TYPE, ZipOwnerView),
        ][..]
    } else {
        &[(API, ZipPosixAttributes)][..]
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
