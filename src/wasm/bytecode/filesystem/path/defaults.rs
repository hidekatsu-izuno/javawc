//! Path interface methods use the receiver's filesystem, including custom providers.
use super::*;
use crate::{
    java::classfile::{BRIDGE, SYNTHETIC},
    wasm::bytecode::documents::virtual_call,
};

pub(super) const RESOLVE_PATHS: &str =
    "(Ljava/nio/file/Path;[Ljava/nio/file/Path;)Ljava/nio/file/Path;";
pub(super) const RESOLVE_STRINGS: &str =
    "(Ljava/lang/String;[Ljava/lang/String;)Ljava/nio/file/Path;";
const SYSTEM: &str = "()Ljava/nio/file/FileSystem;";
const TYPE: Builtin = Builtin::NioPath(Class::Path);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    ResolveMany(bool),
    StringArg(&'static str, bool),
    Sibling,
    Iterate,
    ToFile,
    Compare,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor => Self;
        (Class::Path,"resolve",RESOLVE_PATHS|RESOLVE_STRINGS)=>Self::ResolveMany(descriptor==RESOLVE_STRINGS),
        (Class::Path,"resolve",STRING_ARG)=>Self::StringArg("resolve",false),
        (Class::Path,"resolveSibling",STRING_ARG)=>Self::StringArg("resolveSibling",false),
        (Class::Path,"startsWith","(Ljava/lang/String;)Z")=>Self::StringArg("startsWith",true),
        (Class::Path,"endsWith","(Ljava/lang/String;)Z")=>Self::StringArg("endsWith",true),
        (Class::Path,"resolveSibling",PATH_ARG)=>Self::Sibling,
        (Class::Path,"iterator","()Ljava/util/Iterator;")=>Self::Iterate,
        (Class::Path,"toFile","()Ljava/io/File;")=>Self::ToFile,
        (Class::Path,"compareTo","(Ljava/lang/Object;)I")=>Self::Compare,
    }

    pub(super) fn flags(self, release: u16) -> u16 {
        PUBLIC
            | match self {
                Self::ResolveMany(_) => VARARGS,
                Self::Compare => BRIDGE | SYNTHETIC,
                _ if release == 8 => ABSTRACT,
                _ => 0,
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = Vec::new();
        match self {
            Self::ResolveMany(strings) => {
                let (arg, more) = if strings {
                    (STRING_ARG, "[Ljava/lang/String;")
                } else {
                    (PATH_ARG, "[Ljava/nio/file/Path;")
                };
                let resolve = virtual_call(TYPE, "resolve", arg, linker)?;
                let array = linker.classes.load(more)?;
                // Resolve each component on the previous result, even after an absolute component.
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(resolve),
                    W::LocalSet(3),
                ]);
                nonnull(2, linker, code);
                code.extend([
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(4),
                    W::LocalGet(2),
                    cast(array),
                    W::ArrayLen,
                    W::I32GeU,
                    W::BrIf(1),
                    W::LocalGet(3),
                    W::LocalGet(2),
                    cast(array),
                    W::LocalGet(4),
                    W::ArrayGet(array),
                    W::Call(resolve),
                    W::LocalSet(3),
                    W::LocalGet(4),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(4),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::LocalGet(3),
                ]);
                locals.extend([PAYLOAD, ValType::I32]);
            }
            Self::StringArg(name, boolean) => {
                let descriptor = if boolean {
                    "(Ljava/nio/file/Path;)Z"
                } else {
                    PATH_ARG
                };
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(0),
                    W::Call(virtual_call(TYPE, "getFileSystem", SYSTEM, linker)?),
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::ArrayNewDefault(linker.classes.load("[Ljava/lang/String;")?),
                    W::Call(virtual_call(
                        Builtin::NioPath(Class::FileSystem),
                        "getPath",
                        RESOLVE_STRINGS,
                        linker,
                    )?),
                    W::Call(virtual_call(TYPE, name, descriptor, linker)?),
                ]);
            }
            Self::Sibling => {
                nonnull(1, linker, code);
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(TYPE, "getParent", PATH, linker)?),
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Return,
                    W::End,
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(virtual_call(TYPE, "resolve", PATH_ARG, linker)?),
                ]);
                locals.push(PAYLOAD);
            }
            Self::Iterate => {
                let iter = linker.builtin_instance(Builtin::NioPath(Class::Iterator));
                code.extend([W::LocalGet(0), W::I32Const(0), W::StructNew(iter)]);
            }
            Self::ToFile => {
                let default = input::call(
                    Builtin::NioPath(Class::FileSystems),
                    "getDefault",
                    SYSTEM,
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(TYPE, "getFileSystem", SYSTEM, linker)?),
                    W::Call(default),
                    W::RefEq,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                output::throw_message(
                    Builtin::UnsupportedOperationException,
                    "Path not associated with default file system.",
                    linker,
                    code,
                );
                let (file, init) =
                    input::construct(Builtin::File, "(Ljava/lang/String;)V", linker)?;
                code.extend([
                    W::End,
                    W::StructNewDefault(file),
                    W::LocalTee(1),
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        TYPE,
                        "toString",
                        "()Ljava/lang/String;",
                        linker,
                    )?),
                    W::Call(init),
                    W::LocalGet(1),
                ]);
                locals.push(PAYLOAD);
            }
            Self::Compare => {
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                let class = linker.classes.load_builtin(TYPE);
                linker.checked_cast(class, 2, code);
                code.push(W::Call(virtual_call(
                    TYPE,
                    "compareTo",
                    "(Ljava/nio/file/Path;)I",
                    linker,
                )?));
                locals.push(PAYLOAD);
            }
        }
        Ok(locals)
    }
}

pub(super) fn iterate<R: Read + Seek>(
    next: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let iterator = linker
        .classes
        .load_builtin(Builtin::NioPath(Class::Iterator));
    code.extend(field(iterator, 0, 1));
    code.extend(field(iterator, 0, 0));
    code.extend([
        W::Call(virtual_call(TYPE, "getNameCount", "()I", linker)?),
        W::I32LtS,
    ]);
    if next {
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::NoSuchElementException),
        ));
        code.push(W::End);
        code.extend(field(iterator, 0, 0));
        code.extend(field(iterator, 0, 1));
        code.extend([
            W::Call(virtual_call(
                TYPE,
                "getName",
                "(I)Ljava/nio/file/Path;",
                linker,
            )?),
            W::LocalGet(0),
            cast(iterator),
        ]);
        code.extend(field(iterator, 0, 1));
        code.extend([
            W::I32Const(1),
            W::I32Add,
            W::StructSet {
                struct_type_index: iterator,
                field_index: 1,
            },
        ]);
    }
    Ok(())
}
