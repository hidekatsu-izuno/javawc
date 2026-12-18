use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::{Body, Builtin, Linker, StreamMethod, buffer_capacity, check_buffer, exceptions};
use crate::wasm::bytecode::{
    documents::{self, field, nonnull, virtual_call},
    exceptions::PAYLOAD,
    filesystem::path,
    instant::static_call,
    streams,
};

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
        StreamMethod::ReadAll => {
            // copyOfRange also handles invalid slices exposed by subclasses.
            let slice = static_call(
                class,
                Builtin::Streams(streams::Class::Arrays),
                "copyOfRange",
                "([BII)[B",
                linker,
            )?;
            for member in [ARRAY, POSITION, END] {
                field(class, member, 0, &mut code);
            }
            code.push(W::Call(slice));
            copy(class, POSITION, END, &mut code);
        }
        StreamMethod::ReadNInto => {
            // The byte array implementation makes exactly one virtual read.
            let read = virtual_call(Builtin::ByteArrayInputStream, "read", "([BII)I", linker)?;
            locals.push(ValType::I32);
            code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(3),
                W::Call(read),
                W::LocalTee(4),
                W::I32Const(0),
                W::LocalGet(4),
                W::I32Const(-1),
                W::I32Ne,
                W::Select,
            ]);
        }
        StreamMethod::TransferTo => {
            locals = transfer(class, array, linker, &mut code)?;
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

// Values on the operand stack are in Java argument order. Commit the new
// position only after write returns, including on the last partial chunk.
fn transfer<R: Read + Seek>(
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LENGTH: u32 = 2;
    const LEFT: u32 = 3;
    const SIZE: u32 = 4;
    const TEMP: u32 = 5;
    const OUT_CLASS: u32 = 6;
    const POS: u32 = 7;
    const CAPACITY: u32 = 8;
    let release = linker.classes.target_release();
    let write = virtual_call(Builtin::OutputStream, "write", "([BII)V", linker)?;
    remaining(class, code);
    code.push(W::LocalSet(LENGTH));
    if release == 11 {
        code.push(W::LocalGet(1));
        field(class, ARRAY, 0, code);
        field(class, POSITION, 0, code);
        code.extend([W::LocalGet(LENGTH), W::Call(write)]);
        copy(class, POSITION, END, code);
        code.extend([W::LocalGet(LENGTH), W::I64ExtendI32S]);
        return Ok(vec![ValType::I32]);
    }
    code.extend([
        W::LocalGet(LENGTH),
        W::LocalTee(LEFT),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
    ]);
    let mut locals = vec![ValType::I32; 3];
    if release >= 25 {
        // An overridden write must not acquire a reference to the input buffer.
        locals.extend([PAYLOAD, PAYLOAD, ValType::I32, ValType::I32]);
        nonnull(1, linker, code);
        code.extend([
            W::LocalGet(1),
            W::Call(linker.object_class_function()),
            W::LocalSet(OUT_CLASS),
            W::Block(BlockType::Empty),
        ]);
        for trusted in [
            Builtin::Document(documents::Class::ByteArrayOutput),
            Builtin::NioPath(path::Class::FileOutput),
            Builtin::Document(documents::Class::PipedOutputStream),
        ] {
            let ty = linker.classes.load_builtin(trusted);
            code.extend([
                W::LocalGet(OUT_CLASS),
                W::Call(linker.class_mirror(ty).1),
                W::RefEq,
                W::BrIf(0),
            ]);
        }
        chunk_size(LEFT, code);
        code.extend([W::ArrayNewDefault(array), W::LocalSet(TEMP), W::End]);
    }
    code.push(W::Loop(BlockType::Empty));
    chunk_size(LEFT, code);
    code.extend([W::LocalSet(SIZE)]);
    if release >= 25 {
        code.extend([W::LocalGet(TEMP), W::RefIsNull, W::If(BlockType::Empty)]);
    }
    code.push(W::LocalGet(1));
    field(class, ARRAY, 0, code);
    field(class, POSITION, 0, code);
    code.extend([W::LocalGet(SIZE), W::Call(write)]);
    if release >= 25 {
        code.push(W::Else);
        field(class, POSITION, 0, code);
        code.push(W::LocalSet(POS));
        field(class, ARRAY, 0, code);
        code.extend([cast(array), W::ArrayLen, W::LocalSet(CAPACITY)]);
        check_buffer(
            POS,
            SIZE,
            CAPACITY,
            linker.exception(Builtin::ArrayIndexOutOfBoundsException),
            code,
        );
        code.extend([W::LocalGet(TEMP), cast(array), W::I32Const(0)]);
        field(class, ARRAY, 0, code);
        code.extend([
            cast(array),
            W::LocalGet(POS),
            W::LocalGet(SIZE),
            W::ArrayCopy {
                array_type_index_dst: array,
                array_type_index_src: array,
            },
            W::LocalGet(1),
            W::LocalGet(TEMP),
            W::I32Const(0),
            W::LocalGet(SIZE),
            W::Call(write),
            W::End,
        ]);
    }
    code.extend([W::LocalGet(0), cast(class)]);
    field(class, POSITION, 0, code);
    code.extend([
        W::LocalGet(SIZE),
        W::I32Add,
        W::StructSet {
            struct_type_index: class,
            field_index: POSITION,
        },
        W::LocalGet(LEFT),
        W::LocalGet(SIZE),
        W::I32Sub,
        W::LocalTee(LEFT),
        W::BrIf(0),
        W::End,
        W::End,
        W::LocalGet(LENGTH),
        W::I64ExtendI32S,
    ]);
    Ok(locals)
}

fn chunk_size(left: u32, code: &mut Vec<W<'static>>) {
    const MAX: i32 = 128 * 1024;
    code.extend([
        W::LocalGet(left),
        W::I32Const(MAX),
        W::LocalGet(left),
        W::I32Const(MAX),
        W::I32LtU,
        W::Select,
    ]);
}
