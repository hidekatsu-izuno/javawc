//! Reverse references: ObjectName -> relation ID -> role names. A repeated
//! reference contributes one entry per occurrence, in role insertion order.
use super::*;
const SET: Builtin = Builtin::Collections(collections::Class::Set);
const ITER: Builtin = Builtin::Collections(collections::Class::Iterator);
const MAP_API: Builtin = Builtin::Collections(collections::Class::Map);
const COPY: &str = "(Ljava/util/Collection;)V";

fn ensure<R: Read + Seek>(
    class: u32,
    map: u32,
    key: u32,
    out: u32,
    kind: Builtin,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(class, kind, "()V", l)?;
    c.extend([
        W::LocalGet(map),
        W::LocalGet(key),
        W::Call(virtual_call(MAP, "get", GET, l)?),
        W::LocalTee(out),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(ty),
        W::LocalTee(out),
        W::Call(init),
        W::LocalGet(map),
        W::LocalGet(key),
        W::LocalGet(out),
        W::Call(virtual_call(MAP, "put", PUT, l)?),
        W::Drop,
        W::End,
    ]);
    Ok(())
}
fn keys<R: Read + Seek>(cursor: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.push(W::Call(virtual_call(
        MAP_API,
        "keySet",
        "()Ljava/util/Set;",
        l,
    )?));
    support::loop_start(SET, cursor, l, c)
}
fn end(c: &mut Vec<W<'static>>) {
    c.extend([W::Br(0), W::End, W::End]);
}

// Called after the removal notification. Iterator.remove avoids mutating a
// live key set while pruning the last relation for an ObjectName.
pub(super) fn remove<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, REFERENCES, 0, c);
    c.push(W::Call(virtual_call(
        MAP,
        "values",
        "()Ljava/util/Collection;",
        l,
    )?));
    support::loop_start(COLLECTION, 2, l, c)?;
    c.extend([
        W::LocalTee(3),
        W::LocalGet(1),
        W::Call(virtual_call(MAP, "remove", GET, l)?),
        W::Drop,
        W::LocalGet(3),
        W::Call(virtual_call(MAP, "isEmpty", "()Z", l)?),
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(virtual_call(ITER, "remove", "()V", l)?),
        W::End,
    ]);
    end(c);
    Ok(())
}

