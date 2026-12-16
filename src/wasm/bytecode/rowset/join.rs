//! Disconnected inner joins. Group right rows by Java keys (including
//! composite keys), then traverse both sides backwards to reproduce the
//! reference implementation's insertion order without quadratic inserts.
use super::*;
use crate::wasm::bytecode::{exceptions, rowmeta};

const JOINABLE: &str = "javax/sql/rowset/Joinable";
const ADD: &str = "(Ljavax/sql/rowset/Joinable;)V";
const MAP: Builtin = Builtin::Collections(Coll::HashMap);
const META_IMPL: Builtin = Builtin::RowMeta(rowmeta::Class::Metadata);
const GET: &str = "(I)Ljava/lang/Object;";
const PUSH: &str = "(Ljava/lang/Object;)Z";
const TEXT: &str = "()Ljava/lang/String;";
const STRINGS: &str = "[Ljava/lang/String;";

fn invoke<R: Read + Seek>(
    owner: Builtin,
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(owner, name, desc, l)?))
}
fn list<R: Read + Seek>(name: &str, desc: &str, l: &mut Linker<R>) -> Result<W<'static>> {
    invoke(LIST, name, desc, l)
}
fn add<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([list("add", PUSH, l)?, W::Drop]);
    Ok(())
}
fn new<R: Read + Seek>(
    kind: Builtin,
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    create(kind, local, l, c)?;
    c.push(W::Drop);
    Ok(())
}
fn items<R: Read + Seek>(
    class: u32,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, slot, 0, c);
    c.push(list("size", "()I", l)?);
    Ok(())
}
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Method(_, name, desc) = m;
    match name {
        "getRowSets" => field(class, SOURCES, 0, c),
        "getRowSetNames" => {
            let array = l.classes.load(STRINGS)?;
            field(class, TABLES, 0, c);
            c.extend([
                W::I32Const(0),
                W::ArrayNewDefault(array),
                list("toArray", "([Ljava/lang/Object;)[Ljava/lang/Object;", l)?,
            ]);
        }
        "setJoinType" => {
            c.extend([W::LocalGet(1), W::I32Const(1), W::I32Ne]);
            reject(l, c);
        }
        "toCachedRowSet" => {
            field(class, VIEW, 0, c);
            c.extend([
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                cast(class),
            ]);
            create(Builtin::RowSet(Cached), 1, l, c)?;
            c.extend([set(class, VIEW), W::End]);
            field(class, VIEW, 0, c);
            return Ok(vec![PAYLOAD]);
        }
        "getWhereClause" => return clause(class, l, c),
        "addRowSet" if desc == ADD => return join(class, l, c),
        "addRowSet" => {
            let multiple = desc.starts_with("([");
            let names = desc.contains("String");
            let set_key = invoke(
                api(JOINABLE),
                "setMatchColumn",
                if names {
                    "(Ljava/lang/String;)V"
                } else {
                    "(I)V"
                },
                l,
            )?;
            let join = invoke(api(Join.interface()), "addRowSet", ADD, l)?;
            let jdbc = l.classes.load_builtin(Builtin::RowSet(Jdbc));
            let reject_jdbc = |local, l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
                c.extend([
                    W::LocalGet(local),
                    W::RefTestNonNull(HeapType::Concrete(jdbc)),
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::ClassCastException, l, c);
                c.push(W::End);
            };
            if multiple {
                let rows = l.classes.load("[Ljavax/sql/RowSet;")?;
                let keys = l.classes.load(if names { STRINGS } else { "[I" })?;
                nonnull(1, l, c);
                nonnull(2, l, c);
                c.extend([
                    W::LocalGet(1),
                    cast(rows),
                    W::ArrayLen,
                    W::LocalTee(3),
                    W::LocalGet(2),
                    cast(keys),
                    W::ArrayLen,
                    W::I32Ne,
                ]);
                reject(l, c);
                begin(4, 3, c);
                c.extend([
                    W::LocalGet(1),
                    cast(rows),
                    W::LocalGet(4),
                    W::ArrayGet(rows),
                    W::LocalSet(5),
                ]);
                reject_jdbc(5, l, c);
                c.extend([
                    W::LocalGet(5),
                    W::LocalGet(2),
                    cast(keys),
                    W::LocalGet(4),
                    W::ArrayGet(keys),
                    set_key,
                    W::LocalGet(0),
                    W::LocalGet(5),
                    join,
                ]);
                end(4, c);
                return Ok(vec![I, I, PAYLOAD]);
            }
            reject_jdbc(1, l, c);
            c.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                set_key,
                W::LocalGet(0),
                W::LocalGet(1),
                join,
            ]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

// Locals for addRowSet(Joinable).
const RIGHT_KEYS: u32 = 2;
const LEFT_KEYS: u32 = 3;
const RIGHT_META: u32 = 4;
const LEFT_META: u32 = 5;
const OUTPUT_META: u32 = 6;
const ROW_LIST: u32 = 7;
const ORIG_LIST: u32 = 8;
const FLAG_LIST: u32 = 9;
const INDEX: u32 = 10;
const KEY: u32 = 11;
const BUCKET: u32 = 12;
const LEFT_ROW: u32 = 13;
const RIGHT_ROW: u32 = 14;
const OUTPUT_ROW: u32 = 15;
const TEMP: u32 = 16;
const SKIP: u32 = 17;
const LEFT_TABLE: u32 = 18;
const RIGHT_TABLE: u32 = 19;
const VIEW_ROWSET: u32 = 20;
const LW: u32 = 21;
const RW: u32 = 22;
const WIDTH: u32 = 23;
const KEY_COUNT: u32 = 24;
const COL: u32 = 25;
const K: u32 = 26;
const LI: u32 = 27;
const RI: u32 = 28;
const DEST: u32 = 29;
const LIMIT: u32 = 30;

fn resolve<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let joinable = api(JOINABLE);
    let ints = l.classes.load("[I")?;
    let strings = l.classes.load(STRINGS)?;
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(1),
        invoke(joinable, "getMatchColumnIndexes", "()[I", l)?,
        W::LocalSet(RIGHT_KEYS),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(TEMP),
        W::RefTestNonNull(HeapType::Concrete(l.builtin_instance(SQL))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TEMP),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(1),
        invoke(joinable, "getMatchColumnNames", "()[Ljava/lang/String;", l)?,
        W::LocalTee(TEMP),
        cast(strings),
        W::ArrayLen,
        W::LocalSet(LIMIT),
    ]);
    begin(K, LIMIT, c);
    c.extend([
        W::LocalGet(TEMP),
        cast(strings),
        W::LocalGet(K),
        W::ArrayGet(strings),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    end(K, c);
    c.extend([
        W::LocalGet(K),
        W::ArrayNewDefault(ints),
        W::LocalSet(RIGHT_KEYS),
    ]);
    begin(COL, K, c);
    c.extend([
        W::LocalGet(RIGHT_KEYS),
        cast(ints),
        W::LocalGet(COL),
        W::LocalGet(1),
        W::LocalGet(TEMP),
        cast(strings),
        W::LocalGet(COL),
        W::ArrayGet(strings),
        invoke(api(RESULT), "findColumn", "(Ljava/lang/String;)I", l)?,
        W::ArraySet(ints),
    ]);
    end(COL, c);
    c.extend([
        W::LocalGet(1),
        W::LocalGet(RIGHT_KEYS),
        invoke(joinable, "setMatchColumn", "([I)V", l)?,
        W::LocalGet(1),
        invoke(joinable, "getMatchColumnIndexes", "()[I", l)?,
        W::LocalSet(RIGHT_KEYS),
        W::End,
    ]);
    Ok(())
}

fn key<R: Read + Seek>(
    row: u32,
    columns: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = l.classes.load(ROW)?;
    let ints = l.classes.load("[I")?;
    c.extend([
        W::LocalGet(KEY_COUNT),
        W::I32Const(1),
        W::I32GtS,
        W::If(BlockType::Empty),
    ]);
    new(LIST, KEY, l, c)?;
    c.push(W::End);
    begin(K, KEY_COUNT, c);
    c.extend([
        W::LocalGet(row),
        cast(array),
        W::LocalGet(columns),
        cast(ints),
        W::LocalGet(K),
        W::ArrayGet(ints),
        W::I32Const(1),
        W::I32Sub,
        W::ArrayGet(array),
        W::LocalSet(TEMP),
    ]);
    if row == LEFT_ROW {
        c.extend([W::LocalGet(TEMP), W::RefIsNull]);
        reject(l, c);
    }
    c.extend([
        W::LocalGet(KEY_COUNT),
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(TEMP),
        W::LocalSet(KEY),
        W::Else,
        W::LocalGet(KEY),
        W::LocalGet(TEMP),
    ]);
    add(l, c)?;
    c.push(W::End);
    end(K, c);
    Ok(())
}

fn append<R: Read + Seek>(
    class: u32,
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    for target in [ROW_LIST, ORIG_LIST] {
        c.extend([W::LocalGet(target), W::LocalGet(local)]);
        add(l, c)?;
    }
    c.extend([
        W::LocalGet(FLAG_LIST),
        W::I32Const(0),
        W::Call(static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "valueOf",
            "(I)Ljava/lang/Integer;",
            l,
        )?),
    ]);
    add(l, c)
}

