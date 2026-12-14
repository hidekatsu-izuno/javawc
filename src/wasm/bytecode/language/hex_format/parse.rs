use super::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Source {
    Whole,
    Range,
    Chars,
}

const INPUT: u32 = 1;
const START: u32 = 2;
const END: u32 = 3;
const SEP: u32 = 4;
const OUT: u32 = 5;
const LITERAL: u32 = 6;
const MESSAGE: u32 = 7;
const SIZE: u32 = 8;
const POS: u32 = 9;
const COUNT: u32 = 10;
const INDEX: u32 = 11;
const OFFSET: u32 = 12;
const LENGTH: u32 = 13;
const SUB: &str = "(II)Ljava/lang/CharSequence;";

pub(super) fn emit<R: Read + Seek>(
    source: Source,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let length = virtual_call(SEQUENCE, "length", "()I", linker)?;
    if matches!(source, Source::Whole) {
        nonnull(INPUT, linker, code);
        code.extend([
            W::LocalGet(0),
            W::LocalGet(INPUT),
            W::I32Const(0),
            W::LocalGet(INPUT),
            W::Call(length),
            W::Call(virtual_call(
                HEX,
                "parseHex",
                "(Ljava/lang/CharSequence;II)[B",
                linker,
            )?),
        ]);
        return Ok(vec![]);
    }
    let chars = matches!(source, Source::Chars);
    required(INPUT, if chars { "chars" } else { "string" }, linker, code);
    code.extend([W::LocalGet(START), W::LocalGet(END), W::LocalGet(INPUT)]);
    if chars {
        code.extend([
            W::RefCastNonNull(HeapType::Concrete(linker.classes.load("[C")?)),
            W::ArrayLen,
        ]);
    } else {
        code.push(W::Call(length));
    }
    code.extend([
        W::Call(static_call(
            class,
            Builtin::Objects,
            "checkFromToIndex",
            "(III)I",
            linker,
        )?),
        W::Drop,
    ]);
    if chars {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(INPUT),
            W::LocalGet(START),
            W::LocalGet(END),
            W::LocalGet(START),
            W::I32Sub,
            W::Call(static_call(
                class,
                Builtin::String,
                "valueOf",
                "([CII)Ljava/lang/String;",
                linker,
            )?),
            W::Call(virtual_call(
                HEX,
                "parseHex",
                "(Ljava/lang/CharSequence;)[B",
                linker,
            )?),
        ]);
        return Ok(vec![]);
    }
    let bytes = linker.classes.load("[B")?;
    let slen = virtual_call(Builtin::String, "length", "()I", linker)?;
    let at = virtual_call(SEQUENCE, "charAt", "(I)C", linker)?;
    let sub = virtual_call(SEQUENCE, "subSequence", SUB, linker)?;
    let digit = static_call(class, HEX, "fromHexDigit", "(I)I", linker)?;
    let number = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalGet(START),
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(END),
        W::LocalGet(INPUT),
        W::Call(length),
        W::I32Ne,
        W::End,
        W::If(BlockType::Empty),
        W::LocalGet(INPUT),
        W::LocalGet(START),
        W::LocalGet(END),
        W::Call(sub),
        W::LocalSet(INPUT),
        W::End,
        W::LocalGet(INPUT),
        W::Call(length),
        W::LocalTee(SIZE),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::ArrayNewDefault(bytes),
        W::Return,
        W::End,
    ]);
    // The text between pairs of digits is one literal for matching and diagnostics.
    for i in [2, 0, 1] {
        field(class, i, 0, code);
    }
    code.extend([
        W::Call(linker.concatenate_strings(3)),
        W::LocalTee(SEP),
        W::Call(slen),
        W::LocalSet(LENGTH),
    ]);
    field(class, 1, 0, code);
    code.extend([W::Call(slen), W::LocalSet(START)]);
    field(class, 2, 0, code);
    code.extend([W::Call(slen), W::LocalSet(END)]);
    // Compute the number of pairs using unsigned arithmetic, including one
    // extra delimiter so that the last pair has the same width as its peers.
    code.push(W::LocalGet(SIZE));
    field(class, 0, 0, code);
    code.extend([W::Call(slen),W::I32Add,W::LocalSet(COUNT),
        W::LocalGet(LENGTH),W::I32Const(2),W::I32Add,W::LocalSet(LENGTH),
        W::LocalGet(COUNT),W::LocalGet(LENGTH),W::I32RemU,W::If(BlockType::Empty),
        W::LocalGet(LENGTH),W::I32Const(2),W::I32Eq,W::If(BlockType::Result(PAYLOAD)),
        W::Call(word("string length not even: ",linker)),W::LocalGet(SIZE),W::Call(number),W::Call(linker.concatenate_strings(2)),
        W::Else,W::Call(word("extra or missing delimiters or values consisting of prefix, two hexadecimal digits, and suffix",linker)),W::End,W::LocalSet(MESSAGE)]);
    throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(MESSAGE),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(COUNT),
        W::LocalGet(LENGTH),
        W::I32DivU,
        W::LocalSet(COUNT),
    ]);
    field(class, 1, 0, code);
    check_literal(class, linker, code)?;
    code.extend([
        W::LocalGet(SIZE),
        W::LocalGet(END),
        W::I32Sub,
        W::LocalSet(POS),
    ]);
    field(class, 2, 0, code);
    check_literal(class, linker, code)?;
    code.extend([
        W::LocalGet(START),
        W::LocalSet(POS),
        W::LocalGet(COUNT),
        W::ArrayNewDefault(bytes),
        W::LocalSet(OUT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(OUT),
        W::RefCastNonNull(HeapType::Concrete(bytes)),
        W::LocalGet(INDEX),
        W::LocalGet(INPUT),
        W::LocalGet(POS),
        W::Call(at),
        W::Call(digit),
        W::I32Const(4),
        W::I32Shl,
        W::LocalGet(INPUT),
        W::LocalGet(POS),
        W::I32Const(1),
        W::I32Add,
        W::Call(at),
        W::Call(digit),
        W::I32Or,
        W::ArraySet(bytes),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(INDEX),
        W::LocalGet(COUNT),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(POS),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(POS),
        W::LocalGet(SEP),
    ]);
    check_literal(class, linker, code)?;
    code.extend([
        W::LocalGet(POS),
        W::LocalGet(LENGTH),
        W::I32Add,
        W::LocalSet(POS),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(OUT),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn check_literal<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let at = virtual_call(SEQUENCE, "charAt", "(I)C", linker)?;
    let number = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let replace = virtual_call(
        Builtin::String,
        "replace",
        "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalTee(LITERAL),
        W::Call(virtual_call(Builtin::String, "length", "()I", linker)?),
        W::LocalSet(LENGTH),
        W::I32Const(0),
        W::LocalSet(OFFSET),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(OFFSET),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(INPUT),
        W::LocalGet(POS),
        W::LocalGet(OFFSET),
        W::I32Add,
        W::Call(at),
        W::LocalGet(LITERAL),
        W::LocalGet(OFFSET),
        W::Call(virtual_call(Builtin::String, "charAt", "(I)C", linker)?),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::Call(word("found: \"", linker)),
        W::LocalGet(INPUT),
        W::LocalGet(POS),
        W::LocalGet(POS),
        W::LocalGet(LENGTH),
        W::I32Add,
        W::Call(virtual_call(SEQUENCE, "subSequence", SUB, linker)?),
        W::Call(virtual_call(
            Builtin::Object,
            "toString",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::Call(word("\", expected: \"", linker)),
        W::LocalGet(LITERAL),
        W::Call(word("\", index: ", linker)),
        W::LocalGet(POS),
        W::Call(number),
        W::Call(word(" ch: ", linker)),
        W::LocalGet(INPUT),
        W::LocalGet(POS),
        W::LocalGet(OFFSET),
        W::I32Add,
        W::Call(at),
        W::Call(number),
        W::Call(linker.concatenate_strings(8)),
        W::Call(word("\n", linker)),
        W::Call(word("\\n", linker)),
        W::Call(replace),
        W::Call(word("\r", linker)),
        W::Call(word("\\r", linker)),
        W::Call(replace),
        W::LocalSet(MESSAGE),
    ]);
    throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(MESSAGE),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(OFFSET),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(OFFSET),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}
