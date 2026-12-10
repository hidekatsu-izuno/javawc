//! JUL ErrorManager reports the first error for a handler to standard error.

use wasm_encoder::BlockType;

use crate::java::classfile::PUBLIC;
use crate::wasm::bytecode::{
    boxing::Primitive, concat::word, documents::virtual_call, instant::static_call, monitor,
};

use super::{Builtin, Class, Linker, Read, Result, Seek, ValType, W, field, put};

pub(super) const OWNER: Builtin = Builtin::Logging(Class::ErrorManager);
pub(super) const ERROR: &str = "(Ljava/lang/String;Ljava/lang/Exception;I)V";
const REPORTED: u32 = 0;
pub(super) const FIELDS: &[ValType] = &[ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Error,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (Class::ErrorManager, "<init>", "()V") => Self::Init,
        (Class::ErrorManager, "error", ERROR) => Self::Error,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if matches!(self, Self::Init) {
            return Ok(vec![]);
        }
        let enter = linker.monitor(monitor::Operation::Enter);
        let exit = linker.monitor(monitor::Operation::Exit);
        code.extend([W::LocalGet(0), W::Call(enter)]);
        field(class, REPORTED, 0, code);
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(exit),
            W::Return,
            W::End,
        ]);
        put(class, 0, REPORTED, [W::I32Const(1)], code);
        code.extend([W::LocalGet(0), W::Call(exit)]);
        let (init, output) = linker.standard_error();
        let display = static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "toString",
            "(I)Ljava/lang/String;",
            linker,
        )?;
        let print = virtual_call(
            Builtin::PrintStream,
            "println",
            "(Ljava/lang/String;)V",
            linker,
        )?;
        code.extend([
            W::Call(init),
            W::GlobalGet(output),
            W::Call(word("java.util.logging.ErrorManager: ", linker)),
            W::LocalGet(3),
            W::Call(display),
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Result(
                crate::wasm::bytecode::exceptions::PAYLOAD,
            )),
            W::Call(word("", linker)),
            W::Else,
            W::Call(word(": ", linker)),
            W::LocalGet(1),
            W::Call(linker.concatenate_strings(2)),
            W::End,
            W::Call(linker.concatenate_strings(3)),
            W::Call(print),
            W::LocalGet(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        let trace = virtual_call(Builtin::Throwable, "printStackTrace", "()V", linker)?;
        code.extend([W::LocalGet(2), W::Call(trace), W::End]);
        Ok(vec![])
    }
}
