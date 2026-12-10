//! Provider access checks and Files boolean access predicates.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, PUBLIC, STATIC, VARARGS},
    wasm::{
        archive_runtime::{Import, filesystem::path_io},
        bytecode::{
            Body,
            documents::{field, nonnull, virtual_call},
            enums,
            exceptions::{self, Builtin, PAYLOAD, TAG, io},
            link::Linker,
        },
    },
};

use super::{Class, Layout, attributes, basic, cast, channel, directory};

const CHECK: &str = "(Ljava/nio/file/Path;[Ljava/nio/file/AccessMode;)V";
const PATH: &str = "(Ljava/nio/file/Path;)Z";
const LINKS: &str = "(Ljava/nio/file/Path;[Ljava/nio/file/LinkOption;)Z";
const READ_ATTRS: &str = "(Ljava/nio/file/Path;Ljava/lang/Class;[Ljava/nio/file/LinkOption;)Ljava/nio/file/attribute/BasicFileAttributes;";
const MODES: &str = "[Ljava/nio/file/AccessMode;";
const MODE: Builtin = Builtin::NioPath(Class::AccessMode);
pub(in crate::wasm::bytecode) const NAMES: &[&str] = &["READ", "WRITE", "EXECUTE"];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Probe(&'static str),
    Exists { negate: bool },
    ProviderExists,
    Abstract,
    Check,
    Enum(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (Class::Files, "isReadable", PATH) => Self::Probe("READ"),
        (Class::Files, "isWritable", PATH) => Self::Probe("WRITE"),
        (Class::Files, "isExecutable", PATH) => Self::Probe("EXECUTE"),
        (Class::Files, "exists", LINKS) => Self::Exists { negate: false },
        (Class::Files, "notExists", LINKS) => Self::Exists { negate: true },
        (Class::Provider, "exists", LINKS) => Self::ProviderExists,
        (Class::Provider, "checkAccess", CHECK) => Self::Abstract,
        (Class::WasiProvider, "checkAccess", CHECK) => Self::Check,
        (Class::AccessMode, "values", "()[Ljava/nio/file/AccessMode;") => Self::Enum(false),
        (Class::AccessMode, "valueOf", "(Ljava/lang/String;)Ljava/nio/file/AccessMode;") => Self::Enum(true),
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT | VARARGS,
                Self::Check | Self::ProviderExists => VARARGS,
                Self::Exists { .. } => STATIC | VARARGS,
                Self::Probe(_) | Self::Enum(_) => STATIC,
            }
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::ProviderExists) {
            20
        } else {
            8
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                vec![]
            }
            Self::Probe(mode) => probe(Some(mode), false, false, linker, &mut code)?,
            Self::Exists { negate: false } if linker.classes.target_release() >= 20 => {
                channel::provider_for(0, linker, &mut code)?;
                let method =
                    virtual_call(Builtin::NioPath(Class::Provider), "exists", LINKS, linker)?;
                code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(method)]);
                vec![]
            }
            Self::Exists { negate } => probe(None, negate, false, linker, &mut code)?,
            Self::ProviderExists => probe(None, false, true, linker, &mut code)?,
            Self::Check => check(linker, &mut code)?,
            Self::Enum(value_of) => {
                if value_of {
                    enums::value_of(MODE, linker, &mut code);
                } else {
                    enums::values(MODE, linker, &mut code)?;
                }
                vec![]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn probe<R: Read + Seek>(
    mode: Option<&str>,
    negate: bool,
    provider_receiver: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let path = u32::from(provider_receiver);
    let (options, follow, index) = (path + 1, path + 2, path + 3);
    let provider = Builtin::NioPath(Class::Provider);
    let check = virtual_call(provider, "checkAccess", CHECK, linker)?;
    let modes = linker.classes.load(MODES)?;
    let mut locals = Vec::new();
    exceptions::open_catch(code);
    if mode.is_none() {
        attributes::follows(options, follow, index, linker, code)?;
        locals.extend([ValType::I32, ValType::I32]);
        let read = virtual_call(provider, "readAttributes", READ_ATTRS, linker)?;
        let attr = linker
            .classes
            .load_builtin(Builtin::NioPath(Class::BasicFile(basic::Kind::Attributes)));
        let (_, mirror) = linker.class_mirror(attr);
        let links = linker.classes.load("[Ljava/nio/file/LinkOption;")?;
        let link = Builtin::NioPath(Class::LinkOption);
        let link_class = linker.classes.load_builtin(link);
        let no_follow = linker.object_constant(link, "NOFOLLOW_LINKS").index;
        code.extend([W::LocalGet(follow), W::I32Eqz, W::If(BlockType::Empty)]);
        access_provider(provider_receiver, path, linker, code)?;
        code.extend([
            W::LocalGet(path),
            W::Call(mirror),
            W::Call(linker.initialize(link_class)),
            W::GlobalGet(no_follow),
            W::ArrayNewFixed {
                array_type_index: links,
                array_size: 1,
            },
            W::Call(read),
            W::Drop,
            W::I32Const(i32::from(!negate)),
            W::Return,
            W::End,
        ]);
    }
    access_provider(provider_receiver, path, linker, code)?;
    code.push(W::LocalGet(path));
    if let Some(name) = mode {
        let mode_class = linker.classes.load_builtin(MODE);
        let constant = linker.object_constant(MODE, name).index;
        code.extend([
            W::Call(linker.initialize(mode_class)),
            W::GlobalGet(constant),
        ]);
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: modes,
            array_size: u32::from(mode.is_some()),
        },
        W::Call(check),
        W::I32Const(i32::from(!negate)),
        W::Return,
    ]);
    exceptions::close_catch(code);
    let error = if mode.is_none() { path + 4 } else { path + 1 };
    locals.push(PAYLOAD);
    let io_error = linker.classes.load_builtin(Builtin::IOException);
    code.extend([
        W::LocalTee(error),
        W::RefTestNonNull(HeapType::Concrete(io_error)),
        W::If(BlockType::Empty),
    ]);
    if negate {
        let missing = linker
            .classes
            .load_builtin(Builtin::IoException(io::Class::NoSuchFile));
        code.extend([
            W::LocalGet(error),
            W::RefTestNonNull(HeapType::Concrete(missing)),
        ]);
    } else {
        code.push(W::I32Const(0));
    }
    code.extend([W::Return, W::End, W::LocalGet(error), W::Throw(TAG)]);
    Ok(locals)
}

