//! String comparison against CharSequence implementations.

use super::*;
use crate::wasm::bytecode::{
    builder,
    documents::{field, virtual_call},
    language,
    monitor::Operation,
};

const ARGUMENT: u32 = 1;
const VALUE: u32 = 2;
const LENGTH: u32 = 3;
const INDEX: u32 = 4;
const LOCK_BUFFER: u32 = 5;
const RESULT: u32 = 6;

pub(super) fn equals<R: Read + Seek>(
    string: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([
        W::LocalGet(ARGUMENT),
        W::RefTestNonNull(HeapType::Concrete(string)),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(ARGUMENT),
        W::Call(linker.string_equals()),
        W::Return,
        W::End,
    ]);
    code.extend(super::text(0, string, chars));
    code.push(W::LocalSet(VALUE));

    let builder = linker.classes.load_builtin(Builtin::AbstractStringBuilder);
    let buffer = linker.classes.load_builtin(Builtin::StringBuffer);
    code.extend([
        W::LocalGet(ARGUMENT),
        W::RefTestNonNull(HeapType::Concrete(builder)),
        W::If(BlockType::Empty),
        W::LocalGet(ARGUMENT),
        W::RefTestNonNull(HeapType::Concrete(buffer)),
        W::LocalTee(LOCK_BUFFER),
        W::If(BlockType::Empty),
        W::LocalGet(ARGUMENT),
        W::Call(linker.monitor(Operation::Enter)),
        W::End,
    ]);
    field(builder, builder::LENGTH, ARGUMENT, code);
    code.push(W::LocalSet(LENGTH));
    let mut element = Vec::new();
    field(builder, builder::VALUE, ARGUMENT, &mut element);
    element.extend([
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::LocalGet(INDEX),
        W::ArrayGetU(chars),
    ]);
    // The locked path reads only the StringBuffer backing array and length.
    compare(chars, element, code);
    code.extend([
        W::LocalSet(RESULT),
        W::LocalGet(LOCK_BUFFER),
        W::If(BlockType::Empty),
        W::LocalGet(ARGUMENT),
        W::Call(linker.monitor(Operation::Exit)),
        W::End,
        W::LocalGet(RESULT),
        W::Return,
        W::End,
    ]);

    if linker.classes.target_release() >= 17 {
        code.extend([W::LocalGet(ARGUMENT), W::RefIsNull, W::If(BlockType::Empty)]);
        let detail = concat::word(
            "Cannot invoke \"java.lang.CharSequence.length()\" because \"cs\" is null",
            linker,
        );
        exceptions::throw_new_with_message(
            linker.exception(Builtin::NullPointerException),
            W::Call(detail),
            code,
        );
        code.push(W::End);
    }
    let sequence = Builtin::Language(language::Class::CharSequence);
    let length = virtual_call(sequence, "length", "()I", linker)?;
    let char_at = virtual_call(sequence, "charAt", "(I)C", linker)?;
    code.extend([W::LocalGet(ARGUMENT), W::Call(length), W::LocalSet(LENGTH)]);
    compare(
        chars,
        [W::LocalGet(ARGUMENT), W::LocalGet(INDEX), W::Call(char_at)],
        code,
    );
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn compare(chars: u32, element: impl IntoIterator<Item = W<'static>>, code: &mut Vec<W<'static>>) {
    let heap = HeapType::Concrete(chars);
    code.extend([
        W::Block(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::LocalGet(VALUE),
        W::RefCastNonNull(heap),
        W::ArrayLen,
        W::LocalGet(LENGTH),
        W::I32Ne,
        W::BrIf(0),
        W::Drop,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::I32Const(0),
        W::LocalGet(VALUE),
        W::RefCastNonNull(heap),
        W::LocalGet(INDEX),
        W::ArrayGetU(chars),
    ]);
    code.extend(element);
    code.extend([
        W::I32Ne,
        W::BrIf(2),
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(1),
        W::End,
    ]);
}
