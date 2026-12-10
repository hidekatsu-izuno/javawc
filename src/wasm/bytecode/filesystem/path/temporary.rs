//! Temporary names are resolved and created through the guest filesystem.

pub(super) mod entry;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::{Class, Layout, cast, input};
use crate::{
    java::classfile::{PUBLIC, STATIC, VARARGS},
    wasm::{
        archive_runtime::Import,
        bytecode::{
            Body, concat,
            documents::{nonnull, virtual_call},
            exceptions::{self, Builtin, PAYLOAD, TAG, io},
            link::Linker,
            standard,
        },
    },
};

const PATH: &str = "()Ljava/nio/file/Path;";
const GET_PATH: &str = "(Ljava/lang/String;[Ljava/lang/String;)Ljava/nio/file/Path;";
const RESOLVE: &str = "(Ljava/nio/file/Path;)Ljava/nio/file/Path;";
const CREATE: &str =
    "(Ljava/nio/file/Path;[Ljava/nio/file/attribute/FileAttribute;)Ljava/nio/file/Path;";
const TEMP_FILE: &str = "(Ljava/lang/String;Ljava/lang/String;[Ljava/nio/file/attribute/FileAttribute;)Ljava/nio/file/Path;";
const TEMP_FILE_AT: &str = "(Ljava/nio/file/Path;Ljava/lang/String;Ljava/lang/String;[Ljava/nio/file/attribute/FileAttribute;)Ljava/nio/file/Path;";
const TEMP_DIR: &str =
    "(Ljava/lang/String;[Ljava/nio/file/attribute/FileAttribute;)Ljava/nio/file/Path;";
const TEMP_DIR_AT: &str = "(Ljava/nio/file/Path;Ljava/lang/String;[Ljava/nio/file/attribute/FileAttribute;)Ljava/nio/file/Path;";
const FILES: Builtin = Builtin::NioPath(Class::Files);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    File,
    Temporary { directory: bool, explicit: bool },
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Files, "createFile", CREATE) => Self::File,
        (Class::Files, "createTempFile", TEMP_FILE) => Self::Temporary { directory: false, explicit: false },
        (Class::Files, "createTempFile", TEMP_FILE_AT) => Self::Temporary { directory: false, explicit: true },
        (Class::Files, "createTempDirectory", TEMP_DIR) => Self::Temporary { directory: true, explicit: false },
        (Class::Files, "createTempDirectory", TEMP_DIR_AT) => Self::Temporary { directory: true, explicit: true },
    }

    pub(super) const ACCESS: u16 = PUBLIC | STATIC | VARARGS;

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::File => entry::file(linker, &mut code)?,
            Self::Temporary {
                directory,
                explicit,
            } => create_temp(directory, explicit, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn signature(owner: &str, name: &str, descriptor: &str) -> Option<&'static str> {
    if owner != FILES.name() {
        return None;
    }
    match (name, descriptor) {
        ("createFile", CREATE) => Some(
            "(Ljava/nio/file/Path;[Ljava/nio/file/attribute/FileAttribute<*>;)Ljava/nio/file/Path;",
        ),
        ("createTempFile", TEMP_FILE) => Some(
            "(Ljava/lang/String;Ljava/lang/String;[Ljava/nio/file/attribute/FileAttribute<*>;)Ljava/nio/file/Path;",
        ),
        ("createTempFile", TEMP_FILE_AT) => Some(
            "(Ljava/nio/file/Path;Ljava/lang/String;Ljava/lang/String;[Ljava/nio/file/attribute/FileAttribute<*>;)Ljava/nio/file/Path;",
        ),
        ("createTempDirectory", TEMP_DIR) => Some(
            "(Ljava/lang/String;[Ljava/nio/file/attribute/FileAttribute<*>;)Ljava/nio/file/Path;",
        ),
        ("createTempDirectory", TEMP_DIR_AT) => Some(
            "(Ljava/nio/file/Path;Ljava/lang/String;[Ljava/nio/file/attribute/FileAttribute<*>;)Ljava/nio/file/Path;",
        ),
        _ => None,
    }
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    signature(owner, name, descriptor).map(|_| &["java/io/IOException"][..])
}