fn access_provider<R: Read + Seek>(
    use_receiver: bool,
    path: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if use_receiver {
        code.push(W::LocalGet(0));
        Ok(())
    } else {
        channel::provider_for(path, linker, code)
    }
}

fn check<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PATH: u32 = 1;
    const OPTIONS: u32 = 2;
    const INDEX: u32 = 3;
    const LENGTH: u32 = 4;
    const MASK: u32 = 5;
    const OPTION: u32 = 6;
    const OUTCOME: u32 = 7;
    const ERROR: u32 = 8;
    let layout = Layout::new(linker)?;
    directory::check_wasi_path(&layout, PATH, linker, code);
    nonnull(OPTIONS, linker, code);
    let modes = linker.classes.load(MODES)?;
    let enum_class = linker.classes.load_builtin(Builtin::Enum);
    code.extend([
        W::LocalGet(OPTIONS),
        cast(modes),
        W::ArrayLen,
        W::LocalSet(LENGTH),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(OPTIONS),
        cast(modes),
        W::LocalGet(INDEX),
        W::ArrayGet(modes),
        W::LocalSet(OPTION),
    ]);
    nonnull(OPTION, linker, code);
    code.extend([W::LocalGet(MASK), W::I32Const(4)]);
    field(enum_class, 1, OPTION, code);
    code.extend([
        W::I32ShrU,
        W::I32Or,
        W::LocalSet(MASK),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    layout.path_units(PATH, code);
    code.extend([
        W::LocalGet(MASK),
        W::Call(linker.import(Import::NioCheckAccess)),
        W::LocalSet(OUTCOME),
    ]);
    normalize_missing(OUTCOME, linker.classes.target_release(), code);
    directory::path_errors(&layout, PATH, OUTCOME, ERROR, linker, code)?;
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}

pub(super) fn normalize_missing(status: u32, release: u16, code: &mut Vec<W<'static>>) {
    if release >= 25 {
        code.extend([
            W::LocalGet(status),
            W::I32Const(path_io::NOT_DIRECTORY_COMPONENT),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(path_io::MISSING),
            W::LocalSet(status),
            W::End,
        ]);
    }
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    (matches!(
        owner,
        "java/nio/file/spi/FileSystemProvider" | "javawc/internal/WasiFileSystemProvider"
    ) && name == "checkAccess"
        && descriptor == CHECK)
        .then_some(&["java/io/IOException"])
}
