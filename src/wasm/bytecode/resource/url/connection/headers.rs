//! URLConnection accessors must observe application overrides of getHeaderField.
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, instant::static_call};

pub(super) const DATE: &str = "(Ljava/lang/String;J)J";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Header {
    Int,
    Long,
    Date(bool),
}

impl Header {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let (owner, method, descriptor) = match self {
            Self::Int => (
                Builtin::Wrapper(Primitive::Int),
                "parseInt",
                "(Ljava/lang/String;)I",
            ),
            Self::Long => (
                Builtin::Wrapper(Primitive::Long),
                "parseLong",
                "(Ljava/lang/String;)J",
            ),
            Self::Date(_) => (Builtin::Date, "parse", "(Ljava/lang/String;)J"),
        };
        let parse = static_call(class, owner, method, descriptor, linker)?;
        let get = virtual_call(Builtin::UrlConnection, "getHeaderField", STRING_KEY, linker)?;
        // Header lookup failures propagate. Only a missing or malformed value uses the default.
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(get),
            W::LocalTee(3),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::Return,
            W::End,
        ]);
        if matches!(self, Self::Date(true)) {
            let contains = virtual_call(
                Builtin::String,
                "contains",
                "(Ljava/lang/CharSequence;)Z",
                linker,
            )?;
            code.extend([
                W::LocalGet(3),
                W::Call(concat::word("GMT", linker)),
                W::Call(contains),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(3),
                W::Call(concat::word(" GMT", linker)),
                W::Call(linker.concatenate_strings(2)),
                W::LocalSet(3),
                W::End,
            ]);
        }
        exceptions::open_catch(&mut code);
        code.extend([W::LocalGet(3), W::Call(parse), W::Return]);
        exceptions::close_catch(&mut code);
        let caught = match self {
            Self::Date(_) => Builtin::Exception,
            _ => Builtin::NumberFormatException,
        };
        code.extend([
            W::LocalTee(3),
            W::RefTestNonNull(HeapType::Concrete(linker.exception(caught))),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(3),
            W::Throw(TAG),
            W::End,
            W::LocalGet(2),
            W::End,
        ]);
        Ok(Body::new([PAYLOAD], code))
    }
}
