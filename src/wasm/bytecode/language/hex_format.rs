//! HexFormat's ASCII hex-digit operations and unsigned CharSequence decoding.

use super::*;
use crate::wasm::bytecode::{
    concat::word, documents::virtual_call, exceptions::throw_new_with_message, instant::static_call,
};

type Class = Builtin;
const HEX: Builtin = Builtin::Language(super::Class::HexFormat);
const SEQUENCE: Builtin = Builtin::Language(super::Class::CharSequence);
const FROM_INT: &str = "(Ljava/lang/CharSequence;II)I";
const FROM_LONG: &str = "(Ljava/lang/CharSequence;II)J";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    IsDigit,
    FromDigit,
    FromDigits { wide: bool, slice: bool },
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (HEX, "isHexDigit", "(I)Z") => Self::IsDigit,
        (HEX, "fromHexDigit", "(I)I") => Self::FromDigit,
        (HEX, "fromHexDigits", "(Ljava/lang/CharSequence;)I") => Self::FromDigits { wide: false, slice: false },
        (HEX, "fromHexDigits", FROM_INT) => Self::FromDigits { wide: false, slice: true },
        (HEX, "fromHexDigitsToLong", "(Ljava/lang/CharSequence;)J") => Self::FromDigits { wide: true, slice: false },
        (HEX, "fromHexDigitsToLong", FROM_LONG) => Self::FromDigits { wide: true, slice: true },
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::IsDigit => digit(false, class, linker, code),
            Self::FromDigit => digit(true, class, linker, code),
            Self::FromDigits { wide, slice: true } => digits(wide, class, linker, code),
            Self::FromDigits { wide, slice: false } => {
                let length = virtual_call(SEQUENCE, "length", "()I", linker)?;
                let (name, descriptor) = if wide {
                    ("fromHexDigitsToLong", FROM_LONG)
                } else {
                    ("fromHexDigits", FROM_INT)
                };
                let parse = static_call(class, HEX, name, descriptor, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(0),
                    W::LocalGet(0),
                    W::Call(length),
                    W::Call(parse),
                ]);
                Ok(Vec::new())
            }
        }
    }
}

fn digit<R: Read + Seek>(
    decode: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    for (first, last, base) in [(b'0', b'9', 0), (b'A', b'F', 10), (b'a', b'f', 10)] {
        code.extend([
            W::LocalGet(0),
            W::I32Const(i32::from(first)),
            W::I32Sub,
            W::LocalTee(1),
            W::I32Const(i32::from(last - first)),
            W::I32LeU,
            W::If(BlockType::Empty),
        ]);
        if decode {
            code.extend([W::LocalGet(1), W::I32Const(base), W::I32Add]);
        } else {
            code.push(W::I32Const(1));
        }
        code.extend([W::Return, W::End]);
    }
    if decode {
        let integer = static_call(
            class,
            Builtin::String,
            "valueOf",
            "(I)Ljava/lang/String;",
            linker,
        )?;
        let character = static_call(
            class,
            Builtin::String,
            "valueOf",
            "(C)Ljava/lang/String;",
            linker,
        )?;
        code.extend([
            W::Call(word("not a hexadecimal digit: \"", linker)),
            W::LocalGet(0),
            W::I32Const(0xffff),
            W::I32And,
            W::Call(character),
            W::Call(word("\" = ", linker)),
            W::LocalGet(0),
            W::Call(integer),
            W::Call(linker.concatenate_strings(4)),
            W::LocalSet(2),
        ]);
        throw_new_with_message(
            linker.exception(Builtin::NumberFormatException),
            W::LocalGet(2),
            code,
        );
        Ok(vec![ValType::I32, PAYLOAD])
    } else {
        code.push(W::I32Const(0));
        Ok(vec![ValType::I32])
    }
}

fn digits<R: Read + Seek>(
    wide: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const COUNT: u32 = 3;
    const INDEX: u32 = 4;
    const VALUE: u32 = 5;
    const MESSAGE: u32 = 6;
    let maximum = if wide { 16 } else { 8 };
    let length = virtual_call(SEQUENCE, "length", "()I", linker)?;
    let character = virtual_call(SEQUENCE, "charAt", "(I)C", linker)?;
    let check = static_call(
        class,
        Builtin::Objects,
        "checkFromToIndex",
        "(III)I",
        linker,
    )?;
    let number = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let from_digit = static_call(class, HEX, "fromHexDigit", "(I)I", linker)?;
    code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
    throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(word("string", linker)),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(0),
        W::Call(length),
        W::Call(check),
        W::LocalSet(INDEX),
        W::LocalGet(2),
        W::LocalGet(1),
        W::I32Sub,
        W::LocalTee(COUNT),
        W::I32Const(maximum),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::Call(word(
            &format!("string length greater than {maximum}: "),
            linker,
        )),
        W::LocalGet(COUNT),
        W::Call(number),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(MESSAGE),
    ]);
    throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(MESSAGE),
        code,
    );
    code.extend([
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(2),
        W::I32GeS,
        W::BrIf(1),
        W::LocalGet(VALUE),
        W::I64Const(4),
        W::I64Shl,
        W::LocalGet(0),
        W::LocalGet(INDEX),
        W::Call(character),
        W::Call(from_digit),
        W::I64ExtendI32U,
        W::I64Or,
        W::LocalSet(VALUE),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(VALUE),
    ]);
    if !wide {
        code.push(W::I32WrapI64);
    }
    Ok(vec![ValType::I32, ValType::I32, ValType::I64, PAYLOAD])
}
