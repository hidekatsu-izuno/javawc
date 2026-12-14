//! StringBufferInputStream exposes the low byte of each UTF-16 code unit.

use super::*;
use crate::{java::classfile::SYNCHRONIZED, wasm::bytecode::concat};

pub(in crate::wasm::bytecode) const BUFFER: u32 = 0;
pub(in crate::wasm::bytecode) const POS: u32 = 1;
pub(in crate::wasm::bytecode) const COUNT: u32 = 2;

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init,
    Read(bool),
    Skip,
    Available,
    Reset,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (StringBufferInputStream, "<init>", "(Ljava/lang/String;)V") => Self::Init,
        (StringBufferInputStream, "read", "()I" | "([BII)I") => Self::Read(descriptor != "()I"),
        (StringBufferInputStream, "skip", "(J)J") => Self::Skip,
        (StringBufferInputStream, "available", "()I") => Self::Available,
        (StringBufferInputStream, "reset", "()V") => Self::Reset,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Init => PUBLIC,
            _ => PUBLIC | SYNCHRONIZED,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let receiver = [W::LocalGet(0), cast(class)];
        let set = |field_index| W::StructSet {
            struct_type_index: class,
            field_index,
        };
        let remaining = |code: &mut Vec<W<'static>>| {
            field(class, COUNT, 0, code);
            field(class, POS, 0, code);
            code.push(W::I32Sub);
        };
        match self {
            Self::Init => {
                code.extend(receiver.clone());
                code.extend([W::LocalGet(1), set(BUFFER)]);
                let release = linker.classes.target_release();
                if release >= 17 {
                    let message = if release == 17 {
                        r#"Cannot invoke "String.length()" because "<parameter1>" is null"#
                    } else {
                        r#"Cannot invoke "String.length()" because "s" is null"#
                    };
                    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
                    let message = concat::word(message, linker);
                    exceptions::throw_new_with_message(
                        linker.exception(Builtin::NullPointerException),
                        W::Call(message),
                        code,
                    );
                    code.push(W::End);
                } else {
                    nonnull(1, linker, code);
                }
                let length = virtual_call(Builtin::String, "length", "()I", linker)?;
                code.extend(receiver);
                code.extend([W::LocalGet(1), W::Call(length), set(COUNT)]);
            }
            Self::Available => remaining(code),
            Self::Reset => {
                code.extend(receiver);
                code.extend([W::I32Const(0), set(POS)]);
            }
            Self::Skip => {
                code.extend([
                    W::LocalGet(1),
                    W::I64Const(0),
                    W::I64LtS,
                    W::If(BlockType::Empty),
                    W::I64Const(0),
                    W::Return,
                    W::End,
                ]);
                code.push(W::LocalGet(1));
                remaining(code);
                code.extend([W::I64ExtendI32S, W::I64GtS, W::If(BlockType::Empty)]);
                remaining(code);
                code.extend([W::I64ExtendI32S, W::LocalSet(1), W::End]);
                code.extend(receiver);
                field(class, POS, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::I32WrapI64,
                    W::I32Add,
                    set(POS),
                    W::LocalGet(1),
                ]);
            }
            Self::Read(bulk) => {
                if bulk {
                    nonnull(1, linker, code);
                    code.extend([
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::I32Or,
                        W::I32Const(0),
                        W::I32LtS,
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::I32Add,
                        W::LocalGet(1),
                        cast(linker.classes.load("[B")?),
                        W::ArrayLen,
                        W::I32GtU,
                        W::I32Or,
                        W::If(BlockType::Empty),
                    ]);
                    throw(Builtin::IndexOutOfBoundsException, linker, code);
                    code.push(W::End);
                }
                // Even zero-length reads return -1 at EOF on this legacy stream.
                field(class, POS, 0, code);
                field(class, COUNT, 0, code);
                code.extend([
                    W::I32GeS,
                    W::If(BlockType::Empty),
                    W::I32Const(-1),
                    W::Return,
                    W::End,
                ]);
                if bulk {
                    let copy = virtual_call(Builtin::String, "getBytes", "(II[BI)V", linker)?;
                    code.push(W::LocalGet(3));
                    remaining(code);
                    code.extend([W::I32GtS, W::If(BlockType::Empty)]);
                    remaining(code);
                    code.extend([
                        W::LocalSet(3),
                        W::End,
                        W::LocalGet(3),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                    field(class, BUFFER, 0, code);
                    field(class, POS, 0, code);
                    field(class, POS, 0, code);
                    code.extend([
                        W::LocalGet(3),
                        W::I32Add,
                        W::LocalGet(1),
                        W::LocalGet(2),
                        W::Call(copy),
                    ]);
                    code.extend(receiver);
                    field(class, POS, 0, code);
                    code.extend([W::LocalGet(3), W::I32Add, set(POS), W::LocalGet(3)]);
                } else {
                    let at = virtual_call(Builtin::String, "charAt", "(I)C", linker)?;
                    field(class, BUFFER, 0, code);
                    field(class, POS, 0, code);
                    code.extend(receiver);
                    field(class, POS, 0, code);
                    code.extend([
                        W::I32Const(1),
                        W::I32Add,
                        set(POS),
                        W::Call(at),
                        W::I32Const(255),
                        W::I32And,
                    ]);
                }
            }
        }
        Ok(())
    }
}
