//! Exact array descriptors are sufficient. Only a covariant implementation
//! array needs a walk to verify the OpenType of its individual rows.
use super::*;
use crate::wasm::bytecode::documents::nonnull;
const CURRENT: u32 = 1;
const MIRROR: u32 = 2;
const LEAF: u32 = 3;
const TARGET: u32 = 4;
const PARENTS: u32 = 5;
const INDICES: u32 = 6;
const ITEM: u32 = 7;
const RANK: u32 = 8;
const DEPTH: u32 = 9;
const I: u32 = 10;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let is_array = virtual_call(Builtin::Class, "isArray", "()Z", l)?;
    c.extend([W::LocalGet(CURRENT), W::RefIsNull, W::I32Eqz]);
    composite::reject(c);
    c.extend([
        W::LocalGet(CURRENT),
        W::Call(virtual_call(Builtin::Object, "getClass", COMPONENT, l)?),
        W::LocalTee(MIRROR),
        W::Call(is_array),
    ]);
    composite::reject(c);
    field(class, CLASS, 0, c);
    c.extend([
        W::LocalGet(MIRROR),
        W::Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
        W::Call(l.string_equals()),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    field(class, ELEMENT, 0, c);
    c.extend([
        W::Call(virtual_call(OPEN, "getClassName", TEXT, l)?),
        W::LocalSet(LEAF),
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    for kind in [CompositeData, TabularData] {
        let id = l.classes.load_builtin(builtin(kind));
        c.extend([
            W::LocalGet(LEAF),
            W::Call(word(&kind.name().replace('/', "."), l)),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
            W::Call(l.class_mirror(id).1),
            W::Br(1),
            W::End,
        ]);
    }
    c.extend([W::I32Const(0), W::Return, W::End, W::LocalSet(TARGET)]);
    field(class, DIM, 0, c);
    c.extend([
        W::LocalSet(RANK),
        W::Loop(BlockType::Empty),
        W::LocalGet(MIRROR),
        W::Call(is_array),
    ]);
    composite::reject(c);
    c.extend([
        W::LocalGet(MIRROR),
        W::Call(virtual_call(
            Builtin::Class,
            "getComponentType",
            COMPONENT,
            l,
        )?),
        W::LocalSet(MIRROR),
        W::LocalGet(DEPTH),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(DEPTH),
        W::LocalGet(RANK),
        W::I32LtS,
        W::BrIf(0),
        W::End,
        W::LocalGet(TARGET),
        W::LocalGet(MIRROR),
        W::Call(virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            l,
        )?),
    ]);
    composite::reject(c);
    // Keep the cursor stack proportional to rank, independent of row count.
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    // The cursor can hold any covariant implementation array. Only the
    // private stack below is allocated as an exact Object[].
    let reference = l.classes.reference_array().expect("Object array storage");
    let ints = l.classes.load("[I")?;
    c.extend([
        W::LocalGet(RANK),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(RANK),
        W::If(BlockType::Empty),
        W::LocalGet(RANK),
        W::ArrayNewDefault(objects),
        W::LocalSet(PARENTS),
        W::LocalGet(RANK),
        W::ArrayNewDefault(ints),
        W::LocalSet(INDICES),
        W::End,
        W::I32Const(0),
        W::LocalSet(DEPTH),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
        W::LocalGet(CURRENT),
        cast(reference),
        W::ArrayLen,
        W::I32GeU,
        W::If(BlockType::Empty),
        W::LocalGet(DEPTH),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(DEPTH),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(DEPTH),
        W::LocalGet(PARENTS),
        cast(objects),
        W::LocalGet(DEPTH),
        W::ArrayGet(objects),
        W::LocalSet(CURRENT),
        W::LocalGet(INDICES),
        cast(ints),
        W::LocalGet(DEPTH),
        W::ArrayGet(ints),
        W::LocalSet(I),
        W::Br(1),
        W::End,
        W::LocalGet(CURRENT),
        cast(reference),
        W::LocalGet(I),
        W::ArrayGet(reference),
        W::LocalSet(ITEM),
        W::LocalGet(I),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(I),
        W::LocalGet(DEPTH),
        W::LocalGet(RANK),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(ITEM),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(0),
        W::Call(virtual_call(THIS, "getElementOpenType", ELEMENT_TYPE, l)?),
        W::LocalGet(ITEM),
        W::Call(virtual_call(OPEN, "isValue", TEST, l)?),
    ]);
    composite::reject(c);
    c.push(W::Else);
    nonnull(ITEM, l, c);
    c.extend([
        W::LocalGet(PARENTS),
        cast(objects),
        W::LocalGet(DEPTH),
        W::LocalGet(CURRENT),
        W::ArraySet(objects),
        W::LocalGet(INDICES),
        cast(ints),
        W::LocalGet(DEPTH),
        W::LocalGet(I),
        W::ArraySet(ints),
        W::LocalGet(DEPTH),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(DEPTH),
        W::LocalGet(ITEM),
        W::LocalSet(CURRENT),
        W::I32Const(0),
        W::LocalSet(I),
        W::End,
        W::Br(0),
        W::End,
        W::Unreachable,
    ]);
    Ok(vec![
        PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT, INT, INT,
    ])
}
