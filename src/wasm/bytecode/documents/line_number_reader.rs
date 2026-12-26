//! LineNumberReader's line state over BufferedReader's buffer and lock.

use super::*;

const BUFFERED: Builtin = Builtin::Document(BufferedReader);
const NUMBERED: Builtin = Builtin::Document(LineNumberReader);
const READ: &str = "([CII)I";
const COUNT: u32 = READER_FIELDS + buffered_reader::FIELDS.len() as u32;
const MARKED_COUNT: u32 = COUNT + 1;
// A bulk read exposes CR verbatim. Count a following LF only once, but
// leave it visible to the next read. Only single reads compress CRLF.
const BULK_CR: u32 = COUNT + 2;
const MARKED_BULK_CR: u32 = COUNT + 3;
const PREVIOUS: u32 = COUNT + 4;
const SKIP_BUFFER: u32 = COUNT + 5;
const NONE: i32 = 0;
const CHARACTER: i32 = 1;
const LINE_END: i32 = 2;
const EOF: i32 = 3;
const CR: i32 = b'\r' as i32;
const LF: i32 = b'\n' as i32;

pub(super) const FIELDS: &[ValType] = &[
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
];

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init(bool),
    Number(bool),
    Single,
    Range,
    Line,
    Skip,
    Mark,
    Reset,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (LineNumberReader, "<init>", "(Ljava/io/Reader;)V" | "(Ljava/io/Reader;I)V") =>
            Self::Init(descriptor == "(Ljava/io/Reader;I)V"),
        (LineNumberReader, "getLineNumber", "()I") => Self::Number(false),
        (LineNumberReader, "setLineNumber", "(I)V") => Self::Number(true),
        (LineNumberReader, "read", "()I") => Self::Single,
        (LineNumberReader, "read", READ) => Self::Range,
        (LineNumberReader, "readLine", "()Ljava/lang/String;") => Self::Line,
        (LineNumberReader, "skip", "(J)J") => Self::Skip,
        (LineNumberReader, "mark", "(I)V") => Self::Mark,
        (LineNumberReader, "reset", "()V") => Self::Reset,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let line = State {
            class,
            modern: linker.classes.target_release() >= 17,
        };
        match self {
            Self::Init(size) => {
                let parent = linker.classes.load_builtin(BUFFERED);
                return buffered_reader::Method::Init(size).emit(parent, linker, code);
            }
            Self::Number(true) => {
                line.set(COUNT, [W::LocalGet(1)], code);
                return Ok(Vec::new());
            }
            Self::Number(false) => {
                line.get(COUNT, code);
                return Ok(Vec::new());
            }
            Self::Skip => {
                code.extend([
                    W::LocalGet(1),
                    W::I64Const(0),
                    W::I64LtS,
                    W::If(BlockType::Empty),
                ]);
                let message = super::super::concat::word("skip() value is negative", linker);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IllegalArgumentException),
                    W::Call(message),
                    code,
                );
                code.push(W::End);
            }
            _ => {}
        }
        let body = code.len();
        let (params, result, locals) = match self {
            Self::Single => (1, Some(ValType::I32), line.single(linker, code)?),
            Self::Range => (4, Some(ValType::I32), line.range(linker, code)?),
            Self::Line => (1, Some(PAYLOAD), line.line(linker, code)?),
            Self::Skip => (2, Some(ValType::I64), line.skip(linker, code)?),
            Self::Mark => {
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                line.get(buffered_reader::SKIP_LF, code);
                code.extend([W::I32Add, W::Call(line.parent("mark", "(I)V", linker)?)]);
                line.copy(COUNT, MARKED_COUNT, code);
                line.copy(BULK_CR, MARKED_BULK_CR, code);
                (2, None, Vec::new())
            }
            Self::Reset => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(line.parent("reset", "()V", linker)?),
                ]);
                line.copy(MARKED_COUNT, COUNT, code);
                line.copy(MARKED_BULK_CR, BULK_CR, code);
                (1, None, Vec::new())
            }
            _ => unreachable!("line counter operation"),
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

#[derive(Clone, Copy)]
struct State {
    class: u32,
    modern: bool,
}

impl State {
    fn get(self, index: u32, code: &mut Vec<W<'static>>) {
        field(self.class, index, 0, code);
    }

