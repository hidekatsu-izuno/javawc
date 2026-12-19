//! XML Schema whitespace adapters and binary lexical conversions.
use super::{Class, Class::*, Op};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        base64,
        concat::word,
        documents::{nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        instant::static_call,
        link::{Linker, NULL_REF},
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

const BRIDGE: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const TEXT: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const PARSE: &str = "(Ljava/lang/String;)[B";
const PRINT: &str = "([B)Ljava/lang/String;";
const I: ValType = ValType::I32;
runtime_methods! {
    [pub(super) fn] class, name, descriptor => Op;
    (XmlAdapter | CollapsedStringAdapter | NormalizedStringAdapter | HexBinaryAdapter, "<init>", "()V") => Op::Noop,
    (XmlAdapter, "marshal" | "unmarshal", BRIDGE) => Op::Abstract,
    (CollapsedStringAdapter | NormalizedStringAdapter, "marshal" | "unmarshal", BRIDGE | TEXT) => Op::Adapter,
    (CollapsedStringAdapter, "isWhiteSpace", "(C)Z") => Op::Adapter,
    (NormalizedStringAdapter, "isWhiteSpaceExceptSpace", "(C)Z") => Op::Adapter,
    (HexBinaryAdapter, "marshal", BRIDGE | PRINT) => Op::Adapter,
    (HexBinaryAdapter, "unmarshal", BRIDGE | PARSE) => Op::Adapter,
}

fn cast(ty: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(ty))
}
fn inc(slot: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(slot),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(slot),
    ]);
}
pub(super) fn whitespace(slot: u32, space: bool, c: &mut Vec<W<'static>>) {
    for v in [9, 10, 13, 32] {
        if v == 32 && !space {
            break;
        }
        c.extend([W::LocalGet(slot), W::I32Const(v), W::I32Eq]);
        if v != 9 {
            c.push(W::I32Or)
        }
    }
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Some(Builtin::Jaxb(owner)) = l.classes.builtin(class) else {
        unreachable!()
    };
    let name = method.name.as_str();
    let collapse = owner == CollapsedStringAdapter;
    if owner == DatatypeConverter {
        if name.ends_with("HexBinary") {
            if name == "printHexBinary" {
                super::converter::require(0, "data is null", l, c);
            } else {
                nonnull(0, l, c);
            }
            return hex(name == "printHexBinary", l, c);
        }
        let print = name == "printBase64Binary";
        c.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
        exceptions::throw_new_with_message(
            l.exception(Builtin::IllegalArgumentException),
            W::Call(word(
                if print {
                    "input is null"
                } else {
                    "base64 \"null\" text invalid."
                },
                l,
            )),
            c,
        );
        c.push(W::End);
        if !print {
            return decode(l, c);
        }
        c.extend([
            W::Call(static_call(
                class,
                Builtin::Base64(base64::Class::Base64),
                "getEncoder",
                "()Ljava/util/Base64$Encoder;",
                l,
            )?),
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Base64(base64::Class::Encoder),
                "encodeToString",
                PRINT,
                l,
            )?),
        ]);
        return Ok(vec![]);
    }
    if name.starts_with("isWhiteSpace") {
        whitespace(0, collapse, c);
        return Ok(vec![]);
    }
    let marshal = name == "marshal";
    if method.descriptor == BRIDGE {
        let desc = match (owner, marshal) {
            (HexBinaryAdapter, true) => PRINT,
            (HexBinaryAdapter, false) => PARSE,
            _ => TEXT,
        };
        let target = if desc == PRINT {
            l.classes.load("[B")?
        } else {
            l.runtime_string()
        };
        c.extend([W::LocalGet(0), W::LocalGet(1)]);
        l.checked_cast(target, 1, c);
        c.push(W::Call(virtual_call(Builtin::Jaxb(owner), name, desc, l)?));
        return Ok(vec![]);
    }
    c.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    if owner == HexBinaryAdapter {
        c.push(W::LocalGet(1));
        if !marshal {
            c.push(W::Call(virtual_call(
                Builtin::String,
                "trim",
                "()Ljava/lang/String;",
                l,
            )?));
        }
        c.push(W::Call(static_call(
            class,
            Builtin::Jaxb(DatatypeConverter),
            if marshal {
                "printHexBinary"
            } else {
                "parseHexBinary"
            },
            &method.descriptor,
            l,
        )?));
        return Ok(vec![]);
    }
    if marshal {
        c.push(W::LocalGet(1));
        return Ok(vec![]);
    }
    normalize(class, collapse, l, c)
}

