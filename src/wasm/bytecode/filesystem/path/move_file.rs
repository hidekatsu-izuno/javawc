//! Provider-dispatched copies, moves and Java filesystem failures.

use super::{Class, Layout, channel, directory};
use crate::{
    java::classfile::{ABSTRACT, MethodRef, PUBLIC, STATIC, VARARGS},
    wasm::{
        archive_runtime::{
            Import,
            filesystem::{move_file as mv, path_io},
        },
        bytecode::{
            Body, concat,
            documents::{cast, field, nonnull, virtual_call},
            exceptions::{self, Builtin, PAYLOAD, TAG, io},
            link::Linker,
        },
    },
};
use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

const FILES_MOVE: &str =
    "(Ljava/nio/file/Path;Ljava/nio/file/Path;[Ljava/nio/file/CopyOption;)Ljava/nio/file/Path;";
const PROVIDER_MOVE: &str =
    "(Ljava/nio/file/Path;Ljava/nio/file/Path;[Ljava/nio/file/CopyOption;)V";
const COPY_OPTIONS: &str = "[Ljava/nio/file/CopyOption;";
const OPTION: Builtin = Builtin::NioPath(Class::StandardCopyOption);
type FlagLocals = [ValType; 4];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Files(bool),
    Abstract,
    Wasi(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Files, "move" | "copy", FILES_MOVE) => Self::Files(name == "copy"),
        (Class::Provider, "move" | "copy", PROVIDER_MOVE) => Self::Abstract,
        (Class::WasiProvider, "move" | "copy", PROVIDER_MOVE) => Self::Wasi(name == "copy"),
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | VARARGS
            | match self {
                Self::Files(_) => STATIC,
                Self::Abstract => ABSTRACT,
                Self::Wasi(_) => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Files(copy) => files(copy, linker, &mut code)?,
            Self::Abstract => {
                code.push(W::Unreachable);
                vec![]
            }
            Self::Wasi(copy) => wasi(copy, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn files<R: Read + Seek>(
    copying: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PROVIDER: u32 = 3;
    let move_path = virtual_call(
        Builtin::NioPath(Class::Provider),
        if copying { "copy" } else { "move" },
        PROVIDER_MOVE,
        linker,
    )?;
    channel::provider_for(0, linker, code)?;
    code.push(W::LocalSet(PROVIDER));
    channel::provider_for(1, linker, code)?;
    code.extend([
        W::LocalGet(PROVIDER),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(PROVIDER),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(move_path),
        W::LocalGet(1),
        W::Return,
        W::End,
    ]);

    let flags = flags(2, 4, copying, linker, code)?;
    let text = virtual_call(
        Builtin::NioPath(Class::Path),
        "toString",
        "()Ljava/lang/String;",
        linker,
    )?;
    for (argument, result) in [(0, 8), (1, 9)] {
        code.extend([W::LocalGet(argument), W::Call(text), W::LocalSet(result)]);
    }
    code.extend([
        W::LocalGet(7),
        W::I32Const(mv::ATOMIC),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    raise(
        io::Class::AtomicMoveUnsupported,
        10,
        W::LocalGet(8),
        W::LocalGet(9),
        W::Call(concat::word(
            "Atomic move between providers is not supported",
            linker,
        )),
        linker,
        code,
    )?;
    code.push(W::End);
    raise(
        io::Class::FileSystem,
        10,
        W::LocalGet(8),
        W::LocalGet(9),
        W::Call(concat::word(
            if copying {
                "Copy between file system providers is not supported"
            } else {
                "Move between file system providers requires a copy operation"
            },
            linker,
        )),
        linker,
        code,
    )?;
    Ok([&[PAYLOAD][..], &flags, &[PAYLOAD; 3]].concat())
}

fn wasi<R: Read + Seek>(
    copying: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SOURCE: u32 = 1;
    const TARGET: u32 = 2;
    const OPTIONS: u32 = 3;
    const FLAGS: u32 = 7;
    const STATUS: u32 = 8;
    const SCOPE: u32 = 9;
    const REASON: u32 = 10;
    const FILE: u32 = 11;
    const OTHER: u32 = 12;
    let layout = Layout::new(linker)?;
    directory::check_wasi_path(&layout, SOURCE, linker, code);
    directory::check_wasi_path(&layout, TARGET, linker, code);
    let locals = flags(OPTIONS, 4, copying, linker, code)?;
    layout.path_units(SOURCE, code);
    layout.path_units(TARGET, code);
    code.extend([
        W::LocalGet(FLAGS),
        W::Call(linker.import(if copying {
            Import::PathCopy
        } else {
            Import::PathMove
        })),
        W::LocalSet(REASON),
        W::LocalSet(SCOPE),
        W::LocalTee(STATUS),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(SCOPE),
        W::I32Const(mv::TARGET),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(layout.path, 0, TARGET, code);
    code.push(W::Else);
    field(layout.path, 0, SOURCE, code);
    code.extend([
        W::End,
        W::LocalSet(FILE),
        W::LocalGet(SCOPE),
        W::I32Const(mv::BOTH),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    field(layout.path, 0, TARGET, code);
    code.extend([
        W::LocalSet(OTHER),
        W::End,
        W::LocalGet(REASON),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(REASON),
        cast(layout.chars),
        W::StructNew(layout.string),
        W::LocalSet(REASON),
        W::End,
    ]);
    for (status, kind) in [
        (path_io::MISSING, io::Class::NoSuchFile),
        (path_io::ALREADY_EXISTS, io::Class::AlreadyExists),
        (path_io::DENIED, io::Class::AccessDenied),
        (path_io::DIRECTORY_NOT_EMPTY, io::Class::DirectoryNotEmpty),
        (mv::ATOMIC_UNSUPPORTED, io::Class::AtomicMoveUnsupported),
    ] {
        code.extend([
            W::LocalGet(STATUS),
            W::I32Const(status),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        raise(
            kind,
            13,
            W::LocalGet(FILE),
            W::LocalGet(OTHER),
            W::LocalGet(REASON),
            linker,
            code,
        )?;
        code.push(W::End);
    }
    raise(
        io::Class::FileSystem,
        13,
        W::LocalGet(FILE),
        W::LocalGet(OTHER),
        W::LocalGet(REASON),
        linker,
        code,
    )?;
    Ok([
        &locals[..],
        &[
            ValType::I32,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
        ],
    ]
    .concat())
}

fn flags<R: Read + Seek>(
    options: u32,
    next: u32,
    copying: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<FlagLocals> {
    let (count, index, item, flags) = (next, next + 1, next + 2, next + 3);
    let array = linker.classes.load(COPY_OPTIONS)?;
    let copy_type = linker.classes.load_builtin(OPTION);
    let link_type = linker
        .classes
        .load_builtin(Builtin::NioPath(Class::LinkOption));
    let ordinal = virtual_call(Builtin::Enum, "ordinal", "()I", linker)?;
    nonnull(options, linker, code);
    code.extend([
        W::LocalGet(options),
        cast(array),
        W::ArrayLen,
        W::LocalSet(count),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(count),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(options),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalSet(item),
    ]);
    nonnull(item, linker, code);
    code.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(item),
        W::RefTestNonNull(HeapType::Concrete(link_type)),
        W::If(BlockType::Empty),
    ]);
    if copying {
        code.extend([
            W::LocalGet(flags),
            W::I32Const(mv::NOFOLLOW),
            W::I32Or,
            W::LocalSet(flags),
        ]);
    }
    code.extend([
        W::Br(1),
        W::End,
        W::LocalGet(item),
        W::RefTestNonNull(HeapType::Concrete(copy_type)),
        W::If(BlockType::Empty),
        W::LocalGet(item),
        W::Call(ordinal),
        W::I32Const(if copying { 2 } else { 1 }),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(flags),
        W::LocalGet(item),
        W::Call(ordinal),
        W::I32Eqz,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(mv::REPLACE),
        W::Else,
        W::I32Const(if copying {
            mv::COPY_ATTRIBUTES
        } else {
            mv::ATOMIC
        }),
        W::End,
        W::I32Or,
        W::LocalSet(flags),
        W::Br(2),
        W::End,
        W::End,
    ]);
    let unsupported = linker.exception(Builtin::UnsupportedOperationException);
    let reason = if linker.classes.target_release() >= 21 {
        let text = virtual_call(Builtin::Object, "toString", "()Ljava/lang/String;", linker)?;
        code.extend([
            W::Call(concat::word(
                if copying {
                    "Unsupported copy option: "
                } else {
                    "Unsupported option: "
                },
                linker,
            )),
            W::LocalGet(item),
            W::Call(text),
            W::Call(linker.concatenate_strings(2)),
            W::LocalSet(item),
        ]);
        W::LocalGet(item)
    } else {
        W::Call(concat::word("Unsupported copy option", linker))
    };
    exceptions::throw_new_with_message(unsupported, reason, code);
    code.extend([
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok([ValType::I32, ValType::I32, PAYLOAD, ValType::I32])
}

fn raise<R: Read + Seek>(
    kind: io::Class,
    exception_local: u32,
    file: W<'static>,
    other: W<'static>,
    reason: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let builtin = Builtin::IoException(kind);
    let exception = linker.exception(builtin);
    let single = kind == io::Class::DirectoryNotEmpty;
    let constructor = MethodRef {
        class: builtin.name().into(),
        name: "<init>".into(),
        descriptor: if single {
            io::SINGLE_FILE
        } else {
            io::FILES_REASON
        }
        .into(),
    };
    let init = linker
        .construct(exception, &constructor, exception, exception)?
        .expect("file move exception constructor");
    code.extend([
        W::StructNewDefault(exception),
        W::LocalTee(exception_local),
        file,
    ]);
    if !single {
        code.extend([other, reason]);
    }
    code.extend([W::Call(init), W::LocalGet(exception_local), W::Throw(TAG)]);
    Ok(())
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    matches!(
        (owner, name, descriptor),
        ("java/nio/file/Files", "move" | "copy", FILES_MOVE)
            | (
                "java/nio/file/spi/FileSystemProvider",
                "move" | "copy",
                PROVIDER_MOVE
            )
            | (
                "javawc/internal/WasiFileSystemProvider",
                "move" | "copy",
                PROVIDER_MOVE
            )
    )
    .then_some(&["java/io/IOException"])
}