    fn set(
        self,
        index: u32,
        value: impl IntoIterator<Item = W<'static>>,
        code: &mut Vec<W<'static>>,
    ) {
        code.extend([W::LocalGet(0), cast(self.class)]);
        code.extend(value);
        code.push(W::StructSet {
            struct_type_index: self.class,
            field_index: index,
        });
    }

    fn copy(self, src: u32, dst: u32, code: &mut Vec<W<'static>>) {
        let mut value = Vec::new();
        self.get(src, &mut value);
        self.set(dst, value, code);
    }

    fn increment(self, code: &mut Vec<W<'static>>) {
        let mut value = Vec::new();
        self.get(COUNT, &mut value);
        value.extend([W::I32Const(1), W::I32Add]);
        self.set(COUNT, value, code);
    }

    fn previous(self, state: i32, code: &mut Vec<W<'static>>) {
        if self.modern {
            self.set(PREVIOUS, [W::I32Const(state)], code);
        }
    }

    fn eof(self, code: &mut Vec<W<'static>>) {
        if self.modern {
            self.get(PREVIOUS, code);
            code.extend([W::I32Const(CHARACTER), W::I32Eq, W::If(BlockType::Empty)]);
            self.increment(code);
            code.push(W::End);
            self.previous(EOF, code);
        }
    }

    fn parent<R: Read + Seek>(
        self,
        name: &str,
        descriptor: &str,
        linker: &mut Linker<R>,
    ) -> Result<u32> {
        Ok(linker
            .special_call(
                self.class,
                &MethodRef {
                    class: BUFFERED.name().into(),
                    name: name.into(),
                    descriptor: descriptor.into(),
                },
                false,
            )?
            .0)
    }

