//! Radix parsing of Java CharSequence slices through their virtual methods.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use super::Primitive;
use crate::wasm::bytecode::{
    concat::{object_string, word},
    documents::{nonnull, throw, virtual_call},
    exceptions::{Builtin, PAYLOAD, throw_new_with_message},
    instant::static_call,
    language,
    link::Linker,
};

pub(super) const INT: &str = "(Ljava/lang/CharSequence;III)I";
pub(super) const LONG: &str = "(Ljava/lang/CharSequence;III)J";

const INDEX: u32 = 4;
const FIRST: u32 = 5;
const NEGATIVE: u32 = 6;
const LIMIT: u32 = 7;
const MULTIPLY_LIMIT: u32 = 8;
const VALUE: u32 = 9;
const DIGIT: u32 = 10;
const DETAIL: u32 = 11;

pub(super) fn emit<R: Read + Seek>(
    wide: bool,
    unsigned: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use ValType::{I32, I64};
    let release = linker.classes.target_release();
    let sequence = Builtin::Language(language::Class::CharSequence);
    let length = virtual_call(sequence, "length", "()I", linker)?;
    let character = virtual_call(sequence, "charAt", "(I)C", linker)?;
    let digit = static_call(
        class,
        Builtin::Wrapper(Primitive::Char),
        "digit",
        "(CI)I",
        linker,
    )?;
    let number = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let invalid = linker.exception(Builtin::NumberFormatException);
    nonnull(0, linker, code);
    if release >= 21 {
        let check = static_call(
            class,
            Builtin::Objects,
            "checkFromToIndex",
            "(III)I",
            linker,
        )?;
        code.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(0),
            W::Call(length),
            W::Call(check),
            W::Drop,
        ]);
    } else {
        code.extend([
            W::LocalGet(1),
            W::I32Const(0),
            W::I32LtS,
            W::LocalGet(1),
            W::LocalGet(2),
            W::I32GtS,
            W::I32Or,
            W::If(BlockType::Result(I32)),
            W::I32Const(1),
            W::Else,
            W::LocalGet(2),
            W::LocalGet(0),
            W::Call(length),
            W::I32GtS,
            W::End,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IndexOutOfBoundsException, linker, code);
        code.push(W::End);
    }

    let locals = vec![I32, I32, I32, I64, I64, I64, I32, PAYLOAD];
    if unsigned && release < 25 {
        legacy_unsigned(wide, class, character, digit, linker, code)?;
        return Ok(locals);
    }

    for (boundary, comparison, suffix) in [
        (2, W::I32LtS, " less than Character.MIN_RADIX"),
        (36, W::I32GtS, " greater than Character.MAX_RADIX"),
    ] {
        code.extend([
            W::LocalGet(3),
            W::I32Const(boundary),
            comparison,
            W::If(BlockType::Empty),
            W::Call(word("radix ", linker)),
            W::LocalGet(3),
            W::Call(number),
            W::Call(word(suffix, linker)),
            W::Call(linker.concatenate_strings(3)),
            W::LocalSet(DETAIL),
        ]);
        throw_new_with_message(invalid, W::LocalGet(DETAIL), code);
        code.push(W::End);
    }

    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    if wide && release < 25 {
        throw_new_with_message(invalid, W::Call(word("", linker)), code);
    } else {
        // The String overload has the same release-specific empty input diagnostic.
        let owner = Builtin::Wrapper(if wide {
            Primitive::Long
        } else {
            Primitive::Int
        });
        let (method, descriptor) = if wide {
            ("parseLong", "(Ljava/lang/String;I)J")
        } else {
            ("parseInt", "(Ljava/lang/String;I)I")
        };
        code.extend([
            W::Call(word("", linker)),
            W::LocalGet(3),
            W::Call(static_call(class, owner, method, descriptor, linker)?),
            W::Return,
        ]);
    }
    code.push(W::End);

    let minimum = if wide { i64::MIN } else { i64::from(i32::MIN) };
    code.extend([
        W::LocalGet(1),
        W::LocalSet(INDEX),
        W::LocalGet(0),
        W::LocalGet(INDEX),
        W::Call(character),
        W::LocalTee(FIRST),
        W::I32Const(i32::from(b'-')),
        W::I32Eq,
        W::LocalTee(NEGATIVE),
        W::LocalGet(FIRST),
        W::I32Const(i32::from(b'+')),
        W::I32Eq,
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::End,
    ]);
    if unsigned {
        code.extend([W::LocalGet(NEGATIVE), W::If(BlockType::Empty)]);
        unsigned_error(
            wide,
            "Illegal leading minus sign on unsigned string ",
            ".",
            linker,
            code,
        )?;
        code.push(W::End);
    }
    code.extend([W::I64Const(if unsigned {
        if wide { -1 } else { i64::from(u32::MAX) }
    } else {
        minimum
    })]);
    if !unsigned {
        code.extend([W::I64Const(minimum + 1), W::LocalGet(NEGATIVE), W::Select]);
    }
    code.extend([
        W::LocalTee(LIMIT),
        W::LocalGet(3),
        W::I64ExtendI32S,
        if unsigned { W::I64DivU } else { W::I64DivS },
        W::LocalSet(MULTIPLY_LIMIT),
    ]);
    if unsigned {
        // Last allowable digit when the accumulated value equals MAX / radix.
        code.extend([
            W::LocalGet(LIMIT),
            W::LocalGet(3),
            W::I64ExtendI32U,
            W::I64RemU,
            W::LocalSet(LIMIT),
        ]);
    }
    code.extend([
        W::Block(BlockType::Empty), // Invalid character or insufficient width.
        W::LocalGet(INDEX),
        W::LocalGet(2),
        W::I32Eq,
        W::BrIf(0), // Sign without digits.
    ]);
    if release < 25 {
        code.extend([
            W::LocalGet(INDEX),
            W::LocalGet(1),
            W::I32Eq,
            W::LocalGet(FIRST),
            W::I32Const(i32::from(b'0')),
            W::I32LtU,
            W::I32And,
            W::BrIf(0),
        ]);
    }
    code.push(W::Loop(BlockType::Empty));
    if release >= 25 {
        code.extend([
            W::LocalGet(INDEX),
            W::LocalGet(1),
            W::I32Eq,
            W::If(BlockType::Result(I32)),
            W::LocalGet(FIRST),
            W::Else,
        ]);
    }
    code.extend([W::LocalGet(0), W::LocalGet(INDEX), W::Call(character)]);
    if release >= 25 {
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(3),
        W::Call(digit),
        W::LocalTee(DIGIT),
        W::I32Const(0),
        W::I32LtS,
    ]);
    if unsigned {
        code.extend([
            W::BrIf(1),
            W::LocalGet(VALUE),
            W::LocalGet(MULTIPLY_LIMIT),
            W::I64GtU,
            W::LocalGet(VALUE),
            W::LocalGet(MULTIPLY_LIMIT),
            W::I64Eq,
            W::LocalGet(DIGIT),
            W::I64ExtendI32U,
            W::LocalGet(LIMIT),
            W::I64GtU,
            W::I32And,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        overflow(wide, linker, code)?;
        code.extend([
            W::End,
            W::LocalGet(VALUE),
            W::LocalGet(3),
            W::I64ExtendI32U,
            W::I64Mul,
            W::LocalGet(DIGIT),
            W::I64ExtendI32U,
            W::I64Add,
        ]);
    } else {
        code.extend([
            W::LocalGet(VALUE),
            W::LocalGet(MULTIPLY_LIMIT),
            W::I64LtS,
            W::I32Or,
            W::BrIf(1),
            W::LocalGet(VALUE),
            W::LocalGet(3),
            W::I64ExtendI32S,
            W::I64Mul,
            W::LocalTee(VALUE),
            W::LocalGet(LIMIT),
            W::LocalGet(DIGIT),
            W::I64ExtendI32S,
            W::I64Add,
            W::I64LtS,
            W::BrIf(1),
            W::LocalGet(VALUE),
            W::LocalGet(DIGIT),
            W::I64ExtendI32S,
            W::I64Sub,
        ]);
    }
    code.extend([
        W::LocalSet(VALUE),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(INDEX),
        W::LocalGet(2),
        W::I32LtS,
        W::BrIf(0),
        W::End,
        W::LocalGet(VALUE),
    ]);
    if !unsigned {
        code.extend([
            W::I64Const(0),
            W::LocalGet(VALUE),
            W::I64Sub,
            W::LocalGet(NEGATIVE),
            W::Select,
        ]);
    }
    if !wide {
        code.push(W::I32WrapI64);
    }
    code.extend([W::Return, W::End]);

    let slice = virtual_call(
        sequence,
        "subSequence",
        "(II)Ljava/lang/CharSequence;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(slice),
        W::LocalSet(DETAIL),
        W::Call(word("Error at index ", linker)),
        W::LocalGet(INDEX),
        W::LocalGet(1),
        W::I32Sub,
        W::Call(number),
        W::Call(word(" in: \"", linker)),
    ]);
    object_string(DETAIL, linker, code)?;
    code.extend([
        W::Call(word("\"", linker)),
        W::Call(linker.concatenate_strings(5)),
        W::LocalSet(DETAIL),
    ]);
    throw_new_with_message(invalid, W::LocalGet(DETAIL), code);
    Ok(locals)
}

