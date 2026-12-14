//! CopyMoveHelper semantics when source and target have distinct providers.
use super::super::{access, basic, contents::Cleanup, input, stream_copy};
use super::*;
use crate::wasm::bytecode::link::NULL_REF;

const FILES: Builtin = Builtin::NioPath(Class::Files);
const ATTRIBUTES: Builtin = Builtin::NioPath(Class::BasicFile(basic::Kind::Attributes));
const POSIX_ATTRS: Builtin = Builtin::NioPath(Class::BasicFile(basic::Kind::PosixAttributes));
const POSIX_VIEW: Builtin = basic::posix::VIEW_TYPE;
const SOURCE: u32 = 0;
const TARGET: u32 = 1;
const PROVIDER: u32 = 3;
const FLAGS: u32 = 7;
const LINKS: u32 = 8;
const ATTRS: u32 = 9;
const SOURCE_VIEW: u32 = 10;
const TARGET_VIEW: u32 = 11;
const INPUT: u32 = 12;
const ERROR: u32 = 13;
const SUPPRESSED: u32 = 14;
pub(super) const LOCALS: usize = (SUPPRESSED - LINKS + 1) as usize;

pub(super) fn atomic<R: Read + Seek>(
    temp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    raise(
        io::Class::AtomicMoveUnsupported,
        temp,
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::Call(concat::word(
            "Atomic move between providers is not supported",
            linker,
        )),
        linker,
        code,
    )
}

fn view<R: Read + Seek>(
    path: u32,
    kind: Builtin,
    output: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.classes.load_builtin(kind);
    code.extend([
        W::LocalGet(path),
        W::Call(linker.class_mirror(class).1),
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load(basic::LINK_OPTIONS)?),
        W::Call(input::call(
            FILES,
            "getFileAttributeView",
            basic::VIEW,
            linker,
        )?),
        W::LocalSet(output),
    ]);
    Ok(())
}

fn read<R: Read + Seek>(
    kind: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.classes.load_builtin(kind);
    code.extend([
        W::LocalGet(SOURCE),
        W::Call(linker.class_mirror(class).1),
        W::LocalGet(LINKS),
        W::Call(input::call(FILES, "readAttributes", basic::QUERY, linker)?),
        W::LocalSet(ATTRS),
    ]);
    Ok(())
}

