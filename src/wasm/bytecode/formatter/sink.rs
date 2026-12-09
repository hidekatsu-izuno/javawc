use super::*;

use wasm_encoder::RefType;

use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        documents::{self, streams},
        filesystem::path,
        writers,
    },
};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Kind {
    Memory,
    Appendable,
    PrintStream,
    Stream(CharsetArg),
    FileName(CharsetArg),
    File(CharsetArg),
}

impl Kind {
    pub fn charset(self) -> Option<CharsetArg> {
        match self {
            Self::Stream(charset) | Self::FileName(charset) | Self::File(charset) => Some(charset),
            _ => None,
        }
    }

    pub(super) fn parameters(self) -> u32 {
        if matches!(self, Self::Memory) {
            return 0;
        }
        1 + u32::from(
            self.charset()
                .is_some_and(|charset| !matches!(charset, CharsetArg::Default)),
        )
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        caller: u32,
        scratch: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Memory => {
                new_builder(caller, scratch, linker, code)?;
                Ok(vec![PAYLOAD])
            }
            Self::Appendable => {
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                new_builder(caller, scratch, linker, code)?;
                code.extend([W::Else, W::LocalGet(1), W::End]);
                Ok(vec![PAYLOAD])
            }
            Self::PrintStream => {
                nonnull(1, linker, code);
                code.push(W::LocalGet(1));
                Ok(Vec::new())
            }
            Self::Stream(charset) | Self::FileName(charset) | Self::File(charset) => {
                self.buffered(caller, charset, scratch, linker, code)
            }
        }
    }

    fn buffered<R: Read + Seek>(
        self,
        caller: u32,
        charset: CharsetArg,
        handle: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let stream = matches!(self, Self::Stream(_));
        if stream {
            nonnull(1, linker, code);
        }
        // Open the encoder first so an invalid charset cannot truncate the file.
        streams::charset_arg(charset, 2, linker, code)?;
        code.extend([
            W::Call(linker.import(Import::StreamWriterOpen)),
            W::LocalTee(handle),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        let unsupported =
            linker.exception(Builtin::Document(documents::Class::UnsupportedEncoding));
        if matches!(charset, CharsetArg::Name) {
            exceptions::throw_new_with_message(unsupported, W::LocalGet(2), code);
        } else {
            code.extend(exceptions::throw_new(unsupported));
        }
        code.push(W::End);
        let mut locals = vec![ValType::Ref(RefType::EXTERNREF)];
        if stream {
            code.push(W::LocalGet(1));
        } else {
            let builtin = Builtin::NioPath(path::Class::FileOutput);
            let class = linker.builtin_instance(builtin);
            let descriptor = if matches!(self, Self::File(_)) {
                "(Ljava/io/File;)V"
            } else {
                "(Ljava/lang/String;)V"
            };
            let constructor = MethodRef {
                class: builtin.name().into(),
                name: "<init>".into(),
                descriptor: descriptor.into(),
            };
            let init = linker
                .construct(caller, &constructor, class, class)?
                .expect("FileOutputStream constructor");
            code.extend([
                W::StructNewDefault(class),
                W::LocalTee(handle + 1),
                W::LocalGet(1),
                W::Call(init),
                W::LocalGet(handle + 1),
            ]);
            locals.push(PAYLOAD);
        }
        code.push(W::LocalGet(handle));
        writers::buffered_output(linker, code)?;
        Ok(locals)
    }
}
