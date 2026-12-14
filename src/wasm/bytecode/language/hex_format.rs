//! Immutable HexFormat settings, byte encoding, and unsigned CharSequence decoding.

mod append;
mod parse;

use super::*;
use crate::wasm::bytecode::{
    concat::word,
    documents::{field, nonnull, virtual_call},
    exceptions::throw_new_with_message,
    instant::static_call,
};

type Class = Builtin;
const HEX: Builtin = Builtin::Language(super::Class::HexFormat);
const SEQUENCE: Builtin = Builtin::Language(super::Class::CharSequence);
const FROM_INT: &str = "(Ljava/lang/CharSequence;II)I";
const FROM_LONG: &str = "(Ljava/lang/CharSequence;II)J";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Parse(parse::Source),
    Append(append::Source),
    Factory(bool),
    With(u32),
    Case(bool),
    Get(u32),
    Format(bool),
    FixedDigits(i32),
    SizedDigits,
    Equals,
    Hash,
    ToString,
    Nibble(bool),
    IsDigit,
    FromDigit,
    FromDigits { wide: bool, slice: bool },
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (HEX, "parseHex", "(Ljava/lang/CharSequence;)[B") => Self::Parse(parse::Source::Whole),
        (HEX, "parseHex", "(Ljava/lang/CharSequence;II)[B") => Self::Parse(parse::Source::Range),
        (HEX, "parseHex", "([CII)[B") => Self::Parse(parse::Source::Chars),
        (HEX, "formatHex", "(Ljava/lang/Appendable;[B)Ljava/lang/Appendable;") => Self::Append(append::Source::Whole),
        (HEX, "formatHex", "(Ljava/lang/Appendable;[BII)Ljava/lang/Appendable;") => Self::Append(append::Source::Range),
        (HEX, "toHexDigits", "(Ljava/lang/Appendable;B)Ljava/lang/Appendable;") => Self::Append(append::Source::Byte),
        (HEX, "of", "()Ljava/util/HexFormat;") => Self::Factory(false),
        (HEX, "ofDelimiter", "(Ljava/lang/String;)Ljava/util/HexFormat;") => Self::Factory(true),
        (HEX, "withDelimiter", "(Ljava/lang/String;)Ljava/util/HexFormat;") => Self::With(0),
        (HEX, "withPrefix", "(Ljava/lang/String;)Ljava/util/HexFormat;") => Self::With(1),
        (HEX, "withSuffix", "(Ljava/lang/String;)Ljava/util/HexFormat;") => Self::With(2),
        (HEX, "withUpperCase", "()Ljava/util/HexFormat;") => Self::Case(true),
        (HEX, "withLowerCase", "()Ljava/util/HexFormat;") => Self::Case(false),
        (HEX, "delimiter", "()Ljava/lang/String;") => Self::Get(0),
        (HEX, "prefix", "()Ljava/lang/String;") => Self::Get(1),
        (HEX, "suffix", "()Ljava/lang/String;") => Self::Get(2),
        (HEX, "isUpperCase", "()Z") => Self::Get(3),
        (HEX, "formatHex", "([B)Ljava/lang/String;") => Self::Format(false),
        (HEX, "formatHex", "([BII)Ljava/lang/String;") => Self::Format(true),
        (HEX, "toHexDigits", "(B)Ljava/lang/String;") => Self::FixedDigits(2),
        (HEX, "toHexDigits", "(S)Ljava/lang/String;" | "(C)Ljava/lang/String;") => Self::FixedDigits(4),
        (HEX, "toHexDigits", "(I)Ljava/lang/String;") => Self::FixedDigits(8),
        (HEX, "toHexDigits", "(J)Ljava/lang/String;") => Self::FixedDigits(16),
        (HEX, "toHexDigits", "(JI)Ljava/lang/String;") => Self::SizedDigits,
        (HEX, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (HEX, "hashCode", "()I") => Self::Hash,
        (HEX, "toString", "()Ljava/lang/String;") => Self::ToString,
        (HEX, "toHighHexDigit", "(I)C") => Self::Nibble(true),
        (HEX, "toLowHexDigit", "(I)C") => Self::Nibble(false),
        (HEX, "isHexDigit", "(I)Z") => Self::IsDigit,
        (HEX, "fromHexDigit", "(I)I") => Self::FromDigit,
        (HEX, "fromHexDigits", "(Ljava/lang/CharSequence;)I") => Self::FromDigits { wide: false, slice: false },
        (HEX, "fromHexDigits", FROM_INT) => Self::FromDigits { wide: false, slice: true },
        (HEX, "fromHexDigitsToLong", "(Ljava/lang/CharSequence;)J") => Self::FromDigits { wide: true, slice: false },
        (HEX, "fromHexDigitsToLong", FROM_LONG) => Self::FromDigits { wide: true, slice: true },
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Factory(_) | Self::IsDigit | Self::FromDigit | Self::FromDigits { .. } => STATIC,
            _ => 0,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Parse(source) => parse::emit(source, class, linker, code),
            Self::Append(source) => append::emit(source, class, linker, code),
            Self::Factory(delimited) => {
                let empty = W::Call(word("", linker));
                if delimited {
                    nonnull(0, linker, code);
                    code.push(W::LocalGet(0));
                } else {
                    code.push(empty.clone());
                }
                code.extend([
                    empty.clone(),
                    empty,
                    W::I32Const(0),
                    W::StructNew(linker.builtin_instance(HEX)),
                ]);
                Ok(Vec::new())
            }
            Self::Case(_) | Self::With(_) => {
                if matches!(self, Self::With(_)) {
                    nonnull(1, linker, code);
                }
                for index in 0..4 {
                    match self {
                        Self::With(changed) if index == changed => code.push(W::LocalGet(1)),
                        Self::Case(upper) if index == 3 => code.push(W::I32Const(upper.into())),
                        _ => field(class, index, 0, code),
                    }
                }
                code.push(W::StructNew(linker.builtin_instance(HEX)));
                Ok(Vec::new())
            }
            Self::Get(index) => {
                field(class, index, 0, code);
                Ok(Vec::new())
            }
            Self::Nibble(high) => {
                alphabet(class, linker, code)?;
                code.push(W::LocalGet(1));
                nibble(high, linker.classes.load("[C")?, code);
                Ok(Vec::new())
            }
            Self::FixedDigits(width) => {
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                if width != 16 {
                    code.push(W::I64ExtendI32U);
                }
                code.extend([
                    W::I32Const(width),
                    W::Call(virtual_call(
                        HEX,
                        "toHexDigits",
                        "(JI)Ljava/lang/String;",
                        linker,
                    )?),
                ]);
                Ok(Vec::new())
            }
            Self::SizedDigits => encode_digits(class, linker, code),
            Self::Equals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                field(class, 3, 0, code);
                field(class, 3, 1, code);
                code.push(W::I32Eq);
                for index in 0..3 {
                    field(class, index, 0, code);
                    field(class, index, 1, code);
                    code.extend([W::Call(linker.string_equals()), W::I32And]);
                }
                Ok(Vec::new())
            }
            Self::Hash => {
                let hash = virtual_call(Builtin::String, "hashCode", "()I", linker)?;
                code.push(W::I32Const(1));
                for index in 0..3 {
                    code.extend([W::I32Const(31), W::I32Mul]);
                    field(class, index, 0, code);
                    code.extend([W::Call(hash), W::I32Add]);
                }
                code.extend([
                    W::I32Const(31),
                    W::I32Mul,
                    W::I32Const(1231),
                    W::I32Const(1237),
                ]);
                field(class, 3, 0, code);
                code.extend([W::Select, W::I32Add]);
                Ok(Vec::new())
            }
            Self::ToString => {
                field(class, 3, 0, code);
                code.extend([
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(word("uppercase: true", linker)),
                    W::Else,
                    W::Call(word("uppercase: false", linker)),
                    W::End,
                ]);
                for (index, separator) in [
                    (0, ", delimiter: \""),
                    (1, "\", prefix: \""),
                    (2, "\", suffix: \""),
                ] {
                    code.push(W::Call(word(separator, linker)));
                    field(class, index, 0, code);
                }
                code.extend([
                    W::Call(word("\"", linker)),
                    W::Call(linker.concatenate_strings(8)),
                ]);
                Ok(Vec::new())
            }
            Self::Format(slice) => format_bytes(class, slice, linker, code),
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

