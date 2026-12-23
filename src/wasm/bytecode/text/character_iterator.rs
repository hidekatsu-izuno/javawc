//! Mutable CharacterIterator state, measured in Java char units.

use super::*;

pub(super) const TEXT: u32 = 0;
pub(super) const BEGIN: u32 = 1;
pub(super) const END: u32 = 2;
const POS: u32 = 3;

pub(super) const REVISION: u32 = 4;
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
];
pub(super) const SAFE_FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, ValType::I32, ValType::I32];
pub(super) const TEXT_ARG: &str = "(Ljava/lang/String;)V";
const TEXT_POSITION: &str = "(Ljava/lang/String;I)V";
const TEXT_RANGE: &str = "(Ljava/lang/String;III)V";
const EQUALS: &str = "(Ljava/lang/Object;)Z";
const CLONE: &str = "()Ljava/lang/Object;";
const CHAR: &str = "()C";
const INT: &str = "()I";
const SET_INDEX: &str = "(I)C";
const DONE: i32 = 0xffff;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Reset,
    Initialize(bool, bool),
    SetIndex,
    First,
    Last,
    Step(bool),
    Current,
    Index(u32),
    Equals,
    Hash,
    Clone,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (CharacterIterator, "first" | "last" | "current" | "next" | "previous", CHAR) => Self::Abstract,
        (CharacterIterator, "getBeginIndex" | "getEndIndex" | "getIndex", INT) => Self::Abstract,
        (CharacterIterator, "setIndex", SET_INDEX) => Self::Abstract,
        (CharacterIterator, "clone", CLONE) => Self::Abstract,
        (StringCharacterIterator, "<init>", TEXT_ARG | TEXT_POSITION | TEXT_RANGE) =>
            Self::Initialize(descriptor == TEXT_RANGE, descriptor != TEXT_ARG),
        (StringCharacterIterator, "setText", TEXT_ARG) => Self::Reset,
        (StringCharacterIterator | CharArrayIterator | SafeCharacterIterator | StringCursor | AttributeCursor, "setIndex", SET_INDEX) => Self::SetIndex,
        (StringCharacterIterator | CharArrayIterator | SafeCharacterIterator | StringCursor | AttributeCursor, "first", CHAR) => Self::First,
        (StringCharacterIterator | CharArrayIterator | SafeCharacterIterator | StringCursor | AttributeCursor, "last", CHAR) => Self::Last,
        (StringCharacterIterator | CharArrayIterator | SafeCharacterIterator | StringCursor | AttributeCursor, "next" | "previous", CHAR) => Self::Step(name == "next"),
        (StringCharacterIterator | CharArrayIterator | SafeCharacterIterator | StringCursor | AttributeCursor, "current", CHAR) => Self::Current,
        (StringCharacterIterator | CharArrayIterator | SafeCharacterIterator | StringCursor | AttributeCursor, "getBeginIndex", INT) => Self::Index(BEGIN),
        (StringCharacterIterator | CharArrayIterator | SafeCharacterIterator | StringCursor | AttributeCursor, "getEndIndex", INT) => Self::Index(END),
        (StringCharacterIterator | CharArrayIterator | SafeCharacterIterator | StringCursor | AttributeCursor, "getIndex", INT) => Self::Index(POS),
        (StringCharacterIterator, "equals", EQUALS) => Self::Equals,
        (StringCharacterIterator, "hashCode", INT) => Self::Hash,
        (StringCharacterIterator | CharArrayIterator | SafeCharacterIterator | StringCursor | AttributeCursor, "clone", CLONE) => Self::Clone,
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Abstract) {
            PUBLIC | ABSTRACT
        } else {
            PUBLIC
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::Initialize(range, has_position) => {
                return initialize(class, range, has_position, linker, code);
            }
            Self::Reset => {
                let locals = initialize(class, false, false, linker, code)?;
                code.extend([W::LocalGet(0), cast(class)]);
                read(class, 0, REVISION, code);
                code.extend([W::I32Const(1), W::I32Add, write(class, REVISION)]);
                return Ok(locals);
            }
            Self::SetIndex => {
                check_position(class, 1, linker, code);
                put(class, 0, POS, W::LocalGet(1), code);
                return current(class, linker, code, 2);
            }
            Self::First => {
                code.extend([W::LocalGet(0), cast(class)]);
                read(class, 0, BEGIN, code);
                code.push(write(class, POS));
                return current(class, linker, code, 1);
            }
            Self::Last => {
                code.extend([W::LocalGet(0), cast(class)]);
                read(class, 0, END, code);
                read(class, 0, END, code);
                read(class, 0, BEGIN, code);
                code.extend([W::I32Ne, W::I32Sub, write(class, POS)]);
                return current(class, linker, code, 1);
            }
            Self::Step(forward) => {
                step(class, forward, code);
                return current(class, linker, code, 1);
            }
            Self::Current => return current(class, linker, code, 1),
            Self::Index(field) => read(class, 0, field, code),
            Self::Equals => equal(class, linker, code)?,
            Self::Hash => {
                let hash = virtual_call(Builtin::String, "hashCode", INT, linker)?;
                read(class, 0, TEXT, code);
                code.push(W::Call(hash));
                for index in [BEGIN, END, POS] {
                    read(class, 0, index, code);
                    code.push(W::I32Xor);
                }
            }
            Self::Clone => {
                code.extend([W::LocalGet(0), W::Call(linker.object_clone())]);
                if linker.classes.builtin(class) == Some(SafeCharacterIterator.builtin()) {
                    code.extend([W::LocalTee(1), cast(class)]);
                    read(class, 0, TEXT, code);
                    let clone = virtual_call(CharacterIterator.builtin(), "clone", CLONE, linker)?;
                    code.extend([W::Call(clone), write(class, TEXT), W::LocalGet(1)]);
                    return Ok(vec![PAYLOAD]);
                }
            }
        }
        Ok(Vec::new())
    }
}

