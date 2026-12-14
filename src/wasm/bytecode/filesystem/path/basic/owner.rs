//! Owner operations delegate through the path's provider, including custom views.
use super::*;
use crate::wasm::bytecode::exceptions;

pub(in crate::wasm::bytecode::filesystem::path) const VIEW_TYPE: Builtin =
    Builtin::NioPath(Class::FileStore(file_store::Kind::Owner));
pub(in crate::wasm::bytecode::filesystem::path) const GET: &str =
    "(Ljava/nio/file/Path;[Ljava/nio/file/LinkOption;)Ljava/nio/file/attribute/UserPrincipal;";
pub(super) const SET: &str =
    "(Ljava/nio/file/Path;Ljava/nio/file/attribute/UserPrincipal;)Ljava/nio/file/Path;";
pub(super) const READ: &str = "()Ljava/nio/file/attribute/UserPrincipal;";
pub(in crate::wasm::bytecode::filesystem::path) const WRITE: &str =
    "(Ljava/nio/file/attribute/UserPrincipal;)V";

pub(super) fn files<R: Read + Seek>(
    write: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let view = virtual_call(FILESYSTEM_PROVIDER, "getFileAttributeView", VIEW, linker)?;
    channel::provider_for(0, linker, code)?;
    let owner = linker.classes.load_builtin(VIEW_TYPE);
    code.extend([
        W::LocalGet(0),
        W::Call(linker.class_mirror(owner).1),
        if write {
            empty_options(linker)?
        } else {
            W::LocalGet(1)
        },
        W::Call(view),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::UnsupportedOperationException, linker, code);
    code.extend([W::End, W::LocalGet(2)]);
    if write {
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_call(VIEW_TYPE, "setOwner", WRITE, linker)?),
            W::LocalGet(0),
        ]);
    } else {
        code.push(W::Call(virtual_call(VIEW_TYPE, "getOwner", READ, linker)?));
    }
    Ok(vec![PAYLOAD])
}

pub(super) fn view<R: Read + Seek>(
    class: Class,
    write: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PATH: u32 = 2;
    const STATUS: u32 = 3;
    const FAILURE: u32 = 4;
    const ID: u32 = 5;
    const NAME: u32 = 6;
    let layout = Layout::new(linker)?;
    let view = linker.classes.load_builtin(Builtin::NioPath(class));
    let user = linker.builtin_instance(Builtin::NioPath(Class::WasiUser));
    if write {
        let group = linker
            .classes
            .load_builtin(Builtin::NioPath(Class::WasiGroup));
        code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::NullPointerException),
            W::Call(concat::word("'owner' is null", linker)),
            code,
        );
        code.extend([
            W::End,
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(group)),
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IOException),
            W::Call(concat::word("'owner' parameter can't be a group", linker)),
            code,
        );
        code.extend([
            W::End,
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(user)),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::NioPath(Class::ProviderMismatch), linker, code);
        code.push(W::End);
    }
    field(view, 0, 0, code);
    code.push(W::LocalSet(PATH));
    layout.path_units(PATH, code);
    field(view, 1, 0, code);
    if write {
        field(user, 1, 1, code);
        code.extend([
            W::I32Const(0),
            W::Call(linker.import(Import::FilePrincipalSet)),
            W::LocalSet(STATUS),
        ]);
    } else {
        code.extend([
            W::I32Const(i32::from(linker.classes.target_release())),
            W::Call(linker.import(Import::FileOwnerGet)),
            W::LocalSet(STATUS),
            W::LocalSet(ID),
            W::LocalSet(NAME),
        ]);
    }
    super::super::access::normalize_missing(STATUS, linker.classes.target_release(), code);
    directory::principal_errors(&layout, PATH, STATUS, FAILURE, linker, code)?;
    let mut locals = Vec::new();
    if !write {
        locals.push(PAYLOAD);
    }
    locals.extend([PAYLOAD, ValType::I32, PAYLOAD]);
    if !write {
        locals.extend([ValType::I32, PAYLOAD]);
        code.extend([
            W::LocalGet(NAME),
            cast(layout.chars),
            W::StructNew(layout.string),
            W::LocalGet(ID),
            W::StructNew(user),
        ]);
    }
    Ok(locals)
}
