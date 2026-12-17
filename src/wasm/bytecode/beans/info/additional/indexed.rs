//! Choose the indexed portion before combining ordinary accessors and labels.
use super::*;
use crate::wasm::bytecode::exceptions;
use property::indexed as slot;

pub(super) const KEEP: u32 = BOUND;
pub(super) const READ: u32 = ENTRIES;
pub(super) const WRITE: u32 = NAME;
pub(super) const ELEMENT: u32 = READ_TYPE;

fn swap(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(PREVIOUS),
        W::LocalGet(DESCRIPTOR),
        W::LocalSet(PREVIOUS),
        W::LocalSet(DESCRIPTOR),
    ]);
}

// Called inside the collision block. Exiting that block retains DESCRIPTOR
// unchanged when an incompatible candidate must be ignored entirely.
pub(super) fn select<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let indexed = linker.builtin_instance(Builtin::Beans(IndexedPropertyDescriptor));
    let test = W::RefTestNonNull(HeapType::Concrete(indexed));
    let assignable = virtual_call(Builtin::Class, "isAssignableFrom", ASSIGNABLE, linker)?;
    code.extend([
        W::I32Const(0),
        W::LocalSet(KEEP),
        W::Block(BlockType::Empty),
        W::LocalGet(DESCRIPTOR),
        test.clone(),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(PREVIOUS),
        test.clone(),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    // For a mixed pair the indexed descriptor supplies the final metadata.
    swap(code);
    code.extend([
        W::End,
        W::LocalGet(PREVIOUS),
        test,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(get(class, property::TYPE, PREVIOUS));
    code.extend([
        W::LocalTee(SCRATCH),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(SCRATCH),
        W::Call(virtual_call(
            Builtin::Class,
            "getComponentType",
            GET_CLASS,
            linker,
        )?),
    ]);
    code.extend(get(indexed, slot::TYPE, DESCRIPTOR));
    code.extend([W::RefEq, W::I32Eqz, W::If(BlockType::Empty)]);
    // A complete ordinary property wins over a partial indexed one.
    code.extend(get(class, property::READ, PREVIOUS));
    code.push(W::RefIsNull);
    code.extend(get(class, property::WRITE, PREVIOUS));
    code.extend([W::RefIsNull, W::I32Or, W::I32Eqz]);
    code.extend(get(indexed, slot::READ, DESCRIPTOR));
    code.push(W::RefIsNull);
    code.extend(get(indexed, slot::WRITE, DESCRIPTOR));
    code.extend([
        W::RefIsNull,
        W::I32Or,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(PREVIOUS),
        W::LocalSet(DESCRIPTOR),
        W::Br(5),
        W::End,
        W::Br(3),
        W::End,
        W::End,
    ]);
    for (field, local) in [
        (slot::READ, READ),
        (slot::WRITE, WRITE),
        (slot::TYPE, ELEMENT),
    ] {
        code.extend(get(indexed, field, DESCRIPTOR));
        code.push(W::LocalSet(local));
    }
    code.push(W::Else);
    // Two indexed descriptors. A standalone writer is considered after
    // the reader even when it came from the first provider.
    code.extend(get(indexed, slot::READ, PREVIOUS));
    code.push(W::RefIsNull);
    code.extend(get(indexed, slot::READ, DESCRIPTOR));
    code.extend([W::RefIsNull, W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
    swap(code);
    code.push(W::End);
    preferred(indexed, slot::READ, code);
    code.push(W::LocalSet(READ));
    preferred(indexed, slot::WRITE, code);
    code.push(W::LocalSet(WRITE));
    preferred(indexed, slot::TYPE, code);
    code.push(W::LocalSet(ELEMENT));
    code.extend(get(indexed, slot::READ, DESCRIPTOR));
    code.push(W::RefIsNull);
    code.extend(get(indexed, slot::READ, PREVIOUS));
    code.extend([W::RefIsNull, W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
    code.extend(get(indexed, slot::TYPE, PREVIOUS));
    code.extend([
        W::LocalTee(SCRATCH),
        W::LocalGet(ELEMENT),
        W::Call(assignable),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(PREVIOUS),
        W::LocalSet(DESCRIPTOR),
        W::Br(4),
        W::End,
        W::LocalGet(SCRATCH),
        W::LocalSet(ELEMENT),
        W::Else,
    ]);
    // A later reader can invalidate a writer carried by an earlier pair.
    code.extend(get(indexed, slot::WRITE, DESCRIPTOR));
    code.extend([
        W::RefIsNull,
        W::LocalGet(WRITE),
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    code.extend(get(indexed, slot::TYPE, PREVIOUS));
    code.extend([
        W::LocalTee(SCRATCH),
        W::LocalGet(ELEMENT),
        W::Call(assignable),
        W::LocalGet(ELEMENT),
        W::LocalGet(SCRATCH),
        W::Call(assignable),
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    mismatch(class, linker, code);
    code.extend([
        W::End,
        W::End,
        W::End,
        W::End,
        W::LocalGet(READ),
        W::RefIsNull,
        W::LocalGet(WRITE),
        W::RefIsNull,
        W::I32And,
        W::I32Eqz,
        W::LocalSet(KEEP),
        W::End,
    ]);
    Ok(())
}

fn mismatch<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::Call(word(
        "type mismatch between indexed read and indexed write methods: ",
        linker,
    )));
    code.extend(get(class, feature::NAME, DESCRIPTOR));
    code.extend([W::Call(linker.concatenate_strings(2)), W::LocalSet(SCRATCH)]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::Beans(IntrospectionException)),
        W::RefNull(NULL_REF),
        W::LocalGet(SCRATCH),
        false,
    ));
    code.extend([
        W::LocalSet(METHOD),
        W::Call(word("java.beans.IntrospectionException: ", linker)),
        W::LocalGet(SCRATCH),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(SCRATCH),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::AssertionError),
        W::LocalGet(METHOD),
        W::LocalGet(SCRATCH),
        true,
    ));
    code.push(W::Throw(exceptions::TAG));
}
