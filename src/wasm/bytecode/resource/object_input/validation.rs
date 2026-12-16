//! Validation callbacks are queued on a stream until its outer graph is complete.
use super::*;
use crate::wasm::bytecode::resource::serialization::Class;

const HEAD: u32 = 12;
const CALLBACK: u32 = 0;
const PRIORITY: u32 = 1;
const NEXT: u32 = 2;

pub(super) fn register<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let node = linker.builtin_instance(Builtin::Serialization(Class::ValidationNode));
    let (previous, cursor, entry) = (3, 4, 5);
    field(stream, DEPTH, 0, code);
    code.extend([W::I64Eqz, W::If(BlockType::Empty)]);
    fail(
        Builtin::IoException(io::Class::NotActive),
        "stream inactive",
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    fail(
        Builtin::IoException(io::Class::InvalidObject),
        "null callback",
        linker,
        code,
    );
    code.push(W::End);

    // Descending priority, with the most recent registration first on ties.
    field(stream, HEAD, 0, code);
    code.extend([
        W::LocalSet(cursor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(node, PRIORITY, cursor, code);
    code.extend([
        W::LocalGet(2),
        W::I32LeS,
        W::BrIf(1),
        W::LocalGet(cursor),
        W::LocalSet(previous),
    ]);
    field(node, NEXT, cursor, code);
    code.extend([
        W::LocalSet(cursor),
        W::Br(0),
        W::End,
        W::End,
        W::StructNewDefault(node),
        W::LocalSet(entry),
    ]);
    put(node, CALLBACK, entry, [W::LocalGet(1)], code);
    put(node, PRIORITY, entry, [W::LocalGet(2)], code);
    put(node, NEXT, entry, [W::LocalGet(cursor)], code);
    code.extend([W::LocalGet(previous), W::RefIsNull, W::If(BlockType::Empty)]);
    put(stream, HEAD, 0, [W::LocalGet(entry)], code);
    code.push(W::Else);
    put(node, NEXT, previous, [W::LocalGet(entry)], code);
    code.push(W::End);
    vec![PAYLOAD; 3]
}

pub(super) fn clear_outer(stream: u32, code: &mut Vec<W<'static>>) {
    field(stream, DEPTH, 0, code);
    code.extend([W::I64Eqz, W::If(BlockType::Empty)]);
    put(stream, HEAD, 0, [null()], code);
    code.push(W::End);
}

pub(super) fn finish<R: Read + Seek>(
    stream: u32,
    cursor: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let node = linker.builtin_instance(Builtin::Serialization(Class::ValidationNode));
    let callback = virtual_call(
        Builtin::Serialization(Class::Validation),
        "validateObject",
        VOID,
        linker,
    )?;
    field(stream, DEPTH, 0, code);
    code.extend([W::I64Eqz, W::If(BlockType::Empty)]);
    field(stream, HEAD, 0, code);
    code.push(W::LocalSet(cursor));
    // Detach before invoking user code so nested reads cannot replay this list.
    put(stream, HEAD, 0, [null()], code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(node, CALLBACK, cursor, code);
    code.push(W::Call(callback));
    field(node, NEXT, cursor, code);
    code.extend([W::LocalSet(cursor), W::Br(0), W::End, W::End, W::End]);
    Ok(())
}
