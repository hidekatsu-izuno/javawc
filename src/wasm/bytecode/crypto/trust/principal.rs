//! InputStream and Map overloads for X500Principal.
use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as Collection},
    documents::{self, throw, virtual_call},
};
const INVALID: Builtin = Builtin::IllegalArgumentException;
const INT: ValType = ValType::I32;
const INPUT: Builtin = Builtin::InputStream;
const OUTPUT: Builtin = Builtin::Document(documents::Class::ByteArrayOutput);

pub(super) fn mapped<R: Read + Seek>(
    construct: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TABLE: u32 = 3;
    const ITER: u32 = 4;
    const ENTRY: u32 = 5;
    const STRING_VALUE: u32 = 6;
    const MAP: Builtin = Builtin::Collections(Collection::Map);
    const SET: Builtin = Builtin::Collections(Collection::Set);
    const ITERATOR: Builtin = Builtin::Collections(Collection::Iterator);
    const PAIR: Builtin = Builtin::Collections(Collection::MapEntry);
    if construct {
        nonnull(1, l, c)
    }
    nonnull(2, l, c);
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(MAP, "entrySet", "()Ljava/util/Set;", l)?),
        W::Call(virtual_call(SET, "iterator", "()Ljava/util/Iterator;", l)?),
        W::LocalSet(ITER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(virtual_call(ITERATOR, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(virtual_call(ITERATOR, "next", "()Ljava/lang/Object;", l)?),
        W::LocalSet(ENTRY),
        W::LocalGet(TABLE),
    ]);
    for name in ["getKey", "getValue"] {
        c.extend([
            W::LocalGet(ENTRY),
            W::Call(virtual_call(PAIR, name, "()Ljava/lang/Object;", l)?),
            W::LocalTee(STRING_VALUE),
            W::RefTestNonNull(HeapType::Concrete(l.runtime_string())),
            W::I32Eqz,
            W::BrIf(0),
        ]);
        text(STRING_VALUE, l, c)?;
    }
    c.extend([
        W::Call(l.import(Import::X500Aliases)),
        W::LocalSet(TABLE),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if construct {
        text(1, l, c)?;
        c.extend([
            W::LocalGet(TABLE),
            W::Call(l.import(Import::X500ParseMapped)),
            W::LocalTee(TABLE),
            W::RefIsNull,
        ]);
        fail_if(INVALID, l, c);
        set_field(class, 0, [W::LocalGet(TABLE)], c);
    } else {
        native(class, c);
        super::super::engine::optional_text(1, l, c)?;
        array_template("[C", l, c)?;
        c.extend([
            W::LocalGet(TABLE),
            W::Call(l.import(Import::X500NameMapped)),
            W::LocalTee(STRING_VALUE),
            W::RefIsNull,
        ]);
        fail_if(INVALID, l, c);
        c.extend([W::LocalGet(STRING_VALUE), W::StructNew(l.runtime_string())]);
    }
    Ok(vec![EXTERN, PAYLOAD, PAYLOAD, PAYLOAD])
}

// Consume exactly one definite-length DER object. Grow the buffer from
// received bytes instead of allocating an untrusted length up front.
pub(super) fn stream<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OUT: u32 = 2;
    const BYTE: u32 = 3;
    const LENGTH: u32 = 4;
    const COUNT: u32 = 5;
    const MARKED: u32 = 6;
    const HANDLE: u32 = 7;
    const ERROR: u32 = 8;
    nonnull(1, l, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(INPUT, "markSupported", "()Z", l)?),
        W::LocalTee(MARKED),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::I32Const(i32::MAX),
        W::Call(virtual_call(INPUT, "mark", "(I)V", l)?),
        W::End,
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(c);
    let (out, init) = collections::constructor(class, OUTPUT, "()V", l)?;
    c.extend([W::StructNewDefault(out), W::LocalTee(OUT), W::Call(init)]);
    let read = virtual_call(INPUT, "read", "()I", l)?;
    let write = virtual_call(OUTPUT, "write", "(I)V", l)?;
    let octet = |l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
        c.extend([
            W::LocalGet(1),
            W::Call(read),
            W::LocalTee(BYTE),
            W::I32Const(0),
            W::I32LtS,
        ]);
        fail_if(INVALID, l, c);
        c.extend([W::LocalGet(OUT), W::LocalGet(BYTE), W::Call(write)]);
    };
    octet(l, c);
    c.extend([W::LocalGet(BYTE), W::I32Const(0x30), W::I32Ne]);
    fail_if(INVALID, l, c);
    octet(l, c);
    c.extend([
        W::LocalGet(BYTE),
        W::I32Const(128),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(BYTE),
        W::LocalSet(LENGTH),
        W::Else,
        W::LocalGet(BYTE),
        W::I32Const(128),
        W::I32Sub,
        W::LocalTee(COUNT),
        W::I32Const(1),
        W::I32Sub,
        W::I32Const(3),
        W::I32GtU,
    ]);
    fail_if(INVALID, l, c);
    c.push(W::Loop(BlockType::Empty));
    octet(l, c);
    c.extend([
        W::LocalGet(LENGTH),
        W::I32Const(8),
        W::I32Shl,
        W::LocalGet(BYTE),
        W::I32Or,
        W::LocalSet(LENGTH),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(COUNT),
        W::BrIf(0),
        W::End,
        W::LocalGet(LENGTH),
        W::I32Const(i32::MAX - 6),
        W::I32GtU,
    ]);
    fail_if(INVALID, l, c);
    c.extend([
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(LENGTH),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    octet(l, c);
    c.extend([
        W::LocalGet(LENGTH),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(LENGTH),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(OUT),
        W::Call(virtual_call(OUTPUT, "toByteArray", "()[B", l)?),
        cast(l.classes.load("[B")?),
        W::Call(l.import(Import::X500Read)),
        W::LocalTee(HANDLE),
        W::RefIsNull,
    ]);
    fail_if(INVALID, l, c);
    set_field(class, 0, [W::LocalGet(HANDLE)], c);
    c.push(W::Br(2));
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(ERROR),
        W::RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::Exception),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ERROR),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(MARKED),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_call(INPUT, "reset", "()V", l)?),
        W::End,
    ]);
    throw(INVALID, l, c);
    c.push(W::End);
    Ok(vec![PAYLOAD, INT, INT, INT, INT, EXTERN, PAYLOAD])
}
