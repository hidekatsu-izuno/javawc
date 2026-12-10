//! Streaming array entry points for Inflater and Deflater.

mod buffers;
mod step;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::archive_runtime::{Import, zip_codec};

use super::super::{
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{self, PAYLOAD},
    link::{Linker, NULL_REF},
    nio::Layout,
};
use super::{Builtin, Class, set};

pub(super) const INFLATER: Builtin = Builtin::ZipReader(Class::Inflater);
pub(super) const DEFLATER: Builtin = Builtin::ZipReader(Class::Deflater);
const DATA_ERROR: Builtin = Builtin::ZipReader(Class::DataFormat);
const ID: u32 = 0;
const INPUT: u32 = 1;
const POSITION: u32 = 2;
const LIMIT: u32 = 3;
const FLAGS: u32 = 4;
const LEVEL: u32 = 5;
const STRATEGY: u32 = 6;
const READ: u32 = 7;
const WRITTEN: u32 = 8;
const INPUT_BUFFER: u32 = 9;
const FINISHED: i32 = 1;
const FINISH: i32 = 2;
const DICTIONARY: i32 = 4;
const PARAMS: i32 = 8;

pub(super) const FIELDS: &[ValType] = &[
    ValType::I64,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I64,
    ValType::I64,
    PAYLOAD,
];

