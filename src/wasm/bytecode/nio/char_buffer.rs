//! Character buffers backed by char arrays, ordered byte views, or live CharSequences.

use super::integral_buffer::{BYTE_BACKED, Kind, PackedLocals};

use super::*;
use crate::java::classfile::{BRIDGE, MethodRef, SYNTHETIC};
use crate::wasm::bytecode::{Signature, Value, classes::OBJECT, standard};

const CHAR_SEQUENCE: &str = "java/lang/CharSequence";
const CHAR_SUBSEQUENCE: &str = "(II)Ljava/lang/CharSequence;";
const TO_STRING: &str = "()Ljava/lang/String;";
const PUT_STRING: &str = "(Ljava/lang/String;)Ljava/nio/CharBuffer;";
const PUT_BUFFER: &str = "(Ljava/nio/CharBuffer;)Ljava/nio/CharBuffer;";
const PUT_BUFFER_RANGE: &str = "(ILjava/nio/CharBuffer;II)Ljava/nio/CharBuffer;";

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Helper {
    Read,
    Copy,
    Transfer,
    Mismatch,
}

impl Helper {
    pub fn emit<R: Read + Seek>(self, linker: &mut Linker<R>) -> Result<(Signature, Body)> {
        let layout = Layout::for_storage(Class::CharBuffer, linker)?;
        let (mut code, locals, params, result) = match self {
            Self::Read => (
                read_character(layout, linker)?,
                PackedLocals::TYPES.to_vec(),
                vec![Value::Ref(layout.storage), Value::Int],
                Some(Value::Int),
            ),
            Self::Copy => (
                copy(layout, linker),
                vec![ValType::I32],
                vec![
                    Value::Ref(layout.array),
                    Value::Int,
                    Value::Ref(layout.storage),
                    Value::Int,
                    Value::Int,
                ],
                None,
            ),
            Self::Transfer => (
                transfer(layout, linker)?,
                vec![PAYLOAD, ValType::I32],
                vec![
                    Value::Ref(layout.storage),
                    Value::Int,
                    Value::Ref(layout.storage),
                    Value::Int,
                    Value::Int,
                ],
                None,
            ),
            Self::Mismatch => (
                mismatch(layout, linker),
                vec![ValType::I32; 3],
                vec![
                    Value::Ref(layout.storage),
                    Value::Ref(layout.storage),
                    Value::Int,
                ],
                Some(Value::Int),
            ),
        };
        code.push(W::End);
        Ok((Signature { params, result }, Body::new(locals, code)))
    }
}

fn read_character<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    let mut code = Vec::new();
    layout.flag(0, BYTE_BACKED, &mut code);
    code.push(W::If(BlockType::Empty));
    let bytes = linker.classes.load("[B")?;
    PackedLocals::new(2).access(
        Kind::Char,
        layout,
        bytes,
        0,
        W::LocalGet(1),
        None,
        linker,
        &mut code,
    );
    code.extend([W::Return, W::End]);
    layout.flag(0, SEQUENCE, &mut code);
    code.push(W::If(BlockType::Result(ValType::I32)));
    layout.get(0, CONTENT, &mut code);
    layout.address(0, 1, &mut code);
    code.extend([W::Call(sequence_method("charAt", "(I)C", linker)?), W::Else]);
    layout.contents(0, &mut code);
    layout.address(0, 1, &mut code);
    code.extend([W::ArrayGetU(layout.array), W::End]);
    Ok(code)
}

fn copy<R: Read + Seek>(layout: Layout, linker: &mut Linker<R>) -> Vec<W<'static>> {
    const DESTINATION: u32 = 0;
    const DESTINATION_OFFSET: u32 = 1;
    const SOURCE: u32 = 2;
    const START: u32 = 3;
    const COUNT: u32 = 4;
    const INDEX: u32 = 5;
    let mut code = Vec::new();
    layout.flag(SOURCE, SEQUENCE | BYTE_BACKED, &mut code);
    code.extend([
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(DESTINATION),
        cast(layout.array),
        W::LocalGet(DESTINATION_OFFSET),
        W::LocalGet(INDEX),
        W::I32Add,
        W::LocalGet(SOURCE),
        W::LocalGet(START),
        W::LocalGet(INDEX),
        W::I32Add,
        W::Call(linker.char_buffer_helper(Helper::Read)),
        W::ArraySet(layout.array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::Else,
        W::LocalGet(DESTINATION),
        cast(layout.array),
        W::LocalGet(DESTINATION_OFFSET),
    ]);
    layout.contents(SOURCE, &mut code);
    layout.address(SOURCE, START, &mut code);
    code.extend([W::LocalGet(COUNT), layout.copy(), W::End]);
    code
}

