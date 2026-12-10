//! Unsigned wrapper operations over the Wasm integer instructions.

use super::*;
use crate::wasm::bytecode::{concat, exceptions};

type Class = Primitive;
use Primitive::{Byte, Int, Long, Short};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Compare(Primitive),
    Divide { wide: bool, remainder: bool },
    Convert(Primitive, bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Byte, "compareUnsigned", "(BB)I") => Self::Compare(class),
        (Short, "compareUnsigned", "(SS)I") => Self::Compare(class),
        (Int, "compareUnsigned", "(II)I") => Self::Compare(class),
        (Long, "compareUnsigned", "(JJ)I") => Self::Compare(class),
        (Int, "divideUnsigned" | "remainderUnsigned", "(II)I") => Self::Divide { wide: false, remainder: name == "remainderUnsigned" },
        (Long, "divideUnsigned" | "remainderUnsigned", "(JJ)J") => Self::Divide { wide: true, remainder: name == "remainderUnsigned" },
        (Byte, "toUnsignedInt", "(B)I") => Self::Convert(class, false),
        (Short, "toUnsignedInt", "(S)I") => Self::Convert(class, false),
        (Byte, "toUnsignedLong", "(B)J") => Self::Convert(class, true),
        (Short, "toUnsignedLong", "(S)J") => Self::Convert(class, true),
        (Int, "toUnsignedLong", "(I)J") => Self::Convert(class, true),
    }

    pub(in crate::wasm::bytecode) fn signatures(
        primitive: Primitive,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(primitive)
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Compare(Byte | Short) => 9,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(self, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
        match self {
            Self::Compare(primitive @ (Byte | Short)) => {
                widen(primitive, 0, false, code);
                widen(primitive, 1, false, code);
                code.push(W::I32Sub);
            }
            Self::Compare(primitive) => {
                let operations = if primitive == Long {
                    [W::I64GtU, W::I64LtU]
                } else {
                    [W::I32GtU, W::I32LtU]
                };
                for operation in operations {
                    code.extend([W::LocalGet(0), W::LocalGet(1), operation]);
                }
                code.push(W::I32Sub);
            }
            Self::Divide { wide, remainder } => divide(wide, remainder, linker, code),
            Self::Convert(primitive, wide) => widen(primitive, 0, wide, code),
        }
    }
}

fn widen(primitive: Primitive, local: u32, wide: bool, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(local));
    if matches!(primitive, Byte | Short) {
        let mask = if primitive == Byte { 0xff } else { 0xffff };
        code.extend([W::I32Const(mask), W::I32And]);
    }
    if wide {
        code.push(W::I64ExtendI32U);
    }
}

fn divide<R: Read + Seek>(
    wide: bool,
    remainder: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(1),
        if wide { W::I64Eqz } else { W::I32Eqz },
        W::If(BlockType::Empty),
    ]);
    if wide && linker.classes.target_release() <= 11 {
        if !remainder {
            code.extend([
                W::LocalGet(0),
                W::I64Const(0),
                W::I64GtS,
                W::If(BlockType::Empty),
            ]);
            division_error("/ by zero", linker, code);
            code.push(W::End);
        }
        division_error("BigInteger divide by zero", linker, code);
    } else {
        division_error("/ by zero", linker, code);
    }
    code.extend([
        W::End,
        W::LocalGet(0),
        W::LocalGet(1),
        match (wide, remainder) {
            (true, true) => W::I64RemU,
            (true, false) => W::I64DivU,
            (false, true) => W::I32RemU,
            (false, false) => W::I32DivU,
        },
    ]);
}

fn division_error<R: Read + Seek>(
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    exceptions::throw_new_with_message(
        linker.exception(Builtin::ArithmeticException),
        W::Call(concat::word(message, linker)),
        code,
    );
}