fn reverse(index: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(index),
    ]);
}
fn join<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = l.classes.load(ROW)?;
    let ints = l.classes.load("[I")?;
    let rs = api(RESULT);
    let cache = api(CACHE);
    let meta = api(META_API);
    let lookup = invoke(MAP, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?;
    c.push(W::LocalGet(1));
    // The Joinable overload consumes the remaining JDBC cursor. OpenJDK
    // keeps a disconnected snapshot and copies only numeric match columns.
    let jdbc = l.classes.load_builtin(Builtin::RowSet(Jdbc));
    c.extend([
        W::RefTestNonNull(HeapType::Concrete(jdbc)),
        W::If(BlockType::Empty),
    ]);
    create(Builtin::RowSet(Cached), VIEW_ROWSET, l, c)?;
    c.extend([
        W::LocalGet(1),
        invoke(cache, "populate", "(Ljava/sql/ResultSet;)V", l)?,
        W::LocalGet(1),
        invoke(api(JOINABLE), "getMatchColumnIndexes", "()[I", l)?,
        W::LocalTee(TEMP),
        cast(ints),
        W::ArrayLen,
        W::LocalSet(LIMIT),
    ]);
    begin(K, LIMIT, c);
    c.extend([
        W::LocalGet(TEMP),
        cast(ints),
        W::LocalGet(K),
        W::ArrayGet(ints),
        W::I32Const(-1),
        W::I32Eq,
        W::BrIf(1),
    ]);
    end(K, c);
    c.extend([
        W::LocalGet(K),
        W::ArrayNewDefault(ints),
        W::LocalTee(RIGHT_KEYS),
        cast(ints),
        W::I32Const(0),
        W::LocalGet(TEMP),
        cast(ints),
        W::I32Const(0),
        W::LocalGet(K),
        W::ArrayCopy {
            array_type_index_src: ints,
            array_type_index_dst: ints,
        },
        W::LocalGet(VIEW_ROWSET),
        W::LocalGet(RIGHT_KEYS),
        invoke(api(JOINABLE), "setMatchColumn", "([I)V", l)?,
        W::LocalGet(VIEW_ROWSET),
        W::LocalSet(1),
        W::End,
        W::LocalGet(1),
    ]);
    let ty = l.classes.load_builtin(cache);
    l.type_test(ty, c);
    c.push(W::I32Eqz);
    reject(l, c);
    c.extend([W::LocalGet(1), invoke(cache, "size", "()I", l)?, W::I32Eqz]);
    reject(l, c);
    resolve(l, c)?;
    c.extend([
        W::LocalGet(1),
        invoke(rs, "getMetaData", "()Ljava/sql/ResultSetMetaData;", l)?,
        W::LocalTee(RIGHT_META),
        invoke(meta, "getColumnCount", "()I", l)?,
        W::LocalSet(RW),
        W::LocalGet(1),
        invoke(cache, "getTableName", TEXT, l)?,
        W::LocalSet(RIGHT_TABLE),
    ]);
    for target in [ROW_LIST, ORIG_LIST, FLAG_LIST] {
        new(LIST, target, l, c)?;
    }
    items(class, SOURCES, l, c)?;
    c.push(W::If(BlockType::Empty));
    field(class, META, 0, c);
    c.extend([
        W::LocalTee(LEFT_META),
        invoke(meta, "getColumnCount", "()I", l)?,
        W::LocalSet(LW),
    ]);
    field(class, MATCH, 0, c);
    c.extend([
        W::LocalTee(LEFT_KEYS),
        cast(ints),
        W::ArrayLen,
        W::LocalSet(LIMIT),
        W::LocalGet(RW),
        W::ArrayNewDefault(ints),
        W::LocalSet(SKIP),
    ]);
    begin(KEY_COUNT, LIMIT, c);
    c.extend([
        W::LocalGet(LEFT_KEYS),
        cast(ints),
        W::LocalGet(KEY_COUNT),
        W::ArrayGet(ints),
        W::LocalTee(COL),
        W::I32Const(-1),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(COL),
        W::I32Const(1),
        W::I32Sub,
        W::LocalGet(LW),
        W::I32GeU,
    ]);
    reject(l, c);
    c.extend([
        W::LocalGet(KEY_COUNT),
        W::LocalGet(RIGHT_KEYS),
        cast(ints),
        W::ArrayLen,
        W::I32GeU,
    ]);
    reject(l, c);
    c.extend([
        W::LocalGet(RIGHT_KEYS),
        cast(ints),
        W::LocalGet(KEY_COUNT),
        W::ArrayGet(ints),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(COL),
        W::LocalGet(RW),
        W::I32GeU,
    ]);
    reject(l, c);
    c.extend([
        W::LocalGet(SKIP),
        cast(ints),
        W::LocalGet(COL),
        W::ArrayGet(ints),
    ]);
    reject(l, c);
    c.extend([
        W::LocalGet(SKIP),
        cast(ints),
        W::LocalGet(COL),
        W::I32Const(1),
        W::ArraySet(ints),
    ]);
    end(KEY_COUNT, c);
    c.extend([W::LocalGet(KEY_COUNT), W::I32Eqz]);
    reject(l, c);
    c.extend([
        W::LocalGet(LW),
        W::LocalGet(RW),
        W::I32Add,
        W::LocalGet(KEY_COUNT),
        W::I32Sub,
        W::LocalSet(WIDTH),
    ]);
    new(MAP, INDEX, l, c)?;
    c.push(W::End);
    c.extend([
        W::LocalGet(1),
        invoke(rs, "beforeFirst", "()V", l)?,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        invoke(rs, "next", "()Z", l)?,
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(RW),
        W::ArrayNewDefault(array),
        W::LocalSet(RIGHT_ROW),
    ]);
    begin(COL, RW, c);
    c.extend([
        W::LocalGet(RIGHT_ROW),
        cast(array),
        W::LocalGet(COL),
        W::LocalGet(1),
        W::LocalGet(COL),
        W::I32Const(1),
        W::I32Add,
        invoke(rs, "getObject", GET, l)?,
        W::ArraySet(array),
    ]);
    end(COL, c);
    c.extend([W::LocalGet(INDEX), W::RefIsNull, W::If(BlockType::Empty)]);
    append(class, RIGHT_ROW, l, c)?;
    c.push(W::Else);
    key(RIGHT_ROW, RIGHT_KEYS, l, c)?;
    c.extend([
        W::LocalGet(INDEX),
        W::LocalGet(KEY),
        lookup.clone(),
        W::LocalTee(BUCKET),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    new(LIST, BUCKET, l, c)?;
    c.extend([
        W::LocalGet(INDEX),
        W::LocalGet(KEY),
        W::LocalGet(BUCKET),
        invoke(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?,
        W::Drop,
        W::End,
        W::LocalGet(BUCKET),
        W::LocalGet(RIGHT_ROW),
    ]);
    add(l, c)?;
    c.extend([W::End, W::Br(0), W::End, W::End]);
    c.extend([
        W::LocalGet(INDEX),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(RIGHT_META),
        W::LocalSet(OUTPUT_META),
    ]);
    threads::store(class, 0, MATCH, W::LocalGet(RIGHT_KEYS), c);
    threads::store(class, 0, TABLE, W::LocalGet(RIGHT_TABLE), c);
    c.push(W::Else);
    size(class, l, c)?;
    reverse(LI, c);
    field(class, ROWS, 0, c);
    c.extend([W::LocalGet(LI), list("get", GET, l)?, W::LocalSet(LEFT_ROW)]);
    key(LEFT_ROW, LEFT_KEYS, l, c)?;
    c.extend([
        W::LocalGet(INDEX),
        W::LocalGet(KEY),
        lookup,
        W::LocalTee(BUCKET),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(BUCKET),
        list("size", "()I", l)?,
    ]);
    reverse(RI, c);
    c.extend([
        W::LocalGet(BUCKET),
        W::LocalGet(RI),
        list("get", GET, l)?,
        W::LocalSet(RIGHT_ROW),
        W::LocalGet(WIDTH),
        W::ArrayNewDefault(array),
        W::LocalTee(OUTPUT_ROW),
        cast(array),
        W::I32Const(0),
        W::LocalGet(LEFT_ROW),
        cast(array),
        W::I32Const(0),
        W::LocalGet(LW),
        W::LocalTee(DEST),
        W::ArrayCopy {
            array_type_index_src: array,
            array_type_index_dst: array,
        },
    ]);
    begin(COL, RW, c);
    c.extend([
        W::LocalGet(SKIP),
        cast(ints),
        W::LocalGet(COL),
        W::ArrayGet(ints),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(OUTPUT_ROW),
        cast(array),
        W::LocalGet(DEST),
        W::LocalGet(RIGHT_ROW),
        cast(array),
        W::LocalGet(COL),
        W::ArrayGet(array),
        W::ArraySet(array),
        W::LocalGet(DEST),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(DEST),
        W::End,
    ]);
    end(COL, c);
    append(class, OUTPUT_ROW, l, c)?;
    c.extend([W::Br(0), W::End, W::End, W::Br(0), W::End, W::End]);
    field(class, TABLE, 0, c);
    c.push(W::LocalSet(LEFT_TABLE));
    metadata(l, c)?;
    for t in [LEFT_TABLE, RIGHT_TABLE] {
        field(class, TABLES, 0, c);
        c.push(W::LocalGet(t));
        add(l, c)?;
    }
    threads::store(class, 0, TABLE, NIL, c);
    c.push(W::End);
    field(class, SOURCES, 0, c);
    c.push(W::LocalGet(1));
    add(l, c)?;
    new(Builtin::RowSet(Cached), VIEW_ROWSET, l, c)?;
    let view = l.builtin_instance(Builtin::RowSet(Cached));
    for (slot, local) in [
        (META, OUTPUT_META),
        (ROWS, ROW_LIST),
        (ORIGINALS, ORIG_LIST),
        (FLAGS, FLAG_LIST),
    ] {
        threads::store(class, 0, slot, W::LocalGet(local), c);
        threads::store(view, VIEW_ROWSET, slot, W::LocalGet(local), c);
    }
    for slot in [MATCH, TABLE] {
        c.extend([W::LocalGet(VIEW_ROWSET), cast(view)]);
        field(class, slot, 0, c);
        c.push(set(view, slot));
    }
    threads::store(class, 0, VIEW, W::LocalGet(VIEW_ROWSET), c);
    threads::store(class, 0, POS, W::I32Const(0), c);
    threads::store(class, 0, BUFFER, NIL, c);
    Ok([vec![PAYLOAD; 19], vec![I; 10]].concat())
}

fn metadata<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    new(META_IMPL, OUTPUT_META, l, c)?;
    let ints = l.classes.load("[I")?;
    c.extend([
        W::LocalGet(OUTPUT_META),
        W::LocalGet(WIDTH),
        invoke(META_IMPL, "setColumnCount", "(I)V", l)?,
        W::LocalGet(ROW_LIST),
        list("size", "()I", l)?,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(DEST),
    ]);
    for (source, width, table) in [(LEFT_META, LW, LEFT_TABLE), (RIGHT_META, RW, RIGHT_TABLE)] {
        begin(COL, width, c);
        if source == RIGHT_META {
            c.extend([
                W::LocalGet(SKIP),
                cast(ints),
                W::LocalGet(COL),
                W::ArrayGet(ints),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
        }
        c.extend([
            W::LocalGet(DEST),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(DEST),
        ]);
        for &(name, ty) in xml::COLUMNS {
            c.extend([W::LocalGet(OUTPUT_META), W::LocalGet(DEST)]);
            if name == "TableName" {
                c.push(W::LocalGet(table));
                if source == LEFT_META {
                    c.push(W::LocalSet(TEMP));
                    begin(K, KEY_COUNT, c);
                    c.extend([
                        W::LocalGet(LEFT_KEYS),
                        cast(ints),
                        W::LocalGet(K),
                        W::ArrayGet(ints),
                        W::LocalGet(COL),
                        W::I32Const(1),
                        W::I32Add,
                        W::I32Eq,
                        W::If(BlockType::Empty),
                    ]);
                    for t in [LEFT_TABLE, RIGHT_TABLE] {
                        if t == RIGHT_TABLE {
                            c.push(W::Call(concat::word("#", l)));
                        }
                        c.extend([
                            W::LocalGet(t),
                            W::RefIsNull,
                            W::If(BlockType::Result(PAYLOAD)),
                            W::Call(concat::word("null", l)),
                            W::Else,
                            W::LocalGet(t),
                            W::End,
                        ]);
                    }
                    c.extend([W::Call(l.concatenate_strings(3)), W::LocalSet(TEMP), W::End]);
                    end(K, c);
                    c.push(W::LocalGet(TEMP));
                }
            } else {
                let prefix = if ty == "Z" || name == "Nullable" {
                    "is"
                } else {
                    "get"
                };
                c.extend([
                    W::LocalGet(source),
                    W::LocalGet(COL),
                    W::I32Const(1),
                    W::I32Add,
                    invoke(
                        api(META_API),
                        &format!("{prefix}{name}"),
                        &format!("(I){ty}"),
                        l,
                    )?,
                ]);
            }
            c.push(invoke(
                META_IMPL,
                &format!("set{name}"),
                &format!("(I{ty})V"),
                l,
            )?);
        }
        if source == RIGHT_META {
            c.push(W::End);
        }
        end(COL, c);
    }
    c.push(W::End);
    Ok(())
}

// The provider exposes a diagnostic string with cumulative table names.
// Preserve its exact punctuation. The join never executes this text as SQL.
fn clause<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let strings = l.classes.load(STRINGS)?;
    items(class, SOURCES, l, c)?;
    c.push(W::LocalSet(1));
    for (local, s) in [(2, "Select "), (3, ""), (4, ""), (5, " where ")] {
        c.extend([W::Call(concat::word(s, l)), W::LocalSet(local)]);
    }
    begin(6, 1, c);
    field(class, SOURCES, 0, c);
    c.extend([
        W::LocalGet(6),
        list("get", GET, l)?,
        W::LocalTee(7),
        invoke(
            api(RESULT),
            "getMetaData",
            "()Ljava/sql/ResultSetMetaData;",
            l,
        )?,
        W::LocalTee(8),
        invoke(api(META_API), "getColumnCount", "()I", l)?,
        W::LocalSet(9),
        W::LocalGet(3),
        W::LocalGet(7),
        invoke(api(CACHE), "getTableName", TEXT, l)?,
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(3),
        W::LocalGet(4),
        W::LocalGet(6),
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word(", ", l)),
        W::Else,
        W::Call(concat::word("", l)),
        W::End,
        W::LocalGet(3),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(4),
        W::I32Const(1),
        W::LocalSet(10),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(10),
        W::LocalGet(9),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(2),
        W::LocalGet(6),
        W::LocalGet(10),
        W::I32Const(1),
        W::I32Sub,
        W::I32Or,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word(", ", l)),
        W::Else,
        W::Call(concat::word("", l)),
        W::End,
        W::LocalGet(3),
        W::Call(concat::word(".", l)),
        W::LocalGet(8),
        W::LocalGet(10),
        invoke(api(META_API), "getColumnName", "(I)Ljava/lang/String;", l)?,
        W::Call(l.concatenate_strings(5)),
        W::LocalSet(2),
    ]);
    end(10, c);
    c.extend([
        W::LocalGet(5),
        W::LocalGet(7),
        invoke(
            api(JOINABLE),
            "getMatchColumnNames",
            "()[Ljava/lang/String;",
            l,
        )?,
        cast(strings),
        W::I32Const(0),
        W::ArrayGet(strings),
        W::LocalGet(6),
        W::I32Const(1),
        W::I32And,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("= ", l)),
        W::Else,
        W::Call(concat::word(" and ", l)),
        W::End,
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(5),
    ]);
    end(6, c);
    c.extend([
        W::LocalGet(2),
        W::Call(concat::word(" from ", l)),
        W::LocalGet(4),
        W::LocalGet(5),
        W::Call(l.concatenate_strings(4)),
    ]);
    Ok(vec![
        I, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I, PAYLOAD, PAYLOAD, I, I,
    ])
}
