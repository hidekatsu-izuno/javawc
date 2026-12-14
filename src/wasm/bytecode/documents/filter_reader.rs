//! Delegating character readers and a synchronized UTF-16 pushback buffer.
use super::*;
use crate::wasm::bytecode::{concat, instant::static_call, link::NULL_REF, writers};

const IN: u32 = READER_FIELDS;
const BUF: u32 = IN + 1;
const POS: u32 = BUF + 1;
const READER: Builtin = Builtin::Document(CharacterReader);
const RANGE: &str = "([CII)I";
const UNREAD: &str = "([CII)V";
const INIT: &str = "(Ljava/io/Reader;)V";

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init(bool),
    Read,
    Range,
    Ready,
    Skip,
    Mark,
    Supported,
    Reset,
    Close,
    Unread,
    Array,
    UnreadRange,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (FilterReader | PushbackReader, "<init>", INIT) => Self::Init(false),
        (PushbackReader, "<init>", "(Ljava/io/Reader;I)V") => Self::Init(true),
        (FilterReader | PushbackReader, "read", "()I") => Self::Read,
        (FilterReader | PushbackReader, "read", RANGE) => Self::Range,
        (FilterReader | PushbackReader, "ready", "()Z") => Self::Ready,
        (FilterReader | PushbackReader, "skip", "(J)J") => Self::Skip,
        (FilterReader | PushbackReader, "mark", "(I)V") => Self::Mark,
        (FilterReader | PushbackReader, "markSupported", "()Z") => Self::Supported,
        (FilterReader | PushbackReader, "reset", "()V") => Self::Reset,
        (FilterReader | PushbackReader, "close", "()V") => Self::Close,
        (PushbackReader, "unread", "(I)V") => Self::Unread,
        (PushbackReader, "unread", "([C)V") => Self::Array,
        (PushbackReader, "unread", UNREAD) => Self::UnreadRange,
    }

    fn delegate<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let (name, desc, args) = match self {
            Self::Read => ("read", "()I", 0),
            Self::Range => ("read", RANGE, 3),
            Self::Ready => ("ready", "()Z", 0),
            Self::Skip => ("skip", "(J)J", 1),
            Self::Mark => ("mark", "(I)V", 1),
            Self::Supported => ("markSupported", "()Z", 0),
            Self::Reset => ("reset", "()V", 0),
            Self::Close => ("close", "()V", 0),
            _ => unreachable!(),
        };
        field(class, IN, 0, code);
        code.extend((1..=args).map(W::LocalGet));
        code.push(W::Call(virtual_call(READER, name, desc, linker)?));
        Ok(())
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let chars = linker.classes.load("[C")?;
        let this = [W::LocalGet(0), cast(class)];
        let set = |field_index| W::StructSet {
            struct_type_index: class,
            field_index,
        };
        if let Self::Init(explicit) = self {
            if linker.classes.target_release() == 21 {
                writers::check_nonnull(
                    1,
                    "Cannot invoke \"Object.getClass()\"",
                    "in",
                    linker,
                    code,
                );
            } else {
                nonnull(1, linker, code);
            }
            set_reader_lock(class, 1, code);
            code.extend(this.clone());
            code.extend([W::LocalGet(1), set(IN)]);
            if owner == PushbackReader {
                let size = if explicit {
                    W::LocalGet(2)
                } else {
                    W::I32Const(1)
                };
                if explicit {
                    code.extend([
                        size.clone(),
                        W::I32Const(0),
                        W::I32LeS,
                        W::If(BlockType::Empty),
                    ]);
                    fail(Builtin::IllegalArgumentException, "size <= 0", linker, code);
                    code.push(W::End);
                }
                code.extend(this.clone());
                code.extend([size.clone(), W::ArrayNewDefault(chars), set(BUF)]);
                code.extend(this);
                code.extend([size, set(POS)]);
            }
            return Ok(vec![]);
        }
        if owner == FilterReader {
            self.delegate(class, linker, code)?;
            return Ok(vec![]);
        }
        match self {
            Self::Supported => {
                code.push(W::I32Const(0));
                return Ok(vec![]);
            }
            Self::Mark | Self::Reset => {
                fail(
                    Builtin::IOException,
                    "mark/reset not supported",
                    linker,
                    code,
                );
                return Ok(vec![]);
            }
            Self::Array => {
                writers::check_nonnull(1, "Cannot read the array length", "cbuf", linker, code);
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::LocalGet(1),
                    cast(chars),
                    W::ArrayLen,
                    W::Call(virtual_call(
                        Builtin::Document(PushbackReader),
                        "unread",
                        UNREAD,
                        linker,
                    )?),
                ]);
                return Ok(vec![]);
            }
            Self::Skip => {
                code.extend([
                    W::LocalGet(1),
                    W::I64Const(0),
                    W::I64LtS,
                    W::If(BlockType::Empty),
                ]);
                fail(
                    Builtin::IllegalArgumentException,
                    "skip value is negative",
                    linker,
                    code,
                );
                code.push(W::End);
            }
            _ => {}
        }
        let body = code.len();
        if !matches!(self, Self::Close) {
            field(class, BUF, 0, code);
            code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
            fail(Builtin::IOException, "Stream closed", linker, code);
            code.push(W::End);
        }
        let available = |code: &mut Vec<W<'static>>| {
            field(class, BUF, 0, code);
            code.extend([cast(chars), W::ArrayLen]);
            field(class, POS, 0, code);
            code.push(W::I32Sub);
        };
        let advance = |amount: W<'static>, code: &mut Vec<W<'static>>| {
            code.extend(this.clone());
            field(class, POS, 0, code);
            code.extend([amount, W::I32Add, set(POS)]);
        };
        let (params, result, locals) = match self {
            Self::Read | Self::Ready => {
                available(code);
                code.extend([W::I32Const(0), W::I32GtS, W::If(BlockType::Empty)]);
                if matches!(self, Self::Read) {
                    field(class, BUF, 0, code);
                    code.push(cast(chars));
                    field(class, POS, 0, code);
                    check_position(class, chars, linker, code);
                    code.push(W::ArrayGetU(chars));
                    advance(W::I32Const(1), code);
                } else {
                    code.push(W::I32Const(1));
                }
                code.extend([W::Return, W::End]);
                self.delegate(class, linker, code)?;
                (1, Some(ValType::I32), vec![])
            }
            Self::Range => {
                writers::check_nonnull(1, "Cannot read the array length", "cbuf", linker, code);
                if linker.classes.target_release() >= 17 {
                    let check = static_call(
                        class,
                        Builtin::Objects,
                        "checkFromIndexSize",
                        "(III)I",
                        linker,
                    )?;
                    code.extend([
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::LocalGet(1),
                        cast(chars),
                        W::ArrayLen,
                        W::Call(check),
                        W::Drop,
                    ]);
                } else {
                    writers::check_range(1, 2, 3, chars, linker, code);
                }
                code.extend([
                    W::LocalGet(3),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                available(code);
                code.extend([
                    W::LocalTee(4),
                    W::I32Const(0),
                    W::I32GtS,
                    W::If(BlockType::Empty),
                    W::LocalGet(4),
                    W::LocalGet(3),
                    W::I32GtS,
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    W::LocalSet(4),
                    W::End,
                ]);
                field(class, BUF, 0, code);
                field(class, POS, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(4),
                    W::Call(copy(class, linker)?),
                ]);
                advance(W::LocalGet(4), code);
                code.extend([
                    W::LocalGet(2),
                    W::LocalGet(4),
                    W::I32Add,
                    W::LocalSet(2),
                    W::LocalGet(3),
                    W::LocalGet(4),
                    W::I32Sub,
                    W::LocalTee(3),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(4),
                    W::Return,
                    W::End,
                    W::End,
                ]);
                self.delegate(class, linker, code)?;
                code.extend([
                    W::LocalTee(3),
                    W::I32Const(-1),
                    W::I32Eq,
                    W::LocalGet(4),
                    W::I32Const(0),
                    W::I32GtS,
                    W::I32And,
                    W::If(BlockType::Empty),
                    W::LocalGet(4),
                    W::Return,
                    W::End,
                    W::LocalGet(4),
                    W::LocalGet(3),
                    W::I32Add,
                ]);
                (4, Some(ValType::I32), vec![ValType::I32])
            }
            Self::Unread | Self::UnreadRange => {
                let single = matches!(self, Self::Unread);
                let length = if single {
                    W::I32Const(1)
                } else {
                    W::LocalGet(3)
                };
                code.push(length.clone());
                field(class, POS, 0, code);
                code.extend([W::I32GtS, W::If(BlockType::Empty)]);
                fail(
                    Builtin::IOException,
                    "Pushback buffer overflow",
                    linker,
                    code,
                );
                code.push(W::End);
                code.extend(this.clone());
                field(class, POS, 0, code);
                code.extend([length, W::I32Sub, set(POS)]);
                if single {
                    field(class, BUF, 0, code);
                    code.push(cast(chars));
                    field(class, POS, 0, code);
                    check_position(class, chars, linker, code);
                    code.extend([W::LocalGet(1), W::ArraySet(chars)]);
                } else {
                    code.extend([W::LocalGet(1), W::LocalGet(2)]);
                    field(class, BUF, 0, code);
                    field(class, POS, 0, code);
                    code.extend([W::LocalGet(3), W::Call(copy(class, linker)?)]);
                }
                (if single { 2 } else { 4 }, None, vec![])
            }
            Self::Skip => {
                available(code);
                code.extend([
                    W::LocalTee(2),
                    W::I32Const(0),
                    W::I32GtS,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::I64ExtendI32S,
                    W::I64LeS,
                    W::If(BlockType::Empty),
                ]);
                code.extend(this.clone());
                field(class, POS, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::I32WrapI64,
                    W::I32Add,
                    set(POS),
                    W::LocalGet(1),
                    W::Return,
                    W::End,
                ]);
                advance(W::LocalGet(2), code);
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::I64ExtendI32S,
                    W::I64Sub,
                    W::LocalSet(1),
                    W::End,
                    W::LocalGet(2),
                    W::I64ExtendI32S,
                ]);
                self.delegate(class, linker, code)?;
                code.push(W::I64Add);
                (2, Some(ValType::I64), vec![ValType::I32])
            }
            Self::Close => {
                self.delegate(class, linker, code)?;
                code.extend(this);
                code.extend([W::RefNull(NULL_REF), set(BUF)]);
                (1, None, vec![])
            }
            _ => unreachable!(),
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

fn copy<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    static_call(
        class,
        Builtin::System,
        "arraycopy",
        "(Ljava/lang/Object;ILjava/lang/Object;II)V",
        linker,
    )
}

fn fail<R: Read + Seek>(
    error: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    exceptions::throw_new_with_message(
        linker.exception(error),
        W::Call(concat::word(message, linker)),
        code,
    );
}

// A failing unread(array, offset, count) updates pos before System.arraycopy.
// Preserve the Java exception instead of trapping on a later single-unit access.
fn check_position<R: Read + Seek>(
    class: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, POS, 0, code);
    field(class, BUF, 0, code);
    code.extend([cast(chars), W::ArrayLen, W::I32GeU, W::If(BlockType::Empty)]);
    throw(Builtin::ArrayIndexOutOfBoundsException, linker, code);
    code.push(W::End);
}
