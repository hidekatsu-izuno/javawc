//! Buffered UTF-16 reads over an ordinary Java Reader.

mod lines;

use super::*;
use crate::{
    java::classfile::{BRIDGE, PRIVATE, SYNTHETIC},
    wasm::bytecode::{classes::OBJECT, concat::word, link::NULL_REF},
};

const READER: Builtin = Builtin::Document(CharacterReader);
const BUFFERED: Builtin = Builtin::Document(BufferedReader);
const READ: &str = "([CII)I";
const DEFAULT_CAPACITY: i32 = 8192;
const SOURCE: u32 = READER_FIELDS;
const BUFFER: u32 = SOURCE + 1;
const END: u32 = SOURCE + 2;
const POSITION: u32 = SOURCE + 3;
const MARK: u32 = SOURCE + 4;
const LIMIT: u32 = SOURCE + 5;
pub(super) const SKIP_LF: u32 = SOURCE + 6;
const MARKED_SKIP_LF: u32 = SOURCE + 7;
const UNMARKED: i32 = -1;
const INVALID_MARK: i32 = -2;
const LF: i32 = b'\n' as i32;
const CR: i32 = b'\r' as i32;

pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init(bool),
    Fill,
    ReadOne,
    ReadChunk,
    ReadRange,
    ReadLine,
    Skip,
    Ready,
    MarkSupported,
    Mark,
    Reset,
    Close,
    Lines,
    HasNext,
    Next(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (BufferedReader, "<init>", "(Ljava/io/Reader;)V" | "(Ljava/io/Reader;I)V") => Self::Init(descriptor == "(Ljava/io/Reader;I)V"),
        (BufferedReader, "fill", "()V") => Self::Fill,
        (BufferedReader, "read1", READ) => Self::ReadChunk,
        (BufferedReader, "read", "()I") => Self::ReadOne,
        (BufferedReader, "read", READ) => Self::ReadRange,
        (BufferedReader, "readLine", "()Ljava/lang/String;") => Self::ReadLine,
        (BufferedReader, "skip", "(J)J") => Self::Skip,
        (BufferedReader, "ready", "()Z") => Self::Ready,
        (BufferedReader, "markSupported", "()Z") => Self::MarkSupported,
        (BufferedReader, "mark", "(I)V") => Self::Mark,
        (BufferedReader, "reset", "()V") => Self::Reset,
        (BufferedReader, "close", "()V") => Self::Close,
        (BufferedReader, "lines", "()Ljava/util/stream/Stream;") => Self::Lines,
        (BufferedReaderLines, "hasNext", "()Z") => Self::HasNext,
        (BufferedReaderLines, "next", "()Ljava/lang/String;" | "()Ljava/lang/Object;") => Self::Next(descriptor == "()Ljava/lang/Object;"),
    }

    pub fn flags(self) -> u16 {
        match self {
            Self::Fill | Self::ReadChunk => PRIVATE,
            Self::Next(true) => PUBLIC | BRIDGE | SYNTHETIC,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Lines => return lines::stream(linker, code),
            Self::HasNext => return lines::has_next(class, linker, code),
            Self::Next(_) => return lines::next(class, linker, code),
            _ => {}
        }
        let storage = Storage {
            class,
            chars: linker.classes.load("[C")?,
        };
        match self {
            Self::Init(explicit) => {
                if linker.classes.target_release() == 21 {
                    code.extend([W::LocalGet(1), W::RefIsNull]);
                    reject(
                        Builtin::NullPointerException,
                        r#"Cannot invoke "Object.getClass()" because "in" is null"#,
                        linker,
                        code,
                    );
                } else {
                    nonnull(1, linker, code);
                }
                if explicit {
                    code.extend([W::LocalGet(2), W::I32Const(0), W::I32LeS]);
                    reject(
                        Builtin::IllegalArgumentException,
                        "Buffer size <= 0",
                        linker,
                        code,
                    );
                }
                storage.set(SOURCE, [W::LocalGet(1)], code);
                set_reader_lock(class, 1, code);
                storage.set(
                    BUFFER,
                    [
                        if explicit {
                            W::LocalGet(2)
                        } else {
                            W::I32Const(DEFAULT_CAPACITY)
                        },
                        W::ArrayNewDefault(storage.chars),
                    ],
                    code,
                );
                storage.set(MARK, [W::I32Const(UNMARKED)], code);
                return Ok(Vec::new());
            }
            Self::MarkSupported => {
                code.push(W::I32Const(1));
                return Ok(Vec::new());
            }
            Self::Fill => return storage.fill(linker, code),
            Self::ReadChunk => return storage.read_chunk(linker, code),
            Self::Skip => {
                code.extend([W::LocalGet(1), W::I64Const(0), W::I64LtS]);
                reject(
                    Builtin::IllegalArgumentException,
                    "skip value is negative",
                    linker,
                    code,
                );
            }
            Self::Mark => {
                code.extend([W::LocalGet(1), W::I32Const(0), W::I32LtS]);
                reject(
                    Builtin::IllegalArgumentException,
                    "Read-ahead limit < 0",
                    linker,
                    code,
                );
            }
            _ => {}
        }
        let body = code.len();
        if !matches!(self, Self::Close) {
            storage.get(SOURCE, code);
            code.push(W::RefIsNull);
            reject(Builtin::IOException, "Stream closed", linker, code);
        }
        let (params, result, locals) = match self {
            Self::ReadOne => (1, Some(ValType::I32), storage.read_one(linker, code)?),
            Self::ReadRange => (4, Some(ValType::I32), storage.read_range(linker, code)?),
            Self::ReadLine => (
                1,
                Some(PAYLOAD),
                storage.read_line(1, None, |_, _| {}, linker, code)?,
            ),
            Self::Skip => (2, Some(ValType::I64), storage.skip(linker, code)?),
            Self::Ready => (1, Some(ValType::I32), storage.ready(linker, code)?),
            Self::Mark => {
                storage.set(LIMIT, [W::LocalGet(1)], code);
                storage.copy_state(MARK, POSITION, code);
                storage.copy_state(MARKED_SKIP_LF, SKIP_LF, code);
                (2, None, Vec::new())
            }
            Self::Reset => {
                storage.get(MARK, code);
                code.extend([W::I32Const(INVALID_MARK), W::I32Eq]);
                reject(Builtin::IOException, "Mark invalid", linker, code);
                storage.get(MARK, code);
                code.extend([W::I32Const(UNMARKED), W::I32Eq]);
                reject(Builtin::IOException, "Stream not marked", linker, code);
                storage.copy_state(POSITION, MARK, code);
                storage.copy_state(SKIP_LF, MARKED_SKIP_LF, code);
                (1, None, Vec::new())
            }
            Self::Close => (1, None, storage.close(linker, code)?),
            _ => unreachable!("BufferedReader synchronized operation"),
        };
        Ok(input_reader::synchronize(
            body,
            params,
            result,
            locals,
            reader_lock(class),
            linker,
            code,
        ))
    }
}