    fn single<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        const CURRENT: u32 = 1;
        let read = self.parent("read", "()I", linker)?;
        code.extend([W::LocalGet(0), W::Call(read), W::LocalSet(CURRENT)]);
        self.get(BULK_CR, code);
        self.set(BULK_CR, [W::I32Const(0)], code);
        code.extend([
            W::LocalGet(CURRENT),
            W::I32Const(LF),
            W::I32Eq,
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(CURRENT),
            W::Return,
            W::End,
            W::LocalGet(CURRENT),
            W::I32Const(CR),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        // Let BufferedReader consume the LF for all access paths, including
        // ready(), bulk reads, skip(), and reads across a buffer refill.
        self.set(buffered_reader::SKIP_LF, [W::I32Const(1)], code);
        code.extend([W::I32Const(LF), W::LocalSet(CURRENT), W::End]);
        code.extend([
            W::LocalGet(CURRENT),
            W::I32Const(LF),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        self.increment(code);
        self.previous(LINE_END, code);
        if self.modern {
            code.extend([
                W::Else,
                W::LocalGet(CURRENT),
                W::I32Const(-1),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            self.eof(code);
            code.push(W::Else);
            self.previous(CHARACTER, code);
            code.push(W::End);
        }
        code.extend([W::End, W::LocalGet(CURRENT)]);
        Ok(vec![ValType::I32])
    }

    fn line<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        const EXTRA_SKIP: u32 = 1;
        const RESULT: u32 = 2;
        self.get(BULK_CR, code);
        code.push(W::LocalSet(EXTRA_SKIP));
        let mut locals = vec![ValType::I32, PAYLOAD];
        locals.extend(buffered_reader::tracked_line(
            3,
            EXTRA_SKIP,
            |terminated, code| {
                code.push(W::LocalSet(RESULT));
                self.set(BULK_CR, [W::I32Const(0)], code);
                code.extend([W::LocalGet(RESULT), W::RefIsNull, W::If(BlockType::Empty)]);
                self.eof(code);
                code.push(W::Else);
                self.increment(code);
                self.previous(if terminated { LINE_END } else { EOF }, code);
                code.extend([W::End, W::LocalGet(RESULT)]);
            },
            linker,
            code,
        )?);
        Ok(locals)
    }

    fn range<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        const RECEIVED: u32 = 4;
        const INDEX: u32 = 5;
        const END: u32 = 6;
        const CURRENT: u32 = 7;
        let read = self.parent("read", READ, linker)?;
        let chars = linker.classes.load("[C")?;
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(3),
            W::Call(read),
            W::LocalTee(RECEIVED),
            W::I32Const(0),
            W::I32LeS,
            W::If(BlockType::Empty),
        ]);
        if self.modern {
            code.extend([
                W::LocalGet(RECEIVED),
                W::I32Const(-1),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            self.eof(code);
            code.push(W::End);
        }
        code.extend([
            W::LocalGet(RECEIVED),
            W::Return,
            W::End,
            W::LocalGet(2),
            W::LocalTee(INDEX),
            W::LocalGet(RECEIVED),
            W::I32Add,
            W::LocalSet(END),
            W::Loop(BlockType::Empty),
            W::LocalGet(1),
            cast(chars),
            W::LocalGet(INDEX),
            W::ArrayGetU(chars),
            W::LocalSet(CURRENT),
        ]);
        self.get(BULK_CR, code);
        code.extend([
            W::LocalGet(CURRENT),
            W::I32Const(LF),
            W::I32Eq,
            W::I32And,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        terminator(CURRENT, code);
        code.push(W::If(BlockType::Empty));
        self.increment(code);
        code.extend([W::End, W::End]);
        self.set(
            BULK_CR,
            [W::LocalGet(CURRENT), W::I32Const(CR), W::I32Eq],
            code,
        );
        code.extend([
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalTee(INDEX),
            W::LocalGet(END),
            W::I32LtS,
            W::BrIf(0),
            W::End,
        ]);
        if self.modern {
            let mut value = vec![W::I32Const(LINE_END), W::I32Const(CHARACTER)];
            terminator(CURRENT, &mut value);
            value.push(W::Select);
            self.set(PREVIOUS, value, code);
        }
        code.push(W::LocalGet(RECEIVED));
        Ok(vec![ValType::I32; 4])
    }

    fn skip<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        const LEFT: u32 = 2;
        const CAPACITY: u32 = 3;
        const BUFFER: u32 = 4;
        const AMOUNT: u32 = 5;
        let chars = linker.classes.load("[C")?;
        let read = virtual_call(NUMBERED, "read", READ, linker)?;
        code.extend([
            W::LocalGet(1),
            W::LocalTee(LEFT),
            W::I64Const(8192),
            W::I64GtS,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(8192),
            W::Else,
            W::LocalGet(LEFT),
            W::I32WrapI64,
            W::End,
            W::LocalSet(CAPACITY),
        ]);
        self.get(SKIP_BUFFER, code);
        code.extend([
            W::LocalTee(BUFFER),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
            W::LocalGet(BUFFER),
            cast(chars),
            W::ArrayLen,
            W::LocalGet(CAPACITY),
            W::I32LtU,
            W::End,
            W::If(BlockType::Empty),
        ]);
        self.set(
            SKIP_BUFFER,
            [
                W::LocalGet(CAPACITY),
                W::ArrayNewDefault(chars),
                W::LocalTee(BUFFER),
            ],
            code,
        );
        code.extend([
            W::End,
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(LEFT),
            W::I64Eqz,
            W::BrIf(1),
            W::LocalGet(0),
            W::LocalGet(BUFFER),
            W::I32Const(0),
            W::LocalGet(LEFT),
            W::LocalGet(CAPACITY),
            W::I64ExtendI32U,
            W::I64LtU,
            W::If(BlockType::Result(ValType::I32)),
            W::LocalGet(LEFT),
            W::I32WrapI64,
            W::Else,
            W::LocalGet(CAPACITY),
            W::End,
            W::Call(read),
            W::LocalTee(AMOUNT),
            W::I32Const(-1),
            W::I32Eq,
            W::BrIf(1),
            W::LocalGet(LEFT),
            W::LocalGet(AMOUNT),
            W::I64ExtendI32S,
            W::I64Sub,
            W::LocalSet(LEFT),
            W::Br(0),
            W::End,
            W::End,
        ]);
        if self.modern {
            code.extend([
                W::LocalGet(LEFT),
                W::LocalGet(1),
                W::I64LtS,
                W::If(BlockType::Empty),
            ]);
            self.previous(NONE, code);
            code.push(W::End);
        }
        code.extend([W::LocalGet(1), W::LocalGet(LEFT), W::I64Sub]);
        Ok(vec![ValType::I64, ValType::I32, PAYLOAD, ValType::I32])
    }
}

fn terminator(local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(CR),
        W::I32Eq,
        W::LocalGet(local),
        W::I32Const(LF),
        W::I32Eq,
        W::I32Or,
    ]);
}