pub(super) fn transfer<R: Read + Seek>(
    copying: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let modern = linker.classes.target_release() >= 21;
    let links = linker.classes.load(basic::LINK_OPTIONS)?;
    if !copying {
        code.extend([
            W::LocalGet(FLAGS),
            W::I32Const(mv::NOFOLLOW | mv::COPY_ATTRIBUTES),
            W::I32Or,
            W::LocalSet(FLAGS),
        ]);
    }
    code.extend([
        W::LocalGet(FLAGS),
        W::I32Const(mv::NOFOLLOW),
        W::I32And,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    access::nofollow(linker, code)?;
    code.extend([
        W::Else,
        W::I32Const(0),
        W::ArrayNewDefault(links),
        W::End,
        W::LocalSet(LINKS),
    ]);
    if modern {
        view(SOURCE, POSIX_VIEW, SOURCE_VIEW, linker, code)?;
        code.extend([
            W::LocalGet(SOURCE_VIEW),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        read(POSIX_ATTRS, linker, code)?;
        code.push(W::End);
    }
    code.extend([W::LocalGet(ATTRS), W::RefIsNull, W::If(BlockType::Empty)]);
    read(ATTRIBUTES, linker, code)?;
    code.extend([
        W::End,
        W::LocalGet(ATTRS),
        W::Call(virtual_call(ATTRIBUTES, "isSymbolicLink", "()Z", linker)?),
        W::If(BlockType::Empty),
    ]);
    let io = linker.exception(Builtin::IOException);
    exceptions::throw_new_with_message(
        io,
        W::Call(concat::word(
            "Copying of symbolic links not supported",
            linker,
        )),
        code,
    );
    code.push(W::End);
    if modern {
        let mode = linker.classes.load_builtin(access::MODE);
        code.extend([
            W::LocalGet(PROVIDER),
            W::LocalGet(SOURCE),
            W::Call(linker.initialize(mode)),
            W::GlobalGet(linker.object_constant(access::MODE, "READ").index),
            W::ArrayNewFixed {
                array_type_index: linker.classes.load(access::MODES)?,
                array_size: 1,
            },
            W::Call(virtual_call(
                Builtin::NioPath(Class::Provider),
                "checkAccess",
                access::CHECK,
                linker,
            )?),
        ]);
    }
    code.extend([
        W::LocalGet(FLAGS),
        W::I32Const(mv::REPLACE),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(TARGET),
        W::Call(input::call(
            FILES,
            "deleteIfExists",
            directory::DELETE_OPTIONAL,
            linker,
        )?),
        W::Drop,
        W::Else,
        W::LocalGet(TARGET),
        W::I32Const(0),
        W::ArrayNewDefault(links),
        W::Call(input::call(
            FILES,
            "exists",
            "(Ljava/nio/file/Path;[Ljava/nio/file/LinkOption;)Z",
            linker,
        )?),
        W::If(BlockType::Empty),
        W::LocalGet(TARGET),
        W::Call(virtual_call(
            Builtin::NioPath(Class::Path),
            "toString",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(ERROR),
    ]);
    raise(
        io::Class::AlreadyExists,
        SUPPRESSED,
        W::LocalGet(ERROR),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        linker,
        code,
    )?;
    code.extend([
        W::End,
        W::End,
        W::LocalGet(ATTRS),
        W::Call(virtual_call(ATTRIBUTES, "isDirectory", "()Z", linker)?),
        W::If(BlockType::Empty),
        W::LocalGet(TARGET),
        W::I32Const(0),
        W::ArrayNewDefault(
            linker
                .classes
                .load("[Ljava/nio/file/attribute/FileAttribute;")?,
        ),
        W::Call(input::call(
            FILES,
            "createDirectory",
            directory::CREATE,
            linker,
        )?),
        W::Drop,
        W::Else,
        W::LocalGet(SOURCE),
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load(stream_copy::OPEN_OPTIONS)?),
        W::Call(input::call(
            FILES,
            "newInputStream",
            stream_copy::OPEN_INPUT,
            linker,
        )?),
        W::LocalSet(INPUT),
    ]);
    let cleanup = Cleanup::new(INPUT, ERROR, SUPPRESSED, Builtin::InputStream, linker)?;
    Cleanup::begin(code);
    code.extend([
        W::LocalGet(INPUT),
        W::LocalGet(TARGET),
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load(COPY_OPTIONS)?),
        W::Call(input::call(FILES, "copy", stream_copy::TO_PATH, linker)?),
        W::Drop,
    ]);
    cleanup.end(code);
    code.extend([
        W::End,
        W::LocalGet(FLAGS),
        W::I32Const(mv::COPY_ATTRIBUTES),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    let delete = input::call(FILES, "delete", directory::DELETE, linker)?;
    metadata(modern, delete, linker, code)?;
    code.push(W::End);
    if !copying {
        code.extend([W::LocalGet(SOURCE), W::Call(delete)]);
    }
    code.push(W::LocalGet(TARGET));
    Ok(())
}

fn metadata<R: Read + Seek>(
    modern: bool,
    delete: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if modern {
        code.extend([
            W::LocalGet(SOURCE_VIEW),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        view(TARGET, POSIX_VIEW, TARGET_VIEW, linker, code)?;
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(TARGET_VIEW),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    view(TARGET, basic::BASIC_VIEW, TARGET_VIEW, linker, code)?;
    code.push(W::End);
    // Roll back the newly created target only if attribute application fails.
    Cleanup::begin(code);
    nonnull(TARGET_VIEW, linker, code);
    code.push(W::LocalGet(TARGET_VIEW));
    for method in ["lastModifiedTime", "lastAccessTime", "creationTime"] {
        code.extend([
            W::LocalGet(ATTRS),
            W::Call(virtual_call(ATTRIBUTES, method, basic::TIME, linker)?),
        ]);
    }
    code.push(W::Call(virtual_call(
        basic::BASIC_VIEW,
        "setTimes",
        basic::SET,
        linker,
    )?));
    if modern {
        for (local, kind) in [(ATTRS, POSIX_ATTRS), (TARGET_VIEW, POSIX_VIEW)] {
            let class = linker.classes.load_builtin(kind);
            code.push(W::LocalGet(local));
            linker.type_test(class, code);
        }
        code.extend([
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(TARGET_VIEW),
            W::LocalGet(ATTRS),
            W::Call(virtual_call(
                POSIX_ATTRS,
                "permissions",
                "()Ljava/util/Set;",
                linker,
            )?),
            W::Call(virtual_call(
                POSIX_VIEW,
                "setPermissions",
                "(Ljava/util/Set;)V",
                linker,
            )?),
            W::End,
        ]);
    }
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.push(W::LocalSet(ERROR));
    Cleanup::begin(code);
    code.extend([W::LocalGet(TARGET), W::Call(delete), W::Br(2)]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(SUPPRESSED),
        W::LocalGet(ERROR),
        W::LocalGet(SUPPRESSED),
        W::Call(virtual_call(
            Builtin::Throwable,
            "addSuppressed",
            "(Ljava/lang/Throwable;)V",
            linker,
        )?),
        W::End,
        W::LocalGet(ERROR),
        W::Throw(TAG),
        W::End,
    ]);
    Ok(())
}