// Preserve the original String when it contains no replaceable whitespace.
// A pending space is emitted only before the next non-whitespace character.
fn normalize<R: Read + Seek>(
    class: u32,
    collapse: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = l.classes.load("[C")?;
    const OUT: u32 = 2;
    const AT: u32 = 3;
    const END: u32 = 4;
    const CH: u32 = 5;
    const PENDING: u32 = 6;
    const CHANGED: u32 = 7;
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::String, "toCharArray", "()[C", l)?),
        W::LocalSet(OUT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(AT),
        W::LocalGet(OUT),
        cast(chars),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(OUT),
        cast(chars),
        W::LocalGet(AT),
        W::ArrayGetU(chars),
        W::LocalSet(CH),
    ]);
    inc(AT, c);
    whitespace(CH, collapse, c);
    c.extend([
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::LocalSet(CHANGED),
    ]);
    if collapse {
        c.extend([
            W::LocalGet(END),
            W::LocalSet(PENDING),
            W::Br(1),
            W::End,
            W::LocalGet(PENDING),
            W::If(BlockType::Empty),
            W::LocalGet(OUT),
            cast(chars),
            W::LocalGet(END),
            W::I32Const(32),
            W::ArraySet(chars),
        ]);
        inc(END, c);
        c.extend([W::I32Const(0), W::LocalSet(PENDING), W::End]);
    } else {
        c.extend([W::I32Const(32), W::LocalSet(CH), W::End]);
    }
    c.extend([
        W::LocalGet(OUT),
        cast(chars),
        W::LocalGet(END),
        W::LocalGet(CH),
        W::ArraySet(chars),
    ]);
    inc(END, c);
    c.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(CHANGED),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
        W::LocalGet(OUT),
        W::I32Const(0),
        W::LocalGet(END),
        W::Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            "([CII)Ljava/lang/String;",
            l,
        )?),
    ]);
    Ok(vec![PAYLOAD, I, I, I, I, I])
}

