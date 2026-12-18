//! POSIX views use the same snapshot and pinned file operations as the basic view.
use super::*;
use crate::wasm::{archive_runtime::filesystem::path_attributes, bytecode::collections};

pub(in crate::wasm::bytecode::filesystem::path) const VIEW_TYPE: Builtin =
    Builtin::NioPath(Class::FileStore(file_store::Kind::Posix));
pub(super) const POSIX_READ: &str = "()Ljava/nio/file/attribute/PosixFileAttributes;";
pub(in crate::wasm::bytecode::filesystem::path) const SET_GROUP: &str =
    "(Ljava/nio/file/attribute/GroupPrincipal;)V";
pub(super) const SET_PERMISSIONS: &str = "(Ljava/util/Set;)V";
pub(in crate::wasm::bytecode::filesystem::path) const GROUP: &str =
    "()Ljava/nio/file/attribute/GroupPrincipal;";
pub(super) const PERMISSIONS: &str = "()Ljava/util/Set;";

pub(super) fn principal<R: Read + Seek>(
    group: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let attributes = linker.classes.load_builtin(builtin(UnixPosix));
    let index = if group { 3 } else { 2 };
    let principal = linker.builtin_instance(Builtin::NioPath(if group {
        Class::WasiGroup
    } else {
        Class::WasiUser
    }));
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    field(attributes, index, 0, code);
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(attributes),
    ]);
    field(attributes, 0, 0, code);
    code.extend([
        W::RefAsNonNull,
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::I32Const(i32::from(group)),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::FileBasicPrincipal)),
        W::LocalSet(2),
        W::StructNew(string),
        W::LocalGet(2),
        W::StructNew(principal),
        W::LocalTee(1),
        W::StructSet {
            struct_type_index: attributes,
            field_index: index,
        },
        W::End,
        W::LocalGet(1),
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

pub(super) fn permissions<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    attribute_number(Class::BasicFile(UnixPosix), abi::MODE, linker, code);
    code.extend([W::I32WrapI64, W::LocalSet(1)]);
    permission_set(1, 2, linker, code)?;
    Ok(vec![ValType::I32, PAYLOAD])
}

pub(in crate::wasm::bytecode::filesystem::path) fn permission_set<R: Read + Seek>(
    mode: u32,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let set = Builtin::Collections(collections::Class::EnumSet);
    let empty = input::call(
        set,
        "noneOf",
        "(Ljava/lang/Class;)Ljava/util/EnumSet;",
        linker,
    )?;
    let add = virtual_call(
        Builtin::Collections(collections::Class::Set),
        "add",
        "(Ljava/lang/Object;)Z",
        linker,
    )?;
    let permission = Builtin::NioPath(Class::PosixPermission);
    let class = linker.classes.load_builtin(permission);
    code.extend([
        W::Call(linker.class_mirror(class).1),
        W::Call(empty),
        W::LocalSet(result),
    ]);
    for (index, &name) in attributes::PERMISSIONS.iter().enumerate() {
        let constant = linker.object_constant(permission, name);
        code.extend([
            W::LocalGet(mode),
            W::I32Const(0o400 >> index),
            W::I32And,
            W::If(BlockType::Empty),
            W::Call(linker.initialize(constant.owner)),
            W::LocalGet(result),
            W::GlobalGet(constant.index),
            W::Call(add),
            W::Drop,
            W::End,
        ]);
    }
    code.push(W::LocalGet(result));
    Ok(())
}

pub(super) fn set_group<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let view = linker.classes.load_builtin(builtin(PosixView));
    let group = linker
        .classes
        .load_builtin(Builtin::NioPath(Class::WasiGroup));
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(group)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::NioPath(Class::ProviderMismatch), linker, code);
    code.push(W::End);
    field(view, 0, 0, code);
    code.push(W::LocalSet(2));
    let layout = Layout::new(linker)?;
    layout.path_units(2, code);
    field(view, 1, 0, code);
    field(group, 1, 1, code);
    code.extend([
        W::I32Const(1),
        W::Call(linker.import(Import::FilePrincipalSet)),
        W::LocalSet(3),
    ]);
    super::super::access::normalize_missing(3, linker.classes.target_release(), code);
    directory::principal_errors(&layout, 2, 3, 4, linker, code)?;
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}

pub(super) fn set_permissions<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let view = linker.classes.load_builtin(builtin(PosixView));
    nonnull(1, linker, code);
    attributes::permissions_mask(1, 2, 3, 4, linker, code)?;
    field(view, 0, 0, code);
    code.push(W::LocalSet(5));
    let layout = Layout::new(linker)?;
    layout.path_units(5, code);
    code.push(W::I32Const(path_attributes::SET_MODE));
    field(view, 1, 0, code);
    code.extend([
        W::LocalGet(4),
        W::Call(linker.import(Import::FileAttributeValue)),
    ]);
    attributes::outcome(&layout, 5, 6, 7, linker, code)?;
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}

// Files must let the path's provider choose the implementation of the view.
pub(in crate::wasm::bytecode::filesystem::path) fn files<R: Read + Seek>(
    write: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let files = Builtin::NioPath(Class::Files);
    if write {
        let class = linker.classes.load_builtin(VIEW_TYPE);
        let get = input::call(files, "getFileAttributeView", VIEW, linker)?;
        let set = virtual_call(VIEW_TYPE, "setPermissions", SET_PERMISSIONS, linker)?;
        code.extend([
            W::LocalGet(0),
            W::Call(linker.class_mirror(class).1),
            empty_options(linker)?,
            W::Call(get),
            W::LocalTee(2),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::UnsupportedOperationException, linker, code);
        code.extend([
            W::End,
            W::LocalGet(2),
            W::LocalGet(1),
            W::Call(set),
            W::LocalGet(0),
        ]);
        Ok(vec![PAYLOAD])
    } else {
        let class = linker.classes.load_builtin(builtin(PosixAttributes));
        let read = input::call(files, "readAttributes", QUERY, linker)?;
        let get = virtual_call(builtin(PosixAttributes), "permissions", PERMISSIONS, linker)?;
        code.extend([
            W::LocalGet(0),
            W::Call(linker.class_mirror(class).1),
            W::LocalGet(1),
            W::Call(read),
            W::Call(get),
        ]);
        Ok(Vec::new())
    }
}