fn unsigned_error<R: Read + Seek>(
    wide: bool,
    prefix: &str,
    suffix: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Call(word(prefix, linker)));
    if wide && linker.classes.target_release() < 25 {
        let slice = virtual_call(
            Builtin::Language(language::Class::CharSequence),
            "subSequence",
            "(II)Ljava/lang/CharSequence;",
            linker,
        )?;
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(slice),
            W::LocalSet(DETAIL),
        ]);
        object_string(DETAIL, linker, code)?;
    } else {
        object_string(0, linker, code)?;
    }
    if !suffix.is_empty() {
        code.push(W::Call(word(suffix, linker)));
    }
    code.extend([
        W::Call(linker.concatenate_strings(if suffix.is_empty() { 2 } else { 3 })),
        W::LocalSet(DETAIL),
    ]);
    throw_new_with_message(
        linker.exception(Builtin::NumberFormatException),
        W::LocalGet(DETAIL),
        code,
    );
    Ok(())
}

fn overflow<R: Read + Seek>(
    wide: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    unsigned_error(
        wide,
        "String value ",
        if wide {
            " exceeds range of unsigned long."
        } else {
            " exceeds range of unsigned int."
        },
        linker,
        code,
    )
}

// Before Java 25 the unsigned overloads delegated to signed parsers.
// This affects both the observed charAt calls and the reported error index.
fn legacy_unsigned<R: Read + Seek>(
    wide: bool,
    class: u32,
    character: u32,
    digit: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let invalid = linker.exception(Builtin::NumberFormatException);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        W::I32Sub,
        W::LocalTee(INDEX),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    if wide {
        let parse = static_call(
            class,
            Builtin::Wrapper(Primitive::Long),
            "parseUnsignedLong",
            "(Ljava/lang/String;I)J",
            linker,
        )?;
        code.extend([
            W::Call(word("", linker)),
            W::LocalGet(3),
            W::Call(parse),
            W::Return,
        ]);
    } else {
        throw_new_with_message(invalid, W::Call(word("", linker)), code);
    }
    code.extend([
        W::End,
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(character),
        W::I32Const(i32::from(b'-')),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    unsigned_error(
        wide,
        "Illegal leading minus sign on unsigned string ",
        ".",
        linker,
        code,
    )?;
    let long = static_call(
        class,
        Builtin::Wrapper(Primitive::Long),
        "parseLong",
        LONG,
        linker,
    )?;
    let short = if wide {
        long
    } else {
        static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "parseInt",
            INT,
            linker,
        )?
    };
    code.extend([
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(if wide { 12 } else { 5 }),
        W::I32LeS,
        W::LocalGet(3),
        W::I32Const(10),
        W::I32Eq,
        W::LocalGet(INDEX),
        W::I32Const(if wide { 18 } else { 9 }),
        W::I32LeS,
        W::I32And,
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(short),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
    ]);
    if wide {
        code.extend([W::I32Const(1), W::I32Sub, W::LocalTee(INDEX)]);
    }
    code.extend([W::LocalGet(3), W::Call(long), W::LocalSet(VALUE)]);
    if wide {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(INDEX),
            W::Call(character),
            W::LocalGet(3),
            W::Call(digit),
            W::LocalTee(DIGIT),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        unsigned_error(true, "Bad digit at end of ", "", linker, code)?;
        code.extend([
            W::End,
            W::LocalGet(VALUE),
            W::I64Const(-1),
            W::LocalGet(DIGIT),
            W::I64ExtendI32U,
            W::I64Sub,
            W::LocalGet(3),
            W::I64ExtendI32U,
            W::I64DivU,
            W::I64GtU,
        ]);
    } else {
        code.extend([
            W::LocalGet(VALUE),
            W::I64Const(i64::from(u32::MAX)),
            W::I64GtU,
        ]);
    }
    code.push(W::If(BlockType::Empty));
    overflow(wide, linker, code)?;
    code.extend([W::End, W::LocalGet(VALUE)]);
    if wide {
        code.extend([
            W::LocalGet(3),
            W::I64ExtendI32U,
            W::I64Mul,
            W::LocalGet(DIGIT),
            W::I64ExtendI32U,
            W::I64Add,
        ]);
    } else {
        code.push(W::I32WrapI64);
    }
    Ok(())
}
