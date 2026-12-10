//! Provider dispatch for link creation and filesystem identity queries.

mod identity;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use super::{Class, Layout, attributes, cast, channel, directory};
use crate::{
    java::classfile::{ABSTRACT, MethodRef, PUBLIC, STATIC, VARARGS},
    wasm::{
        archive_runtime::{Import, filesystem::path_io},
        bytecode::{
            Body, collections, concat,
            documents::{field, nonnull, throw, virtual_call},
            exceptions::{self, Builtin, PAYLOAD, TAG, io},
            link::{Linker, NULL_REF},
        },
    },
};

const CREATE_HARD: &str = "(Ljava/nio/file/Path;Ljava/nio/file/Path;)Ljava/nio/file/Path;";
const PROVIDER_HARD: &str = "(Ljava/nio/file/Path;Ljava/nio/file/Path;)V";
const CREATE_SYMBOLIC: &str = "(Ljava/nio/file/Path;Ljava/nio/file/Path;[Ljava/nio/file/attribute/FileAttribute;)Ljava/nio/file/Path;";
const PROVIDER_SYMBOLIC: &str =
    "(Ljava/nio/file/Path;Ljava/nio/file/Path;[Ljava/nio/file/attribute/FileAttribute;)V";
const SAME_FILE: &str = "(Ljava/nio/file/Path;Ljava/nio/file/Path;)Z";
const HIDDEN: &str = "(Ljava/nio/file/Path;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create(bool),
    Default(bool),
    Wasi(bool),
    Probe { hidden: bool, provider: bool },
    Abstract,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Files, "createLink", CREATE_HARD) => Self::Create(false),
        (Class::Files, "createSymbolicLink", CREATE_SYMBOLIC) => Self::Create(true),
        (Class::Provider, "createLink", PROVIDER_HARD) => Self::Default(false),
        (Class::Provider, "createSymbolicLink", PROVIDER_SYMBOLIC) => Self::Default(true),
        (Class::WasiProvider, "createLink", PROVIDER_HARD) => Self::Wasi(false),
        (Class::WasiProvider, "createSymbolicLink", PROVIDER_SYMBOLIC) => Self::Wasi(true),
        (Class::Files, "isSameFile", SAME_FILE) => Self::Probe { hidden: false, provider: false },
        (Class::Files, "isHidden", HIDDEN) => Self::Probe { hidden: true, provider: false },
        (Class::Provider, "isSameFile", SAME_FILE) => Self::Abstract,
        (Class::Provider, "isHidden", HIDDEN) => Self::Abstract,
        (Class::WasiProvider, "isSameFile", SAME_FILE) => Self::Probe { hidden: false, provider: true },
        (Class::WasiProvider, "isHidden", HIDDEN) => Self::Probe { hidden: true, provider: true },
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Create(false)
                | Self::Probe {
                    provider: false, ..
                } => STATIC,
                Self::Create(true) => STATIC | VARARGS,
                Self::Default(true) | Self::Wasi(true) => VARARGS,
                Self::Abstract => ABSTRACT,
                Self::Default(false) | Self::Wasi(false) | Self::Probe { provider: true, .. } => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Create(symbolic) => {
                channel::provider_for(0, linker, &mut code)?;
                let (name, descriptor) = if symbolic {
                    ("createSymbolicLink", PROVIDER_SYMBOLIC)
                } else {
                    ("createLink", PROVIDER_HARD)
                };
                let call =
                    virtual_call(Builtin::NioPath(Class::Provider), name, descriptor, linker)?;
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                if symbolic {
                    code.push(W::LocalGet(2));
                }
                code.extend([W::Call(call), W::LocalGet(0)]);
                Vec::new()
            }
            Self::Default(_) => {
                throw(Builtin::UnsupportedOperationException, linker, &mut code);
                Vec::new()
            }
            Self::Wasi(symbolic) => create_wasi(symbolic, linker, &mut code)?,
            Self::Probe {
                hidden,
                provider: false,
            } => {
                channel::provider_for(0, linker, &mut code)?;
                let (name, descriptor) = if hidden {
                    ("isHidden", HIDDEN)
                } else {
                    ("isSameFile", SAME_FILE)
                };
                let call =
                    virtual_call(Builtin::NioPath(Class::Provider), name, descriptor, linker)?;
                code.push(W::LocalGet(0));
                if !hidden {
                    code.push(W::LocalGet(1));
                }
                code.push(W::Call(call));
                Vec::new()
            }
            Self::Probe {
                hidden: true,
                provider: true,
            } => identity::hidden(linker, &mut code)?,
            Self::Probe {
                hidden: false,
                provider: true,
            } => identity::same_file(linker, &mut code)?,
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn signature(owner: &str, name: &str, descriptor: &str) -> Option<&'static str> {
    match (owner, name, descriptor) {
        ("java/nio/file/Files", "createSymbolicLink", CREATE_SYMBOLIC) => Some(
            "(Ljava/nio/file/Path;Ljava/nio/file/Path;[Ljava/nio/file/attribute/FileAttribute<*>;)Ljava/nio/file/Path;",
        ),
        (
            "java/nio/file/spi/FileSystemProvider" | "javawc/internal/WasiFileSystemProvider",
            "createSymbolicLink",
            PROVIDER_SYMBOLIC,
        ) => Some(
            "(Ljava/nio/file/Path;Ljava/nio/file/Path;[Ljava/nio/file/attribute/FileAttribute<*>;)V",
        ),
        _ => None,
    }
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    matches!(
        (owner, name, descriptor),
        ("java/nio/file/Files", "createSymbolicLink", CREATE_SYMBOLIC)
            | ("java/nio/file/Files", "createLink", CREATE_HARD)
            | (
                "java/nio/file/spi/FileSystemProvider" | "javawc/internal/WasiFileSystemProvider",
                "createSymbolicLink",
                PROVIDER_SYMBOLIC,
            )
            | (
                "java/nio/file/spi/FileSystemProvider" | "javawc/internal/WasiFileSystemProvider",
                "createLink",
                PROVIDER_HARD,
            )
            | (
                "java/nio/file/Files"
                    | "java/nio/file/spi/FileSystemProvider"
                    | "javawc/internal/WasiFileSystemProvider",
                "isSameFile",
                SAME_FILE,
            )
            | (
                "java/nio/file/Files" | "java/nio/file/spi/FileSystemProvider",
                "isHidden",
                HIDDEN
            )
    )
    .then_some(&["java/io/IOException"])
}

