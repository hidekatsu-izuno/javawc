//! Unix-domain endpoint values reference a Path in the guest default filesystem.
use super::{
    Class,
    Class::UnixAddress,
    emit::{empty_array, get, instance, nonnull},
};
use crate::wasm::bytecode::{
    documents::virtual_call,
    exceptions::{self, Builtin},
    filesystem::path::Class as PathClass,
    instant::static_call,
    link::Linker,
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

const PATH: Builtin = Builtin::NioPath(PathClass::Path);
const FILE_SYSTEM: &str = "()Ljava/nio/file/FileSystem;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Of(bool),
    Path,
    Equals,
    Delegate(&'static str, &'static str),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (UnixAddress,"of","(Ljava/lang/String;)Ljava/net/UnixDomainSocketAddress;") => Self::Of(true),
        (UnixAddress,"of","(Ljava/nio/file/Path;)Ljava/net/UnixDomainSocketAddress;") => Self::Of(false),
        (UnixAddress,"getPath","()Ljava/nio/file/Path;") => Self::Path,
        (UnixAddress,"equals","(Ljava/lang/Object;)Z") => Self::Equals,
        (UnixAddress,"hashCode","()I") => Self::Delegate("hashCode","()I"),
        (UnixAddress,"toString","()Ljava/lang/String;") => Self::Delegate("toString","()Ljava/lang/String;"),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Of(text) => {
                nonnull(0, linker, code);
                if text {
                    let strings = linker.classes.load("[Ljava/lang/String;")?;
                    let of = static_call(
                        class,
                        PATH,
                        "of",
                        "(Ljava/lang/String;[Ljava/lang/String;)Ljava/nio/file/Path;",
                        linker,
                    )?;
                    code.extend([
                        W::LocalGet(0),
                        empty_array(strings),
                        W::Call(of),
                        W::LocalSet(0),
                    ]);
                }
                let fs = virtual_call(PATH, "getFileSystem", FILE_SYSTEM, linker)?;
                let default = static_call(
                    class,
                    Builtin::NioPath(PathClass::FileSystems),
                    "getDefault",
                    FILE_SYSTEM,
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(fs),
                    W::Call(default),
                    W::RefEq,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::IllegalArgumentException),
                ));
                code.extend([
                    W::End,
                    W::LocalGet(0),
                    W::StructNew(instance(UnixAddress, linker)),
                ]);
            }
            Self::Path => code.extend(get(class, 0, 0)),
            Self::Equals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                code.extend(get(class, 0, 0));
                code.extend(get(class, 0, 1));
                code.extend([
                    W::Call(virtual_call(
                        PATH,
                        "equals",
                        "(Ljava/lang/Object;)Z",
                        linker,
                    )?),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
            Self::Delegate(name, descriptor) => {
                code.extend(get(class, 0, 0));
                code.push(W::Call(virtual_call(PATH, name, descriptor, linker)?));
            }
        }
        Ok(Vec::new())
    }
}
