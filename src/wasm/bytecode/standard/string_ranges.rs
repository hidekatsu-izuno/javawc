use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{
    concat,
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
};

const BEGIN: u32 = 1;
const END: u32 = 2;
const DESTINATION: u32 = 3;
const OFFSET: u32 = 4;
const SOURCE: u32 = 5;
const SOURCE_LENGTH: u32 = 6;
const COUNT: u32 = 7;
const DESTINATION_LENGTH: u32 = 8;
const LEGACY_INDEX: u32 = 9;

pub(super) fn repeat<R: Read + Seek>(
    string: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<[ValType; 6]> {
    const SOURCE: u32 = 2;
    const LENGTH: u32 = 3;
    const RESULT: u32 = 4;
    const TOTAL: u32 = 5;
    const COPIED: u32 = 6;
    const NEXT: u32 = 7;
    let array = HeapType::Concrete(chars);
    let integer = linker.call(
        string,
        &MethodRef {
            class: "java/lang/Integer".into(),
            name: "toString".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::Call(concat::word("count is negative: ", linker)),
        W::LocalGet(1),
        W::Call(integer),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(SOURCE),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(SOURCE),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    code.extend(super::text(0, string, chars));
    code.extend([
        W::LocalTee(SOURCE),
        W::RefCastNonNull(array),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::I32Eqz,
        W::LocalGet(1),
        W::I32Eqz,
        W::I32Or,
        W::If(BlockType::Empty),
        W::Call(linker.string_literal(&[]).1),
        W::Return,
        W::End,
        W::I32Const(i32::MAX),
        W::LocalGet(1),
        W::I32DivU,
        W::LocalTee(COPIED),
        W::LocalGet(LENGTH),
        W::I32Const(1),
        W::I32Shl,
        W::I32LtU,
        W::If(BlockType::Empty),
        // Only inspect compact-string width when it can affect the limit.
        W::LocalGet(LENGTH),
        W::LocalSet(NEXT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(TOTAL),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(SOURCE),
        W::RefCastNonNull(array),
        W::LocalGet(TOTAL),
        W::ArrayGetU(chars),
        W::I32Const(0xff),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(LENGTH),
        W::I32Const(1),
        W::I32Shl,
        W::LocalSet(NEXT),
        W::Br(2),
        W::End,
        W::LocalGet(TOTAL),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(TOTAL),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(COPIED),
        W::LocalGet(NEXT),
        W::I32LtU,
        W::If(BlockType::Empty),
    ]);
    let message = if linker.classes.target_release() == 11 {
        code.extend([
            W::Call(concat::word("Repeating ", linker)),
            W::LocalGet(NEXT),
            W::Call(integer),
            W::Call(concat::word(" bytes String ", linker)),
            W::LocalGet(1),
            W::Call(integer),
            W::Call(concat::word(
                " times will produce a String exceeding maximum size.",
                linker,
            )),
            W::Call(linker.concatenate_strings(5)),
            W::LocalSet(RESULT),
        ]);
        W::LocalGet(RESULT)
    } else {
        W::Call(concat::word(
            "Required length exceeds implementation limit",
            linker,
        ))
    };
    exceptions::throw_new_with_message(linker.exception(Builtin::OutOfMemoryError), message, code);
    code.extend([
        W::End,
        W::End,
        W::LocalGet(LENGTH),
        W::LocalGet(1),
        W::I32Mul,
        W::LocalTee(TOTAL),
        W::ArrayNewDefault(chars),
        W::LocalTee(RESULT),
        W::RefCastNonNull(array),
        W::I32Const(0),
        W::LocalGet(SOURCE),
        W::RefCastNonNull(array),
        W::I32Const(0),
        W::LocalGet(LENGTH),
        W::ArrayCopy {
            array_type_index_dst: chars,
            array_type_index_src: chars,
        },
        W::LocalGet(LENGTH),
        W::LocalSet(COPIED),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(TOTAL),
        W::LocalGet(COPIED),
        W::I32Sub,
        W::LocalTee(NEXT),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(NEXT),
        W::LocalGet(COPIED),
        W::LocalGet(NEXT),
        W::LocalGet(COPIED),
        W::I32LtU,
        W::Select,
        W::LocalSet(NEXT),
        W::LocalGet(RESULT),
        W::RefCastNonNull(array),
        W::LocalGet(COPIED),
        W::LocalGet(RESULT),
        W::RefCastNonNull(array),
        W::I32Const(0),
        W::LocalGet(NEXT),
        W::ArrayCopy {
            array_type_index_dst: chars,
            array_type_index_src: chars,
        },
        W::LocalGet(COPIED),
        W::LocalGet(NEXT),
        W::I32Add,
        W::LocalSet(COPIED),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(RESULT),
        W::RefCastNonNull(array),
        W::StructNew(string),
    ]);
    Ok([
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

pub(super) fn whitespace<R: Read + Seek>(string: u32, linker: &mut Linker<R>) -> Result<u32> {
    linker.call(
        string,
        &MethodRef {
            class: "java/lang/Character".into(),
            name: "isWhitespace".into(),
            descriptor: "(C)Z".into(),
        },
        false,
    )
}

pub(super) fn is_blank<R: Read + Seek>(
    string: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<[ValType; 3]> {
    let whitespace = whitespace(string, linker)?;
    let (source, length, index) = (1, 2, 3);
    let array = HeapType::Concrete(chars);
    code.extend(super::text(0, string, chars));
    code.extend([
        W::LocalTee(source),
        W::RefCastNonNull(array),
        W::ArrayLen,
        W::LocalSet(length),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(source),
        W::RefCastNonNull(array),
        W::LocalGet(index),
        W::ArrayGetU(chars),
        W::Call(whitespace),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(1),
    ]);
    Ok([PAYLOAD, ValType::I32, ValType::I32])
}

pub(in crate::wasm::bytecode) fn throw_null_destination<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let release = linker.classes.target_release();
    let null_pointer = linker.exception(Builtin::NullPointerException);
    let destination_name = match release {
        8 | 11 => None,
        17 => Some(r#"Cannot read the array length because "<parameter3>" is null"#),
        _ => Some(r#"Cannot read the array length because "dst" is null"#),
    };
    if let Some(message) = destination_name {
        exceptions::throw_new_with_message(
            null_pointer,
            W::Call(concat::word(message, linker)),
            code,
        );
    } else {
        code.extend(exceptions::throw_new(null_pointer));
    }
}

pub(super) fn get_chars<R: Read + Seek>(
    string: u32,
    chars: u32,
    destination: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> [ValType; 5] {
    let release = linker.classes.target_release();
    let layout = [string, chars];
    let array = HeapType::Concrete(chars);
    code.extend(super::text(0, string, chars));
    code.extend([
        W::LocalTee(SOURCE),
        W::RefCastNonNull(array),
        W::ArrayLen,
        W::LocalSet(SOURCE_LENGTH),
        W::LocalGet(END),
        W::LocalGet(BEGIN),
        W::I32Sub,
        W::LocalSet(COUNT),
        W::LocalGet(BEGIN),
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(END),
        W::LocalGet(SOURCE_LENGTH),
        W::I32GtS,
        W::I32Or,
        W::LocalGet(BEGIN),
        W::LocalGet(END),
        W::I32GtS,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    match release {
        8 => {
            code.extend([
                W::LocalGet(BEGIN),
                W::LocalGet(END),
                W::LocalGet(COUNT),
                W::LocalGet(END),
                W::LocalGet(SOURCE_LENGTH),
                W::I32GtS,
                W::Select,
                W::LocalGet(BEGIN),
                W::I32Const(0),
                W::I32LtS,
                W::Select,
                W::LocalSet(LEGACY_INDEX),
            ]);
            throw_indices(
                layout,
                &[("String index out of range: ", LEGACY_INDEX)],
                linker,
                code,
            );
        }
        _ => throw_range(layout, [BEGIN, END, SOURCE_LENGTH], linker, code),
    }
    code.extend([
        W::End,
        W::LocalGet(DESTINATION),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    throw_null_destination(linker, code);
    code.extend([
        W::End,
        W::LocalGet(DESTINATION),
        W::RefCastNonNull(HeapType::Concrete(destination)),
        W::ArrayLen,
        W::LocalSet(DESTINATION_LENGTH),
        W::LocalGet(OFFSET),
        W::LocalGet(DESTINATION_LENGTH),
        W::LocalGet(COUNT),
        W::I32Sub,
        W::I32GtS,
        W::LocalGet(OFFSET),
        W::I32Const(0),
        W::I32LtS,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    match release {
        8 => code.extend(exceptions::throw_new(
            linker.exception(Builtin::ArrayIndexOutOfBoundsException),
        )),
        11 | 17 => throw_indices(
            layout,
            &[
                ("offset ", OFFSET),
                (", count ", COUNT),
                (", length ", DESTINATION_LENGTH),
            ],
            linker,
            code,
        ),
        _ => throw_indices(
            layout,
            &[
                ("Range [", OFFSET),
                (", ", OFFSET),
                (" + ", COUNT),
                (") out of bounds for length ", DESTINATION_LENGTH),
            ],
            linker,
            code,
        ),
    }
    code.push(W::End);
    if destination != chars {
        // Deprecated getBytes drops the high eight bits of each UTF-16 unit.
        let index = SOURCE_LENGTH;
        code.extend([W::I32Const(0), W::LocalSet(index)]);
        super::begin_string_loop(COUNT, index, code);
        code.extend([
            W::LocalGet(DESTINATION),
            W::RefCastNonNull(HeapType::Concrete(destination)),
            W::LocalGet(OFFSET),
            W::LocalGet(index),
            W::I32Add,
            W::LocalGet(SOURCE),
            W::RefCastNonNull(array),
            W::LocalGet(BEGIN),
            W::LocalGet(index),
            W::I32Add,
            W::ArrayGetU(chars),
            W::ArraySet(destination),
        ]);
        super::end_string_loop(index, code);
    } else {
        code.extend([
            W::LocalGet(DESTINATION),
            W::RefCastNonNull(array),
            W::LocalGet(OFFSET),
            W::LocalGet(SOURCE),
            W::RefCastNonNull(array),
            W::LocalGet(BEGIN),
            W::LocalGet(COUNT),
            W::ArrayCopy {
                array_type_index_dst: chars,
                array_type_index_src: chars,
            },
        ]);
    }
    [
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ]
}

pub(super) fn throw_range<R: Read + Seek>(
    layout: [u32; 2],
    [begin, end, length]: [u32; 3],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let parts = if linker.classes.target_release() <= 17 {
        [("begin ", begin), (", end ", end), (", length ", length)]
    } else {
        [
            ("Range [", begin),
            (", ", end),
            (") out of bounds for length ", length),
        ]
    };
    throw_indices(layout, &parts, linker, code);
}

pub(in crate::wasm::bytecode) fn throw_indices<R: Read + Seek>(
    layout: [u32; 2],
    parts: &[(&str, u32)],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    throw_index_message(
        Builtin::StringIndexOutOfBoundsException,
        layout,
        parts,
        linker,
        code,
    );
}

pub(in crate::wasm::bytecode) fn throw_index_message<R: Read + Seek>(
    exception: Builtin,
    [string, chars]: [u32; 2],
    parts: &[(&str, u32)],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let integer_chars = linker.integral_chars();
    let message = linker.concatenate_strings(parts.len() as u32 * 2);
    let exception = linker.exception(exception);
    let [cause, suppressed, detail, flags, trace, throwable] =
        exceptions::new_throwable(exception, W::RefNull(NULL_REF), W::Call(message), true);
    code.extend([cause, suppressed]);
    for &(prefix, local) in parts {
        code.extend([
            W::Call(concat::word(prefix, linker)),
            W::LocalGet(local),
            W::I64ExtendI32S,
            W::Call(integer_chars),
            W::RefCastNonNull(HeapType::Concrete(chars)),
            W::StructNew(string),
        ]);
    }
    code.extend([detail, flags, trace, throwable, W::Throw(exceptions::TAG)]);
}

#[derive(Clone, Copy)]
pub(super) enum Input {
    Chars,
    HighBytes,
    CodePoints,
}

pub(super) fn validate_constructor_range<R: Read + Seek>(
    [string, chars, array]: [u32; 3],
    input: Input,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let high_bytes = matches!(input, Input::HighBytes);
    let offset = if high_bytes { 3 } else { 2 };
    let count = offset + 1;
    let length = count + 1;
    let release = linker.classes.target_release();
    if release == 8 {
        // Java 8 checks negative arguments before reading the source array.
        // The deprecated high-byte constructor checks count first.
        let order = if high_bytes {
            [count, offset]
        } else {
            [offset, count]
        };
        for local in order {
            code.extend([
                W::LocalGet(local),
                W::I32Const(0),
                W::I32LtS,
                W::If(BlockType::Empty),
            ]);
            throw_indices(
                [string, chars],
                &[("String index out of range: ", local)],
                linker,
                code,
            );
            code.push(W::End);
        }
    }

    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    let null = linker.exception(Builtin::NullPointerException);
    if release >= 17 {
        let name = match (release, input) {
            (17, Input::Chars) => "<parameter0>",
            (17, _) => "<parameter1>",
            (_, Input::Chars) => "value",
            (_, Input::HighBytes) => "ascii",
            (_, Input::CodePoints) => "codePoints",
        };
        let detail = format!("Cannot read the array length because \"{name}\" is null");
        let message = W::Call(concat::word(&detail, linker));
        exceptions::throw_new_with_message(null, message, code);
    } else {
        code.extend(exceptions::throw_new(null));
    }
    code.extend([
        W::End,
        W::LocalGet(1),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::ArrayLen,
        W::LocalSet(length),
        W::LocalGet(offset),
        W::LocalGet(length),
        W::I32GtU,
        W::LocalGet(count),
        W::LocalGet(length),
        W::LocalGet(offset),
        W::I32Sub,
        W::I32GtU,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    if release == 8 {
        code.extend([
            W::LocalGet(offset),
            W::LocalGet(count),
            W::I32Add,
            W::LocalSet(length),
        ]);
        throw_indices(
            [string, chars],
            &[("String index out of range: ", length)],
            linker,
            code,
        );
    } else if release <= 17 {
        throw_indices(
            [string, chars],
            &[("offset ", offset), (", count ", count), (", length ", length)],
            linker,
            code,
        );
    } else {
        throw_indices(
            [string, chars],
            &[
                ("Range [", offset),
                (", ", offset),
                (" + ", count),
                (") out of bounds for length ", length),
            ],
            linker,
            code,
        );
    }
    code.push(W::End);
}