// Transfer between two logical character ranges without changing either cursor.
fn transfer<R: Read + Seek>(layout: Layout, linker: &mut Linker<R>) -> Result<Vec<W<'static>>> {
    const TARGET: u32 = 0;
    const OFFSET: u32 = 1;
    const SOURCE: u32 = 2;
    const START: u32 = 3;
    const COUNT: u32 = 4;
    const SNAPSHOT: u32 = 5;
    const INDEX: u32 = 6;
    let mut code = Vec::new();
    layout.flag(TARGET, BYTE_BACKED, &mut code);
    code.push(W::If(BlockType::Empty));
    // Byte views can overlap, even with different byte orders.
    code.extend([
        W::LocalGet(COUNT),
        W::ArrayNewDefault(layout.array),
        W::LocalTee(SNAPSHOT),
        W::I32Const(0),
        W::LocalGet(SOURCE),
        W::LocalGet(START),
        W::LocalGet(COUNT),
        W::Call(linker.char_buffer_helper(Helper::Copy)),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(TARGET),
        W::LocalGet(OFFSET),
        W::LocalGet(INDEX),
        W::I32Add,
        W::LocalGet(SNAPSHOT),
        cast(layout.array),
        W::LocalGet(INDEX),
        W::ArrayGetU(layout.array),
        W::Call(buffer_method("put", "(IC)Ljava/nio/CharBuffer;", linker)?),
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::Else,
    ]);
    layout.contents(TARGET, &mut code);
    layout.address(TARGET, OFFSET, &mut code);
    code.extend([
        W::LocalGet(SOURCE),
        W::LocalGet(START),
        W::LocalGet(COUNT),
        W::Call(linker.char_buffer_helper(Helper::Copy)),
        W::End,
    ]);
    Ok(code)
}

