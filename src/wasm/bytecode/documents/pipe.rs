//! A bounded Java character pipe using the normal guest monitor and thread state.

use super::*;
use crate::{
    java::classfile::SYNCHRONIZED,
    wasm::bytecode::{concat, crypto, writers},
};

pub(in crate::wasm::bytecode) mod writer;

const BUFFER: u32 = READER_FIELDS;
const INPUT: u32 = READER_FIELDS + 1;
const OUTPUT: u32 = READER_FIELDS + 2;
const CONNECTED: u32 = READER_FIELDS + 3;
const CLOSED_READER: u32 = READER_FIELDS + 4;
const CLOSED_WRITER: u32 = READER_FIELDS + 5;
const READ_SIDE: u32 = READER_FIELDS + 6;
const WRITE_SIDE: u32 = READER_FIELDS + 7;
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
        (PipedReader, "close", "()V") => Self::Close,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Receive(_) | Self::Finish => SYNCHRONIZED,
            Self::Read(_) | Self::Ready => PUBLIC | SYNCHRONIZED,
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
            Self::Init { source, size } => {
                let chars = linker.classes.load("[C")?;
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
                    "Pipe size <= 0",
                    linker,
                    code,
                );
                code.push(W::End);
                put(class, READER_LOCK, [W::LocalGet(0)], code);
                put(class, BUFFER, [requested, W::ArrayNewDefault(chars)], code);
                put(class, INPUT, [W::I32Const(-1)], code);
                if source {
                    let connect = virtual_call(SENDER, "connect", SINK, linker)?;
                    code.extend([W::LocalGet(1), W::LocalGet(0), W::Call(connect)]);
                }
            }
            Self::Connect => {
                let connect = virtual_call(SENDER, "connect", SINK, linker)?;
                code.extend([W::LocalGet(1), W::LocalGet(0), W::Call(connect)]);
            }
            Self::Receive(false) => return receive(class, linker, code),
            Self::Receive(true) => return receive_array(class, linker, code),
            Self::Read(false) => return read(class, linker, code),
            Self::Read(true) => return read_array(class, linker, code),
            Self::Ready => {
                check_reader(class, 1, linker, code)?;
                field(class, INPUT, 0, code);
                code.extend([W::I32Const(0), W::I32GeS]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Close => {
                put(class, INPUT, [W::I32Const(-1)], code);
                put(class, CLOSED_READER, [W::I32Const(1)], code);
            }
            Self::Finish => {
                put(class, CLOSED_WRITER, [W::I32Const(1)], code);
                notify(0, linker, code)?;
            }
        }
        Ok(Vec::new())
    }
}