fn alphabet<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    field(class, 3, 0, code);
    code.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word("0123456789ABCDEF", linker)),
        W::Else,
        W::Call(word("0123456789abcdef", linker)),
        W::End,
        W::RefCastNonNull(HeapType::Concrete(string)),
        W::StructGet {
            struct_type_index: string,
            field_index: 0,
        },
        W::RefCastNonNull(HeapType::Concrete(linker.classes.load("[C")?)),
    ]);
    Ok(())
}

fn nibble(high: bool, chars: u32, code: &mut Vec<W<'static>>) {
    if high {
        code.extend([W::I32Const(4), W::I32ShrU]);
    }
    code.extend([W::I32Const(15), W::I32And, W::ArrayGetU(chars)]);
}

// Digit conversions ignore the byte-array prefix, delimiter and suffix.
// Consume nibbles from the low end to preserve two's complement truncation.
fn encode_digits<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const VALUE: u32 = 1;
    const COUNT: u32 = 2;
    const DIGITS: u32 = 3;
    const OUT: u32 = 4;
    let chars = linker.classes.load("[C")?;
    let cast = || W::RefCastNonNull(HeapType::Concrete(chars));
    let number = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalGet(COUNT),
        W::I32Const(16),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::Call(word("number of digits: ", linker)),
        W::LocalGet(COUNT),
        W::Call(number),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(OUT),
    ]);
    throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(OUT),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(COUNT),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word("", linker)),
        W::Return,
        W::End,
    ]);
    alphabet(class, linker, code)?;
    code.extend([
        W::LocalSet(DIGITS),
        W::LocalGet(COUNT),
        W::ArrayNewDefault(chars),
        W::LocalSet(OUT),
        W::Loop(BlockType::Empty),
        W::LocalGet(OUT),
        cast(),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(COUNT),
        W::LocalGet(DIGITS),
        cast(),
        W::LocalGet(VALUE),
        W::I32WrapI64,
    ]);
    nibble(false, chars, code);
    code.extend([
        W::ArraySet(chars),
        W::LocalGet(VALUE),
        W::I64Const(4),
        W::I64ShrU,
        W::LocalSet(VALUE),
        W::LocalGet(COUNT),
        W::BrIf(0),
        W::End,
        W::LocalGet(OUT),
        cast(),
        W::StructNew(linker.runtime_string()),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn format_bytes<R: Read + Seek>(
    class: u32,
    slice: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FROM: u32 = 2;
    const END: u32 = 3;
    const DELIMITER: u32 = 4;
    const PREFIX: u32 = 5;
    const SUFFIX: u32 = 6;
    const DIGITS: u32 = 7;
    const OUT: u32 = 8;
    const POS: u32 = 9;
    const SIZE: u32 = 10;
    let bytes = linker.classes.load("[B")?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let cast = || W::RefCastNonNull(HeapType::Concrete(chars));
    let mut locals = Vec::new();
    nonnull(1, linker, code);
    if slice {
        code.extend([W::LocalGet(FROM), W::LocalGet(END)]);
    } else {
        locals.extend([ValType::I32; 2]);
    }
    code.extend([
        W::LocalGet(1),
        W::RefCastNonNull(HeapType::Concrete(bytes)),
        W::ArrayLen,
    ]);
    if slice {
        let check = static_call(
            class,
            Builtin::Objects,
            "checkFromToIndex",
            "(III)I",
            linker,
        )?;
        code.extend([W::Call(check), W::Drop]);
    } else {
        code.push(W::LocalSet(END));
    }
    locals.extend([PAYLOAD; 5]);
    locals.extend([ValType::I32, ValType::I64]);
    code.extend([
        W::LocalGet(FROM),
        W::LocalGet(END),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Call(word("", linker)),
        W::Return,
        W::End,
    ]);
    alphabet(class, linker, code)?;
    code.extend([W::LocalSet(DIGITS), W::I64Const(2)]);
    // One output buffer, including separators between adjacent bytes only.
    for local in DELIMITER..=SUFFIX {
        field(class, local - DELIMITER, 0, code);
        code.extend([
            W::RefCastNonNull(HeapType::Concrete(string)),
            W::StructGet {
                struct_type_index: string,
                field_index: 0,
            },
            W::LocalTee(local),
            cast(),
            W::ArrayLen,
            W::I64ExtendI32U,
            W::I64Add,
        ]);
    }
    code.extend([
        W::LocalGet(END),
        W::LocalGet(FROM),
        W::I32Sub,
        W::I64ExtendI32U,
        W::I64Mul,
        W::LocalGet(DELIMITER),
        cast(),
        W::ArrayLen,
        W::I64ExtendI32U,
        W::I64Sub,
        W::LocalTee(SIZE),
        W::I64Const(i32::MAX.into()),
        W::I64GtU,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::OutOfMemoryError),
    ));
    code.extend([
        W::End,
        W::LocalGet(SIZE),
        W::I32WrapI64,
        W::ArrayNewDefault(chars),
        W::LocalSet(OUT),
        W::Loop(BlockType::Empty),
    ]);
    let copy = |source, code: &mut Vec<W<'static>>| {
        code.extend([
            W::LocalGet(OUT),
            cast(),
            W::LocalGet(POS),
            W::LocalGet(source),
            cast(),
            W::I32Const(0),
            W::LocalGet(source),
            cast(),
            W::ArrayLen,
            W::ArrayCopy {
                array_type_index_dst: chars,
                array_type_index_src: chars,
            },
            W::LocalGet(POS),
            W::LocalGet(source),
            cast(),
            W::ArrayLen,
            W::I32Add,
            W::LocalSet(POS),
        ]);
    };
    code.extend([W::LocalGet(POS), W::If(BlockType::Empty)]);
    copy(DELIMITER, code);
    code.push(W::End);
    copy(PREFIX, code);
    for high in [true, false] {
        code.extend([
            W::LocalGet(OUT),
            cast(),
            W::LocalGet(POS),
            W::LocalGet(DIGITS),
            cast(),
            W::LocalGet(1),
            W::RefCastNonNull(HeapType::Concrete(bytes)),
            W::LocalGet(FROM),
            W::ArrayGetU(bytes),
        ]);
        nibble(high, chars, code);
        code.extend([
            W::ArraySet(chars),
            W::LocalGet(POS),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(POS),
        ]);
    }
    copy(SUFFIX, code);
    code.extend([
        W::LocalGet(FROM),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(FROM),
        W::LocalGet(END),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::LocalGet(OUT),
        cast(),
        W::StructNew(string),
    ]);
    Ok(locals)
}

fn required<R: Read + Seek>(
    index: u32,
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(index), W::RefIsNull, W::If(BlockType::Empty)]);
    throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(word(name, linker)),
        code,
    );
    code.push(W::End);
}