fn mismatch<R: Read + Seek>(layout: Layout, linker: &mut Linker<R>) -> Vec<W<'static>> {
    const LENGTH: u32 = 2;
    const INDEX: u32 = 3;
    const LEFT_POSITION: u32 = 4;
    let mut code = Vec::new();
    for buffer in [0, 1] {
        layout.get(buffer, POSITION, &mut code);
        code.push(W::LocalSet(LEFT_POSITION + buffer));
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
    ]);
    let read = linker.char_buffer_helper(Helper::Read);
    for buffer in [0, 1] {
        code.extend([
            W::LocalGet(buffer),
            W::LocalGet(LEFT_POSITION + buffer),
            W::LocalGet(INDEX),
            W::I32Add,
            W::Call(read),
        ]);
    }
    code.extend([
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(INDEX),
        W::Return,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(-1),
    ]);
    code
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    WrapSequence(bool),
    IsEmpty,
    CharAt,
    Chars,
    ToString,
    PutString(bool),
    AppendChar(bool),
    AppendSequence { range: bool, bridge: bool },
    GetChars,
    Read,
    Compare(bool),
    Equals,
    Mismatch,
    Hash,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (CharBuffer, "wrap", "(Ljava/lang/CharSequence;)Ljava/nio/CharBuffer;" | "(Ljava/lang/CharSequence;II)Ljava/nio/CharBuffer;") =>
            Self::WrapSequence(descriptor.contains(";II)")),
        (CharBuffer, "isEmpty", "()Z") => Self::IsEmpty,
        (CharBuffer, "chars", "()Ljava/util/stream/IntStream;") => Self::Chars,
        (CharBuffer, "charAt", "(I)C") => Self::CharAt,
        (CharBuffer, "toString", TO_STRING) => Self::ToString,
        (CharBuffer, "put", PUT_STRING | "(Ljava/lang/String;II)Ljava/nio/CharBuffer;") =>
            Self::PutString(descriptor.contains(";II)")),
        (CharBuffer, "append", "(C)Ljava/nio/CharBuffer;" | "(C)Ljava/lang/Appendable;") =>
            Self::AppendChar(descriptor.ends_with("Appendable;")),
        (CharBuffer, "append",
            "(Ljava/lang/CharSequence;)Ljava/nio/CharBuffer;" | "(Ljava/lang/CharSequence;II)Ljava/nio/CharBuffer;"
            | "(Ljava/lang/CharSequence;)Ljava/lang/Appendable;" | "(Ljava/lang/CharSequence;II)Ljava/lang/Appendable;"
        ) => Self::AppendSequence { range: descriptor.contains(";II)"), bridge: descriptor.ends_with("Appendable;") },
        (CharBuffer, "getChars", "(II[CI)V") => Self::GetChars,
        (CharBuffer, "read", "(Ljava/nio/CharBuffer;)I") => Self::Read,
        (CharBuffer, "compareTo", "(Ljava/nio/CharBuffer;)I" | "(Ljava/lang/Object;)I") =>
            Self::Compare(descriptor == "(Ljava/lang/Object;)I"),
        (CharBuffer, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (CharBuffer, "mismatch", "(Ljava/nio/CharBuffer;)I") => Self::Mismatch,
        (CharBuffer, "hashCode", "()I") => Self::Hash,
    }

    pub fn since(self) -> u16 {
        match self {
            Self::IsEmpty => 15,
            Self::GetChars => 25,
            Self::Mismatch => 11,
            _ => 8,
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::WrapSequence(_) => STATIC,
            Self::CharAt | Self::IsEmpty | Self::PutString(false) => FINAL,
            Self::AppendChar(true)
            | Self::AppendSequence { bridge: true, .. }
            | Self::Compare(true) => BRIDGE | SYNTHETIC,
            _ => 0,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        layout: Layout,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        Ok(match self {
            Self::WrapSequence(range) => wrap_sequence(range, linker, code)?,
            Self::IsEmpty => {
                layout.remaining(0, code);
                code.push(W::I32Eqz);
                vec![]
            }
            Self::Chars => {
                use crate::wasm::bytecode::streams;
                streams::int_source(streams::Class::BufferChars, linker, code)?;
                vec![]
            }
            Self::CharAt => {
                code.push(W::LocalGet(1));
                layout.remaining(0, code);
                code.push(W::I32GeU);
                reject(Builtin::IndexOutOfBoundsException, linker, code);
                code.push(W::LocalGet(0));
                position_with_offset(layout, 0, 1, code);
                code.push(W::Call(linker.char_buffer_helper(Helper::Read)));
                vec![]
            }
            Self::ToString => to_string(layout, linker, code)?,
            Self::PutString(range) => put_string(layout, range, linker, code)?,
            Self::AppendChar(_) => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(buffer_method("put", "(C)Ljava/nio/CharBuffer;", linker)?),
                ]);
                vec![]
            }
            Self::AppendSequence { range, .. } => append_sequence(layout, range, linker, code)?,
            Self::GetChars => get_chars(layout, linker, code),
            Self::Read => read(layout, linker, code),
            Self::Compare(_) | Self::Equals | Self::Mismatch => self.compare(layout, linker, code),
            Self::Hash => hash(layout, linker, code),
        })
    }

    fn compare<R: Read + Seek>(
        self,
        layout: Layout,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        const LEFT: u32 = 2;
        const RIGHT: u32 = 3;
        const COMMON: u32 = 4;
        const INDEX: u32 = 5;
        if matches!(self, Self::Equals) {
            code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::RefEq,
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::Return,
                W::End,
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(layout.storage)),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
        } else {
            nonnull(1, linker, code);
            if matches!(self, Self::Compare(true)) {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(layout.storage)),
                    W::I32Eqz,
                ]);
                reject(Builtin::ClassCastException, linker, code);
            }
        }
        layout.remaining(0, code);
        code.push(W::LocalSet(LEFT));
        layout.remaining(1, code);
        code.push(W::LocalSet(RIGHT));
        if matches!(self, Self::Equals) {
            code.extend([
                W::LocalGet(LEFT),
                W::LocalGet(RIGHT),
                W::I32Ne,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
        }
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(LEFT),
            W::LocalGet(RIGHT),
            W::LocalGet(LEFT),
            W::LocalGet(RIGHT),
            W::I32LtU,
            W::Select,
            W::LocalTee(COMMON),
            W::Call(linker.char_buffer_helper(Helper::Mismatch)),
            W::LocalSet(INDEX),
        ]);
        match self {
            Self::Equals => code.extend([W::LocalGet(INDEX), W::I32Const(-1), W::I32Eq]),
            Self::Mismatch => {
                code.extend([
                    W::LocalGet(INDEX),
                    W::I32Const(0),
                    W::I32GeS,
                    W::If(BlockType::Empty),
                    W::LocalGet(INDEX),
                    W::Return,
                    W::End,
                    W::I32Const(-1),
                    W::LocalGet(COMMON),
                    W::LocalGet(LEFT),
                    W::LocalGet(RIGHT),
                    W::I32Eq,
                    W::Select,
                ]);
            }
            Self::Compare(_) => {
                let get = linker.char_buffer_helper(Helper::Read);
                code.extend([
                    W::LocalGet(INDEX),
                    W::I32Const(0),
                    W::I32GeS,
                    W::If(BlockType::Empty),
                ]);
                for buffer in [0, 1] {
                    code.push(W::LocalGet(buffer));
                    position_with_offset(layout, buffer, INDEX, code);
                    code.push(W::Call(get));
                }
                code.extend([
                    W::I32Sub,
                    W::Return,
                    W::End,
                    W::LocalGet(LEFT),
                    W::LocalGet(RIGHT),
                    W::I32Sub,
                ]);
            }
            _ => unreachable!("character buffer comparison"),
        }
        vec![ValType::I32; 4]
    }
}

