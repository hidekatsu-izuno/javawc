use super::*;

use crate::wasm::bytecode::writers::{self, OutputTarget};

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
                let target = match self {
                    Self::Stream(_) => OutputTarget::Stream,
                    Self::FileName(_) => OutputTarget::Path,
                    Self::File(_) => OutputTarget::File,
                    _ => unreachable!(),
                };
                writers::buffered_output(caller, target, charset, scratch, linker, code)?;
                Ok(vec![PAYLOAD, PAYLOAD])
            }
        }
    }
}
