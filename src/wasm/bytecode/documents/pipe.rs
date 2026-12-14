//! A bounded Java byte or character pipe using the normal guest monitor and thread state.

use super::*;
use crate::{
    java::classfile::SYNCHRONIZED,
    wasm::bytecode::{concat, crypto, writers},
};

pub(in crate::wasm::bytecode) mod writer;

pub(in crate::wasm::bytecode) const BUFFER: u32 = 0;
pub(in crate::wasm::bytecode) const INPUT: u32 = 1;
pub(in crate::wasm::bytecode) const OUTPUT: u32 = 2;
const CONNECTED: u32 = 3;
const CLOSED_READER: u32 = 4;
const CLOSED_WRITER: u32 = 5;
const READ_SIDE: u32 = 6;
const WRITE_SIDE: u32 = 7;
const BYTE_SOURCE: &str = "(Ljava/io/PipedOutputStream;)V";
const BYTE_SOURCE_SIZE: &str = "(Ljava/io/PipedOutputStream;I)V";
const BYTE_SINK: &str = "(Ljava/io/PipedInputStream;)V";

#[derive(Clone, Copy)]
struct Pipe {
    base: u32,
    array: &'static str,
    receiver: Builtin,
    sender: Builtin,
    sink: &'static str,
}
impl Pipe {
    fn bytes(self) -> bool {
        self.receiver == Builtin::Document(PipedInputStream)
    }
}

const BYTES: Pipe = Pipe {
    base: 0,
    array: "[B",
    receiver: Builtin::Document(PipedInputStream),
    sender: Builtin::Document(PipedOutputStream),
    sink: BYTE_SINK,
};
const CHARS: Pipe = Pipe {
    base: READER_FIELDS,
    array: "[C",
    receiver: RECEIVER,
    sender: SENDER,
    sink: SINK,
};

const READ: &str = "([CII)I";
const SOURCE: &str = "(Ljava/io/PipedWriter;)V";
const SOURCE_SIZE: &str = "(Ljava/io/PipedWriter;I)V";
const SINK: &str = "(Ljava/io/PipedReader;)V";
const RECEIVER: Builtin = Builtin::Document(PipedReader);
const SENDER: Builtin = Builtin::Writer(writers::Class::PipedWriter);

pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
];

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init { source: bool, size: bool },
    Connect,
    Receive(bool),
    Finish,
    Read(bool),
    Ready,
    Available,
    Writer(writer::Method),
    Close,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (PipedReader, "<init>", "()V" | "(I)V" | SOURCE | SOURCE_SIZE) => Self::Init {
            source: matches!(descriptor, SOURCE | SOURCE_SIZE),
            size: matches!(descriptor, "(I)V" | SOURCE_SIZE),
        },
        (PipedReader, "connect", SOURCE) => Self::Connect,
        (PipedReader, "receive", "(I)V" | "([CII)V") => Self::Receive(descriptor != "(I)V"),
        (PipedReader, "receivedLast", "()V") => Self::Finish,
        (PipedReader, "read", "()I" | READ) => Self::Read(descriptor == READ),
        (PipedReader, "ready", "()Z") => Self::Ready,
        (PipedReader | PipedInputStream, "close", "()V") => Self::Close,
        (PipedInputStream, "<init>", "()V" | "(I)V" | BYTE_SOURCE | BYTE_SOURCE_SIZE) => Self::Init {
            source: matches!(descriptor, BYTE_SOURCE | BYTE_SOURCE_SIZE),
            size: matches!(descriptor, "(I)V" | BYTE_SOURCE_SIZE),
        },
        (PipedInputStream, "connect", BYTE_SOURCE) => Self::Connect,
        (PipedInputStream, "receive", "(I)V" | "([BII)V") => Self::Receive(descriptor != "(I)V"),
        (PipedInputStream, "receivedLast", "()V") => Self::Finish,
        (PipedInputStream, "read", "()I" | "([BII)I") => Self::Read(descriptor != "()I"),
        (PipedInputStream, "available", "()I") => Self::Available,
        (PipedOutputStream, "<init>", "()V" | BYTE_SINK) => Self::Writer(writer::Method::Init(descriptor == BYTE_SINK)),
        (PipedOutputStream, "connect", BYTE_SINK) => Self::Writer(writer::Method::Connect),
        (PipedOutputStream, "write", "(I)V" | "([BII)V") => Self::Writer(writer::Method::Write(descriptor != "(I)V")),
        (PipedOutputStream, "flush", "()V") => Self::Writer(writer::Method::Flush),
        (PipedOutputStream, "close", "()V") => Self::Writer(writer::Method::Close),
    }

    pub(super) fn access(self, owner: Class) -> u16 {
        match self {
            Self::Writer(method) => method.access(),
            Self::Receive(false) if owner == PipedInputStream => {
                crate::java::classfile::PROTECTED | SYNCHRONIZED
            }
            Self::Receive(_) | Self::Finish => SYNCHRONIZED,
            Self::Read(_) | Self::Ready | Self::Available => PUBLIC | SYNCHRONIZED,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let pipe = if owner == PipedReader { CHARS } else { BYTES };
        match self {
            Self::Writer(method) => return method.emit_pipe(class, pipe, linker, code),
            Self::Available => {
                field(class, pipe.base + INPUT, 0, code);
                code.extend([
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                field(class, pipe.base + INPUT, 0, code);
                field(class, pipe.base + OUTPUT, 0, code);
                code.extend([
                    W::I32Sub,
                    W::LocalTee(1),
                    W::I32Const(0),
                    W::I32LeS,
                    W::If(BlockType::Empty),
                ]);
                field(class, pipe.base + BUFFER, 0, code);
                code.extend([
                    cast(linker.classes.load("[B")?),
                    W::ArrayLen,
                    W::LocalGet(1),
                    W::I32Add,
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                ]);
                return Ok(vec![ValType::I32]);
            }
            Self::Init { source, size } => {
                let chars = linker.classes.load(pipe.array)?;
                let requested = if size {
                    W::LocalGet(1 + u32::from(source))
                } else {
                    W::I32Const(1024)
                };
                code.extend([
                    requested.clone(),
                    W::I32Const(0),
                    W::I32LeS,
                    W::If(BlockType::Empty),
                ]);
                failure(
                    Builtin::IllegalArgumentException,
                    if pipe.bytes() {
                        "Pipe Size <= 0"
                    } else {
                        "Pipe size <= 0"
                    },
                    linker,
                    code,
                );
                code.push(W::End);
                if owner == PipedReader {
                    put(class, READER_LOCK, [W::LocalGet(0)], code);
                }
                put(
                    class,
                    pipe.base + BUFFER,
                    [requested, W::ArrayNewDefault(chars)],
                    code,
                );
                put(class, pipe.base + INPUT, [W::I32Const(-1)], code);
                if source {
                    let connect = virtual_call(pipe.sender, "connect", pipe.sink, linker)?;
                    code.extend([W::LocalGet(1), W::LocalGet(0), W::Call(connect)]);
                }
            }
            Self::Connect => {
                let connect = virtual_call(pipe.sender, "connect", pipe.sink, linker)?;
                code.extend([W::LocalGet(1), W::LocalGet(0), W::Call(connect)]);
            }
            Self::Receive(false) => return receive(pipe, class, false, linker, code),
            Self::Receive(true) if pipe.bytes() => return receive(pipe, class, true, linker, code),
            Self::Receive(true) => return receive_array(pipe, class, linker, code),
            Self::Read(false) => return read(pipe, class, linker, code),
            Self::Read(true) => return read_array(pipe, class, linker, code),
            Self::Ready => {
                check_reader(pipe, class, 1, linker, code)?;
                field(class, pipe.base + INPUT, 0, code);
                code.extend([W::I32Const(0), W::I32GeS]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Close => {
                put(class, pipe.base + INPUT, [W::I32Const(-1)], code);
                put(class, pipe.base + CLOSED_READER, [W::I32Const(1)], code);
            }
            Self::Finish => {
                put(class, pipe.base + CLOSED_WRITER, [W::I32Const(1)], code);
                notify(0, linker, code)?;
            }
        }
        Ok(Vec::new())
    }
}

fn receive<R: Read + Seek>(
    pipe: Pipe,
    class: u32,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let thread = if range { 4 } else { 2 };
    let error = thread + 1;
    let position = thread + 2;
    let count = thread + 3;
    let chars = linker.classes.load(pipe.array)?;
    connected(pipe, class, linker, code);
    field(class, pipe.base + CLOSED_READER, 0, code);
    field(class, pipe.base + CLOSED_WRITER, 0, code);
    code.extend([W::I32Or, W::If(BlockType::Empty)]);
    io_error("Pipe closed", linker, code);
    code.push(W::End);
    dead(class, pipe.base + READ_SIDE, thread, linker, code)?;
    code.push(W::If(BlockType::Empty));
    io_error("Read end dead", linker, code);
    code.push(W::End);
    put(
        class,
        pipe.base + WRITE_SIDE,
        [W::Call(linker.current_thread())],
        code,
    );

    if range {
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(3),
            W::I32Eqz,
            W::BrIf(1),
        ]);
    }
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    field(class, pipe.base + INPUT, 0, code);
    field(class, pipe.base + OUTPUT, 0, code);
    code.extend([W::I32Ne, W::BrIf(1)]);
    dead(class, pipe.base + READ_SIDE, thread, linker, code)?;
    code.push(W::If(BlockType::Empty));
    io_error(
        if pipe.bytes() {
            "Read end dead"
        } else {
            "Pipe broken"
        },
        linker,
        code,
    );
    code.push(W::End);
    wait(error, linker, code)?;
    code.extend([W::Br(0), W::End, W::End]);

    field(class, pipe.base + INPUT, 0, code);
    code.extend([
        W::LocalTee(position),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    put(class, pipe.base + OUTPUT, [W::I32Const(0)], code);
    code.extend([W::I32Const(0), W::LocalSet(position), W::End]);
    if range {
        // Write up to the next wrap or reader position. Bulk writes bypass
        // subclasses' receive(int), just as PipedOutputStream.write(byte[],...) does.
        field(class, pipe.base + OUTPUT, 0, code);
        code.extend([
            W::LocalTee(count),
            W::LocalGet(position),
            W::I32LeS,
            W::If(BlockType::Empty),
        ]);
        field(class, pipe.base + BUFFER, 0, code);
        code.extend([
            cast(chars),
            W::ArrayLen,
            W::LocalSet(count),
            W::End,
            W::LocalGet(count),
            W::LocalGet(position),
            W::I32Sub,
            W::LocalTee(count),
            W::LocalGet(3),
            W::I32GtS,
            W::If(BlockType::Empty),
            W::LocalGet(3),
            W::LocalSet(count),
            W::End,
        ]);
        field(class, pipe.base + BUFFER, 0, code);
        code.extend([
            cast(chars),
            W::LocalGet(position),
            W::LocalGet(1),
            cast(chars),
            W::LocalGet(2),
            W::LocalGet(count),
            W::ArrayCopy {
                array_type_index_dst: chars,
                array_type_index_src: chars,
            },
            W::LocalGet(2),
            W::LocalGet(count),
            W::I32Add,
            W::LocalSet(2),
            W::LocalGet(3),
            W::LocalGet(count),
            W::I32Sub,
            W::LocalSet(3),
        ]);
        advance(
            pipe,
            class,
            chars,
            pipe.base + INPUT,
            position,
            W::LocalGet(count),
            code,
        );
        code.extend([W::Br(0), W::End, W::End]);
        Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
    } else {
        field(class, pipe.base + BUFFER, 0, code);
        code.extend([
            cast(chars),
            W::LocalGet(position),
            W::LocalGet(1),
            W::ArraySet(chars),
        ]);
        advance(
            pipe,
            class,
            chars,
            pipe.base + INPUT,
            position,
            W::I32Const(1),
            code,
        );
        Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
    }
}

fn receive_array<R: Read + Seek>(
    pipe: Pipe,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load(pipe.array)?;
    let receive = reader_package_method(pipe, class, "receive", "(I)V", linker)?;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(1),
        cast(chars),
        W::LocalGet(2),
        W::ArrayGetU(chars),
        W::Call(receive),
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(2),
        W::LocalGet(3),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(3),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(Vec::new())
}

fn read<R: Read + Seek>(
    pipe: Pipe,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const THREAD: u32 = 1;
    const TRIALS: u32 = 2;
    const ERROR: u32 = 3;
    const POSITION: u32 = 4;
    let chars = linker.classes.load(pipe.array)?;
    check_reader(pipe, class, 1, linker, code)?;
    put(
        class,
        pipe.base + READ_SIDE,
        [W::Call(linker.current_thread())],
        code,
    );
    code.extend([
        W::I32Const(2),
        W::LocalSet(TRIALS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    field(class, pipe.base + INPUT, 0, code);
    code.extend([W::I32Const(0), W::I32GeS, W::BrIf(1)]);
    field(class, pipe.base + CLOSED_WRITER, 0, code);
    code.extend([W::If(BlockType::Empty), W::I32Const(-1), W::Return, W::End]);
    dead(class, pipe.base + WRITE_SIDE, THREAD, linker, code)?;
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(TRIALS),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(TRIALS),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    io_error("Pipe broken", linker, code);
    code.extend([W::End, W::End]);
    wait(ERROR, linker, code)?;
    code.extend([W::Br(0), W::End, W::End]);
    pop(pipe, class, chars, POSITION, code);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, ValType::I32])
}

fn read_array<R: Read + Seek>(
    pipe: Pipe,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const WRITTEN: u32 = 5;
    const POSITION: u32 = 6;
    let chars = linker.classes.load(pipe.array)?;
    if !pipe.bytes() {
        check_reader(pipe, class, 4, linker, code)?;
    }
    bounds(pipe, class, chars, true, linker, code)?;
    let read = virtual_call(pipe.receiver, "read", "()I", linker)?;
    code.extend([
        W::LocalGet(3),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(read),
        W::LocalTee(WRITTEN),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::Return,
        W::End,
        W::LocalGet(1),
        cast(chars),
        W::LocalGet(2),
        W::LocalGet(WRITTEN),
        W::ArraySet(chars),
        W::I32Const(1),
        W::LocalSet(WRITTEN),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    field(class, pipe.base + INPUT, 0, code);
    code.extend([
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(WRITTEN),
        W::LocalGet(3),
        W::I32GeS,
        W::I32Or,
        W::BrIf(1),
        W::LocalGet(1),
        cast(chars),
        W::LocalGet(2),
        W::LocalGet(WRITTEN),
        W::I32Add,
    ]);
    pop(pipe, class, chars, POSITION, code);
    code.extend([
        W::ArraySet(chars),
        W::LocalGet(WRITTEN),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(WRITTEN),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(WRITTEN),
    ]);
    // The initial health check runs before the first read and uses a distinct thread scratch.
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}

fn pop(pipe: Pipe, class: u32, chars: u32, position: u32, code: &mut Vec<W<'static>>) {
    field(class, pipe.base + BUFFER, 0, code);
    code.push(cast(chars));
    field(class, pipe.base + OUTPUT, 0, code);
    code.extend([W::LocalTee(position), W::ArrayGetU(chars)]);
    advance(
        pipe,
        class,
        chars,
        pipe.base + OUTPUT,
        position,
        W::I32Const(1),
        code,
    );
    code.push(W::LocalGet(position));
    field(class, pipe.base + INPUT, 0, code);
    code.extend([W::I32Eq, W::If(BlockType::Empty)]);
    put(class, pipe.base + INPUT, [W::I32Const(-1)], code);
    code.push(W::End);
}

fn advance(
    pipe: Pipe,
    class: u32,
    chars: u32,
    field_index: u32,
    position: u32,
    amount: W<'static>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(position),
        amount,
        W::I32Add,
    ]);
    field(class, pipe.base + BUFFER, 0, code);
    code.extend([
        cast(chars),
        W::ArrayLen,
        W::I32RemU,
        W::LocalTee(position),
        set(class, field_index),
    ]);
}

fn check_reader<R: Read + Seek>(
    pipe: Pipe,
    class: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    connected(pipe, class, linker, code);
    field(class, pipe.base + CLOSED_READER, 0, code);
    code.push(W::If(BlockType::Empty));
    io_error("Pipe closed", linker, code);
    code.push(W::End);
    field(class, pipe.base + CLOSED_WRITER, 0, code);
    code.push(W::I32Eqz);
    field(class, pipe.base + INPUT, 0, code);
    code.extend([
        W::I32Const(0),
        W::I32LtS,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    dead(class, pipe.base + WRITE_SIDE, scratch, linker, code)?;
    code.push(W::If(BlockType::Empty));
    io_error("Write end dead", linker, code);
    code.extend([W::End, W::End]);
    Ok(())
}

fn connected<R: Read + Seek>(
    pipe: Pipe,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, pipe.base + CONNECTED, 0, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    io_error("Pipe not connected", linker, code);
    code.push(W::End);
}

fn dead<R: Read + Seek>(
    class: u32,
    index: u32,
    temporary: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let alive = virtual_call(Builtin::Thread, "isAlive", "()Z", linker)?;
    field(class, index, 0, code);
    code.extend([
        W::LocalTee(temporary),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(temporary),
        W::Call(alive),
        W::I32Eqz,
        W::End,
    ]);
    Ok(())
}

fn wait<R: Read + Seek>(
    error: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let wait = virtual_call(Builtin::Object, "wait", "(J)V", linker)?;
    let interrupted = linker.exception(Builtin::InterruptedException);
    let io = linker.exception(Builtin::Crypto(crypto::Class::InterruptedIo));
    notify(0, linker, code)?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([W::LocalGet(0), W::I64Const(1000), W::Call(wait), W::Br(2)]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(error),
        W::RefTestNonNull(HeapType::Concrete(interrupted)),
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(io));
    code.extend([
        W::End,
        W::LocalGet(error),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(())
}

fn notify<R: Read + Seek>(
    object: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let notify = virtual_call(Builtin::Object, "notifyAll", "()V", linker)?;
    code.extend([W::LocalGet(object), W::Call(notify)]);
    Ok(())
}

fn reader_package_method<R: Read + Seek>(
    pipe: Pipe,
    caller: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let method = MethodRef {
        class: pipe.receiver.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(caller, &method, false)?.0)
}

fn bounds<R: Read + Seek>(
    pipe: Pipe,
    class: u32,
    chars: u32,
    reader: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let release = linker.classes.target_release();
    let modern = release >= if reader && !pipe.bytes() { 17 } else { 21 };
    if pipe.bytes() {
        nonnull(1, linker, code);
    }
    let bounds_error = linker.exception(Builtin::IndexOutOfBoundsException);
    if !modern {
        code.extend([
            W::LocalGet(2),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(bounds_error));
        code.push(W::End);
    }
    if !pipe.bytes() && release >= 17 {
        code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
        let message = if release == 17 {
            "Cannot read the array length because \"<parameter1>\" is null"
        } else {
            "Cannot read the array length because \"cbuf\" is null"
        };
        failure(Builtin::NullPointerException, message, linker, code);
        code.push(W::End);
    } else if !pipe.bytes() {
        nonnull(1, linker, code);
    }
    if modern {
        let method = MethodRef {
            class: Builtin::Objects.name().into(),
            name: "checkFromIndexSize".into(),
            descriptor: "(III)I".into(),
        };
        let check = linker.call(class, &method, false)?;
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
        code.extend([
            W::LocalGet(3),
            W::I32Const(0),
            W::I32LtS,
            W::LocalGet(2),
            W::LocalGet(3),
            W::I32Add,
            W::LocalGet(1),
            cast(chars),
            W::ArrayLen,
            W::I32GtU,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(bounds_error));
        code.push(W::End);
    }
    Ok(())
}

fn put(
    class: u32,
    index: u32,
    values: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    put_on(class, index, 0, values, code);
}

fn put_on(
    class: u32,
    index: u32,
    receiver: u32,
    values: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(receiver), cast(class)]);
    code.extend(values);
    code.push(set(class, index));
}

fn set(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}

fn io_error<R: Read + Seek>(message: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    failure(Builtin::IOException, message, linker, code);
}

fn failure<R: Read + Seek>(
    error: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let text = concat::word(message, linker);
    exceptions::throw_new_with_message(linker.exception(error), W::Call(text), code);
}