const INIT_LEVEL: &str = "(I)V";
const INIT_RAW: &str = "(Z)V";
const INIT_LEVEL_RAW: &str = "(IZ)V";
const ARRAY: &str = "([B)V";
const ARRAY_RANGE: &str = "([BII)V";
const OUTPUT: &str = "([B)I";
const OUTPUT_RANGE: &str = "([BII)I";
const OUTPUT_FLUSH: &str = "([BIII)I";
const BUFFER: &str = "(Ljava/nio/ByteBuffer;)V";
const BUFFER_OUTPUT: &str = "(Ljava/nio/ByteBuffer;)I";
const BUFFER_FLUSH: &str = "(Ljava/nio/ByteBuffer;I)I";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init { level: bool, raw: bool },
    Input,
    InputRange,
    InputBuffer,
    Dictionary,
    DictionaryRange,
    DictionaryBuffer,
    Output,
    OutputRange,
    OutputFlush,
    OutputBuffer,
    BufferDefault,
    Remaining,
    NeedsInput,
    NeedsDictionary,
    Finish,
    Finished,
    Adler,
    BytesRead,
    BytesWritten,
    TotalIn,
    TotalOut,
    Reset,
    End,
    Close,
    Level,
    Strategy,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Inflater, "<init>", "()V" | INIT_RAW) =>
            Self::Init { level: false, raw: descriptor == INIT_RAW },
        (Class::Deflater, "<init>", "()V" | INIT_LEVEL | INIT_LEVEL_RAW) =>
            Self::Init { level: descriptor != "()V", raw: descriptor == INIT_LEVEL_RAW },
        (Class::Inflater | Class::Deflater, "setInput", ARRAY) => Self::Input,
        (Class::Inflater | Class::Deflater, "setInput", ARRAY_RANGE) => Self::InputRange,
        (Class::Inflater | Class::Deflater, "setInput", BUFFER) => Self::InputBuffer,
        (Class::Inflater | Class::Deflater, "setDictionary", ARRAY) => Self::Dictionary,
        (Class::Inflater | Class::Deflater, "setDictionary", ARRAY_RANGE) => Self::DictionaryRange,
        (Class::Inflater | Class::Deflater, "setDictionary", BUFFER) => Self::DictionaryBuffer,
        (Class::Inflater, "inflate", OUTPUT) => Self::Output,
        (Class::Inflater, "inflate", OUTPUT_RANGE) => Self::OutputRange,
        (Class::Deflater, "deflate", OUTPUT) => Self::Output,
        (Class::Deflater, "deflate", OUTPUT_RANGE) => Self::OutputRange,
        (Class::Deflater, "deflate", OUTPUT_FLUSH) => Self::OutputFlush,
        (Class::Inflater, "inflate", BUFFER_OUTPUT) => Self::OutputBuffer,
        (Class::Deflater, "deflate", BUFFER_FLUSH) => Self::OutputBuffer,
        (Class::Deflater, "deflate", BUFFER_OUTPUT) => Self::BufferDefault,
        (Class::Inflater, "getRemaining", "()I") => Self::Remaining,
        (Class::Inflater | Class::Deflater, "needsInput", "()Z") => Self::NeedsInput,
        (Class::Inflater, "needsDictionary", "()Z") => Self::NeedsDictionary,
        (Class::Deflater, "finish", "()V") => Self::Finish,
        (Class::Inflater | Class::Deflater, "finished", "()Z") => Self::Finished,
        (Class::Inflater | Class::Deflater, "getAdler", "()I") => Self::Adler,
        (Class::Inflater | Class::Deflater, "getBytesRead", "()J") => Self::BytesRead,
        (Class::Inflater | Class::Deflater, "getBytesWritten", "()J") => Self::BytesWritten,
        (Class::Inflater | Class::Deflater, "getTotalIn", "()I") => Self::TotalIn,
        (Class::Inflater | Class::Deflater, "getTotalOut", "()I") => Self::TotalOut,
        (Class::Inflater | Class::Deflater, "reset", "()V") => Self::Reset,
        (Class::Inflater | Class::Deflater, "end", "()V") => Self::End,
        (Class::Inflater | Class::Deflater, "close", "()V") => Self::Close,
        (Class::Deflater, "setLevel", "(I)V") => Self::Level,
        (Class::Deflater, "setStrategy", "(I)V") => Self::Strategy,
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Close => 25,
            Self::InputBuffer
            | Self::DictionaryBuffer
            | Self::OutputBuffer
            | Self::BufferDefault => 11,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        inflate: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let bytes = linker.classes.load("[B")?;
        let owner = if inflate { INFLATER } else { DEFLATER };
        match self {
            Self::Init { level, raw } => {
                if level {
                    check_level(false, linker, code);
                }
                let id = 1 + u32::from(level) + u32::from(raw);
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(i32::from(inflate)),
                    if level {
                        W::LocalGet(1)
                    } else {
                        W::I32Const(-1)
                    },
                    if raw {
                        W::LocalGet(id - 1)
                    } else {
                        W::I32Const(0)
                    },
                    W::Call(linker.import(Import::ZipCodecOpen)),
                    W::LocalTee(id),
                    W::I64Const(0),
                    W::I64LeS,
                    W::If(BlockType::Empty),
                    W::LocalGet(id),
                    W::I32WrapI64,
                    W::I32Const(-4),
                    W::I32Eq,
                ]);
                reject(Builtin::OutOfMemoryError, linker, code);
                throw(Builtin::InternalError, linker, code);
                code.push(W::End);
                set(class, 0, ID, [W::LocalGet(id)], code);
                if !inflate {
                    let value = if level {
                        W::LocalGet(1)
                    } else {
                        W::I32Const(-1)
                    };
                    set(class, 0, LEVEL, [value], code);
                }
                return Ok(vec![ValType::I64]);
            }
            Self::Input | Self::Dictionary | Self::Output => {
                let (name, descriptor) = match self {
                    Self::Input => ("setInput", ARRAY_RANGE),
                    Self::Dictionary => ("setDictionary", ARRAY_RANGE),
                    _ if inflate => ("inflate", OUTPUT_RANGE),
                    _ => ("deflate", OUTPUT_FLUSH),
                };
                let call = virtual_call(owner, name, descriptor, linker)?;
                nonnull(1, linker, code);
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::LocalGet(1),
                    cast(bytes),
                    W::ArrayLen,
                ]);
                if matches!(self, Self::Output) && !inflate {
                    code.push(W::I32Const(0));
                }
                code.push(W::Call(call));
            }
            Self::InputRange => {
                check_range(bytes, linker, code);
                set(class, 0, INPUT, [W::LocalGet(1)], code);
                set(class, 0, INPUT_BUFFER, [W::RefNull(NULL_REF)], code);
                set(class, 0, POSITION, [W::LocalGet(2)], code);
                set(
                    class,
                    0,
                    LIMIT,
                    [W::LocalGet(2), W::LocalGet(3), W::I32Add],
                    code,
                );
            }
            Self::InputBuffer => {
                nonnull(1, linker, code);
                buffers::store_input(class, code);
            }
            Self::DictionaryRange | Self::DictionaryBuffer => {
                let layout = if matches!(self, Self::DictionaryBuffer) {
                    nonnull(1, linker, code);
                    Some(Layout::load(linker)?)
                } else {
                    check_range(bytes, linker, code);
                    None
                };
                let status = if layout.is_some() { 2 } else { 4 };
                require_open(class, inflate, linker, code);
                field(class, ID, 0, code);
                code.push(W::I32Const(i32::from(inflate)));
                if let Some(layout) = layout {
                    buffers::dictionary_range(inflate, layout, linker, code)?;
                } else {
                    // OpenJDK 11 validates the range, but Deflater's array native ignores its offset.
                    let offset = if !inflate && linker.classes.target_release() == 11 {
                        W::I32Const(0)
                    } else {
                        W::LocalGet(2)
                    };
                    code.extend([W::LocalGet(1), cast(bytes), offset, W::LocalGet(3)]);
                }
                code.extend([
                    W::Call(linker.import(Import::ZipCodecDictionary)),
                    W::LocalTee(status),
                    W::If(BlockType::Empty),
                    W::LocalGet(status),
                    W::I32Const(-2),
                    W::I32Eq,
                    W::LocalGet(status),
                    W::I32Const(-3),
                    W::I32Eq,
                    W::I32Or,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::IllegalArgumentException, linker, code);
                code.push(W::End);
                step::failure(class, inflate, status, status + 1, linker, code)?;
                code.push(W::End);
                if let Some(layout) = layout {
                    buffers::consume_dictionary(layout, code);
                }
                if inflate {
                    alter_flags(class, [W::I32Const(!DICTIONARY), W::I32And], code);
                }
                return Ok(vec![ValType::I32, PAYLOAD]);
            }
            Self::OutputRange if !inflate => {
                let call = virtual_call(owner, "deflate", OUTPUT_FLUSH, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::I32Const(0),
                    W::Call(call),
                ]);
            }
            Self::OutputRange | Self::OutputFlush => {
                check_range(bytes, linker, code);
                return step::emit(class, bytes, inflate, false, linker, code);
            }
            Self::BufferDefault => {
                let call = virtual_call(owner, "deflate", BUFFER_FLUSH, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::Call(call),
                ]);
            }
            Self::OutputBuffer => {
                return step::emit(class, bytes, inflate, true, linker, code);
            }
            Self::Remaining | Self::NeedsInput => {
                let modern = linker.classes.target_release() >= 11;
                if modern {
                    buffers::input_remaining(class, linker, code)?;
                } else {
                    remaining(class, code);
                }
                if matches!(self, Self::NeedsInput) {
                    code.push(W::I32Eqz);
                }
                return Ok(if modern { vec![PAYLOAD] } else { Vec::new() });
            }
            Self::NeedsDictionary | Self::Finished => {
                let flag = if matches!(self, Self::NeedsDictionary) {
                    DICTIONARY
                } else {
                    FINISHED
                };
                field(class, FLAGS, 0, code);
                code.extend([W::I32Const(flag), W::I32And, W::I32Eqz, W::I32Eqz]);
            }
            Self::Finish => alter_flags(class, [W::I32Const(FINISH), W::I32Or], code),
            Self::Adler => {
                require_open(class, inflate, linker, code);
                control(class, inflate, zip_codec::ADLER, linker, code);
            }
            Self::BytesRead | Self::BytesWritten => {
                require_open(class, inflate, linker, code);
                let slot = if matches!(self, Self::BytesRead) {
                    READ
                } else {
                    WRITTEN
                };
                field(class, slot, 0, code);
            }
            Self::TotalIn | Self::TotalOut => {
                let name = if matches!(self, Self::TotalIn) {
                    "getBytesRead"
                } else {
                    "getBytesWritten"
                };
                let call = virtual_call(owner, name, "()J", linker)?;
                code.extend([W::LocalGet(0), W::Call(call), W::I32WrapI64]);
            }
            Self::Reset => {
                require_open(class, inflate, linker, code);
                control(class, inflate, zip_codec::RESET, linker, code);
                code.extend([W::LocalTee(1), W::If(BlockType::Empty)]);
                step::failure(class, inflate, 1, 2, linker, code)?;
                code.push(W::End);
                clear_input(class, true, code);
                alter_flags(class, [W::I32Const(PARAMS), W::I32And], code);
                for slot in [READ, WRITTEN] {
                    set(class, 0, slot, [W::I64Const(0)], code);
                }
                return Ok(vec![ValType::I32, PAYLOAD]);
            }
            Self::End => {
                field(class, ID, 0, code);
                code.extend([W::I64Eqz, W::If(BlockType::Empty), W::Return, W::End]);
                control(class, inflate, zip_codec::END, linker, code);
                code.push(W::Drop);
                set(class, 0, ID, [W::I64Const(0)], code);
                clear_input(class, linker.classes.target_release() >= 11, code);
            }
            Self::Close => {
                let call = virtual_call(owner, "end", "()V", linker)?;
                code.extend([W::LocalGet(0), W::Call(call)]);
            }
            Self::Level | Self::Strategy => {
                let slot = if matches!(self, Self::Level) {
                    check_level(true, linker, code);
                    LEVEL
                } else {
                    code.extend([W::LocalGet(1), W::I32Const(2), W::I32GtU]);
                    reject(Builtin::IllegalArgumentException, linker, code);
                    STRATEGY
                };
                field(class, slot, 0, code);
                code.extend([W::LocalGet(1), W::I32Ne, W::If(BlockType::Empty)]);
                set(class, 0, slot, [W::LocalGet(1)], code);
                alter_flags(class, [W::I32Const(PARAMS), W::I32Or], code);
                code.push(W::End);
            }
        }
        Ok(Vec::new())
    }
}