fn create_temp<R: Read + Seek>(
    directory: bool,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let prefix = u32::from(explicit);
    let suffix = prefix + 1;
    let attributes = suffix + u32::from(!directory);
    let base = attributes + 1;
    let system = base + 1;
    let name = base + 2;
    let destination = base + 3;
    let error = base + 4;
    let layout = Layout::new(linker)?;
    let strings = linker.classes.load("[Ljava/lang/String;")?;
    let path_system = virtual_call(
        Builtin::NioPath(Class::Path),
        "getFileSystem",
        "()Ljava/nio/file/FileSystem;",
        linker,
    )?;
    let path_name = virtual_call(
        Builtin::NioPath(Class::FileSystem),
        "getPath",
        GET_PATH,
        linker,
    )?;
    let get_parent = virtual_call(Builtin::NioPath(Class::Path), "getParent", PATH, linker)?;
    let resolve = virtual_call(Builtin::NioPath(Class::Path), "resolve", RESOLVE, linker)?;

    if explicit {
        nonnull(0, linker, code);
    }
    default_directory(name, &layout, linker, code)?;
    if explicit {
        code.extend([W::Drop, W::LocalGet(0)]);
    }
    code.extend([W::LocalTee(base), W::Call(path_system), W::LocalSet(system)]);
    code.extend([
        W::LocalGet(base),
        W::RefTestNonNull(HeapType::Concrete(layout.path)),
        W::If(BlockType::Empty),
    ]);
    entry::temporary_attributes(attributes, error + 1, linker, code)?;
    code.extend([W::End, W::Loop(BlockType::Empty), W::LocalGet(system)]);
    nullable_text(prefix, "", &layout, linker, code);
    if directory {
        code.push(W::Call(concat::word("", linker)));
        code.extend(standard::backing(layout.string, layout.chars));
    } else {
        nullable_text(suffix, ".tmp", &layout, linker, code);
    }
    code.extend([
        W::Call(linker.import(Import::NioTemporaryName)),
        cast(layout.chars),
        W::StructNew(layout.string),
        W::ArrayNewFixed {
            array_type_index: strings,
            array_size: 0,
        },
        W::Call(path_name),
        W::LocalTee(name),
        W::Call(get_parent),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let invalid = linker.exception(Builtin::IllegalArgumentException);
    let message = concat::word("Invalid prefix or suffix", linker);
    exceptions::throw_new_with_message(invalid, W::Call(message), code);
    code.extend([
        W::End,
        W::LocalGet(base),
        W::LocalGet(name),
        W::Call(resolve),
        W::LocalSet(destination),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(destination),
        W::RefTestNonNull(HeapType::Concrete(layout.path)),
        W::If(BlockType::Empty),
    ]);
    entry::native(
        destination,
        attributes,
        directory,
        true,
        error + 1,
        &layout,
        linker,
        code,
    )?;
    code.push(W::Else);
    if directory {
        let create = input::call(FILES, "createDirectory", CREATE, linker)?;
        code.extend([
            W::LocalGet(destination),
            W::LocalGet(attributes),
            W::Call(create),
            W::Drop,
        ]);
    } else {
        entry::provider_file(destination, attributes, linker, code)?;
    }
    code.extend([W::End, W::LocalGet(destination), W::Return]);
    exceptions::close_catch(code);
    let exists = linker.exception(Builtin::IoException(io::Class::AlreadyExists));
    code.extend([
        W::LocalTee(error),
        W::RefTestNonNull(HeapType::Concrete(exists)),
        W::BrIf(0),
        W::LocalGet(error),
        W::Throw(TAG),
        W::End,
        W::Unreachable,
    ]);
    let mut locals = vec![PAYLOAD; 5];
    locals.extend(entry::LOCALS);
    Ok(locals)
}

fn nullable_text<R: Read + Seek>(
    local: u32,
    fallback: &str,
    layout: &Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word(fallback, linker)),
        W::Else,
        W::LocalGet(local),
        W::End,
    ]);
    code.extend(standard::backing(layout.string, layout.chars));
}

fn default_directory<R: Read + Seek>(
    local: u32,
    layout: &Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    super::super::temporary::directory(local, layout.string, layout.chars, false, linker, code)?;
    let strings = linker.classes.load("[Ljava/lang/String;")?;
    let path = input::call(Builtin::NioPath(Class::Paths), "get", GET_PATH, linker)?;
    code.extend([
        W::LocalGet(local),
        cast(layout.chars),
        W::StructNew(layout.string),
        W::ArrayNewFixed {
            array_type_index: strings,
            array_size: 0,
        },
        W::Call(path),
    ]);
    Ok(())
}
