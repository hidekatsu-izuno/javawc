use super::*;

pub(in crate::wasm::bytecode) const ARRAY: u32 = READER_FIELDS;
pub(in crate::wasm::bytecode) const POSITION: u32 = ARRAY + 1;
pub(in crate::wasm::bytecode) const LIMIT: u32 = ARRAY + 2;
pub(in crate::wasm::bytecode) const MARK: u32 = ARRAY + 3;
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, ValType::I32, ValType::I32];

#[derive(Clone, Copy)]
pub(super) enum Op {
    Init(bool),
    Read,
    ReadOne(bool),
    ReadBuffer,
    Skip,
    Ready,
    MarkSupported,
    Mark,
    Reset,
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let body = code.len();
        let (params, result, locals) = match self {
            Self::Init(range) => return init(range, class, linker, code),
            Self::Read => {
                string_reader_range(class, Some(LIMIT), linker, code)?;
                (
                    4,
                    Some(ValType::I32),
                    vec![PAYLOAD, ValType::I32, ValType::I32],
                )
            }
            Self::MarkSupported => {
                code.push(W::I32Const(1));
                return Ok(Vec::new());
            }
            _ => {
                field(class, ARRAY, 0, code);
                check_open(linker, code);
                match self {
                    Self::ReadOne(string) => {
                        read_one(class, string, linker, code)?;
                        (1, Some(ValType::I32), vec![ValType::I32])
                    }
                    Self::ReadBuffer => {
                        read_buffer(class, linker, code)?;
                        (2, Some(ValType::I32), vec![ValType::I32; 2])
                    }
                    Self::Skip => {
                        skip(class, code);
                        (2, Some(ValType::I64), vec![ValType::I64])
                    }
                    Self::Ready => {
                        field(class, POSITION, 0, code);
                        field(class, LIMIT, 0, code);
                        code.push(W::I32LtS);
                        (1, Some(ValType::I32), Vec::new())
                    }
                    Self::Mark | Self::Reset => {
                        let (target, source) = if matches!(self, Self::Mark) {
                            (MARK, POSITION)
                        } else {
                            (POSITION, MARK)
                        };
                        receiver(class, code);
                        field(class, source, 0, code);
                        code.push(set(class, target));
                        (
                            if matches!(self, Self::Mark) { 2 } else { 1 },
                            None,
                            Vec::new(),
                        )
                    }
                    _ => unreachable!(),
                }
            }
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

pub(super) fn ensure_open<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalGet(local));
    check_open(linker, code);
}

fn check_open<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    let message = super::super::concat::word("Stream closed", linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IOException),
        W::Call(message),
        code,
    );
    code.push(W::End);
}

fn receiver(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(class)]);
}

fn set(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}

