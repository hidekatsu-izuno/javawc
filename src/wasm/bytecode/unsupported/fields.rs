//! Offsets are opaque guest tokens. Keep a private Field copy per registration
//! on the Unsafe singleton so setAccessible on the caller's Field is unchanged.
use super::*;
use crate::wasm::bytecode::{documents::virtual_call, reflection::ACCESSIBLE};

fn head<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    field(
        l.classes.load_builtin(Builtin::Unsupported(Unsafe)),
        0,
        0,
        c,
    );
}

fn item(array: u32, node: u32, index: i32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(node),
        cast(array),
        W::I32Const(index),
        W::ArrayGet(array),
    ]);
}

fn token(array: u32, node: u32, c: &mut Vec<W<'static>>) {
    item(array, node, 1, c);
    c.extend([W::RefCastNonNull(HeapType::I31), W::I31GetU]);
}

pub(super) fn offset<R: Read + Seek>(
    name: &str,
    l: &mut Linker<R>,
    mut c: Vec<W<'static>>,
) -> Result<Body> {
    let ty = l.builtin_instance(Builtin::Field);
    let declaring = virtual_call(
        Builtin::Field,
        "getDeclaringClass",
        "()Ljava/lang/Class;",
        l,
    )?;
    let stat = name != "objectFieldOffset";
    nonnull(1, l, &mut c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::Field, "getModifiers", "()I", l)?),
        W::I32Const(i32::from(STATIC)),
        W::I32And,
        W::I32Eqz,
        W::I32Const(i32::from(stat)),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, l, &mut c);
    c.push(W::End);
    if name == "staticFieldBase" {
        c.extend([W::LocalGet(1), W::Call(declaring), W::End]);
        return Ok(Body::new([], c));
    }
    let array = l.classes.load("[Ljava/lang/Object;")?;
    const NODE: u32 = 2;
    const NEXT: u32 = 3;
    head(l, &mut c);
    c.extend([
        W::LocalTee(NODE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(8),
        W::LocalSet(NEXT),
        W::Else,
    ]);
    token(array, NODE, &mut c);
    c.extend([
        W::I32Const(8),
        W::I32Add,
        W::LocalSet(NEXT),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
    ]);
    item(array, NODE, 0, &mut c);
    c.extend([
        W::Call(virtual_call(
            Builtin::Field,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::If(BlockType::Empty),
    ]);
    token(array, NODE, &mut c);
    c.extend([W::I64ExtendI32U, W::Return, W::End]);
    item(array, NODE, 2, &mut c);
    c.extend([
        W::LocalTee(NODE),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    let owner = l.classes.load_builtin(Builtin::Unsupported(Unsafe));
    c.extend([W::LocalGet(0), cast(owner)]);
    // AccessibleObject followed by Field's metadata, including shared image IDs.
    for slot in 0..7 {
        if slot == ACCESSIBLE {
            c.push(W::I32Const(1));
        } else {
            field(ty, slot, 1, &mut c);
        }
    }
    c.extend([W::StructNew(ty), W::LocalGet(NEXT), W::RefI31]);
    head(l, &mut c);
    c.extend([
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 3,
        },
        W::StructSet {
            struct_type_index: owner,
            field_index: 0,
        },
        W::LocalGet(NEXT),
        W::I64ExtendI32U,
        W::End,
    ]);
    Ok(Body::new([PAYLOAD, ValType::I32], c))
}

pub(super) fn resolve<R: Read + Seek>(
    node: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = l.classes.load("[Ljava/lang/Object;")?;
    head(l, c);
    c.extend([
        W::LocalSet(node),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(node),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(W::End);
    token(array, node, c);
    c.extend([W::I64ExtendI32U, W::LocalGet(2), W::I64Eq, W::BrIf(1)]);
    item(array, node, 2, c);
    c.extend([W::LocalSet(node), W::Br(0), W::End, W::End]);
    item(array, node, 0, c);
    c.push(W::LocalSet(node));
    Ok(())
}

pub(super) fn accessor<R: Read + Seek>(kind: u8, write: bool, l: &mut Linker<R>) -> Result<u32> {
    let suffix = match kind {
        b'B' => "Byte",
        b'C' => "Char",
        b'Z' => "Boolean",
        b'S' => "Short",
        b'I' => "Int",
        b'J' => "Long",
        b'F' => "Float",
        b'D' => "Double",
        b'L' => "",
        _ => unreachable!(),
    };
    let ty = if kind == b'L' {
        "Ljava/lang/Object;".to_string()
    } else {
        (kind as char).to_string()
    };
    let (method, desc) = if write {
        (format!("set{suffix}"), format!("(Ljava/lang/Object;{ty})V"))
    } else {
        (format!("get{suffix}"), format!("(Ljava/lang/Object;){ty}"))
    };
    virtual_call(Builtin::Field, &method, &desc, l)
}
