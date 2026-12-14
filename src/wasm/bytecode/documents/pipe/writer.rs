//! The producer side of a Java byte or character pipe.

use super::*;

const CLOSED: u32 = writers::OUT + 1;
const WRITE_RANGE: &str = "([CII)V";

pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Connect,
    Write(bool),
    Flush,
    Close,
}

impl Method {
    pub(in crate::wasm::bytecode) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Connect | Self::Flush) {
                SYNCHRONIZED
            } else {
                0
            }
    }

    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if matches!(self, Self::Init(_)) {
            writers::init_lock(class, 0, code);
        }
        self.emit_pipe(class, CHARS, linker, code)
    }

    pub(super) fn emit_pipe<R: Read + Seek>(
        self,
        class: u32,
        pipe: Pipe,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let sink_field = if pipe.bytes() { 0 } else { writers::OUT };
        match self {
            Self::Init(false) => {}
            Self::Init(true) => {
                let connect = virtual_call(pipe.sender, "connect", pipe.sink, linker)?;
                code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(connect)]);
            }
            Self::Connect => {
                let reader = linker.classes.load_builtin(pipe.receiver);
                nonnull(1, linker, code);
                field(class, sink_field, 0, code);
                code.extend([W::RefIsNull, W::I32Eqz]);
                field(reader, pipe.base + CONNECTED, 1, code);
                code.extend([W::I32Or, W::If(BlockType::Empty)]);
                io_error("Already connected", linker, code);
                code.push(W::End);
                if !pipe.bytes() {
                    field(reader, pipe.base + CLOSED_READER, 1, code);
                    field(class, CLOSED, 0, code);
                    code.extend([W::I32Or, W::If(BlockType::Empty)]);
                    io_error("Pipe closed", linker, code);
                    code.push(W::End);
                }
                put(class, sink_field, [W::LocalGet(1)], code);
                put_on(reader, pipe.base + INPUT, 1, [W::I32Const(-1)], code);
                put_on(reader, pipe.base + OUTPUT, 1, [W::I32Const(0)], code);
                put_on(reader, pipe.base + CONNECTED, 1, [W::I32Const(1)], code);
            }
            Self::Write(range) => {
                field(class, sink_field, 0, code);
                code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                io_error("Pipe not connected", linker, code);
                code.push(W::End);
                let descriptor = if range && pipe.bytes() {
                    "([BII)V"
                } else if range {
                    WRITE_RANGE
                } else {
                    "(I)V"
                };
                let receive = reader_package_method(pipe, class, "receive", descriptor, linker)?;
                if range {
                    let chars = linker.classes.load(pipe.array)?;
                    bounds(pipe, class, chars, false, linker, code)?;
                    if pipe.bytes() {
                        code.extend([
                            W::LocalGet(3),
                            W::I32Eqz,
                            W::If(BlockType::Empty),
                            W::Return,
                            W::End,
                        ]);
                    }
                }
                field(class, sink_field, 0, code);
                code.extend((1..if range { 4 } else { 2 }).map(W::LocalGet));
                code.push(W::Call(receive));
            }
            Self::Flush => {
                const READER: u32 = 1;
                let reader = linker.classes.load_builtin(pipe.receiver);
                field(class, sink_field, 0, code);
                code.extend([
                    W::LocalTee(READER),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                if !pipe.bytes() {
                    field(reader, pipe.base + CLOSED_READER, READER, code);
                    field(class, CLOSED, 0, code);
                    code.extend([W::I32Or, W::If(BlockType::Empty)]);
                    io_error("Pipe closed", linker, code);
                    code.push(W::End);
                }
                let body = code.len();
                notify(READER, linker, code)?;
                return Ok(input_reader::synchronize(
                    body,
                    1,
                    None,
                    vec![PAYLOAD],
                    [W::LocalGet(READER)],
                    linker,
                    code,
                ));
            }
            Self::Close => {
                let finish = reader_package_method(pipe, class, "receivedLast", "()V", linker)?;
                if !pipe.bytes() {
                    put(class, CLOSED, [W::I32Const(1)], code);
                }
                field(class, sink_field, 0, code);
                code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                field(class, sink_field, 0, code);
                code.extend([W::Call(finish), W::End]);
            }
        }
        Ok(Vec::new())
    }
}
