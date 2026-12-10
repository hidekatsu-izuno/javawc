//! Reader.of retains the supplied CharSequence and its virtual operations.

use super::*;
use crate::wasm::bytecode::{concat::word, language};

const SEQUENCE: Builtin = Builtin::Language(language::Class::CharSequence);
const SOURCE: u32 = READER_FIELDS + 1;
const NEXT: u32 = SOURCE + 1;
const MARK: u32 = SOURCE + 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) enum Method {
    Create,
    Read,
    ReadRange,
    ReadAll(bool),
    Skip,
    Ready,
    MarkSupported,
    Mark,
    Reset,
    Close,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::documents) fn] class, name, descriptor => Self;
        (CharacterReader, "of", "(Ljava/lang/CharSequence;)Ljava/io/Reader;") => Self::Create,
        (SequenceReader, "read", "()I") => Self::Read,
        (SequenceReader, "read", READ) => Self::ReadRange,
        (SequenceReader, "readAllAsString", STRING) => Self::ReadAll(false),
        (SequenceReader, "readAllLines", LINES) => Self::ReadAll(true),
        (SequenceReader, "skip", "(J)J") => Self::Skip,
        (SequenceReader, "ready", "()Z") => Self::Ready,
        (SequenceReader, "markSupported", "()Z") => Self::MarkSupported,
        (SequenceReader, "mark", "(I)V") => Self::Mark,
        (SequenceReader, "reset", "()V") => Self::Reset,
        (SequenceReader, "close", "()V") => Self::Close,
    }

    pub(in crate::wasm::bytecode::documents) fn flags(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Create) {
                STATIC
            } else {
                0
            }
    }

    pub(in crate::wasm::bytecode::documents) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Create => {
                nonnull(0, linker, code);
                let reader = instance(SequenceReader, linker);
                code.extend([
                    W::StructNewDefault(reader),
                    W::LocalTee(1),
                    cast(reader),
                    W::LocalGet(0),
                    W::StructSet {
                        struct_type_index: reader,
                        field_index: SOURCE,
                    },
                ]);
                code.extend([W::LocalGet(1), cast(reader), W::LocalGet(1)]);
                code.push(W::StructSet {
                    struct_type_index: reader,
                    field_index: READER_LOCK,
                });
                code.push(W::LocalGet(1));
                return Ok(vec![PAYLOAD]);
            }
            Self::MarkSupported => {
                code.push(W::I32Const(1));
                return Ok(Vec::new());
            }
            Self::Close => {
                store(class, CLOSED, [W::I32Const(1)], code);
                return Ok(Vec::new());
            }
            Self::Mark => {
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IllegalArgumentException),
                    W::Call(word("Read-ahead limit < 0", linker)),
                    code,
                );
                code.push(W::End);
            }
            _ => {}
        }
        ensure_open(class, linker, code);
        match self {
            Self::Read => read_one(class, linker, code),
            Self::ReadRange => read_range(class, linker, code),
            Self::ReadAll(lines) => read_all(class, lines, linker, code),
            Self::Skip => skip(class, linker, code),
            Self::Ready => {
                code.push(W::I32Const(1));
                Ok(Vec::new())
            }
            Self::Mark => {
                let mut value = Vec::new();
                field(class, NEXT, 0, &mut value);
                store(class, MARK, value, code);
                Ok(Vec::new())
            }
            Self::Reset => {
                let mut value = Vec::new();
                field(class, MARK, 0, &mut value);
                store(class, NEXT, value, code);
                Ok(Vec::new())
            }
            _ => unreachable!("open sequence reader operation"),
        }
    }
}

fn read_one<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let length = virtual_call(SEQUENCE, "length", "()I", linker)?;
    let at = virtual_call(SEQUENCE, "charAt", "(I)C", linker)?;
    field(class, NEXT, 0, code);
    code.push(W::LocalTee(1));
    field(class, SOURCE, 0, code);
    code.extend([
        W::Call(length),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::Return,
        W::End,
    ]);
    store(
        class,
        NEXT,
        [W::LocalGet(1), W::I32Const(1), W::I32Add],
        code,
    );
    field(class, SOURCE, 0, code);
    code.extend([W::LocalGet(1), W::Call(at)]);
    Ok(vec![ValType::I32])
}

