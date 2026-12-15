use super::*;

pub(super) fn emit<R: Read + Seek>(
    method: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::collections::Class as Coll;
    let pair = matches!(method, Method::Build(true));
    let map = matches!(method, Method::FromMap);
    const KEYS: u32 = 3;
    const DATA: u32 = 4;
    const KEY: u32 = 5;
    const VALUE: u32 = 6;
    const I: u32 = 7;
    const POS: u32 = 8;
    const CMP: u32 = 9;
    const COUNT: u32 = 10;
    const END: u32 = 11;
    const MID: u32 = 12;
    let names = l.classes.load(NAMES)?;
    let values = l.classes.load(VALUES)?;
    let illegal = l.exception(Builtin::IllegalArgumentException);
    let reject = |message, c: &mut Vec<_>| {
        c.push(W::If(BlockType::Empty));
        exceptions::throw_new_with_message(illegal, W::Call(message), c);
        c.push(W::End);
    };
    c.extend([W::LocalGet(1), W::RefIsNull]);
    if pair {
        c.extend([W::LocalGet(2), W::RefIsNull, W::I32Or]);
        reject(word("Null array parameter", l), c);
        c.extend([
            W::LocalGet(1),
            cast(names),
            W::ArrayLen,
            W::LocalGet(2),
            W::RefCastNonNull(ARRAY_HEAP),
            W::ArrayLen,
            W::I32Ne,
        ]);
        reject(word("Different size arrays", l), c);
    } else if map {
        reject(word("Null Map", l), c);
        // Read entry pairs together. Looking up each key separately can reorder
        // an access-ordered map, and would allocate a second pair of arrays.
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(
                Builtin::Collections(Coll::Map),
                "entrySet",
                "()Ljava/util/Set;",
                l,
            )?),
            W::Call(virtual_call(
                Builtin::Collections(Coll::Set),
                "toArray",
                "()[Ljava/lang/Object;",
                l,
            )?),
            W::LocalSet(1),
        ]);
    } else {
        reject(word("Null fields parameter", l), c);
    }
    let input = if map { values } else { names };
    for (local, ty) in [(KEYS, names), (DATA, values)] {
        c.extend([
            W::LocalGet(1),
            cast(input),
            W::ArrayLen,
            W::ArrayNewDefault(ty),
            W::LocalSet(local),
        ]);
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
        W::LocalGet(1),
        cast(input),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        cast(input),
        W::LocalGet(I),
        W::ArrayGet(input),
    ]);
    if map {
        let entry = Builtin::Collections(Coll::MapEntry);
        c.extend([
            W::LocalTee(2),
            W::Call(virtual_call(entry, "getKey", CLONE, l)?),
            W::LocalSet(KEY),
            W::LocalGet(2),
            W::Call(virtual_call(entry, "getValue", CLONE, l)?),
            W::LocalSet(VALUE),
        ]);
        let string = l.classes.load_builtin(Builtin::String);
        c.extend([
            W::LocalGet(KEY),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(KEY),
        ]);
        l.type_test(string, c);
        c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        c.extend(exceptions::throw_new(
            l.exception(Builtin::ClassCastException),
        ));
        c.extend([W::End, W::End]);
    } else {
        c.push(W::LocalSet(KEY));
    }
    if pair {
        c.extend([
            W::LocalGet(2),
            cast(values),
            W::LocalGet(I),
            W::ArrayGet(values),
            W::LocalSet(VALUE),
        ]);
    } else if !map {
        nonnull(KEY, l, c);
        c.extend([
            W::LocalGet(KEY),
            W::I32Const(61),
            W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", l)?),
            W::LocalTee(POS),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        error_with_key("Missing = character: ", KEY, l, c);
        c.extend([
            W::End,
            W::LocalGet(KEY),
            W::LocalGet(POS),
            W::I32Const(1),
            W::I32Add,
            W::Call(virtual_call(
                Builtin::String,
                "substring",
                "(I)Ljava/lang/String;",
                l,
            )?),
            W::LocalSet(VALUE),
            W::LocalGet(KEY),
            W::I32Const(0),
            W::LocalGet(POS),
            W::Call(virtual_call(
                Builtin::String,
                "substring",
                "(II)Ljava/lang/String;",
                l,
            )?),
            W::LocalSet(KEY),
        ]);
    }
    invalid_name(KEY, l, c)?;
    reject(word("Empty or null field name", l), c);
    increment(I, c);
    // Search the sorted prefix before shifting it. Overlapping array.copy
    // moves each suffix in bulk and already sorted inputs need no moves.
    c.extend([
        W::I32Const(0),
        W::LocalSet(POS),
        W::LocalGet(COUNT),
        W::LocalSet(END),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(POS),
        W::LocalGet(END),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(KEY),
        W::LocalGet(KEYS),
        cast(names),
        W::LocalGet(POS),
        W::LocalGet(END),
        W::I32Add,
        W::I32Const(1),
        W::I32ShrU,
        W::LocalTee(MID),
        W::ArrayGet(names),
        W::Call(virtual_call(
            Builtin::String,
            "compareToIgnoreCase",
            "(Ljava/lang/String;)I",
            l,
        )?),
        W::LocalTee(CMP),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    if pair {
        // The array constructor checks Map.put's previous value. A prior
        // null is replaced without changing the first spelling of the key.
        c.extend([
            W::LocalGet(DATA),
            cast(values),
            W::LocalGet(MID),
            W::ArrayGet(values),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(DATA),
            cast(values),
            W::LocalGet(MID),
            W::LocalGet(VALUE),
            W::ArraySet(values),
            W::Br(4),
            W::End,
        ]);
    }
    error_with_key(
        if map {
            "Duplicate name: "
        } else {
            "Duplicate field name: "
        },
        KEY,
        l,
        c,
    );
    c.extend([
        W::End,
        W::LocalGet(CMP),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(MID),
        W::LocalSet(END),
        W::Else,
        W::LocalGet(MID),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(POS),
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(POS),
        W::LocalGet(COUNT),
        W::I32LtU,
        W::If(BlockType::Empty),
    ]);
    for (local, ty) in [(KEYS, names), (DATA, values)] {
        c.extend([
            W::LocalGet(local),
            cast(ty),
            W::LocalGet(POS),
            W::I32Const(1),
            W::I32Add,
            W::LocalGet(local),
            cast(ty),
            W::LocalGet(POS),
            W::LocalGet(COUNT),
            W::LocalGet(POS),
            W::I32Sub,
            W::ArrayCopy {
                array_type_index_dst: ty,
                array_type_index_src: ty,
            },
        ]);
    }
    c.push(W::End);
    for (local, ty, item) in [(KEYS, names, KEY), (DATA, values, VALUE)] {
        c.extend([
            W::LocalGet(local),
            cast(ty),
            W::LocalGet(POS),
            W::LocalGet(item),
            W::ArraySet(ty),
        ]);
    }
    increment(COUNT, c);
    c.extend([W::Br(0), W::End, W::End]);
    if pair {
        c.extend([
            W::LocalGet(COUNT),
            W::LocalGet(I),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        for (local, ty) in [(KEYS, names), (DATA, values)] {
            c.extend([
                W::LocalGet(COUNT),
                W::ArrayNewDefault(ty),
                W::LocalTee(KEY),
                cast(ty),
                W::I32Const(0),
                W::LocalGet(local),
                cast(ty),
                W::I32Const(0),
                W::LocalGet(COUNT),
                W::ArrayCopy {
                    array_type_index_dst: ty,
                    array_type_index_src: ty,
                },
                W::LocalGet(KEY),
                W::LocalSet(local),
            ]);
        }
        c.push(W::End);
    }
    for (field_index, local) in [(0, KEYS), (1, DATA)] {
        c.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(local),
            W::StructSet {
                struct_type_index: class,
                field_index,
            },
        ]);
    }
    let mut locals = vec![PAYLOAD; if pair { 4 } else { 5 }];
    locals.extend([ValType::I32; 6]);
    Ok(locals)
}
fn error_with_key<R: Read + Seek>(
    prefix: &str,
    key: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([
        W::Call(word(prefix, l)),
        W::LocalGet(key),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(key),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::LocalGet(key),
        c,
    );
}