fn create_wasi<R: Read + Seek>(
    symbolic: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LINK: u32 = 1;
    const TARGET: u32 = 2;
    let status = 3 + u32::from(symbolic);
    let reason = status + 1;
    let failure = status + 2;
    let mut locals = vec![ValType::I32, PAYLOAD, PAYLOAD];
    let layout = Layout::new(linker)?;
    directory::check_wasi_path(&layout, LINK, linker, code);
    directory::check_wasi_path(&layout, TARGET, linker, code);
    if symbolic {
        check_attributes(linker, code)?;
        locals.extend([
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
        ]);
    }
    layout.path_units(LINK, code);
    layout.path_units(TARGET, code);
    code.extend([
        W::I32Const(i32::from(symbolic)),
        W::Call(linker.import(Import::PathLink)),
        W::LocalSet(reason),
        W::LocalSet(status),
    ]);
    for (outcome, class) in [
        (path_io::MISSING, io::Class::NoSuchFile),
        (path_io::DENIED, io::Class::AccessDenied),
        (path_io::ALREADY_EXISTS, io::Class::AlreadyExists),
        (path_io::FAILED, io::Class::FileSystem),
    ] {
        let builtin = Builtin::IoException(class);
        let exception = linker.exception(builtin);
        let init = linker
            .construct(
                exception,
                &MethodRef {
                    class: builtin.name().into(),
                    name: "<init>".into(),
                    descriptor: io::FILES_REASON.into(),
                },
                exception,
                exception,
            )?
            .expect("filesystem exception constructor");
        code.extend([
            W::LocalGet(status),
            W::I32Const(outcome),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::StructNewDefault(exception),
            W::LocalTee(failure),
        ]);
        field(layout.path, 0, LINK, code);
        if symbolic {
            code.push(W::RefNull(NULL_REF));
        } else {
            field(layout.path, 0, TARGET, code);
        }
        if outcome == path_io::FAILED {
            code.extend([
                W::LocalGet(reason),
                cast(layout.chars),
                W::StructNew(layout.string),
            ]);
        } else {
            code.push(W::RefNull(NULL_REF));
        }
        code.extend([W::Call(init), W::LocalGet(failure), W::Throw(TAG), W::End]);
    }
    Ok(locals)
}