pub(super) fn update<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ROOT: u32 = 4;
    const ROLE_NAME: u32 = 5;
    const OLD: u32 = 6;
    const CURSOR: u32 = 7;
    const OBJECT: u32 = 8;
    const IDS: u32 = 9;
    const NAMES: u32 = 10;
    required(2, INVALID, l, c);
    required(3, INVALID, l, c);
    active(l, c)?;
    field(class, RELATIONS, 0, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(INDEX, "containsKey", HAS, l)?),
        W::I32Eqz,
    ]);
    types::named_error(
        RelationNotFoundException,
        "No relation associated to relation id ",
        1,
        ROOT,
        l,
        c,
    );
    field(class, REFERENCES, 0, c);
    let (list, copy) = collections::constructor(class, ARRAY_LIST, COPY, l)?;
    c.extend([
        W::LocalSet(ROOT),
        W::LocalGet(2),
        W::Call(virtual_call(builtin(Role), "getRoleName", STR, l)?),
        W::LocalSet(ROLE_NAME),
        W::StructNewDefault(list),
        W::LocalTee(OLD),
        W::LocalGet(3),
        W::Call(copy),
        W::LocalGet(2),
        W::Call(virtual_call(builtin(Role), "getRoleValue", ALL, l)?),
    ]);
    support::loop_start(LIST, CURSOR, l, c)?;
    let name = l
        .classes
        .load_builtin(super::super::super::super::super::NAME);
    l.checked_cast(name, OBJECT, c);
    // Cancel exactly one matching old occurrence. Unchanged entries retain
    // their position even if the same target is present in several roles.
    let remove_one = virtual_call(ARRAY_LIST, "remove", HAS, l)?;
    c.extend([
        W::LocalSet(OBJECT),
        W::LocalGet(OLD),
        W::LocalGet(OBJECT),
        W::Call(remove_one),
        W::BrIf(0),
    ]);
    required(OBJECT, INVALID, l, c);
    ensure(class, ROOT, OBJECT, IDS, MAP, l, c)?;
    ensure(class, IDS, 1, NAMES, ARRAY_LIST, l, c)?;
    c.extend([
        W::LocalGet(NAMES),
        W::LocalGet(ROLE_NAME),
        W::Call(virtual_call(ARRAY_LIST, "add", HAS, l)?),
        W::Drop,
    ]);
    end(c);
    c.push(W::LocalGet(OLD));
    support::loop_start(LIST, CURSOR, l, c)?;
    l.checked_cast(name, OBJECT, c);
    c.push(W::LocalSet(OBJECT));
    required(OBJECT, INVALID, l, c);
    let get = virtual_call(MAP, "get", GET, l)?;
    let drop_key = virtual_call(MAP, "remove", GET, l)?;
    c.extend([
        W::LocalGet(ROOT),
        W::LocalGet(OBJECT),
        W::Call(get),
        W::LocalTee(IDS),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(IDS),
        W::LocalGet(1),
        W::Call(get),
        W::LocalTee(NAMES),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(NAMES),
        W::LocalGet(ROLE_NAME),
        W::Call(remove_one),
        W::Drop,
        W::LocalGet(NAMES),
        W::Call(virtual_call(ARRAY_LIST, "isEmpty", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(IDS),
        W::LocalGet(1),
        W::Call(drop_key),
        W::Drop,
        W::LocalGet(IDS),
        W::Call(virtual_call(MAP, "isEmpty", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(ROOT),
        W::LocalGet(OBJECT),
        W::Call(drop_key),
        W::Drop,
    ]);
    end(c);
    super::super::purge::subscribe(true, class, l, c)?;
    Ok(vec![PAYLOAD; 7])
}

pub(super) fn search<R: Read + Seek>(
    associated: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OUT: u32 = 4;
    const IDS: u32 = 5;
    const CURSOR: u32 = 6;
    const ID: u32 = 7;
    const NAMES: u32 = 8;
    const TEMP: u32 = 9;
    const OBJECT: u32 = 10;
    let (map, init) = collections::constructor(class, MAP, "()V", l)?;
    c.extend([W::StructNewDefault(map), W::LocalTee(OUT), W::Call(init)]);
    if associated {
        c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(3),
            W::Call(virtual_call(
                SERVICE,
                "findReferencingRelations",
                SEARCH,
                l,
            )?),
        ]);
        keys(CURSOR, l, c)?;
        c.extend([
            W::LocalSet(ID),
            W::LocalGet(0),
            W::LocalGet(ID),
            W::Call(virtual_call(
                SERVICE,
                "getReferencedMBeans",
                "(Ljava/lang/String;)Ljava/util/Map;",
                l,
            )?),
        ]);
        keys(TEMP, l, c)?;
        c.extend([
            W::LocalTee(OBJECT),
            W::LocalGet(1),
            W::Call(virtual_call(
                super::super::super::super::super::NAME,
                "equals",
                HAS,
                l,
            )?),
            W::BrIf(0),
        ]);
        ensure(class, OUT, OBJECT, NAMES, ARRAY_LIST, l, c)?;
        c.extend([
            W::LocalGet(NAMES),
            W::LocalGet(ID),
            W::Call(virtual_call(ARRAY_LIST, "add", HAS, l)?),
            W::Drop,
        ]);
        end(c);
        end(c);
    } else {
        field(class, REFERENCES, 0, c);
        let get = virtual_call(MAP, "get", GET, l)?;
        c.extend([
            W::LocalGet(1),
            W::Call(get),
            W::LocalTee(IDS),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(OUT),
            W::Return,
            W::End,
            W::LocalGet(IDS),
        ]);
        keys(CURSOR, l, c)?;
        c.extend([
            W::LocalSet(ID),
            W::LocalGet(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        field(class, RELATIONS, 0, c);
        c.extend([
            W::LocalGet(ID),
            W::Call(virtual_call(INDEX, "get", GET, l)?),
            W::Call(virtual_call(BASIC, "getRelationTypeName", STR, l)?),
            W::LocalGet(2),
            W::Call(l.string_equals()),
            W::I32Eqz,
            W::BrIf(1),
            W::End,
        ]);
        let (list, copy) = collections::constructor(class, ARRAY_LIST, COPY, l)?;
        let (_, empty) = collections::constructor(class, ARRAY_LIST, "()V", l)?;
        c.extend([
            W::LocalGet(IDS),
            W::LocalGet(ID),
            W::Call(get),
            W::LocalSet(NAMES),
            W::LocalGet(3),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::StructNewDefault(list),
            W::LocalTee(TEMP),
            W::LocalGet(NAMES),
            W::Call(copy),
            W::Else,
            W::LocalGet(NAMES),
            W::LocalGet(3),
            W::Call(virtual_call(ARRAY_LIST, "contains", HAS, l)?),
            W::I32Eqz,
            W::BrIf(1),
            W::StructNewDefault(list),
            W::LocalTee(TEMP),
            W::Call(empty),
            W::LocalGet(TEMP),
            W::LocalGet(3),
            W::Call(virtual_call(ARRAY_LIST, "add", HAS, l)?),
            W::Drop,
            W::End,
            W::LocalGet(OUT),
            W::LocalGet(ID),
            W::LocalGet(TEMP),
            W::Call(virtual_call(MAP, "put", PUT, l)?),
            W::Drop,
        ]);
        end(c);
    }
    c.push(W::LocalGet(OUT));
    Ok(vec![PAYLOAD; if associated { 7 } else { 6 }])
}
