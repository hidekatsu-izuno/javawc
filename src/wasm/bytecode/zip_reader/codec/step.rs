use wasm_encoder::HeapType;

use super::*;

const DATA_CORRUPT: i32 = -3;
const MEMORY: i32 = -4;
const COUNT_MASK: i64 = 0x7fff_ffff;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    bytes: u32,
    inflate: bool,
    buffer_target: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let flush = if buffer_target { 2 } else { 4 };
    let packed = flush + u32::from(!inflate);
    let status = packed + 1;
    let read = packed + 2;
    let written = packed + 3;
    let message = packed + 4;
    let input_buffer = packed + 5;
    let input_array = packed + 6;
    let input_address = packed + 7;
    let input_remaining = packed + 8;
    let output_pos = packed + 9;
    let legacy = linker.classes.target_release() == 8;
    let layout = if legacy {
        None
    } else {
        Some(Layout::load(linker)?)
    };
    if buffer_target {
        nonnull(1, linker, code);
        layout
            .expect("ByteBuffer overload starts in Java 11")
            .require_writable(1, linker, code);
    }
    if legacy {
        require_open(class, inflate, linker, code);
    }
    if !inflate {
        code.extend([
            W::LocalGet(flush),
            W::I32Const(0),
            W::I32Ne,
            W::LocalGet(flush),
            W::I32Const(2),
            W::I32Ne,
            W::I32And,
            W::LocalGet(flush),
            W::I32Const(3),
            W::I32Ne,
            W::I32And,
        ]);
        reject(Builtin::IllegalArgumentException, linker, code);
    }
    if !legacy {
        require_open(class, inflate, linker, code);
    }
    if let Some(layout) = layout {
        field(class, INPUT_BUFFER, 0, code);
        code.extend([
            W::LocalTee(input_buffer),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        array_input(class, bytes, code);
        code.extend([
            W::LocalSet(input_remaining),
            W::LocalSet(input_address),
            W::LocalSet(input_array),
            W::Else,
        ]);
        layout.positioned_contents(input_buffer, code);
        layout.remaining(input_buffer, code);
        code.extend([
            W::LocalSet(input_remaining),
            W::LocalSet(input_address),
            W::LocalSet(input_array),
            W::End,
        ]);
    }
    field(class, ID, 0, code);
    code.push(W::I32Const(i32::from(inflate)));
    if layout.is_some() {
        code.extend([
            W::LocalGet(input_array),
            W::RefCastNullable(HeapType::Concrete(bytes)),
            W::LocalGet(input_address),
            W::LocalGet(input_remaining),
        ]);
    } else {
        array_input(class, bytes, code);
    }
    if buffer_target {
        let layout = layout.expect("ByteBuffer overload starts in Java 11");
        buffers::position(layout, 1, code);
        code.push(W::LocalSet(output_pos));
        layout.positioned_contents(1, code);
        layout.remaining(1, code);
    } else {
        code.extend([W::LocalGet(1), cast(bytes), W::LocalGet(2), W::LocalGet(3)]);
    }
    if inflate {
        code.extend([W::I32Const(0), W::I32Const(0)]);
    } else {
        field(class, FLAGS, 0, code);
        code.extend([
            W::I32Const(FINISH),
            W::I32And,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(4),
            W::Else,
            W::LocalGet(flush),
            W::End,
        ]);
        field(class, FLAGS, 0, code);
        code.extend([
            W::I32Const(PARAMS),
            W::I32And,
            W::If(BlockType::Result(ValType::I32)),
        ]);
        field(class, LEVEL, 0, code);
        code.extend([W::I32Const(3), W::I32Shl]);
        field(class, STRATEGY, 0, code);
        code.extend([
            W::I32Const(1),
            W::I32Shl,
            W::I32Or,
            W::I32Const(1),
            W::I32Or,
            W::Else,
            W::I32Const(0),
            W::End,
        ]);
    }
    code.extend([
        W::Call(linker.import(Import::ZipCodecStep)),
        W::LocalSet(status),
        W::LocalSet(packed),
    ]);
    code.extend([W::LocalGet(status), W::I32Eqz]);
    if inflate && linker.classes.target_release() >= 11 {
        code.extend([
            W::LocalGet(status),
            W::I32Const(DATA_CORRUPT),
            W::I32Eq,
            W::I32Or,
        ]);
    }
    code.push(W::If(BlockType::Empty));
    code.extend([
        W::LocalGet(packed),
        W::I32WrapI64,
        W::I32Const(COUNT_MASK as i32),
        W::I32And,
        W::LocalSet(read),
        W::LocalGet(packed),
        W::I64Const(31),
        W::I64ShrU,
        W::I32WrapI64,
        W::I32Const(COUNT_MASK as i32),
        W::I32And,
        W::LocalSet(written),
    ]);
    if let Some(layout) = layout {
        code.extend([
            W::LocalGet(input_buffer),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        advance_array(class, read, code);
        code.push(W::Else);
        buffers::advance_from(
            layout,
            input_buffer,
            |code| buffers::position(layout, input_buffer, code),
            read,
            code,
        );
        code.push(W::End);
        if buffer_target {
            buffers::advance_from(
                layout,
                1,
                |code| code.push(W::LocalGet(output_pos)),
                written,
                code,
            );
        }
    } else {
        advance_array(class, read, code);
    }
    for (slot, local) in [(READ, read), (WRITTEN, written)] {
        code.extend([W::LocalGet(0), cast(class)]);
        field(class, slot, 0, code);
        code.extend([
            W::LocalGet(local),
            W::I64ExtendI32U,
            W::I64Add,
            W::StructSet {
                struct_type_index: class,
                field_index: slot,
            },
        ]);
    }
    alter_flags(
        class,
        [
            W::LocalGet(packed),
            W::I64Const(62),
            W::I64ShrU,
            W::I32WrapI64,
            W::I32Const(FINISHED),
            W::I32And,
            W::I32Or,
        ],
        code,
    );
    code.extend([W::LocalGet(packed), W::I64Const(0), W::I64LtS]);
    if inflate {
        code.push(W::If(BlockType::Empty));
        alter_flags(class, [W::I32Const(DICTIONARY), W::I32Or], code);
    } else {
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        alter_flags(class, [W::I32Const(!PARAMS), W::I32And], code);
    }
    code.extend([W::End, W::End, W::LocalGet(status), W::If(BlockType::Empty)]);
    failure(class, inflate, status, message, linker, code)?;
    code.extend([W::End, W::LocalGet(written)]);
    let mut locals = vec![
        ValType::I64,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ];
    if layout.is_some() {
        locals.extend([PAYLOAD, PAYLOAD, ValType::I32, ValType::I32]);
        if buffer_target {
            locals.push(ValType::I32);
        }
    }
    Ok(locals)
}

fn array_input(class: u32, bytes: u32, code: &mut Vec<W<'static>>) {
    field(class, INPUT, 0, code);
    code.push(W::RefCastNullable(HeapType::Concrete(bytes)));
    field(class, POSITION, 0, code);
    remaining(class, code);
}

fn advance_array(class: u32, read: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(class)]);
    field(class, POSITION, 0, code);
    code.extend([
        W::LocalGet(read),
        W::I32Add,
        W::StructSet {
            struct_type_index: class,
            field_index: POSITION,
        },
    ]);
}

pub(super) fn failure<R: Read + Seek>(
    class: u32,
    inflate: bool,
    status: u32,
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([W::LocalGet(status), W::I32Const(MEMORY), W::I32Eq]);
    reject(Builtin::OutOfMemoryError, linker, code);
    field(class, ID, 0, code);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend([
        W::I32Const(i32::from(inflate)),
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::Call(linker.import(Import::ZipCodecError)),
        W::LocalTee(message),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(message),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(message),
        W::End,
    ]);
    if inflate {
        code.extend([
            W::LocalGet(status),
            W::I32Const(DATA_CORRUPT),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(DATA_ERROR),
            W::LocalGet(message),
            code,
        );
        code.push(W::End);
    }
    exceptions::throw_new_with_message(
        linker.exception(Builtin::InternalError),
        W::LocalGet(message),
        code,
    );
    Ok(())
}