fn initialize<R: Read + Seek>(
    class: u32,
    range: bool,
    has_position: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    let string = linker.classes.load_builtin(Builtin::String);
    let chars = linker.classes.load("[C")?;
    let (start, end, position, length) = if range {
        (2, 3, 4, 5)
    } else if has_position {
        (3, 4, 2, 4)
    } else {
        (2, 3, 4, 3)
    };
    read(string, 1, 0, code);
    code.extend([cast(chars), W::ArrayLen, W::LocalSet(length)]);
    if range {
        code.extend([
            W::LocalGet(start),
            W::I32Const(0),
            W::I32LtS,
            W::LocalGet(start),
            W::LocalGet(end),
            W::I32GtS,
            W::I32Or,
            W::LocalGet(end),
            W::LocalGet(length),
            W::I32GtS,
            W::I32Or,
        ]);
        invalid_if("Invalid substring range", linker, code);
    }
    code.extend([
        W::LocalGet(position),
        W::LocalGet(start),
        W::I32LtS,
        W::LocalGet(position),
        W::LocalGet(end),
        W::I32GtS,
        W::I32Or,
    ]);
    invalid_if("Invalid position", linker, code);
    put(class, 0, TEXT, W::LocalGet(1), code);
    put(class, 0, BEGIN, W::LocalGet(start), code);
    put(class, 0, END, W::LocalGet(end), code);
    put(class, 0, POS, W::LocalGet(position), code);
    Ok(vec![
        ValType::I32;
        if range {
            1
        } else if has_position {
            2
        } else {
            3
        }
    ])
}

fn check_position<R: Read + Seek>(
    class: u32,
    index: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalGet(index));
    read(class, 0, BEGIN, code);
    code.extend([W::I32LtS, W::LocalGet(index)]);
    read(class, 0, END, code);
    code.extend([W::I32GtS, W::I32Or]);
    let message = if linker.classes.builtin(class) == Some(SafeCharacterIterator.builtin()) {
        "Invalid position"
    } else {
        "Invalid index"
    };
    invalid_if(message, linker, code);
}

fn invalid_if<R: Read + Seek>(
    message: &'static str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    throw_message(
        Builtin::IllegalArgumentException,
        W::Call(concat::word(message, linker)),
        linker,
        code,
    );
    code.push(W::End);
}

fn step(class: u32, forward: bool, code: &mut Vec<W<'static>>) {
    read(class, 0, POS, code);
    read(class, 0, if forward { END } else { BEGIN }, code);
    if forward {
        code.extend([W::I32LtS, W::If(BlockType::Empty)]);
    } else {
        code.extend([
            W::I32LeS,
            W::If(BlockType::Empty),
            W::I32Const(DONE),
            W::Return,
            W::End,
        ]);
    }
    code.extend([W::LocalGet(0), cast(class)]);
    read(class, 0, POS, code);
    code.extend([
        W::I32Const(if forward { 1 } else { -1 }),
        W::I32Add,
        write(class, POS),
    ]);
    if forward {
        code.push(W::End);
    }
}

fn current<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
    index: u32,
) -> Result<Vec<ValType>> {
    read(class, 0, POS, code);
    code.push(W::LocalTee(index));
    read(class, 0, END, code);
    code.extend([W::I32LtS, W::If(BlockType::Result(ValType::I32))]);
    read(class, 0, TEXT, code);
    if linker.classes.builtin(class) == Some(SafeCharacterIterator.builtin()) {
        let set = virtual_call(CharacterIterator.builtin(), "setIndex", SET_INDEX, linker)?;
        code.extend([W::LocalGet(index), W::Call(set)]);
    } else if linker.classes.builtin(class) == Some(CharArrayIterator.builtin()) {
        // Font paragraphs expose absolute offsets over a compact UTF-16 copy.
        let chars = linker.classes.load("[C")?;
        code.extend([cast(chars), W::LocalGet(index)]);
        read(class, 0, BEGIN, code);
        code.extend([W::I32Sub, W::ArrayGetU(chars)]);
    } else {
        let string = linker.classes.load_builtin(Builtin::String);
        let chars = linker.classes.load("[C")?;
        code.extend([
            cast(string),
            W::StructGet {
                struct_type_index: string,
                field_index: 0,
            },
            cast(chars),
            W::LocalGet(index),
            W::ArrayGetU(chars),
        ]);
    }
    code.extend([W::Else, W::I32Const(DONE), W::End]);
    Ok(vec![ValType::I32])
}

fn equal<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    for index in [BEGIN, END, POS] {
        read(class, 0, index, code);
        read(class, 1, index, code);
        code.extend([
            W::I32Ne,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    }
    read(class, 0, TEXT, code);
    read(class, 1, TEXT, code);
    code.push(W::Call(virtual_call(
        Builtin::String,
        "equals",
        EQUALS,
        linker,
    )?));
    Ok(())
}
