//! Descriptor names are case insensitive. Arrays use deep value semantics.
use super::*;
use crate::wasm::bytecode::{instant::static_call, streams};
const ARRAYS: Builtin = Builtin::Streams(streams::Class::Arrays);
const STR: &str = "()Ljava/lang/String;";
const HASH: u32 = 2;

fn reject(c: &mut Vec<W<'static>>) {
    c.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
}

pub(super) fn equals<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OTHER: u32 = 2;
    const DIRECT: u32 = 3;
    const I: u32 = 4;
    let names = l.classes.load(NAMES)?;
    let descriptor = builtin(Descriptor);
    c.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(1),
    ]);
    let api = l.classes.load_builtin(descriptor);
    l.type_test(api, c);
    c.push(W::I32Eqz);
    reject(c);
    c.push(W::LocalGet(1));
    l.type_test(class, c);
    c.extend([W::LocalTee(DIRECT), W::If(BlockType::Empty)]);
    field(class, 0, 1, c);
    c.extend([
        W::LocalSet(OTHER),
        W::Else,
        W::LocalGet(1),
        W::Call(virtual_call(
            descriptor,
            "getFieldNames",
            "()[Ljava/lang/String;",
            l,
        )?),
        W::LocalTee(OTHER),
    ]);
    let order = l.object_constant(Builtin::String, "CASE_INSENSITIVE_ORDER");
    c.extend([
        W::Call(l.initialize(order.owner)),
        W::GlobalGet(order.index),
        W::Call(static_call(
            class,
            ARRAYS,
            "sort",
            "([Ljava/lang/Object;Ljava/util/Comparator;)V",
            l,
        )?),
        W::End,
    ]);
    field(class, 0, 0, c);
    c.extend([
        cast(names),
        W::ArrayLen,
        W::LocalGet(OTHER),
        cast(names),
        W::ArrayLen,
        W::I32Ne,
    ]);
    reject(c);
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
        W::LocalGet(OTHER),
        cast(names),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
    ]);
    field(class, 0, 0, c);
    c.extend([
        cast(names),
        W::LocalGet(I),
        W::ArrayGet(names),
        W::LocalGet(OTHER),
        cast(names),
        W::LocalGet(I),
        W::ArrayGet(names),
        W::Call(virtual_call(
            Builtin::String,
            "equalsIgnoreCase",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::I32Eqz,
    ]);
    reject(c);
    increment(I, c);
    c.extend([W::Br(0), W::End, W::End]);
    field(class, 1, 0, c);
    c.extend([W::LocalGet(DIRECT), W::If(BlockType::Result(PAYLOAD))]);
    field(class, 1, 1, c);
    c.extend([
        W::Else,
        W::LocalGet(1),
        W::LocalGet(OTHER),
        W::Call(virtual_call(
            descriptor,
            "getFieldValues",
            "([Ljava/lang/String;)[Ljava/lang/Object;",
            l,
        )?),
        W::End,
        W::Call(static_call(
            class,
            ARRAYS,
            "deepEquals",
            "([Ljava/lang/Object;[Ljava/lang/Object;)Z",
            l,
        )?),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}

fn begin(class: u32, names: u32, i: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(i),
    ]);
    field(class, 0, 0, c);
    c.extend([cast(names), W::ArrayLen, W::I32GeU, W::BrIf(1)]);
}
fn element(class: u32, slot: u32, ty: u32, i: u32, c: &mut Vec<W<'static>>) {
    field(class, slot, 0, c);
    c.extend([cast(ty), W::LocalGet(i), W::ArrayGet(ty)]);
}

pub(super) fn hash<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const I: u32 = 1;
    const SUM: u32 = 2;
    let names = l.classes.load(NAMES)?;
    let values = l.classes.load(VALUES)?;
    // Store the complement so zero-initialized Wasm fields encode the JDK's -1 sentinel.
    field(class, HASH, 0, c);
    c.extend([
        W::LocalTee(SUM),
        W::If(BlockType::Empty),
        W::LocalGet(SUM),
        W::I32Const(-1),
        W::I32Xor,
        W::Return,
        W::End,
    ]);
    begin(class, names, I, c);
    c.push(W::LocalGet(SUM));
    element(class, 0, names, I, c);
    c.extend([
        W::Call(virtual_call(Builtin::String, "toLowerCase", STR, l)?),
        W::Call(virtual_call(Builtin::String, "hashCode", "()I", l)?),
    ]);
    element(class, 1, values, I, c);
    // A one-element array contributes 31 plus the null-safe deep hash of its element.
    c.extend([
        W::ArrayNewFixed {
            array_type_index: values,
            array_size: 1,
        },
        W::Call(static_call(
            class,
            ARRAYS,
            "deepHashCode",
            "([Ljava/lang/Object;)I",
            l,
        )?),
        W::I32Const(31),
        W::I32Sub,
        W::I32Xor,
        W::I32Add,
        W::LocalSet(SUM),
    ]);
    increment(I, c);
    c.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        cast(class),
        W::LocalGet(SUM),
        W::I32Const(-1),
        W::I32Xor,
        W::StructSet {
            struct_type_index: class,
            field_index: HASH,
        },
        W::LocalGet(SUM),
    ]);
    Ok(vec![ValType::I32; 2])
}

pub(super) fn text<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OUT: u32 = 1;
    const ITEM: u32 = 2;
    const I: u32 = 3;
    let names = l.classes.load(NAMES)?;
    let values = l.classes.load(VALUES)?;
    let builder = Builtin::StringBuilder;
    let (ty, init) = collections::constructor(class, builder, "(Ljava/lang/String;)V", l)?;
    let append = virtual_call(
        builder,
        "append",
        "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
        l,
    )?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(OUT),
        W::Call(word("{", l)),
        W::Call(init),
    ]);
    begin(class, names, I, c);
    c.extend([
        W::LocalGet(I),
        W::If(BlockType::Empty),
        W::LocalGet(OUT),
        W::Call(word(", ", l)),
        W::Call(append),
        W::Drop,
        W::End,
        W::LocalGet(OUT),
    ]);
    element(class, 0, names, I, c);
    c.extend([W::Call(append), W::Call(word("=", l)), W::Call(append)]);
    element(class, 1, values, I, c);
    c.extend([
        W::LocalTee(ITEM),
        W::RefTestNonNull(ARRAY_HEAP),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(ITEM),
        W::ArrayNewFixed {
            array_type_index: values,
            array_size: 1,
        },
        W::Call(static_call(
            class,
            ARRAYS,
            "deepToString",
            "([Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?),
        W::LocalTee(ITEM),
        W::I32Const(1),
        W::LocalGet(ITEM),
        W::Call(virtual_call(Builtin::String, "length", "()I", l)?),
        W::I32Const(1),
        W::I32Sub,
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            l,
        )?),
        W::Else,
        W::LocalGet(ITEM),
        W::Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?),
        W::End,
        W::Call(append),
        W::Drop,
    ]);
    increment(I, c);
    c.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(OUT),
        W::Call(word("}", l)),
        W::Call(append),
        W::Call(virtual_call(builder, "toString", STR, l)?),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}