fn check_attributes<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const ATTRS: u32 = 3;
    const INDEX: u32 = 7;
    const ATTRIBUTE: u32 = 8;
    const VALUE: u32 = 9;
    const ITERATOR: u32 = 10;
    const ELEMENT: u32 = 11;
    const MASK: u32 = 12;
    let array = linker
        .classes
        .load("[Ljava/nio/file/attribute/FileAttribute;")?;
    let attribute = Builtin::NioPath(Class::FileAttribute);
    let name = virtual_call(attribute, "name", "()Ljava/lang/String;", linker)?;
    let value = virtual_call(attribute, "value", "()Ljava/lang/Object;", linker)?;
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    let set = linker
        .classes
        .load_builtin(Builtin::Collections(collections::Class::Set));
    let unsupported = linker.exception(Builtin::UnsupportedOperationException);
    nonnull(ATTRS, linker, code);
    code.extend([
        W::LocalGet(ATTRS),
        cast(array),
        W::ArrayLen,
        W::If(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ATTRS),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(ATTRIBUTE),
    ]);
    nonnull(ATTRIBUTE, linker, code);
    code.extend([W::LocalGet(ATTRIBUTE), W::Call(name), W::LocalSet(VALUE)]);
    nonnull(VALUE, linker, code);
    for text in ["posix:permissions", "unix:permissions"] {
        code.extend([
            W::LocalGet(VALUE),
            W::Call(concat::word(text, linker)),
            W::Call(equals),
        ]);
    }
    code.extend([
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(concat::word("'", linker)),
        W::LocalGet(ATTRIBUTE),
        W::Call(name),
        W::LocalSet(VALUE),
    ]);
    concat::object_string(VALUE, linker, code)?;
    code.extend([
        W::Call(concat::word("' not supported as initial attribute", linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(VALUE),
    ]);
    exceptions::throw_new_with_message(unsupported, W::LocalGet(VALUE), code);
    code.extend([
        W::End,
        W::LocalGet(ATTRIBUTE),
        W::Call(value),
        W::LocalSet(VALUE),
        W::LocalGet(VALUE),
    ]);
    linker.checked_cast(set, VALUE, code);
    code.push(W::LocalSet(VALUE));
    nonnull(VALUE, linker, code);
    attributes::permissions_mask(VALUE, ITERATOR, ELEMENT, MASK, linker, code)?;
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(INDEX),
        W::LocalGet(ATTRS),
        cast(array),
        W::ArrayLen,
        W::I32LtU,
        W::BrIf(0),
        W::End,
    ]);
    let message = if linker.classes.target_release() < 22 {
        "Initial file attributesnot supported when creating symbolic link"
    } else {
        "Initial file attributes not supported when creating symbolic link"
    };
    let message = concat::word(message, linker);
    exceptions::throw_new_with_message(unsupported, W::Call(message), code);
    code.push(W::End);
    Ok(())
}