fn check_level<R: Read + Seek>(setter: bool, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Add,
        W::I32Const(10),
        W::I32GtU,
    ]);
    let error = Builtin::IllegalArgumentException;
    if setter {
        code.push(W::If(BlockType::Empty));
        let message = super::super::concat::word("invalid compression level", linker);
        exceptions::throw_new_with_message(linker.exception(error), W::Call(message), code);
        code.push(W::End);
    } else {
        reject(error, linker, code);
    }
}

fn check_range<R: Read + Seek>(bytes: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(3),
        W::I32Or,
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(2),
        W::LocalGet(1),
        cast(bytes),
        W::ArrayLen,
        W::LocalGet(3),
        W::I32Sub,
        W::I32GtS,
        W::I32Or,
    ]);
    reject(Builtin::ArrayIndexOutOfBoundsException, linker, code);
}

fn reject<R: Read + Seek>(error: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    throw(error, linker, code);
    code.push(W::End);
}

fn require_open<R: Read + Seek>(
    class: u32,
    inflate: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, ID, 0, code);
    code.extend([W::I64Eqz, W::If(BlockType::Empty)]);
    let error = if linker.classes.target_release() >= 25 {
        Builtin::IllegalStateException
    } else {
        Builtin::NullPointerException
    };
    let message = if inflate {
        "Inflater has been closed"
    } else {
        "Deflater has been closed"
    };
    let (_, message) = linker.string_literal(&message.encode_utf16().collect::<Vec<_>>());
    exceptions::throw_new_with_message(linker.exception(error), W::Call(message), code);
    code.push(W::End);
}

fn control<R: Read + Seek>(
    class: u32,
    inflate: bool,
    operation: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, ID, 0, code);
    code.extend([
        W::I32Const(i32::from(inflate)),
        W::I32Const(operation),
        W::Call(linker.import(Import::ZipCodecControl)),
    ]);
}

fn clear_input(class: u32, clear_range: bool, code: &mut Vec<W<'static>>) {
    set(class, 0, INPUT, [W::RefNull(NULL_REF)], code);
    set(class, 0, INPUT_BUFFER, [W::RefNull(NULL_REF)], code);
    if clear_range {
        for slot in [POSITION, LIMIT] {
            set(class, 0, slot, [W::I32Const(0)], code);
        }
    }
}

fn remaining(class: u32, code: &mut Vec<W<'static>>) {
    field(class, LIMIT, 0, code);
    field(class, POSITION, 0, code);
    code.push(W::I32Sub);
}

fn alter_flags(
    class: u32,
    operation: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(0), cast(class)]);
    field(class, FLAGS, 0, code);
    code.extend(operation);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: FLAGS,
    });
}