fn wrap_sequence<R: Read + Seek>(
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let length = if range { 3 } else { 1 };
    nonnull(0, linker, code);
    code.extend([
        W::LocalGet(0),
        W::Call(sequence_method("length", "()I", linker)?),
        W::LocalSet(length),
    ]);
    if range {
        check_interval(1, 2, |code| code.push(W::LocalGet(length)), linker, code);
    }
    code.extend([
        W::I32Const(-1),
        if range {
            W::LocalGet(1)
        } else {
            W::I32Const(0)
        },
        W::LocalGet(if range { 2 } else { length }),
        W::LocalGet(length),
        W::LocalGet(0),
        W::I32Const(0),
        W::I32Const(SEQUENCE | READ_ONLY),
        W::StructNew(linker.builtin_instance(Builtin::Nio(StringCharBuffer))),
    ]);
    Ok(vec![ValType::I32])
}

fn to_string<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ARRAY: u32 = 1;
    const LENGTH: u32 = 2;
    layout.flag(0, SEQUENCE, code);
    code.push(W::If(BlockType::Empty));
    layout.get(0, CONTENT, code);
    layout.position_address(0, code);
    layout.get(0, OFFSET, code);
    layout.get(0, LIMIT, code);
    code.extend([
        W::I32Add,
        W::Call(sequence_method("subSequence", CHAR_SUBSEQUENCE, linker)?),
        W::Call(sequence_method("toString", TO_STRING, linker)?),
        W::Return,
        W::End,
    ]);
    layout.remaining(0, code);
    code.extend([
        W::LocalTee(LENGTH),
        W::ArrayNewDefault(layout.array),
        W::LocalTee(ARRAY),
        W::I32Const(0),
        W::LocalGet(0),
    ]);
    layout.get(0, POSITION, code);
    code.extend([
        W::LocalGet(LENGTH),
        W::Call(linker.char_buffer_helper(Helper::Copy)),
        W::LocalGet(ARRAY),
        W::StructNew(linker.runtime_string()),
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

fn put_string<R: Read + Seek>(
    layout: Layout,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = if range { 4 } else { 2 };
    let count = array + 1;
    nonnull(1, linker, code);
    let string = linker.runtime_string();
    code.extend(standard::text(1, string, layout.array));
    code.extend([
        W::LocalTee(array),
        cast(layout.array),
        W::ArrayLen,
        W::LocalSet(count),
    ]);
    if range {
        check_interval(2, 3, |code| code.push(W::LocalGet(count)), linker, code);
        code.extend([
            W::LocalGet(3),
            W::LocalGet(2),
            W::I32Sub,
            W::LocalSet(count),
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(array),
        if range {
            W::LocalGet(2)
        } else {
            W::I32Const(0)
        },
        W::LocalGet(count),
        W::Call(buffer_method("put", "([CII)Ljava/nio/CharBuffer;", linker)?),
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

fn append_sequence<R: Read + Seek>(
    layout: Layout,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SOURCE: u32 = 1;
    const START: u32 = 2;
    const END: u32 = 3;
    const COUNT: u32 = 4;
    let direct = linker.classes.target_release() >= 21;
    if direct {
        code.extend([
            W::LocalGet(SOURCE),
            W::RefTestNonNull(HeapType::Concrete(layout.storage)),
            W::If(BlockType::Empty),
        ]);
        if range {
            check_interval(
                START,
                END,
                |code| layout.remaining(SOURCE, code),
                linker,
                code,
            );
            code.extend([
                W::LocalGet(END),
                W::LocalGet(START),
                W::I32Sub,
                W::LocalTee(COUNT),
            ]);
            layout.remaining(0, code);
            code.push(W::I32GtU);
            reject(Builtin::BufferOverflowException, linker, code);
            code.push(W::LocalGet(0));
            layout.get(0, POSITION, code);
            code.extend([
                W::LocalGet(SOURCE),
                W::LocalGet(START),
                W::LocalGet(COUNT),
                W::Call(buffer_method("put", PUT_BUFFER_RANGE, linker)?),
                W::Drop,
            ]);
            access::advance(layout, 0, W::LocalGet(COUNT), code);
            code.push(W::LocalGet(0));
        } else {
            code.extend([
                W::LocalGet(0),
                W::LocalGet(SOURCE),
                W::Call(buffer_method("put", PUT_BUFFER, linker)?),
            ]);
        }
        code.extend([W::Return, W::End]);
    }
    let null = linker
        .string_literal(&"null".encode_utf16().collect::<Vec<_>>())
        .1;
    code.extend([
        W::LocalGet(SOURCE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(null),
        W::LocalSet(SOURCE),
        W::End,
        W::LocalGet(0),
        W::LocalGet(SOURCE),
    ]);
    if range {
        code.extend([
            W::LocalGet(START),
            W::LocalGet(END),
            W::Call(sequence_method("subSequence", CHAR_SUBSEQUENCE, linker)?),
        ]);
    }
    code.extend([
        W::Call(sequence_method("toString", TO_STRING, linker)?),
        W::Call(buffer_method("put", PUT_STRING, linker)?),
    ]);
    Ok(if direct && range {
        vec![ValType::I32]
    } else {
        vec![]
    })
}

fn get_chars<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const ARRAY: u32 = 3;
    const OFFSET: u32 = 4;
    const LENGTH: u32 = 5;
    const COUNT: u32 = 6;
    check_interval(1, 2, |code| layout.remaining(0, code), linker, code);
    array_length(ARRAY, LENGTH, layout, linker, code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        W::I32Sub,
        W::LocalSet(COUNT),
    ]);
    check_range(OFFSET, COUNT, LENGTH, linker, code);
    code.extend([W::LocalGet(ARRAY), W::LocalGet(OFFSET), W::LocalGet(0)]);
    position_with_offset(layout, 0, 1, code);
    code.extend([
        W::LocalGet(COUNT),
        W::Call(linker.char_buffer_helper(Helper::Copy)),
    ]);
    vec![ValType::I32; 2]
}

fn read<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const SOURCE_COUNT: u32 = 2;
    const TARGET_COUNT: u32 = 3;
    layout.remaining(0, code);
    code.extend([
        W::LocalTee(SOURCE_COUNT),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::Return,
        W::End,
    ]);
    nonnull(1, linker, code);
    layout.remaining(1, code);
    code.extend([
        W::LocalTee(TARGET_COUNT),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
    ]);
    reject(Builtin::IllegalArgumentException, linker, code);
    layout.require_writable(1, linker, code);
    code.extend([
        W::LocalGet(SOURCE_COUNT),
        W::LocalGet(TARGET_COUNT),
        W::LocalGet(SOURCE_COUNT),
        W::LocalGet(TARGET_COUNT),
        W::I32LtU,
        W::Select,
        W::LocalSet(SOURCE_COUNT),
    ]);
    code.push(W::LocalGet(1));
    layout.get(1, POSITION, code);
    code.push(W::LocalGet(0));
    layout.get(0, POSITION, code);
    code.extend([
        W::LocalGet(SOURCE_COUNT),
        W::Call(linker.char_buffer_helper(Helper::Transfer)),
    ]);
    for buffer in [0, 1] {
        access::advance(layout, buffer, W::LocalGet(SOURCE_COUNT), code);
    }
    code.push(W::LocalGet(SOURCE_COUNT));
    vec![ValType::I32; 2]
}

fn position_with_offset(layout: Layout, object: u32, index: u32, code: &mut Vec<W<'static>>) {
    layout.get(object, POSITION, code);
    code.extend([W::LocalGet(index), W::I32Add]);
}

fn hash<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const POSITION_LOCAL: u32 = 1;
    const INDEX: u32 = 2;
    const HASH: u32 = 3;
    layout.get(0, POSITION, code);
    code.push(W::LocalSet(POSITION_LOCAL));
    layout.get(0, LIMIT, code);
    code.extend([
        W::LocalSet(INDEX),
        W::I32Const(1),
        W::LocalSet(HASH),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(POSITION_LOCAL),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(HASH),
        W::I32Const(31),
        W::I32Mul,
        W::LocalGet(0),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(INDEX),
        W::Call(linker.char_buffer_helper(Helper::Read)),
        W::I32Add,
        W::LocalSet(HASH),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(HASH),
    ]);
    vec![ValType::I32; 3]
}

fn buffer_method<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let target = MethodRef {
        class: CharBuffer.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(OBJECT, &target, false)?.0)
}

fn sequence_method<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let target = MethodRef {
        class: CHAR_SEQUENCE.into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(OBJECT, &target, true)?.0)
}