pub(super) fn tracked_line<R: Read + Seek>(
    first: u32,
    extra_skip: u32,
    finish_line: impl FnMut(bool, &mut Vec<W<'static>>),
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let storage = Storage {
        class: linker.classes.load_builtin(BUFFERED),
        chars: linker.classes.load("[C")?,
    };
    storage.get(SOURCE, code);
    code.push(W::RefIsNull);
    reject(Builtin::IOException, "Stream closed", linker, code);
    storage.read_line(first, Some(extra_skip), finish_line, linker, code)
}

#[derive(Clone, Copy)]
struct Storage {
    class: u32,
    chars: u32,
}

impl Storage {
    fn get(self, member: u32, code: &mut Vec<W<'static>>) {
        field(self.class, member, 0, code);
    }

    fn set(
        self,
        member: u32,
        value: impl IntoIterator<Item = W<'static>>,
        code: &mut Vec<W<'static>>,
    ) {
        code.extend([W::LocalGet(0), cast(self.class)]);
        code.extend(value);
        code.push(W::StructSet {
            struct_type_index: self.class,
            field_index: member,
        });
    }

    fn copy_state(self, to: u32, from: u32, code: &mut Vec<W<'static>>) {
        let mut value = Vec::new();
        self.get(from, &mut value);
        self.set(to, value, code);
    }

    fn buffer(self, code: &mut Vec<W<'static>>) {
        self.get(BUFFER, code);
        code.push(cast(self.chars));
    }

    fn available(self, code: &mut Vec<W<'static>>) {
        self.get(POSITION, code);
        self.get(END, code);
        code.push(W::I32LtS);
    }

    fn char_at(self, index: Option<u32>, code: &mut Vec<W<'static>>) {
        self.buffer(code);
        if let Some(index) = index {
            code.push(W::LocalGet(index));
        } else {
            self.get(POSITION, code);
        }
        code.push(W::ArrayGetU(self.chars));
    }

    fn advance(self, count: W<'static>, code: &mut Vec<W<'static>>) {
        let mut value = Vec::new();
        self.get(POSITION, &mut value);
        value.extend([count, W::I32Add]);
        self.set(POSITION, value, code);
    }

    fn fill<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        const OFFSET: u32 = 1;
        const MARKED_AT: u32 = 2;
        const DELTA: u32 = 3;
        const READ_COUNT: u32 = 4;
        const NEW_BUFFER: u32 = 5;

        self.get(MARK, code);
        code.extend([
            W::LocalTee(MARKED_AT),
            W::I32Const(0),
            W::I32GeS,
            W::If(BlockType::Empty),
        ]);
        self.get(POSITION, code);
        code.extend([W::LocalGet(MARKED_AT), W::I32Sub, W::LocalTee(DELTA)]);
        self.get(LIMIT, code);
        code.extend([W::I32GeS, W::If(BlockType::Empty)]);
        self.set(MARK, [W::I32Const(INVALID_MARK)], code);
        self.set(LIMIT, [W::I32Const(0)], code);
        code.push(W::Else);
        self.get(LIMIT, code);
        self.buffer(code);
        code.extend([W::ArrayLen, W::I32GtS, W::If(BlockType::Result(PAYLOAD))]);
        self.get(LIMIT, code);
        code.extend([W::ArrayNewDefault(self.chars), W::Else]);
        self.get(BUFFER, code);
        code.extend([
            W::End,
            W::LocalTee(NEW_BUFFER),
            cast(self.chars),
            W::I32Const(0),
        ]);
        self.buffer(code);
        code.extend([
            W::LocalGet(MARKED_AT),
            W::LocalGet(DELTA),
            W::ArrayCopy {
                array_type_index_dst: self.chars,
                array_type_index_src: self.chars,
            },
        ]);
        self.set(BUFFER, [W::LocalGet(NEW_BUFFER)], code);
        self.set(MARK, [W::I32Const(0)], code);
        self.set(POSITION, [W::LocalGet(DELTA)], code);
        self.set(END, [W::LocalGet(DELTA)], code);
        code.extend([W::LocalGet(DELTA), W::LocalSet(OFFSET), W::End, W::End]);
        let read = virtual_call(READER, "read", READ, linker)?;
        code.push(W::Loop(BlockType::Empty));
        self.get(SOURCE, code);
        self.get(BUFFER, code);
        code.push(W::LocalGet(OFFSET));
        self.buffer(code);
        code.extend([
            W::ArrayLen,
            W::LocalGet(OFFSET),
            W::I32Sub,
            W::Call(read),
            W::LocalTee(READ_COUNT),
            W::I32Eqz,
            W::BrIf(0),
            W::End,
            W::LocalGet(READ_COUNT),
            W::I32Const(0),
            W::I32GtS,
            W::If(BlockType::Empty),
        ]);
        self.set(POSITION, [W::LocalGet(OFFSET)], code);
        self.set(
            END,
            [W::LocalGet(OFFSET), W::LocalGet(READ_COUNT), W::I32Add],
            code,
        );
        code.push(W::End);
        Ok(vec![
            ValType::I32,
            ValType::I32,
            ValType::I32,
            ValType::I32,
            PAYLOAD,
        ])
    }

    fn prepare<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        self.prepare_with_skip(None, linker, code)
    }

    fn prepare_with_skip<R: Read + Seek>(
        self,
        extra_skip: Option<u32>,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let fill = private(self.class, "fill", "()V", linker)?;
        code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
        self.available(code);
        code.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(fill),
        ]);
        self.available(code);
        code.extend([W::I32Eqz, W::BrIf(2), W::End]);
        self.get(SKIP_LF, code);
        if let Some(extra) = extra_skip {
            code.extend([W::LocalGet(extra), W::I32Or]);
        }
        code.push(W::If(BlockType::Empty));
        if let Some(extra) = extra_skip {
            code.extend([W::I32Const(0), W::LocalSet(extra)]);
        }
        self.set(SKIP_LF, [W::I32Const(0)], code);
        self.char_at(None, code);
        code.extend([W::I32Const(LF), W::I32Eq, W::If(BlockType::Empty)]);
        self.advance(W::I32Const(1), code);
        code.extend([W::Br(2), W::End, W::End, W::Br(1), W::End, W::End]);
        Ok(())
    }

    fn read_one<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        self.prepare(linker, code)?;
        self.available(code);
        code.push(W::If(BlockType::Result(ValType::I32)));
        self.char_at(None, code);
        self.advance(W::I32Const(1), code);
        code.extend([W::Else, W::I32Const(-1), W::End]);
        Ok(Vec::new())
    }

    fn read_chunk<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        const COUNT: u32 = 4;
        self.available(code);
        code.push(W::I32Eqz);
        self.buffer(code);
        code.extend([W::ArrayLen, W::LocalGet(3), W::I32LeS, W::I32And]);
        self.get(MARK, code);
        code.extend([W::I32Const(0), W::I32LtS, W::I32And]);
        self.get(SKIP_LF, code);
        code.extend([W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
        self.get(SOURCE, code);
        code.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(3),
            W::Call(virtual_call(READER, "read", READ, linker)?),
            W::Return,
            W::End,
        ]);
        self.prepare(linker, code)?;
        self.available(code);
        code.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::Return,
            W::End,
        ]);
        self.get(END, code);
        self.get(POSITION, code);
        code.extend([W::I32Sub, W::LocalSet(COUNT)]);
        code.extend([
            W::LocalGet(COUNT),
            W::LocalGet(3),
            W::LocalGet(COUNT),
            W::LocalGet(3),
            W::I32LtS,
            W::Select,
            W::LocalSet(COUNT),
            W::LocalGet(1),
            cast(self.chars),
            W::LocalGet(2),
        ]);
        self.buffer(code);
        self.get(POSITION, code);
        code.extend([
            W::LocalGet(COUNT),
            W::ArrayCopy {
                array_type_index_dst: self.chars,
                array_type_index_src: self.chars,
            },
        ]);
        self.advance(W::LocalGet(COUNT), code);
        code.push(W::LocalGet(COUNT));
        Ok(vec![ValType::I32])
    }

    fn read_range<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        const COUNT: u32 = 4;
        const MORE: u32 = 5;
        nonnull(1, linker, code);
        if linker.classes.target_release() >= 17 {
            let check = linker.call(
                OBJECT,
                &reference(Builtin::Objects, "checkFromIndexSize", "(III)I"),
                false,
            )?;
            code.extend([
                W::LocalGet(2),
                W::LocalGet(3),
                W::LocalGet(1),
                cast(self.chars),
                W::ArrayLen,
                W::Call(check),
                W::Drop,
            ]);
        } else {
            code.extend([
                W::LocalGet(2),
                W::LocalGet(3),
                W::I32Or,
                W::I32Const(0),
                W::I32LtS,
                W::LocalGet(2),
                W::LocalGet(1),
                cast(self.chars),
                W::ArrayLen,
                W::LocalGet(3),
                W::I32Sub,
                W::I32GtS,
                W::I32Or,
                W::If(BlockType::Empty),
            ]);
            throw(Builtin::IndexOutOfBoundsException, linker, code);
            code.push(W::End);
        }
        let read = private(self.class, "read1", READ, linker)?;
        let ready = virtual_call(READER, "ready", "()Z", linker)?;
        code.extend([
            W::LocalGet(3),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(3),
            W::Call(read),
            W::LocalTee(COUNT),
            W::I32Const(0),
            W::I32LeS,
            W::If(BlockType::Empty),
            W::LocalGet(COUNT),
            W::Return,
            W::End,
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(COUNT),
            W::LocalGet(3),
            W::I32GeS,
            W::BrIf(1),
        ]);
        self.get(SOURCE, code);
        code.extend([
            W::Call(ready),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(COUNT),
            W::I32Add,
            W::LocalGet(3),
            W::LocalGet(COUNT),
            W::I32Sub,
            W::Call(read),
            W::LocalTee(MORE),
            W::I32Const(0),
            W::I32LeS,
            W::BrIf(1),
            W::LocalGet(COUNT),
            W::LocalGet(MORE),
            W::I32Add,
            W::LocalSet(COUNT),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(COUNT),
        ]);
        Ok(vec![ValType::I32; 2])
    }

    fn read_line<R: Read + Seek>(
        self,
        first: u32,
        extra_skip: Option<u32>,
        mut finish_line: impl FnMut(bool, &mut Vec<W<'static>>),
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let builder = first;
        let start = first + 1;
        let scan = first + 2;
        let character = first + 3;
        let delimiter = first + 4;
        let text = first + 5;
        const STRING: &str = "()Ljava/lang/String;";

        let builder_class = linker.builtin_instance(Builtin::StringBuilder);
        let string = linker.runtime_string();
        let new_builder = linker
            .construct(
                self.class,
                &reference(Builtin::StringBuilder, "<init>", "()V"),
                builder_class,
                builder_class,
            )?
            .expect("StringBuilder constructor");
        let from_chars = linker
            .construct(
                self.class,
                &reference(Builtin::String, "<init>", "([CII)V"),
                string,
                string,
            )?
            .expect("String character-range constructor");
        let append = virtual_call(
            Builtin::StringBuilder,
            "append",
            "([CII)Ljava/lang/StringBuilder;",
            linker,
        )?;
        let finish = virtual_call(Builtin::StringBuilder, "toString", STRING, linker)?;

        code.push(W::Loop(BlockType::Empty));
        self.prepare_with_skip(extra_skip, linker, code)?;
        self.available(code);
        code.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(builder),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::RefNull(NULL_REF),
            W::Else,
            W::LocalGet(builder),
            W::Call(finish),
            W::End,
        ]);
        finish_line(false, code);
        code.extend([W::Return, W::End]);
        self.get(POSITION, code);
        code.extend([W::LocalTee(start), W::LocalSet(scan)]);
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(scan),
        ]);
        self.get(END, code);
        code.extend([W::I32GeS, W::BrIf(1)]);
        self.char_at(Some(scan), code);
        code.extend([
            W::LocalTee(character),
            W::I32Const(LF),
            W::I32Eq,
            W::LocalGet(character),
            W::I32Const(CR),
            W::I32Eq,
            W::I32Or,
            W::BrIf(1),
            W::LocalGet(scan),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(scan),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(scan),
        ]);
        self.get(END, code);
        code.extend([W::I32LtS, W::LocalSet(delimiter)]);
        self.set(
            POSITION,
            [W::LocalGet(scan), W::LocalGet(delimiter), W::I32Add],
            code,
        );
        code.extend([W::LocalGet(delimiter), W::If(BlockType::Empty)]);
        self.set(
            SKIP_LF,
            [W::LocalGet(character), W::I32Const(CR), W::I32Eq],
            code,
        );
        code.extend([
            W::LocalGet(builder),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::StructNewDefault(string),
            W::LocalTee(text),
        ]);
        self.get(BUFFER, code);
        code.extend([
            W::LocalGet(start),
            W::LocalGet(scan),
            W::LocalGet(start),
            W::I32Sub,
            W::Call(from_chars),
            W::LocalGet(text),
        ]);
        finish_line(true, code);
        code.extend([W::Return, W::End, W::End]);
        code.extend([
            W::LocalGet(builder),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::StructNewDefault(builder_class),
            W::LocalTee(builder),
            W::Call(new_builder),
            W::End,
            W::LocalGet(builder),
        ]);
        self.get(BUFFER, code);
        code.extend([
            W::LocalGet(start),
            W::LocalGet(scan),
            W::LocalGet(start),
            W::I32Sub,
            W::Call(append),
            W::Drop,
            W::LocalGet(delimiter),
            W::If(BlockType::Empty),
            W::LocalGet(builder),
            W::Call(finish),
        ]);
        finish_line(true, code);
        code.extend([W::Return, W::End, W::Br(0), W::End, W::Unreachable]);
        Ok(vec![
            PAYLOAD,
            ValType::I32,
            ValType::I32,
            ValType::I32,
            ValType::I32,
            PAYLOAD,
        ])
    }

    fn skip<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        const REMAINING: u32 = 2;
        const COUNT: u32 = 3;
        code.extend([
            W::LocalGet(1),
            W::LocalSet(REMAINING),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
        ]);
        code.extend([W::LocalGet(REMAINING), W::I64Eqz, W::BrIf(1)]);
        self.prepare(linker, code)?;
        self.available(code);
        code.extend([W::I32Eqz, W::BrIf(1)]);
        self.get(END, code);
        self.get(POSITION, code);
        code.extend([
            W::I32Sub,
            W::LocalSet(COUNT),
            W::LocalGet(COUNT),
            W::LocalGet(REMAINING),
            W::I32WrapI64,
            W::LocalGet(COUNT),
            W::I64ExtendI32U,
            W::LocalGet(REMAINING),
            W::I64LtU,
            W::Select,
            W::LocalSet(COUNT),
        ]);
        self.advance(W::LocalGet(COUNT), code);
        code.extend([
            W::LocalGet(REMAINING),
            W::LocalGet(COUNT),
            W::I64ExtendI32U,
            W::I64Sub,
            W::LocalSet(REMAINING),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(1),
            W::LocalGet(REMAINING),
            W::I64Sub,
        ]);
        Ok(vec![ValType::I64, ValType::I32])
    }

    fn ready<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let ready = virtual_call(READER, "ready", "()Z", linker)?;
        let fill = private(self.class, "fill", "()V", linker)?;
        self.get(SKIP_LF, code);
        code.push(W::If(BlockType::Empty));
        self.available(code);
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        self.get(SOURCE, code);
        code.extend([
            W::Call(ready),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(fill),
            W::End,
            W::End,
        ]);
        self.available(code);
        code.push(W::If(BlockType::Empty));
        self.char_at(None, code);
        code.extend([W::I32Const(LF), W::I32Eq, W::If(BlockType::Empty)]);
        self.advance(W::I32Const(1), code);
        code.push(W::End);
        self.set(SKIP_LF, [W::I32Const(0)], code);
        code.extend([W::End, W::End]);
        self.available(code);
        code.extend([
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
        ]);
        self.get(SOURCE, code);
        code.extend([W::Call(ready), W::End]);
        Ok(Vec::new())
    }

    fn close<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        const DELEGATE: u32 = 1;
        const FAILURE: u32 = 2;
        let close = virtual_call(READER, "close", "()V", linker)?;
        self.get(SOURCE, code);
        code.extend([
            W::LocalTee(DELEGATE),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
        code.push(W::Block(BlockType::Empty));
        exceptions::open_catch(code);
        code.extend([W::LocalGet(DELEGATE), W::Call(close), W::Br(2)]);
        exceptions::close_catch(code);
        code.extend([W::LocalSet(FAILURE), W::End]);
        self.set(SOURCE, [W::RefNull(NULL_REF)], code);
        self.set(BUFFER, [W::RefNull(NULL_REF)], code);
        code.extend([
            W::LocalGet(FAILURE),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(FAILURE),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
        Ok(vec![PAYLOAD, PAYLOAD])
    }
}

fn reject<R: Read + Seek>(
    exception: Builtin,
    text: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    let class = linker.exception(exception);
    exceptions::throw_new_with_message(class, W::Call(word(text, linker)), code);
    code.push(W::End);
}

fn reference(owner: Builtin, name: &str, descriptor: &str) -> MethodRef {
    MethodRef {
        class: owner.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    }
}

fn private<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker
        .special_call(class, &reference(BUFFERED, name, descriptor), false)
        .map(|(function, _)| function)
}
