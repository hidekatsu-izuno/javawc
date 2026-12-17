//! Prepare the entire batch before inserting any row. The temporary map
//! remembers the first position of duplicate indexes for the diagnostic.
use super::*;
const ITEM: u32 = 2;
const INDEX: u32 = 3;
const TEMP: u32 = 4;
const POSITIONS: u32 = 5;
const KEYS: u32 = 6;
const I: u32 = 7;
const INTEGER: Builtin = Builtin::Wrapper(Primitive::Int);

pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bulk = matches!(op, Op::Bulk(false));
    l.classes.load(ROWS)?;
    let array = l.classes.reference_array().expect("CompositeData array storage");
    match op {
        Op::Bulk(true) => return from_map(l, c),
        Op::Bulk(false) => {
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::Return,
                W::End,
                W::LocalGet(1),
                cast(array),
                W::ArrayLen,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::Return,
                W::End,
            ]);
            let (ty, new) = collections::constructor(class, HASH, "()V", l)?;
            c.extend([
                W::StructNewDefault(ty),
                W::LocalTee(POSITIONS),
                W::Call(new),
                W::LocalGet(1),
                cast(array),
                W::ArrayLen,
                W::ArrayNewDefault(l.classes.load(OBJECTS)?),
                W::LocalSet(KEYS),
            ]);
            start(array, c);
        }
        Op::Put(true) => {
            c.push(W::LocalGet(2));
            let row = l.classes.load_builtin(ROW);
            l.checked_cast(row, ITEM, c);
            c.push(W::LocalSet(ITEM));
        }
        _ => c.extend([W::LocalGet(1), W::LocalSet(ITEM)]),
    }
    calculate(class, l, c)?;
    if matches!(op, Op::Index) {
        c.extend([
            W::LocalGet(INDEX),
            W::Call(virtual_call(LIST, "toArray", "()[Ljava/lang/Object;", l)?),
        ]);
        return Ok(vec![PAYLOAD; 3]);
    }
    field(class, CONTENTS, 0, c);
    c.extend([
        W::LocalGet(INDEX),
        W::Call(virtual_call(MAP, "containsKey", TEST, l)?),
    ]);
    data::fail(
        builtin(KeyAlreadyExistsException),
        "Argument value's index, calculated according to this TabularData instance's tabularType, already refers to a value in this table.",
        l,
        c,
    );
    if bulk {
        let num = number(class, l)?;
        let objects = l.classes.load(OBJECTS)?;
        c.extend([W::LocalGet(POSITIONS),W::LocalGet(INDEX),W::LocalGet(I),W::Call(static_call(class,INTEGER,"valueOf","(I)Ljava/lang/Integer;",l)?),W::Call(virtual_call(HASH,"put",PUT,l)?),W::LocalTee(TEMP),W::RefIsNull,W::I32Eqz,W::If(BlockType::Empty),
 W::Call(word("Argument elements values[",l)),W::LocalGet(I),W::Call(num),W::Call(word("] and values[",l)),W::LocalGet(TEMP),W::Call(virtual_call(INTEGER,"intValue","()I",l)?),W::Call(num),
 W::Call(word("] have the same indexes, calculated according to this TabularData instance's tabularType.",l))]);
        error(KeyAlreadyExistsException, 5, TEMP, l, c);
        c.extend([
            W::LocalGet(KEYS),
            cast(objects),
            W::LocalGet(I),
            W::LocalGet(INDEX),
            W::ArraySet(objects),
        ]);
        finish(c);
        start(array, c);
        c.extend([
            W::LocalGet(KEYS),
            cast(objects),
            W::LocalGet(I),
            W::ArrayGet(objects),
            W::LocalSet(INDEX),
        ]);
    }
    field(class, CONTENTS, 0, c);
    c.extend([
        W::LocalGet(INDEX),
        W::LocalGet(ITEM),
        W::Call(virtual_call(MAP, "put", PUT, l)?),
        W::Drop,
    ]);
    if bulk {
        finish(c);
        return Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT]);
    }
    if matches!(op, Op::Put(true)) {
        c.push(W::LocalGet(ITEM));
        return Ok(vec![PAYLOAD; 2]);
    }
    Ok(vec![PAYLOAD; 3])
}
fn start(array: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::I32Const(0),
        W::LocalSet(I),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(I),
        W::ArrayGet(array),
        W::LocalSet(ITEM),
    ]);
}
fn finish(c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(I),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(I),
        W::Br(0),
        W::End,
        W::End,
    ]);
}
fn calculate<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([W::LocalGet(ITEM), W::RefIsNull]);
    data::fail(
        Builtin::NullPointerException,
        "Argument value cannot be null.",
        l,
        c,
    );
    row_type(class, l, c)?;
    let show = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
        l,
    )?;
    c.extend([
        W::LocalGet(ITEM),
        W::Call(virtual_call(builtin(CompositeType), "isValue", TEST, l)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word("Argument value's composite type [", l)),
        W::LocalGet(ITEM),
        W::Call(virtual_call(ROW, "getCompositeType", ROW_DESC, l)?),
        W::Call(show),
        W::Call(word(
            "] is not assignable to this TabularData instance's row type [",
            l,
        )),
    ]);
    row_type(class, l, c)?;
    c.extend([W::Call(show), W::Call(word("].", l))]);
    error(InvalidOpenTypeException, 5, TEMP, l, c);
    c.push(W::LocalGet(ITEM));
    field(class, NAMES, 0, c);
    c.extend([
        W::Call(virtual_call(
            ROW,
            "getAll",
            "([Ljava/lang/String;)[Ljava/lang/Object;",
            l,
        )?),
        W::Call(as_list(class, l)?),
        W::Call(static_call(
            class,
            Builtin::Collections(Coll::Collections),
            "unmodifiableList",
            "(Ljava/util/List;)Ljava/util/List;",
            l,
        )?),
        W::LocalSet(INDEX),
    ]);
    Ok(())
}
fn from_map<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<Vec<ValType>> {
    let size = virtual_call(MAP, "size", SIZE, l)?;
    c.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(size),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(MAP, "values", VALUES, l)?),
        W::LocalGet(1),
        W::Call(size),
        W::ArrayNewDefault(l.classes.load(ROWS)?),
        W::Call(virtual_call(COLLECTION, "toArray", TO_ARRAY, l)?),
        W::LocalSet(2),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalTee(2));
    let store = l.classes.load_builtin(Builtin::ArrayStoreException);
    l.type_test(store, c);
    data::fail(
        Builtin::ClassCastException,
        "Map argument t contains values which are not instances of {@code CompositeData}",
        l,
        c,
    );
    c.extend([
        W::LocalGet(2),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(0),
        W::LocalGet(2),
        W::Call(virtual_call(SELF, "putAll", BULK, l)?),
    ]);
    Ok(vec![PAYLOAD])
}