fn hex<R: Read + Seek>(
    print: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = l.classes.load("[B")?;
    let chars = l.classes.load("[C")?;
    let (src, dst) = if print {
        (bytes, chars)
    } else {
        (chars, bytes)
    };
    const IN: u32 = 1;
    const OUT: u32 = 2;
    const LEN: u32 = 3;
    const AT: u32 = 4;
    const CH: u32 = 5;
    const DIGIT: u32 = 6;
    c.push(W::LocalGet(0));
    if !print {
        c.push(W::Call(virtual_call(
            Builtin::String,
            "toCharArray",
            "()[C",
            l,
        )?));
    }
    c.extend([W::LocalTee(IN), cast(src), W::ArrayLen]);
    if print {
        c.extend([W::I32Const(1), W::I32Shl]);
    }
    c.push(W::LocalSet(LEN));
    if !print {
        c.extend([
            W::LocalGet(LEN),
            W::I32Const(1),
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        bad_hex("hexBinary needs to be even-length: ", l, c);
        c.push(W::End);
    }
    c.push(W::LocalGet(LEN));
    if !print {
        c.extend([W::I32Const(1), W::I32ShrU]);
    }
    c.extend([
        W::ArrayNewDefault(dst),
        W::LocalSet(OUT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(AT),
        W::LocalGet(LEN),
        W::I32GeU,
        W::BrIf(1),
    ]);
    if print {
        c.extend([
            W::LocalGet(IN),
            cast(bytes),
            W::LocalGet(AT),
            W::I32Const(1),
            W::I32ShrU,
            W::ArrayGetU(bytes),
            W::LocalSet(CH),
        ]);
        for shift in [4, 0] {
            c.extend([
                W::LocalGet(OUT),
                cast(chars),
                W::LocalGet(AT),
                W::LocalGet(CH),
                W::I32Const(shift),
                W::I32ShrU,
                W::I32Const(15),
                W::I32And,
                W::LocalTee(DIGIT),
                W::I32Const(48),
                W::I32Const(55),
                W::LocalGet(DIGIT),
                W::I32Const(10),
                W::I32LtU,
                W::Select,
                W::I32Add,
                W::ArraySet(chars),
            ]);
            inc(AT, c);
        }
    } else {
        c.extend([
            W::LocalGet(OUT),
            cast(bytes),
            W::LocalGet(AT),
            W::I32Const(1),
            W::I32ShrU,
        ]);
        for shift in [4, 0] {
            c.extend([
                W::LocalGet(IN),
                cast(chars),
                W::LocalGet(AT),
                W::ArrayGetU(chars),
                W::LocalSet(CH),
                W::Block(BlockType::Result(I)),
            ]);
            for (first, base, count) in [(48, 0, 10), (65, 10, 6), (97, 10, 6)] {
                c.extend([
                    W::LocalGet(CH),
                    W::I32Const(first),
                    W::I32Sub,
                    W::LocalTee(DIGIT),
                    W::I32Const(count),
                    W::I32LtU,
                    W::If(BlockType::Empty),
                    W::LocalGet(DIGIT),
                    W::I32Const(base),
                    W::I32Add,
                    W::Br(1),
                    W::End,
                ]);
            }
            bad_hex("contains illegal character for hexBinary: ", l, c);
            c.extend([W::End, W::I32Const(shift), W::I32Shl]);
            inc(AT, c);
        }
        c.extend([W::I32Or, W::ArraySet(bytes)]);
    }
    c.extend([W::Br(0), W::End, W::End, W::LocalGet(OUT)]);
    if print {
        c.extend([cast(chars), W::StructNew(l.runtime_string())]);
    }
    Ok(vec![PAYLOAD, PAYLOAD, I, I, I, I])
}

fn bad_hex<R: Read + Seek>(prefix: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    exceptions::throw_new_with_detail(
        l.exception(Builtin::IllegalArgumentException),
        [
            W::Call(word(prefix, l)),
            W::LocalGet(0),
            W::Call(l.concatenate_strings(2)),
        ],
        c,
    );
}

// JAXB accepts non-alphabet ASCII separators and ignores incomplete
// quartets. A MIME decoder has different rules for padding and tails.
fn decode<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<Vec<ValType>> {
    const OUT: u32 = 1;
    const TABLE: u32 = 2;
    const LEN: u32 = 3;
    const AT: u32 = 4;
    const END: u32 = 5;
    const QUAD: u32 = 6;
    const FILL: u32 = 7;
    const DIGIT: u32 = 8;
    const SIZE: u32 = 9;
    let bytes = l.classes.load("[B")?;
    let char_at = virtual_call(Builtin::String, "charAt", "(I)C", l)?;
    let mut table = vec![0xffff; 128];
    for (index, b) in b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
        .iter()
        .enumerate()
    {
        table[*b as usize] = index as u16;
    }
    table[b'=' as usize] = 127;
    let text = String::from_utf16(&table).unwrap();
    c.extend([
        W::Call(word(&text, l)),
        W::LocalSet(TABLE),
        W::LocalGet(0),
        W::Call(virtual_call(Builtin::String, "length", "()I", l)?),
        W::LocalTee(LEN),
        W::I32Const(2),
        W::I32ShrU,
        W::I32Const(3),
        W::I32Mul,
        W::LocalSet(SIZE),
    ]);
    // The API estimates the output size using up to two trailing '='.
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(FILL),
        W::LocalGet(LEN),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(LEN),
        W::LocalGet(FILL),
        W::I32Sub,
        W::I32Const(1),
        W::I32Sub,
        W::Call(char_at),
        W::I32Const(61),
        W::I32Ne,
        W::BrIf(1),
    ]);
    inc(FILL, c);
    c.extend([
        W::LocalGet(FILL),
        W::I32Const(3),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::End,
        W::LocalGet(FILL),
        W::I32Const(3),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(SIZE),
        W::LocalGet(FILL),
        W::I32Sub,
        W::LocalSet(SIZE),
        W::End,
        W::LocalGet(SIZE),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::NegativeArraySizeException),
    ));
    c.extend([
        W::End,
        W::LocalGet(SIZE),
        W::ArrayNewDefault(bytes),
        W::LocalSet(OUT),
        W::I32Const(0),
        W::LocalSet(FILL),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(AT),
        W::LocalGet(LEN),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(AT),
        W::Call(char_at),
        W::LocalTee(DIGIT),
        W::I32Const(128),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::ArrayIndexOutOfBoundsException),
    ));
    c.push(W::End);
    inc(AT, c);
    c.extend([
        W::LocalGet(TABLE),
        W::LocalGet(DIGIT),
        W::Call(char_at),
        W::LocalTee(DIGIT),
        W::I32Const(65535),
        W::I32Eq,
        W::BrIf(0),
        W::LocalGet(QUAD),
        W::I32Const(8),
        W::I32Shl,
        W::LocalGet(DIGIT),
        W::I32Or,
        W::LocalSet(QUAD),
    ]);
    inc(FILL, c);
    c.extend([
        W::LocalGet(FILL),
        W::I32Const(4),
        W::I32Ne,
        W::BrIf(0),
        W::I32Const(0),
        W::LocalSet(FILL),
    ]);
    for (offset, shift) in [(16, 2), (8, 4), (0, 6)] {
        c.extend([
            W::LocalGet(QUAD),
            W::I32Const(offset),
            W::I32ShrU,
            W::I32Const(255),
            W::I32And,
            W::LocalSet(DIGIT),
        ]);
        if offset != 16 {
            c.extend([
                W::LocalGet(DIGIT),
                W::I32Const(127),
                W::I32Ne,
                W::If(BlockType::Empty),
            ]);
        }
        c.extend([
            W::LocalGet(END),
            W::LocalGet(SIZE),
            W::I32GeU,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            l.exception(Builtin::IllegalArgumentException),
            W::Call(word("base64 text invalid.", l)),
            c,
        );
        c.extend([
            W::End,
            W::LocalGet(OUT),
            cast(bytes),
            W::LocalGet(END),
            W::LocalGet(QUAD),
            W::I32Const(offset + 8),
            W::I32ShrU,
            W::I32Const(shift),
            W::I32Shl,
            W::LocalGet(DIGIT),
            W::I32Const(6 - shift),
            W::I32ShrU,
            W::I32Or,
            W::ArraySet(bytes),
        ]);
        inc(END, c);
        if offset != 16 {
            c.push(W::End);
        }
    }
    c.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(SIZE),
        W::LocalGet(END),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(OUT),
        W::Return,
        W::End,
        W::LocalGet(END),
        W::ArrayNewDefault(bytes),
        W::LocalTee(TABLE),
        cast(bytes),
        W::I32Const(0),
        W::LocalGet(OUT),
        cast(bytes),
        W::I32Const(0),
        W::LocalGet(END),
        W::ArrayCopy {
            array_type_index_dst: bytes,
            array_type_index_src: bytes,
        },
        W::LocalGet(TABLE),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, I, I, I, I, I, I, I])
}
