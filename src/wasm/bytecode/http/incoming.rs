use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::{
    archive_runtime::{self as abi, Import},
    bytecode::{
        Body,
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
        resource::{StreamMethod, buffer_capacity, check_buffer},
    },
};

pub(super) fn emit<R: Read + Seek>(
    method: StreamMethod,
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    use StreamMethod::*;
    const ARRAY: HeapType = HeapType::Abstract {
        shared: false,
        ty: AbstractHeapType::Array,
    };
    let mut locals = Vec::new();
    let stream = [
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::StructGet {
            struct_type_index: class,
            field_index: 0,
        },
    ];
    match method {
        Read | ReadRange | ReadNInto => {
            let status = if matches!(method, Read) {
                code.extend(stream);
                code.extend([
                    W::RefNull(ARRAY),
                    W::I32Const(0),
                    W::I32Const(1),
                    W::I32Const(0),
                ]);
                locals.push(ValType::I32);
                1
            } else {
                const CAPACITY: u32 = 4;
                let byte_array = linker.classes.load("[B")?;
                let null = linker.exception(Builtin::NullPointerException);
                buffer_capacity(CAPACITY, null, &mut code);
                let bounds = linker.exception(Builtin::IndexOutOfBoundsException);
                check_buffer(2, 3, CAPACITY, bounds, &mut code);
                code.extend(stream);
                code.extend([
                    W::LocalGet(1),
                    W::RefCastNonNull(HeapType::Concrete(byte_array)),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::I32Const(i32::from(matches!(method, ReadNInto))),
                ]);
                locals.extend([ValType::I32; 2]);
                5
            };
            code.extend([
                W::Call(linker.import(Import::ReadHttpBody)),
                W::LocalSet(status),
            ]);
            read_error(class, status, linker, &mut code);
            code.push(W::LocalGet(status));
        }
        ReadAll | ReadN => {
            let limited = matches!(method, ReadN);
            if limited {
                let argument = linker.exception(Builtin::IllegalArgumentException);
                super::super::arrays::check_negative(1, argument, &mut code);
            }
            let bytes = linker.classes.load("[B")?;
            let status = if limited { 2 } else { 1 };
            let array = status + 1;
            code.extend(stream);
            code.extend([
                W::ArrayNewFixed {
                    array_type_index: bytes,
                    array_size: 0,
                },
                if limited {
                    W::LocalGet(1)
                } else {
                    W::I32Const(-1)
                },
                W::Call(linker.import(Import::ReadHttpBodyArray)),
                W::LocalSet(array),
                W::LocalSet(status),
            ]);
            read_error(class, status, linker, &mut code);
            code.extend([
                W::LocalGet(status),
                W::I32Const(abi::HTTP_BODY_CAPACITY),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::OutOfMemoryError),
            ));
            code.extend([W::End, W::LocalGet(array)]);
            locals.extend([ValType::I32, PAYLOAD]);
        }
        Skip | SkipN => {
            code.extend(stream);
            code.extend([
                W::LocalGet(1),
                W::Call(linker.import(Import::SkipHttpBody)),
                W::LocalTee(2),
                W::I64Const(0),
                W::I64LtS,
                W::If(BlockType::Empty),
            ]);
            code.extend([
                W::LocalGet(2),
                W::I64Const(i64::from(abi::HTTP_BODY_TIMEOUT)),
                W::I64Eq,
                W::If(BlockType::Empty),
            ]);
            throw_timeout(linker, &mut code);
            code.push(W::End);
            throw_closed(class, linker, &mut code);
            code.extend([W::End, W::LocalGet(2)]);
            if matches!(method, SkipN) {
                code.extend([W::LocalGet(1), W::I64LtS, W::If(BlockType::Empty)]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::EOFException),
                ));
                code.push(W::End);
            }
            locals.push(ValType::I64);
        }
        Available | Close => {
            let close = matches!(method, Close);
            code.extend(stream);
            code.extend([
                W::I32Const(if close {
                    abi::HTTP_BODY_CLOSE
                } else {
                    abi::HTTP_BODY_AVAILABLE
                }),
                W::Call(linker.import(Import::HttpBodyControl)),
            ]);
            if close {
                code.push(W::Drop);
            }
        }
        _ => unreachable!("only implemented HTTP stream overrides are registered"),
    }
    code.push(W::End);
    Ok(Body::new(locals, code))
}

fn read_error<R: Read + Seek>(
    class: u32,
    status: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(status),
        W::I32Const(abi::HTTP_BODY_TIMEOUT),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw_timeout(linker, code);
    code.push(W::End);
    code.extend([
        W::LocalGet(status),
        W::I32Const(abi::HTTP_BODY_IO_ERROR),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw_closed(class, linker, code);
    code.push(W::End);
}

fn throw_timeout<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let timeout = linker.exception(Builtin::Crypto(super::super::crypto::Class::SocketTimeout));
    let message = super::super::concat::word("Read timed out", linker);
    exceptions::throw_with_field(
        timeout,
        W::RefNull(super::super::link::NULL_REF),
        W::Call(message),
        |c| c.push(W::I32Const(0)),
        code,
    );
}

fn throw_closed<R: Read + Seek>(stream: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let class = linker.exception(Builtin::IOException);
    let message = linker
        .string_literal(&"closed".encode_utf16().collect::<Vec<_>>())
        .1;
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(stream)),
        W::StructGet {
            struct_type_index: stream,
            field_index: 0,
        },
        W::Call(linker.import(Import::HttpBodyFailure)),
    ]);
    code.extend(exceptions::new_throwable(
        class,
        W::Nop,
        W::Call(message),
        true,
    ));
    code.push(W::Throw(exceptions::TAG));
}
