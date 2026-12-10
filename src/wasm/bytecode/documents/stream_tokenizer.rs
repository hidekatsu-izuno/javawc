//! StreamTokenizer with guest Reader and InputStream dispatch.

use super::*;
use crate::wasm::{
    archive_runtime::stream_tokenizer as abi,
    bytecode::{concat, instant::static_call, link::NULL_REF},
};

const STATE: u32 = 0;
const SOURCE: u32 = 1;
const READER: u32 = 2;
pub(in crate::wasm::bytecode) const TTYPE: u32 = 3;
pub(in crate::wasm::bytecode) const NVAL: u32 = 4;
pub(in crate::wasm::bytecode) const SVAL: u32 = 5;
const PUSHED: u32 = 6;
const READER_ARG: &str = "(Ljava/io/Reader;)V";

pub(super) const FIELDS: &[ValType] = &[
    EXTERN,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::F64,
    PAYLOAD,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init(bool),
    Configure { operation: i32, arguments: u8 },
    Next,
    PushBack,
    Line,
    Text,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (StreamTokenizer, "<init>", READER_ARG | "(Ljava/io/InputStream;)V") => Self::Init(descriptor == READER_ARG),
        (StreamTokenizer, "resetSyntax", "()V") => Self::Configure { operation: abi::RESET, arguments: 0 },
        (StreamTokenizer, "wordChars", "(II)V") => Self::Configure { operation: abi::WORDS, arguments: 2 },
        (StreamTokenizer, "whitespaceChars", "(II)V") => Self::Configure { operation: abi::SPACE, arguments: 2 },
        (StreamTokenizer, "ordinaryChars", "(II)V") => Self::Configure { operation: abi::ORDINARY, arguments: 2 },
        (StreamTokenizer, "ordinaryChar", "(I)V") => Self::Configure { operation: abi::ORDINARY, arguments: 1 },
        (StreamTokenizer, "commentChar", "(I)V") => Self::Configure { operation: abi::COMMENT, arguments: 1 },
        (StreamTokenizer, "quoteChar", "(I)V") => Self::Configure { operation: abi::QUOTE, arguments: 1 },
        (StreamTokenizer, "parseNumbers", "()V") => Self::Configure { operation: abi::NUMBERS, arguments: 0 },
        (StreamTokenizer, "eolIsSignificant", "(Z)V") => Self::Configure { operation: abi::EOL_SIGNIFICANT, arguments: 1 },
        (StreamTokenizer, "slashStarComments", "(Z)V") => Self::Configure { operation: abi::BLOCK_COMMENTS, arguments: 1 },
        (StreamTokenizer, "slashSlashComments", "(Z)V") => Self::Configure { operation: abi::LINE_COMMENTS, arguments: 1 },
        (StreamTokenizer, "lowerCaseMode", "(Z)V") => Self::Configure { operation: abi::LOWERCASE, arguments: 1 },
        (StreamTokenizer, "nextToken", "()I") => Self::Next,
        (StreamTokenizer, "pushBack", "()V") => Self::PushBack,
        (StreamTokenizer, "lineno", "()I") => Self::Line,
        (StreamTokenizer, "toString", STRING) => Self::Text,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init(reader) => {
                nonnull(1, linker, code);
                store(class, SOURCE, [W::LocalGet(1)], code);
                store(class, READER, [W::I32Const(i32::from(reader))], code);
                store(class, TTYPE, [W::I32Const(abi::NOTHING)], code);
                store(
                    class,
                    STATE,
                    [W::Call(linker.import(Import::StreamTokenizerNew))],
                    code,
                );
            }
            Self::Configure {
                operation,
                arguments,
            } => {
                state(class, code);
                code.push(W::I32Const(operation));
                if arguments == 0 {
                    code.extend([W::I32Const(0), W::I32Const(0)]);
                } else {
                    code.extend([W::LocalGet(1), W::LocalGet(u32::from(arguments))]);
                }
                code.push(W::Call(linker.import(Import::StreamTokenizerSet)));
            }
            Self::Next => return next(class, linker, code),
            Self::PushBack => {
                field(class, TTYPE, 0, code);
                code.extend([W::I32Const(abi::NOTHING), W::I32Ne, W::If(BlockType::Empty)]);
                store(class, PUSHED, [W::I32Const(1)], code);
                code.push(W::End);
            }
            Self::Line => {
                state(class, code);
                code.extend([
                    W::I32Const(abi::NOTHING),
                    W::Call(linker.import(Import::StreamTokenizerInfo)),
                    W::Drop,
                ]);
            }
            Self::Text => return description(class, linker, code),
        }
        Ok(Vec::new())
    }
}