fn read_range<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const START: u32 = 4;
    const AVAILABLE: u32 = 5;
    const COUNT: u32 = 6;
    check_range(class, linker, code)?;
    code.extend([
        W::LocalGet(3),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    let length = virtual_call(SEQUENCE, "length", "()I", linker)?;
    let copy = virtual_call(SEQUENCE, "getChars", "(II[CI)V", linker)?;
    field(class, SOURCE, 0, code);
    code.push(W::Call(length));
    field(class, NEXT, 0, code);
    code.extend([
        W::LocalTee(START),
        W::I32Sub,
        W::LocalTee(AVAILABLE),
        W::I32Const(0),
        W::I32LeS,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::Return,
        W::End,
        W::LocalGet(AVAILABLE),
        W::LocalGet(3),
        W::LocalGet(AVAILABLE),
        W::LocalGet(3),
        W::I32LtS,
        W::Select,
        W::LocalSet(COUNT),
    ]);
    field(class, SOURCE, 0, code);
    code.extend([
        W::LocalGet(START),
        W::LocalGet(START),
        W::LocalGet(COUNT),
        W::I32Add,
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(copy),
    ]);
    advance(class, [W::LocalGet(COUNT)], code);
    code.push(W::LocalGet(COUNT));
    Ok(vec![ValType::I32; 3])
}

fn read_all<R: Read + Seek>(
    class: u32,
    lines: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let length = virtual_call(SEQUENCE, "length", "()I", linker)?;
    let subsequence = virtual_call(
        SEQUENCE,
        "subSequence",
        "(II)Ljava/lang/CharSequence;",
        linker,
    )?;
    let to_string = virtual_call(Builtin::Object, "toString", STRING, linker)?;
    let string_length = virtual_call(Builtin::String, "length", "()I", linker)?;
    field(class, SOURCE, 0, code);
    code.extend([W::Call(length), W::LocalSet(2)]);
    field(class, SOURCE, 0, code);
    field(class, NEXT, 0, code);
    code.extend([
        W::LocalGet(2),
        W::Call(subsequence),
        W::Call(to_string),
        W::LocalSet(1),
    ]);
    advance(class, [W::LocalGet(1), W::Call(string_length)], code);
    code.push(W::LocalGet(1));
    if lines {
        read_lines(class, 1, 3, linker, code)?;
    }
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}

fn skip<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let length = virtual_call(SEQUENCE, "length", "()I", linker)?;
    field(class, NEXT, 0, code);
    field(class, SOURCE, 0, code);
    code.extend([
        W::Call(length),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::I64Const(0),
        W::Return,
        W::End,
    ]);
    field(class, SOURCE, 0, code);
    code.push(W::Call(length));
    field(class, NEXT, 0, code);
    code.extend([
        W::I32Sub,
        W::I64ExtendI32S,
        W::LocalSet(2),
        W::LocalGet(2),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(1),
        W::I64LtS,
        W::Select,
        W::LocalSet(2),
        W::I64Const(0),
    ]);
    field(class, NEXT, 0, code);
    code.extend([
        W::I64ExtendI32S,
        W::I64Sub,
        W::LocalSet(3),
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(2),
        W::LocalGet(3),
        W::I64GtS,
        W::Select,
        W::LocalSet(2),
    ]);
    advance(class, [W::LocalGet(2), W::I32WrapI64], code);
    code.push(W::LocalGet(2));
    Ok(vec![ValType::I64; 2])
}

fn advance(class: u32, count: impl IntoIterator<Item = W<'static>>, code: &mut Vec<W<'static>>) {
    let mut value = Vec::new();
    field(class, NEXT, 0, &mut value);
    value.extend(count);
    value.push(W::I32Add);
    store(class, NEXT, value, code);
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
