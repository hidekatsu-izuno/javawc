use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::{Body, Builtin, Linker, StreamMethod, buffer_capacity, check_buffer, exceptions};
use crate::wasm::bytecode::documents::field;

pub(in crate::wasm::bytecode) const ARRAY: u32 = 0;
pub(in crate::wasm::bytecode) const POSITION: u32 = 1;
pub(in crate::wasm::bytecode) const END: u32 = 2;
pub(in crate::wasm::bytecode) const MARK: u32 = 3;

pub(super) fn emit<R: Read + Seek>(
    method: StreamMethod,
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let array = linker.classes.load("[B")?;
    let bounds = linker.exception(Builtin::IndexOutOfBoundsException);
    let null = linker.exception(Builtin::NullPointerException);
    let mut locals = Vec::new();
    match method {
        StreamMethod::ByteArrayInit(ranged) => {
            let capacity = if ranged { 4 } else { 2 };
            locals.push(ValType::I32);
            buffer_capacity(capacity, null, &mut code);
            store(class, ARRAY, [W::LocalGet(1)], &mut code);
            if ranged {
                let end = capacity + 1;
                locals.push(ValType::I32);
                code.extend([W::LocalGet(2), W::LocalGet(3), W::I32Add, W::LocalSet(end)]);
                store(class, POSITION, [W::LocalGet(2)], &mut code);
                store(class, MARK, [W::LocalGet(2)], &mut code);
                store(
                    class,
                    END,
                    [
                        W::LocalGet(end),
                        W::LocalGet(capacity),
                        W::LocalGet(end),
                        W::LocalGet(capacity),
                        W::I32LtS,
                        W::Select,
                    ],
                    &mut code,
                );
            } else {
                store(class, END, [W::LocalGet(capacity)], &mut code);
            }
        }
        StreamMethod::Read => {
            remaining(class, &mut code);
            return_when_empty(&mut code);
            locals.extend([ValType::I32; 2]);
            field(class, POSITION, 0, &mut code);
            code.push(W::LocalSet(1));
            field(class, ARRAY, 0, &mut code);
            code.extend([cast(array), W::ArrayLen, W::LocalSet(2)]);
            check_byte_position(1, 2, linker, &mut code);
            field(class, ARRAY, 0, &mut code);
            code.extend([cast(array), W::LocalGet(1), W::ArrayGetU(array)]);
            store(
                class,
                POSITION,
                [W::LocalGet(1), W::I32Const(1), W::I32Add],
                &mut code,
            );
        }
        StreamMethod::ReadRange => {
            const OFFSET: u32 = 2;
            const LENGTH: u32 = 3;
            const CAPACITY: u32 = 4;
            const AVAILABLE: u32 = 5;
            const AMOUNT: u32 = 6;
            const POS: u32 = 7;
            locals.extend([ValType::I32; 4]);
            buffer_capacity(CAPACITY, null, &mut code);
            check_buffer(OFFSET, LENGTH, CAPACITY, bounds, &mut code);
            remaining(class, &mut code);
            code.push(W::LocalTee(AVAILABLE));
            return_when_empty(&mut code);
            code.extend([
                W::LocalGet(LENGTH),
                W::LocalGet(AVAILABLE),
                W::LocalGet(LENGTH),
                W::LocalGet(AVAILABLE),
                W::I32LtU,
                W::Select,
                W::LocalSet(AMOUNT),
            ]);
            field(class, POSITION, 0, &mut code);
            code.push(W::LocalSet(POS));
            field(class, ARRAY, 0, &mut code);
            code.extend([cast(array), W::ArrayLen, W::LocalSet(CAPACITY)]);
            check_buffer(
                POS,
                AMOUNT,
                CAPACITY,
                linker.exception(Builtin::ArrayIndexOutOfBoundsException),
                &mut code,
            );
            code.extend([W::LocalGet(1), cast(array), W::LocalGet(OFFSET)]);
            field(class, ARRAY, 0, &mut code);
            code.extend([
                cast(array),
                W::LocalGet(POS),
                W::LocalGet(AMOUNT),
                W::ArrayCopy {
                    array_type_index_dst: array,
                    array_type_index_src: array,
                },
            ]);
            store(
                class,
                POSITION,
                [W::LocalGet(POS), W::LocalGet(AMOUNT), W::I32Add],
                &mut code,
            );
            code.push(W::LocalGet(AMOUNT));
        }
        StreamMethod::Available => remaining(class, &mut code),
        StreamMethod::Skip => {
            locals.extend([ValType::I64; 2]);
            remaining(class, &mut code);
            code.extend([
                W::I64ExtendI32S,
                W::LocalTee(2),
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(1),
                W::I64LtS,
                W::Select,
                W::LocalTee(3),
                W::I64Const(0),
                W::LocalGet(3),
                W::I64Const(0),
                W::I64GtS,
                W::Select,
                W::LocalSet(3),
            ]);
            code.extend([W::LocalGet(0), cast(class)]);
            field(class, POSITION, 0, &mut code);
            code.extend([
                W::LocalGet(3),
                W::I32WrapI64,
                W::I32Add,
                W::StructSet {
                    struct_type_index: class,
                    field_index: POSITION,
                },
                W::LocalGet(3),
            ]);
        }
        StreamMethod::Mark => copy(class, MARK, POSITION, &mut code),
        StreamMethod::Reset => copy(class, POSITION, MARK, &mut code),
        StreamMethod::MarkSupported => code.push(W::I32Const(1)),
        StreamMethod::Close => {}
        _ => unreachable!("inherited ByteArrayInputStream method"),
    }
    code.push(W::End);
    Ok(Body::new(locals, code))
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn remaining(class: u32, code: &mut Vec<W<'static>>) {
    field(class, END, 0, code);
    field(class, POSITION, 0, code);
    code.push(W::I32Sub);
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

fn copy(class: u32, destination: u32, source: u32, code: &mut Vec<W<'static>>) {
    store(
        class,
        destination,
        [
            W::LocalGet(0),
            cast(class),
            W::StructGet {
                struct_type_index: class,
                field_index: source,
            },
        ],
        code,
    );
}

fn return_when_empty(code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Const(0),
        W::I32LeS,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::Return,
        W::End,
    ]);
}

fn check_byte_position<R: Read + Seek>(
    position: u32,
    capacity: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(position),
        W::LocalGet(capacity),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ArrayIndexOutOfBoundsException),
    ));
    code.push(W::End);
}