fn receive<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const THREAD: u32 = 2;
    const ERROR: u32 = 3;
    const POSITION: u32 = 4;
    let chars = linker.classes.load("[C")?;
    connected(class, linker, code);
    field(class, CLOSED_READER, 0, code);
    field(class, CLOSED_WRITER, 0, code);
    code.extend([W::I32Or, W::If(BlockType::Empty)]);
    io_error("Pipe closed", linker, code);
    code.push(W::End);
    dead(class, READ_SIDE, THREAD, linker, code)?;
    code.push(W::If(BlockType::Empty));
    io_error("Read end dead", linker, code);
    code.push(W::End);
    put(class, WRITE_SIDE, [W::Call(linker.current_thread())], code);

    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    field(class, INPUT, 0, code);
    field(class, OUTPUT, 0, code);
    code.extend([W::I32Ne, W::BrIf(1)]);
    dead(class, READ_SIDE, THREAD, linker, code)?;
    code.push(W::If(BlockType::Empty));
    io_error("Pipe broken", linker, code);
    code.push(W::End);
    wait(ERROR, linker, code)?;
    code.extend([W::Br(0), W::End, W::End]);

    field(class, INPUT, 0, code);
    code.extend([
        W::LocalTee(POSITION),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    put(class, OUTPUT, [W::I32Const(0)], code);
    code.extend([W::I32Const(0), W::LocalSet(POSITION), W::End]);
    field(class, BUFFER, 0, code);
    code.extend([
        cast(chars),
        W::LocalGet(POSITION),
        W::LocalGet(1),
        W::ArraySet(chars),
    ]);
    advance(class, chars, INPUT, POSITION, code);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

fn receive_array<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    let receive = reader_package_method(class, "receive", "(I)V", linker)?;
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
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const THREAD: u32 = 1;
    const TRIALS: u32 = 2;
    const ERROR: u32 = 3;
    const POSITION: u32 = 4;
    let chars = linker.classes.load("[C")?;
    check_reader(class, 1, linker, code)?;
    put(class, READ_SIDE, [W::Call(linker.current_thread())], code);
    code.extend([
        W::I32Const(2),
        W::LocalSet(TRIALS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    field(class, INPUT, 0, code);
    code.extend([W::I32Const(0), W::I32GeS, W::BrIf(1)]);
    field(class, CLOSED_WRITER, 0, code);
    code.extend([W::If(BlockType::Empty), W::I32Const(-1), W::Return, W::End]);
    dead(class, WRITE_SIDE, THREAD, linker, code)?;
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
    pop(class, chars, POSITION, code);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, ValType::I32])
}

fn read_array<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const WRITTEN: u32 = 5;
    const POSITION: u32 = 6;
    let chars = linker.classes.load("[C")?;
    check_reader(class, 4, linker, code)?;
    bounds(class, chars, true, linker, code)?;
    let read = virtual_call(RECEIVER, "read", "()I", linker)?;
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
    field(class, INPUT, 0, code);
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
    pop(class, chars, POSITION, code);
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

fn pop(class: u32, chars: u32, position: u32, code: &mut Vec<W<'static>>) {
    field(class, BUFFER, 0, code);
    code.push(cast(chars));
    field(class, OUTPUT, 0, code);
    code.extend([W::LocalTee(position), W::ArrayGetU(chars)]);
    advance(class, chars, OUTPUT, position, code);
    code.push(W::LocalGet(position));
    field(class, INPUT, 0, code);
    code.extend([W::I32Eq, W::If(BlockType::Empty)]);
    put(class, INPUT, [W::I32Const(-1)], code);
    code.push(W::End);
}

fn advance(class: u32, chars: u32, field_index: u32, position: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(position),
        W::I32Const(1),
        W::I32Add,
    ]);
    field(class, BUFFER, 0, code);
    code.extend([
        cast(chars),
        W::ArrayLen,
        W::I32RemU,
        W::LocalTee(position),
        set(class, field_index),
    ]);
}

fn check_reader<R: Read + Seek>(
    class: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    connected(class, linker, code);
    field(class, CLOSED_READER, 0, code);
    code.push(W::If(BlockType::Empty));
    io_error("Pipe closed", linker, code);
    code.push(W::End);
    field(class, CLOSED_WRITER, 0, code);
    code.push(W::I32Eqz);
    field(class, INPUT, 0, code);
    code.extend([
        W::I32Const(0),
        W::I32LtS,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    dead(class, WRITE_SIDE, scratch, linker, code)?;
    code.push(W::If(BlockType::Empty));
    io_error("Write end dead", linker, code);
    code.extend([W::End, W::End]);
    Ok(())
}

fn connected<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    field(class, CONNECTED, 0, code);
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
    caller: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let method = MethodRef {
        class: RECEIVER.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(caller, &method, false)?.0)
}

fn bounds<R: Read + Seek>(
    class: u32,
    chars: u32,
    reader: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let release = linker.classes.target_release();
    let modern = release >= if reader { 17 } else { 21 };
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
    if release >= 17 {
        code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
        let message = if release == 17 {
            "Cannot read the array length because \"<parameter1>\" is null"
        } else {
            "Cannot read the array length because \"cbuf\" is null"
        };
        failure(Builtin::NullPointerException, message, linker, code);
        code.push(W::End);
    } else {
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
