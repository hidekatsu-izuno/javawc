//! Java provider callbacks, with the synchronization required by SecureRandom.

use crate::wasm::bytecode::monitor;

use super::*;

#[derive(Clone, Copy)]
pub(super) enum Operation {
    SetSeed,
    SetLongSeed,
    NextBytes,
    GenerateSeed,
    Params,
    NextWithParams,
    Reseed(bool),
    Text,
}

impl Operation {
    fn name_and_descriptor(self) -> (&'static str, &'static str) {
        match self {
            Self::SetSeed | Self::SetLongSeed => ("engineSetSeed", BYTES),
            Self::NextBytes => ("engineNextBytes", BYTES),
            Self::Params => ("engineGetParameters", GET_PARAMS),
            Self::NextWithParams => ("engineNextBytes", NEXT_PARAMS),
            Self::Reseed(_) => ("engineReseed", PARAMS),
            Self::Text => ("toString", STRING),
            Self::GenerateSeed => ("engineGenerateSeed", "(I)[B"),
        }
    }

    pub(super) fn invoke_if_present<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let (name, descriptor) = self.name_and_descriptor();
        let target = linker
            .virtual_call(
                class,
                &provider::reference(SPI_CLASS, name, descriptor),
                false,
            )?
            .0;

        field(class, SPI, 0, code);
        code.extend([W::RefIsNull, W::I32Eqz]);
        field(class, ALGORITHM, 0, code);
        code.extend([W::RefIsNull, W::I32Or, W::If(BlockType::Empty)]);
        field(class, SPI, 0, code);
        code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::NullPointerException),
        ));
        code.push(W::End);

        if linker.classes.target_release() == 8 || matches!(self, Self::Params | Self::Text) {
            self.invoke(class, target, linker, code)?;
            code.extend([W::Return, W::End]);
            return Ok(());
        }
        field(class, THREAD_SAFE, 0, code);
        code.push(W::If(BlockType::Empty));
        self.invoke(class, target, linker, code)?;
        code.extend([W::Return, W::End]);

        let result = match self {
            Self::GenerateSeed => BlockType::Result(PAYLOAD),
            _ => BlockType::Empty,
        };
        let enter = linker.monitor(monitor::Operation::Enter);
        let exit = linker.monitor(monitor::Operation::Exit);
        code.extend([W::LocalGet(0), W::Call(enter), W::Block(result)]);
        exceptions::open_catch(code);
        self.invoke(class, target, linker, code)?;
        code.push(W::Br(2));
        exceptions::close_catch(code);
        code.extend([
            W::LocalGet(0),
            W::Call(exit),
            W::Throw(exceptions::TAG),
            W::End,
            W::LocalGet(0),
            W::Call(exit),
            W::Return,
            W::End,
        ]);
        Ok(())
    }
    fn invoke<R: Read + Seek>(
        self,
        class: u32,
        target: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        field(class, SPI, 0, code);
        match self {
            Self::SetLongSeed => long_bytes(linker, code)?,
            Self::Params | Self::Text => (),
            Self::NextWithParams => code.extend([W::LocalGet(1), W::LocalGet(2)]),
            Self::Reseed(false) => code.push(W::RefNull(NULL_REF)),
            _ => code.push(W::LocalGet(1)),
        }
        code.push(W::Call(target));
        Ok(())
    }
}
