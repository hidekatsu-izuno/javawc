//! The producer side of a Java character pipe.

use super::*;

const SINK_FIELD: u32 = 0;
const CLOSED: u32 = 1;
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
        match self {
            Self::Init(false) => {}
            Self::Init(true) => {
                let connect = virtual_call(SENDER, "connect", SINK, linker)?;
                code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(connect)]);
            }
            Self::Connect => {
                let reader = linker.classes.load_builtin(RECEIVER);
                nonnull(1, linker, code);
                field(class, SINK_FIELD, 0, code);
                code.extend([W::RefIsNull, W::I32Eqz]);
                field(reader, CONNECTED, 1, code);
                code.extend([W::I32Or, W::If(BlockType::Empty)]);
                io_error("Already connected", linker, code);
                code.push(W::End);
                field(reader, CLOSED_READER, 1, code);
                field(class, CLOSED, 0, code);
                code.extend([W::I32Or, W::If(BlockType::Empty)]);
                io_error("Pipe closed", linker, code);
                code.push(W::End);
                put(class, SINK_FIELD, [W::LocalGet(1)], code);
                put_on(reader, INPUT, 1, [W::I32Const(-1)], code);
                put_on(reader, OUTPUT, 1, [W::I32Const(0)], code);
                put_on(reader, CONNECTED, 1, [W::I32Const(1)], code);
            }
            Self::Write(range) => {
                field(class, SINK_FIELD, 0, code);
                code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                io_error("Pipe not connected", linker, code);
                code.push(W::End);
                let descriptor = if range { WRITE_RANGE } else { "(I)V" };
                let receive = reader_package_method(class, "receive", descriptor, linker)?;
                if range {
                    let chars = linker.classes.load("[C")?;
                    bounds(class, chars, false, linker, code)?;
                }
                field(class, SINK_FIELD, 0, code);
                code.extend((1..if range { 4 } else { 2 }).map(W::LocalGet));
                code.push(W::Call(receive));
            }
            Self::Flush => {
                const READER: u32 = 1;
                let reader = linker.classes.load_builtin(RECEIVER);
                field(class, SINK_FIELD, 0, code);
                code.extend([
                    W::LocalTee(READER),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                field(reader, CLOSED_READER, READER, code);
                field(class, CLOSED, 0, code);
                code.extend([W::I32Or, W::If(BlockType::Empty)]);
                io_error("Pipe closed", linker, code);
                code.push(W::End);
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
                let finish = reader_package_method(class, "receivedLast", "()V", linker)?;
                put(class, CLOSED, [W::I32Const(1)], code);
                field(class, SINK_FIELD, 0, code);
                code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                field(class, SINK_FIELD, 0, code);
                code.extend([W::Call(finish), W::End]);
            }
        }
        Ok(Vec::new())
    }
}
