//! Incremental decode and flush with Java buffer positions and coder state.

use super::*;
use crate::wasm::{archive_runtime::charset_encoder as coder, bytecode::documents::virtual_call};

use crate::wasm::bytecode::nio::{charset_encoder, coder_result, mapping};

pub(super) const SIGNATURE: &str =
    "(Ljava/nio/ByteBuffer;Ljava/nio/CharBuffer;Z)Ljava/nio/charset/CoderResult;";
pub(super) const FLUSH: &str = "(Ljava/nio/CharBuffer;)Ljava/nio/charset/CoderResult;";

pub(super) fn decode<R: Read + Seek>(
    class: u32,
    bytes: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INPUT: u32 = 1;
    const OUTPUT: u32 = 2;
    const LAST: u32 = 3;
    const NEXT: u32 = 4;
    const WINDOW: u32 = 5;
    const START: u32 = 6;
    const LENGTH: u32 = 7;
    const DATA: u32 = 8;
    const CONSUMED: u32 = 9;
    const RESULT: u32 = 10;
    const WIDTH: u32 = 11;
    const ORDER_LOCAL: u32 = 12;
    let chars = Layout::for_storage(Nio::CharBuffer, linker)?;
    let byte_buffer = Builtin::Nio(Nio::ByteBuffer);
    let char_buffer = Builtin::Nio(Nio::CharBuffer);
    let input_array = virtual_call(byte_buffer, "hasArray", "()Z", linker)?;
    let output_array = virtual_call(char_buffer, "hasArray", "()Z", linker)?;
    let put = virtual_call(char_buffer, "put", "([CII)Ljava/nio/CharBuffer;", linker)?;
    code.extend([
        W::I32Const(coder::END),
        W::I32Const(coder::CODING),
        W::LocalGet(LAST),
        W::Select,
        W::LocalSet(NEXT),
    ]);
    field(class, PHASE, 0, code);
    code.extend([W::I32Const(coder::CODING), W::I32GtU]);
    field(class, PHASE, 0, code);
    code.extend([
        W::LocalGet(NEXT),
        W::I32Ne,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    charset_encoder::state_error(class, PHASE, NEXT, WINDOW, linker, code);
    code.push(W::End);
    set_slot(class, PHASE, W::LocalGet(NEXT), code);

    custom_coder::step(class, true, linker, code)?;
    for local in [INPUT, OUTPUT] {
        code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
        malfunction(
            Builtin::NullPointerException,
            "java.lang.NullPointerException",
            linker,
            code,
        );
        code.push(W::End);
    }

    bytes.remaining(INPUT, code);
    code.push(W::LocalSet(LENGTH));
    mapping::test(bytes, INPUT, code);
    code.push(W::If(BlockType::Empty));
    code.extend([
        W::LocalGet(LENGTH),
        W::ArrayNewDefault(bytes.array),
        W::LocalSet(WINDOW),
    ]);
    mapping::copy(
        bytes,
        mapping::Operand::Buffer(INPUT, None),
        mapping::Operand::Array(WINDOW, W::I32Const(0)),
        LENGTH,
        linker,
        code,
    );
    code.push(W::Else);
    bytes.backing(INPUT, code);
    code.push(W::LocalSet(WINDOW));
    bytes.position_address(INPUT, code);
    code.extend([W::LocalSet(START), W::End]);

    code.extend([
        W::LocalGet(WINDOW),
        W::RefCastNonNull(ARRAY_HEAP),
        W::LocalGet(START),
        W::LocalGet(LENGTH),
    ]);
    chars.remaining(OUTPUT, code);
    field(class, KIND, 0, code);
    field(class, ORDER, 0, code);
    code.extend([
        W::I32Const(abi::ORDER_SHIFT),
        W::I32Shl,
        W::LocalGet(LAST),
        W::I32Const(abi::END_OF_INPUT),
        W::I32And,
        W::I32Or,
        W::LocalGet(INPUT),
        W::Call(input_array),
        W::LocalGet(OUTPUT),
        W::Call(output_array),
        W::I32And,
    ]);
    if linker.classes.target_release() <= 11 {
        // The old ASCII loop inspects malformed bytes before checking capacity.
        field(class, KIND, 0, code);
        code.extend([W::I32Const(abi::ASCII), W::I32Ne, W::I32And]);
    }
    code.extend([W::I32Const(abi::ARRAY_PATH), W::I32Mul, W::I32Or]);
    chars.read_only(OUTPUT, code);
    code.extend([
        W::I32Eqz,
        W::I32Eqz,
        W::I32Const(abi::READ_ONLY_OUTPUT),
        W::I32Mul,
        W::I32Or,
    ]);
    field(class, REPLACEMENT, 0, code);
    string_chars(linker.runtime_string(), code);
    action_codes(class, linker, code);
    code.extend([
        W::Call(linker.import(Import::CharsetDecoderStep)),
        W::LocalSet(ORDER_LOCAL),
        W::LocalSet(WIDTH),
        W::LocalSet(RESULT),
        W::LocalSet(CONSUMED),
        W::LocalTee(DATA),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(OUTPUT),
        W::LocalGet(DATA),
        W::I32Const(0),
        W::LocalGet(DATA),
        W::RefCastNonNull(ARRAY_HEAP),
        W::ArrayLen,
        W::Call(put),
        W::Drop,
        W::End,
    ]);
    bytes.set(INPUT, POSITION, code, |code| {
        bytes.get(INPUT, POSITION, code);
        code.extend([W::LocalGet(CONSUMED), W::I32Add]);
    });
    set_slot(class, ORDER, W::LocalGet(ORDER_LOCAL), code);
    code.extend([
        W::LocalGet(RESULT),
        W::I32Const(abi::READ_ONLY_LOOP),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    malfunction(
        Builtin::ReadOnlyBufferException,
        "java.nio.ReadOnlyBufferException",
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(RESULT),
        W::I32Const(abi::READ_ONLY_REPLACEMENT),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::ReadOnlyBufferException, linker, code);
    code.push(W::End);
    coder_result::from_step(class, RESULT, WIDTH, linker, code)?;
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

pub(super) fn flush<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, PHASE, 0, code);
    code.extend([
        W::I32Const(coder::END),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::I32Const(coder::FLUSHED),
        W::LocalSet(2),
    ]);
    charset_encoder::state_error(class, PHASE, 2, 3, linker, code);
    code.push(W::End);
    custom_coder::flush(class, PHASE, linker, code)?;
    field(class, KIND, 0, code);
    code.extend([W::I32Const(abi::ISCII), W::I32Eq, W::If(BlockType::Empty)]);
    field(class, ORDER, 0, code);
    code.extend([
        W::I32Const(encoding_rs::java::iscii::PENDING),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    Layout::for_storage(Nio::CharBuffer, linker)?.remaining(1, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    coder_result::common(coder::OVERFLOW as usize, linker, code);
    code.extend([W::Return, W::End, W::LocalGet(1)]);
    field(class, ORDER, 0, code);
    code.extend([
        W::I32Const(65535),
        W::I32And,
        W::Call(virtual_call(
            Builtin::Nio(Nio::CharBuffer),
            "put",
            "(C)Ljava/nio/CharBuffer;",
            linker,
        )?),
        W::Drop,
        W::End,
    ]);
    set_slot(class, ORDER, W::I32Const(0), code);
    code.push(W::End);
    set_slot(class, PHASE, W::I32Const(coder::FLUSHED), code);
    coder_result::common(coder::UNDERFLOW as usize, linker, code);
    Ok(vec![ValType::I32, PAYLOAD])
}

fn malfunction<R: Read + Seek>(
    cause: Builtin,
    detail: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if linker.classes.target_release() <= 11 {
        throw(cause, linker, code);
        return;
    }
    let cause = linker.exception(cause);
    let error = linker.exception(Builtin::IoException(
        exceptions::io::Class::CoderMalfunction,
    ));
    code.extend(exceptions::new_throwable(
        error,
        W::StructNewDefault(cause),
        W::Call(word(detail, linker)),
        true,
    ));
    code.push(W::Throw(exceptions::TAG));
}