fn init<R: Read + Seek>(
    range: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let length = if range { 4 } else { 2 };
    let chars = linker.classes.load("[C")?;
    if range {
        code.extend([
            W::LocalGet(2),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IllegalArgumentException, linker, code);
        code.push(W::End);
    }
    nonnull(1, linker, code);
    set_reader_lock(class, 0, code);
    code.extend([
        W::LocalGet(1),
        cast(chars),
        W::ArrayLen,
        W::LocalSet(length),
    ]);
    if range {
        const END: u32 = 5;
        code.extend([
            W::LocalGet(2),
            W::LocalGet(length),
            W::I32GtU,
            W::LocalGet(3),
            W::I32Const(0),
            W::I32LtS,
            W::I32Or,
            W::LocalGet(2),
            W::LocalGet(3),
            W::I32Add,
            W::LocalTee(END),
            W::I32Const(0),
            W::I32LtS,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IllegalArgumentException, linker, code);
        code.push(W::End);
        for slot in [POSITION, MARK] {
            receiver(class, code);
            code.extend([W::LocalGet(2), set(class, slot)]);
        }
        code.extend([
            W::LocalGet(END),
            W::LocalGet(length),
            W::LocalGet(END),
            W::LocalGet(length),
            W::I32LtU,
            W::Select,
            W::LocalSet(length),
        ]);
    }
    receiver(class, code);
    code.extend([W::LocalGet(1), set(class, ARRAY)]);
    receiver(class, code);
    code.extend([W::LocalGet(length), set(class, LIMIT)]);
    Ok(vec![ValType::I32; if range { 2 } else { 1 }])
}

// Both readers store a char array followed by a cursor. StringReader's
// limit is the array length, while CharArrayReader may expose just a slice.
fn read_one<R: Read + Seek>(
    class: u32,
    string: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const INDEX: u32 = 1;
    let chars = linker.classes.load("[C")?;
    field(class, POSITION, 0, code);
    code.push(W::LocalTee(INDEX));
    if string {
        field(class, ARRAY, 0, code);
        code.extend([cast(chars), W::ArrayLen]);
    } else {
        field(class, LIMIT, 0, code);
    }
    code.extend([
        W::I32GeS,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::Return,
        W::End,
    ]);
    receiver(class, code);
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        set(class, POSITION),
    ]);
    if !string {
        // buf[pos++] increments pos even if the array access fails.
        code.push(W::LocalGet(INDEX));
        field(class, ARRAY, 0, code);
        code.extend([cast(chars), W::ArrayLen, W::I32GeU, W::If(BlockType::Empty)]);
        throw(Builtin::ArrayIndexOutOfBoundsException, linker, code);
        code.push(W::End);
    }
    field(class, ARRAY, 0, code);
    code.extend([cast(chars), W::LocalGet(INDEX), W::ArrayGetU(chars)]);
    Ok(())
}

fn read_buffer<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const COUNT: u32 = 2;
    const SPACE: u32 = 3;
    let buffer = Builtin::Nio(crate::wasm::bytecode::nio::Class::CharBuffer);
    let remaining = virtual_call(buffer, "remaining", "()I", linker)?;
    let put = virtual_call(buffer, "put", "([CII)Ljava/nio/CharBuffer;", linker)?;
    // CharArrayReader checks EOF before accessing the destination.
    field(class, LIMIT, 0, code);
    field(class, POSITION, 0, code);
    code.extend([
        W::I32Sub,
        W::LocalTee(COUNT),
        W::I32Const(0),
        W::I32LeS,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::Return,
        W::End,
    ]);
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::Call(remaining),
        W::LocalSet(SPACE),
        W::LocalGet(SPACE),
        W::LocalGet(COUNT),
        W::LocalGet(SPACE),
        W::LocalGet(COUNT),
        W::I32LtS,
        W::Select,
        W::LocalSet(COUNT),
        W::LocalGet(1),
    ]);
    field(class, ARRAY, 0, code);
    field(class, POSITION, 0, code);
    code.extend([W::LocalGet(COUNT), W::Call(put), W::Drop]);
    // Advance only when the destination accepted the characters.
    receiver(class, code);
    field(class, POSITION, 0, code);
    code.extend([
        W::LocalGet(COUNT),
        W::I32Add,
        set(class, POSITION),
        W::LocalGet(COUNT),
    ]);
    Ok(())
}

fn skip(class: u32, code: &mut Vec<W<'static>>) {
    const AVAILABLE: u32 = 2;
    code.extend([
        W::LocalGet(1),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
        W::I64Const(0),
        W::Return,
        W::End,
    ]);
    field(class, LIMIT, 0, code);
    field(class, POSITION, 0, code);
    code.extend([
        W::I32Sub,
        W::I64ExtendI32S,
        W::LocalTee(AVAILABLE),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
        W::I64Const(0),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(AVAILABLE),
        W::LocalGet(1),
        W::LocalGet(AVAILABLE),
        W::I64LtU,
        W::Select,
        W::LocalSet(1),
    ]);
    receiver(class, code);
    field(class, POSITION, 0, code);
    code.extend([
        W::LocalGet(1),
        W::I32WrapI64,
        W::I32Add,
        set(class, POSITION),
        W::LocalGet(1),
    ]);
}
