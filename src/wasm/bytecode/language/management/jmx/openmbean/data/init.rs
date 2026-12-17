use super::*;
use crate::wasm::bytecode::boxing::Primitive;
const ILLEGAL: Builtin = Builtin::IllegalArgumentException;
const OPEN: Builtin = builtin(OpenDataException);
const COPY: u32 = 4;
const KEY: u32 = 5;
const ITEM: u32 = 6;
const IT: u32 = 7;
const MSG: u32 = 8;
const EXPECTED: u32 = 9;
const ACTUAL: u32 = 10;
const TEMP: u32 = 11;
const I: u32 = 12;

fn error<R: Read + Seek>(kind: Builtin, count: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::Call(l.concatenate_strings(count)), W::LocalSet(MSG)]);
    exceptions::throw_new_with_message(l.exception(kind), W::LocalGet(MSG), c);
    c.push(W::End);
}

pub(super) fn emit<R: Read + Seek>(
    map: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (ty, init) = collections::constructor(class, TREE, "()V", l)?;
    let show = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
        l,
    )?;
    c.extend([W::StructNewDefault(ty), W::LocalTee(COPY), W::Call(init)]);
    if map {
        c.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Result(INT)),
            W::I32Const(1),
            W::Else,
            W::LocalGet(2),
            W::Call(virtual_call(MAP, "isEmpty", "()Z", l)?),
            W::End,
        ]);
        fail(ILLEGAL, "Null or empty items map", l, c);
        c.extend([
            W::LocalGet(2),
            W::Call(virtual_call(MAP, "keySet", KEYS, l)?),
        ]);
        keys(IT, KEY, l, c)?;
    } else {
        let names = l.classes.load("[Ljava/lang/String;")?;
        let items = l.classes.reference_array().expect("String array storage");
        let number = static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "toString",
            "(I)Ljava/lang/String;",
            l,
        )?;
        c.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::LocalGet(3),
            W::RefIsNull,
            W::I32Or,
        ]);
        fail(ILLEGAL, "Null itemNames or itemValues", l, c);
        let n = || [W::LocalGet(2), cast(names), W::ArrayLen];
        let v = || [W::LocalGet(3), cast(items), W::ArrayLen];
        c.extend(n());
        c.push(W::I32Eqz);
        c.extend(v());
        c.extend([W::I32Eqz, W::I32Or]);
        fail(ILLEGAL, "Empty itemNames or itemValues", l, c);
        c.extend(n());
        c.extend(v());
        c.extend([
            W::I32Ne,
            W::If(BlockType::Empty),
            W::Call(word("Different lengths: itemNames[", l)),
        ]);
        c.extend(n());
        c.extend([W::Call(number), W::Call(word("], itemValues[", l))]);
        c.extend(v());
        c.extend([W::Call(number), W::Call(word("]", l))]);
        error(ILLEGAL, 5, l, c);
        c.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(I),
        ]);
        c.extend(n());
        c.extend([
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(2),
            cast(names),
            W::LocalGet(I),
            W::ArrayGet(names),
            W::LocalSet(KEY),
            W::LocalGet(3),
            cast(items),
            W::LocalGet(I),
            W::ArrayGet(items),
            W::LocalSet(ITEM),
            W::LocalGet(I),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(I),
        ]);
    }
    c.extend([W::LocalGet(KEY), W::RefIsNull]);
    fail(ILLEGAL, "Null or empty item name", l, c);
    if map {
        let string = l.classes.load_builtin(Builtin::String);
        c.push(W::LocalGet(KEY));
        l.type_test(string, c);
        c.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::Call(word("Item name is not string: ", l)),
            W::LocalGet(KEY),
            W::Call(show),
        ]);
        error(Builtin::ArrayStoreException, 2, l, c);
    }
    c.extend([
        W::LocalGet(KEY),
        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
    ]);
    fail(ILLEGAL, "Null or empty item name", l, c);
    if map {
        c.extend([
            W::LocalGet(2),
            W::LocalGet(KEY),
            W::Call(virtual_call(MAP, "get", GET, l)?),
            W::LocalSet(ITEM),
        ]);
    } else {
        c.extend([
            W::LocalGet(COPY),
            W::LocalGet(KEY),
            W::Call(virtual_call(TREE, "containsKey", TEST, l)?),
            W::If(BlockType::Empty),
            W::Call(word("Duplicate item name ", l)),
            W::LocalGet(KEY),
        ]);
        error(OPEN, 2, l, c);
    }
    c.extend([
        W::LocalGet(COPY),
        W::LocalGet(KEY),
        W::LocalGet(ITEM),
        W::Call(virtual_call(
            TREE,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Drop,
    ]);
    finish(c);
    c.extend([W::LocalGet(1), W::RefIsNull]);
    fail(ILLEGAL, "Argument compositeType cannot be null.", l, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(TYPE, "keySet", KEYS, l)?),
        W::LocalTee(EXPECTED),
        W::LocalGet(COPY),
        W::Call(virtual_call(TREE, "keySet", KEYS, l)?),
        W::LocalTee(ACTUAL),
        W::Call(virtual_call(SET, "equals", TEST, l)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    // Compute diagnostic sets only for a mismatch, preserving sorted key order.
    let list = Builtin::Collections(Coll::ArrayList);
    let (array, new_list) = collections::constructor(class, list, "()V", l)?;
    for (src, other, out) in [(ACTUAL, EXPECTED, 2), (EXPECTED, ACTUAL, 3)] {
        c.extend([
            W::StructNewDefault(array),
            W::LocalTee(out),
            W::Call(new_list),
            W::LocalGet(src),
        ]);
        keys(IT, KEY, l, c)?;
        c.extend([
            W::LocalGet(other),
            W::LocalGet(KEY),
            W::Call(virtual_call(SET, "contains", TEST, l)?),
            W::BrIf(0),
            W::LocalGet(out),
            W::LocalGet(KEY),
            W::Call(virtual_call(list, "add", TEST, l)?),
            W::Drop,
        ]);
        finish(c);
    }
    c.extend([
        W::Call(word(
            "Item names do not match CompositeType: names in items but not in CompositeType: ",
            l,
        )),
        W::LocalGet(2),
        W::Call(show),
        W::Call(word("; names in CompositeType but not in items: ", l)),
        W::LocalGet(3),
        W::Call(show),
    ]);
    error(OPEN, 4, l, c);
    c.push(W::LocalGet(EXPECTED));
    keys(IT, KEY, l, c)?;
    c.extend([
        W::LocalGet(COPY),
        W::LocalGet(KEY),
        W::Call(virtual_call(TREE, "get", GET, l)?),
        W::LocalTee(ITEM),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(1),
        W::LocalGet(KEY),
        W::Call(virtual_call(
            TYPE,
            "getType",
            "(Ljava/lang/String;)Ljavax/management/openmbean/OpenType;",
            l,
        )?),
        W::LocalTee(TEMP),
        W::LocalGet(ITEM),
        W::Call(virtual_call(builtin(OpenType), "isValue", TEST, l)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word("Argument value of wrong type for item ", l)),
        W::LocalGet(KEY),
        W::Call(word(": value ", l)),
        W::LocalGet(ITEM),
        W::Call(show),
        W::Call(word(", type ", l)),
        W::LocalGet(TEMP),
        W::Call(show),
    ]);
    error(OPEN, 6, l, c);
    finish(c);
    for (field_index, slot) in [(0, 1), (1, COPY)] {
        c.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(slot),
            W::StructSet {
                struct_type_index: class,
                field_index,
            },
        ]);
    }
    let mut locals = vec![PAYLOAD; if map { 9 } else { 8 }];
    locals.push(INT);
    Ok(locals)
}
