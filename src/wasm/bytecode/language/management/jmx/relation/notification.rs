//! Relation event payloads. Normalize ObjectName subclasses at the input boundary.
use super::*;
const NAME: Builtin = super::super::super::NAME;
const ITER: Builtin = Builtin::Collections(collections::Class::Iterator);
const OUT: u32 = 12;
const CURSOR: u32 = 13;
const TEMP: u32 = 14;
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
        c.extend([W::LocalGet(1), W::Call(word(ty, l)), W::Call(equals)]);
        if i != 0 {
            c.push(W::I32Or);
        }
    }
    c.extend([W::I32And, W::I32Eqz, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::Call(word(INVALID, l)),
        c,
    );
    c.push(W::End);
    store(class, 7, 6, c);
    store(class, 8, 7, c);
    let normalize = static_call(
        class,
        NAME,
        "getInstance",
        "(Ljavax/management/ObjectName;)Ljavax/management/ObjectName;",
        l,
    )?;
    c.extend([
        W::LocalGet(8),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(8),
        W::Call(normalize),
        W::LocalSet(TEMP),
    ]);
    store(class, 9, TEMP, c);
    c.push(W::End);
    let lists: &[(u32, u32)] = if update {
        store(class, 10, 9, c);
        &[(11, 13), (10, 12)]
    } else {
        &[(9, 11)]
    };
    let (list, empty) = collections::constructor(class, ARRAY_LIST, "()V", l)?;
    let name = l.classes.load_builtin(NAME);
    for &(arg, slot) in lists {
        c.extend([
            W::LocalGet(arg),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::StructNewDefault(list),
            W::LocalTee(OUT),
            W::Call(empty),
            W::LocalGet(arg),
            W::Call(virtual_call(LIST, "iterator", "()Ljava/util/Iterator;", l)?),
            W::LocalSet(CURSOR),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(CURSOR),
            W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(OUT),
            W::LocalGet(CURSOR),
            W::Call(virtual_call(ITER, "next", ITEM, l)?),
        ]);
        l.checked_cast(name, TEMP, c);
        c.extend([
            W::Call(normalize),
            W::Call(virtual_call(ARRAY_LIST, "add", "(Ljava/lang/Object;)Z", l)?),
            W::Drop,
            W::Br(0),
            W::End,
            W::End,
        ]);
        store(class, slot, OUT, c);
        c.push(W::End);
    }
    Ok(vec![PAYLOAD; if update { 3 } else { 5 }])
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
