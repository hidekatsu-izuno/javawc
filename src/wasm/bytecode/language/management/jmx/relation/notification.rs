//! Relation event payloads. Normalize ObjectName subclasses at the input boundary.
use super::*;
const NAME: Builtin = super::super::super::NAME;
const ITER: Builtin = Builtin::Collections(collections::Class::Iterator);
const OUT: u32 = 12;
pub(super) fn init<R: Read + Seek>(
    update: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let init = parent_init(
        class,
        "(Ljava/lang/String;Ljava/lang/Object;JJLjava/lang/String;)V",
        l,
    )?;
    c.extend((0..=5).map(W::LocalGet));
    c.push(W::Call(init));
    for arg in [1, 6, 7] {
        required(arg, INVALID, l, c);
    }
    if update {
        for arg in 9..=11 {
            required(arg, INVALID, l, c);
        }
    }
    for ty in [NAME, builtin(RelationService)] {
        c.push(W::LocalGet(2));
        let id = l.classes.load_builtin(ty);
        l.type_test(id, c);
    }
    c.push(W::I32Or);
    matches_kind(update, 1, l, c)?;
    c.extend([W::I32And, W::I32Eqz, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::Call(word(INVALID, l)),
        c,
    );
    c.push(W::End);
    store(class, 7, 6, c);
    store(class, 8, 7, c);
    store(class, 9, 8, c);
    let lists: &[u32] = if update {
        store(class, 10, 9, c);
        store(class, 12, 10, c);
        store(class, 13, 11, c);
        &[13, 12]
    } else {
        store(class, 11, 9, c);
        &[11]
    };
    normalize(class, 0, lists, OUT, l, c)?;
    Ok(vec![PAYLOAD; if update { 3 } else { 5 }])
}

fn matches_kind<R: Read + Seek>(
    update: bool,
    kind: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let allowed: &[&str] = if update {
        &["jmx.relation.update.basic", "jmx.relation.update.mbean"]
    } else {
        &[
            "jmx.relation.creation.basic",
            "jmx.relation.creation.mbean",
            "jmx.relation.removal.basic",
            "jmx.relation.removal.mbean",
        ]
    };
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?;
    for (i, ty) in allowed.iter().enumerate() {
        c.extend([W::Call(word(ty, l)), W::LocalGet(kind), W::Call(equals)]);
        if i != 0 {
            c.push(W::I32Or);
        }
    }
    Ok(())
}

fn normalize<R: Read + Seek>(
    class: u32,
    object: u32,
    lists: &[u32],
    out: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (cursor, temp) = (out + 1, out + 2);
    let normalize = static_call(
        class,
        NAME,
        "getInstance",
        "(Ljavax/management/ObjectName;)Ljavax/management/ObjectName;",
        l,
    )?;
    field(class, 9, object, c);
    c.extend([
        W::LocalTee(temp),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(object),
        cast(class),
        W::LocalGet(temp),
        W::Call(normalize),
        W::StructSet {
            struct_type_index: class,
            field_index: 9,
        },
        W::End,
    ]);
    let (list, empty) = collections::constructor(class, ARRAY_LIST, "()V", l)?;
    let name = l.classes.load_builtin(NAME);
    for &slot in lists {
        field(class, slot, object, c);
        c.extend([
            W::LocalTee(temp),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::StructNewDefault(list),
            W::LocalTee(out),
            W::Call(empty),
            W::LocalGet(temp),
            W::Call(virtual_call(LIST, "iterator", "()Ljava/util/Iterator;", l)?),
            W::LocalSet(cursor),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(cursor),
            W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(out),
            W::LocalGet(cursor),
            W::Call(virtual_call(ITER, "next", ITEM, l)?),
        ]);
        l.checked_cast(name, temp, c);
        c.extend([
            W::Call(normalize),
            W::Call(virtual_call(ARRAY_LIST, "add", "(Ljava/lang/Object;)Z", l)?),
            W::Drop,
            W::Br(0),
            W::End,
            W::End,
        ]);
        c.extend([
            W::LocalGet(object),
            cast(class),
            W::LocalGet(out),
            W::StructSet {
                struct_type_index: class,
                field_index: slot,
            },
        ]);
        c.push(W::End);
    }
    Ok(())
}

// readObject accepts a cleared source but rejects unrelated source types.
// Never retain a list shared with another object in the input graph.
pub(in crate::wasm::bytecode) fn restore<R: Read + Seek>(
    class: u32,
    object: u32,
    scratch: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use super::super::notifications::{SERIAL_SOURCE, SOURCE, TYPE};
    field(class, SOURCE, object, c);
    c.extend([W::LocalTee(scratch), W::RefIsNull]);
    for ty in [NAME, builtin(RelationService)] {
        c.push(W::LocalGet(scratch));
        let ty = l.classes.load_builtin(ty);
        l.type_test(ty, c);
        c.push(W::I32Or);
    }
    for slot in [7, 8] {
        field(class, slot, object, c);
        c.extend([W::RefIsNull, W::I32Eqz, W::I32And]);
    }
    field(class, TYPE, object, c);
    c.push(W::LocalSet(scratch));
    matches_kind(false, scratch, l, c)?;
    matches_kind(true, scratch, l, c)?;
    for slot in [10, 12, 13] {
        field(class, slot, object, c);
        c.extend([W::RefIsNull, W::I32Eqz, W::I32And]);
    }
    c.extend([W::I32Or, W::I32And, W::I32Eqz, W::If(BlockType::Empty)]);
    for slot in [SOURCE, SERIAL_SOURCE] {
        c.extend([
            W::LocalGet(object),
            cast(class),
            W::RefNull(NULL_REF),
            W::StructSet {
                struct_type_index: class,
                field_index: slot,
            },
        ]);
    }
    exceptions::throw_new_with_message(
        l.exception(Builtin::IoException(exceptions::io::Class::InvalidObject)),
        W::Call(word("Invalid object read", l)),
        c,
    );
    c.push(W::End);
    normalize(class, object, &[12, 13, 11], scratch, l, c)
}

pub(super) fn snapshot<R: Read + Seek>(
    slot: u32,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (list, copy) = collections::constructor(class, ARRAY_LIST, "(Ljava/util/Collection;)V", l)?;
    field(class, slot, 0, c);
    c.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(static_call(
            class,
            Builtin::Collections(collections::Class::Collections),
            "emptyList",
            "()Ljava/util/List;",
            l,
        )?),
        W::Else,
        W::StructNewDefault(list),
        W::LocalTee(2),
        W::LocalGet(1),
        W::Call(copy),
        W::LocalGet(2),
        W::End,
    ]);
    Ok(vec![PAYLOAD; 2])
}