fn next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BEGIN: u32 = 1;
    const UNIT: u32 = 2;
    const TEMPLATE: u32 = 3;
    const STATUS: u32 = 4;
    const KIND: u32 = 5;
    const NUMBER: u32 = 6;
    const TEXT: u32 = 7;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let reader = virtual_call(Builtin::Document(CharacterReader), "read", "()I", linker)?;
    let stream = virtual_call(Builtin::InputStream, "read", "()I", linker)?;
    let lower = virtual_call(Builtin::String, "toLowerCase", STRING, linker)?;
    field(class, PUSHED, 0, code);
    code.push(W::If(BlockType::Empty));
    store(class, PUSHED, [W::I32Const(0)], code);
    field(class, TTYPE, 0, code);
    code.extend([W::Return, W::End]);
    store(class, SVAL, [W::RefNull(NULL_REF)], code);
    code.extend([
        W::I32Const(1),
        W::LocalSet(BEGIN),
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::LocalSet(TEMPLATE),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    state(class, code);
    code.extend([W::LocalGet(BEGIN), W::LocalGet(UNIT)]);
    field(class, TTYPE, 0, code);
    code.extend([
        W::LocalGet(TEMPLATE),
        cast(chars),
        W::Call(linker.import(Import::StreamTokenizerNext)),
        W::LocalSet(TEXT),
        W::LocalSet(NUMBER),
        W::LocalSet(KIND),
        W::LocalSet(STATUS),
    ]);
    store(class, TTYPE, [W::LocalGet(KIND)], code);
    code.extend([
        W::LocalGet(STATUS),
        W::I32Const(abi::NEED_INPUT),
        W::I32And,
        W::I32Eqz,
        W::BrIf(1),
    ]);
    field(class, READER, 0, code);
    code.push(W::If(BlockType::Result(ValType::I32)));
    field(class, SOURCE, 0, code);
    code.extend([W::Call(reader), W::Else]);
    field(class, SOURCE, 0, code);
    code.extend([
        W::Call(stream),
        W::End,
        W::LocalSet(UNIT),
        W::I32Const(0),
        W::LocalSet(BEGIN),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(KIND),
        W::I32Const(abi::NUMBER),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    store(class, NVAL, [W::LocalGet(NUMBER)], code);
    code.extend([
        W::End,
        W::LocalGet(TEXT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TEXT),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(TEXT),
        W::LocalGet(STATUS),
        W::I32Const(abi::LOWER_RESULT),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(TEXT),
        W::Call(lower),
        W::LocalSet(TEXT),
        W::End,
    ]);
    store(class, SVAL, [W::LocalGet(TEXT)], code);
    code.extend([W::End, W::LocalGet(KIND)]);
    Ok(vec![
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::F64,
        PAYLOAD,
    ])
}

fn description<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const KIND: u32 = 1;
    const LINE: u32 = 2;
    const QUOTED: u32 = 3;
    const TEXT: u32 = 4;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let show_int = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let show_double = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(D)Ljava/lang/String;",
        linker,
    )?;
    state(class, code);
    field(class, TTYPE, 0, code);
    code.extend([
        W::LocalTee(KIND),
        W::Call(linker.import(Import::StreamTokenizerInfo)),
        W::LocalSet(QUOTED),
        W::LocalSet(LINE),
        W::Call(concat::word("Token[", linker)),
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    for (kind, name) in [
        (abi::EOF, "EOF"),
        (abi::EOL, "EOL"),
        (abi::NOTHING, "NOTHING"),
    ] {
        code.extend([
            W::LocalGet(KIND),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Call(concat::word(name, linker)),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(KIND),
        W::I32Const(abi::NUMBER),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.push(W::Call(concat::word("n=", linker)));
    field(class, NVAL, 0, code);
    code.extend([
        W::Call(show_double),
        W::Call(linker.concatenate_strings(2)),
        W::Br(1),
        W::End,
    ]);
    code.extend([
        W::LocalGet(KIND),
        W::I32Const(abi::WORD),
        W::I32Eq,
        W::LocalGet(QUOTED),
        W::I32Or,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(class, SVAL, 0, code);
    code.extend([
        W::LocalTee(TEXT),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("null", linker)),
        W::Else,
        W::LocalGet(TEXT),
        W::End,
        W::Else,
        W::LocalGet(KIND),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ArrayIndexOutOfBoundsException),
    ));
    code.extend([
        W::End,
        W::I32Const(i32::from(b'\'')),
        W::LocalGet(KIND),
        W::I32Const(i32::from(b'\'')),
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 3,
        },
        W::StructNew(string),
        W::End,
        W::End,
        W::Call(concat::word("], line ", linker)),
        W::LocalGet(LINE),
        W::Call(show_int),
        W::Call(linker.concatenate_strings(4)),
    ]);
    Ok(vec![ValType::I32, ValType::I32, ValType::I32, PAYLOAD])
}

fn state(class: u32, code: &mut Vec<W<'static>>) {
    field(class, STATE, 0, code);
    code.push(W::RefAsNonNull);
}

fn store(
    class: u32,
    index: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(value);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: index,
    });
}
