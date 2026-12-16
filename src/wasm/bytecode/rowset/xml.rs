//! Keep Java I/O, metadata callbacks and the typed row cache on the guest.
//! The runtime codec handles the WebRowSet document syntax.
use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{documents, exceptions, rowmeta, writers},
};
use wasm_encoder::RefType;

const INTEGER: Builtin = Builtin::Wrapper(Primitive::Int);
const META_IMPL: Builtin = Builtin::RowMeta(rowmeta::Class::Metadata);
const STR: &str = "Ljava/lang/String;";
const PROPS: &[(u32, &str)] = &[
    (rowbase::COMMAND, STR),
    (rowbase::CONCURRENCY, "I"),
    (rowbase::SOURCE, STR),
    (rowbase::ESCAPE, "Z"),
    (rowbase::DIRECTION, "I"),
    (rowbase::FETCH_SIZE, "I"),
    (rowbase::ISOLATION, "I"),
    (rowbase::MAX_FIELD, "I"),
    (rowbase::MAX_ROWS, "I"),
    (rowbase::TIMEOUT, "I"),
    (rowbase::READ_ONLY, "Z"),
    (rowbase::TYPE, "I"),
    (rowbase::DELETED, "Z"),
    (TABLE, STR),
    (rowbase::URL, STR),
];
pub(super) const COLUMNS: &[(&str, &str)] = &[
    ("AutoIncrement", "Z"),
    ("CaseSensitive", "Z"),
    ("Currency", "Z"),
    ("Nullable", "I"),
    ("Signed", "Z"),
    ("Searchable", "Z"),
    ("ColumnDisplaySize", "I"),
    ("ColumnLabel", STR),
    ("ColumnName", STR),
    ("SchemaName", STR),
    ("Precision", "I"),
    ("Scale", "I"),
    ("TableName", STR),
    ("CatalogName", STR),
    ("ColumnType", "I"),
    ("ColumnTypeName", STR),
];

fn convert<R: Read + Seek>(
    class: u32,
    ty: &str,
    write: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if ty == STR {
        return Ok(());
    }
    let boolean = ty == "Z";
    let owner = if boolean {
        Builtin::Wrapper(Primitive::Boolean)
    } else {
        INTEGER
    };
    let name = if write {
        "toString"
    } else if boolean {
        "parseBoolean"
    } else {
        "parseInt"
    };
    let desc = if write {
        format!("({ty}){STR}")
    } else {
        format!("({STR}){ty}")
    };
    c.push(W::Call(static_call(class, owner, name, &desc, l)?));
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Method(_, name, desc) = m;
    if name == "readXml" {
        return read(class, desc.contains("Reader"), l, c);
    }
    let out = if desc.starts_with("(Ljava/sql/ResultSet;") {
        2
    } else {
        1
    };
    let chars = desc.contains("Writer");
    nonnull(out, l, c);
    if out == 2 {
        c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(
                api(CACHE),
                "populate",
                "(Ljava/sql/ResultSet;)V",
                l,
            )?),
        ]);
    }
    let list = out + 1;
    let width = list + 1;
    let col = list + 2;
    let n = list + 3;
    let index = list + 4;
    let flag = list + 5;
    let temp = list + 6;
    let array = l.classes.load(ROW)?;
    let keys = l.classes.load("[I")?;
    let add = W::Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?);
    let call_get = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?;
    count(class, l, c)?;
    c.push(W::LocalSet(width));
    create(LIST, list, l, c)?;
    c.push(W::Drop);
    for &(slot, ty) in PROPS {
        c.push(W::LocalGet(list));
        field(class, slot, 0, c);
        convert(class, ty, true, l, c)?;
        c.extend([add.clone(), W::Drop]);
    }
    field(class, KEYS, 0, c);
    c.extend([
        W::LocalTee(temp),
        W::RefIsNull,
        W::If(BlockType::Result(I)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(temp),
        cast(keys),
        W::ArrayLen,
        W::End,
        W::LocalSet(n),
        W::LocalGet(list),
        W::LocalGet(n),
    ]);
    convert(class, "I", true, l, c)?;
    c.extend([add.clone(), W::Drop]);
    begin(index, n, c);
    c.extend([
        W::LocalGet(list),
        W::LocalGet(temp),
        cast(keys),
        W::LocalGet(index),
        W::ArrayGet(keys),
    ]);
    convert(class, "I", true, l, c)?;
    c.extend([add.clone(), W::Drop]);
    end(index, c);
    // Keep the map's iteration order, including application Map implementations.
    let entry = temp + 1;
    let map = Builtin::Collections(Coll::Map);
    let iter = Builtin::Collections(Coll::Iterator);
    let pair = Builtin::Collections(Coll::MapEntry);
    field(class, rowbase::TYPE_MAP, 0, c);
    c.extend([
        W::LocalTee(temp),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(list),
        W::Call(concat::word("0", l)),
        add.clone(),
        W::Drop,
        W::Else,
        W::LocalGet(list),
        W::LocalGet(temp),
        W::Call(virtual_call(map, "size", "()I", l)?),
    ]);
    convert(class, "I", true, l, c)?;
    c.extend([
        add.clone(),
        W::Drop,
        W::LocalGet(temp),
        W::Call(virtual_call(map, "entrySet", "()Ljava/util/Set;", l)?),
        W::Call(virtual_call(
            Builtin::Collections(Coll::Set),
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::LocalSet(temp),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(temp),
        W::Call(virtual_call(iter, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(temp),
        W::Call(virtual_call(iter, "next", "()Ljava/lang/Object;", l)?),
        W::LocalSet(entry),
        W::LocalGet(list),
        W::LocalGet(entry),
        W::Call(virtual_call(pair, "getKey", "()Ljava/lang/Object;", l)?),
        add.clone(),
        W::Drop,
        W::LocalGet(list),
        W::LocalGet(entry),
        W::Call(virtual_call(pair, "getValue", "()Ljava/lang/Object;", l)?),
        W::Call(virtual_call(
            Builtin::Class,
            "getName",
            "()Ljava/lang/String;",
            l,
        )?),
        add.clone(),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    c.extend([W::LocalGet(list), W::LocalGet(width)]);
    convert(class, "I", true, l, c)?;
    c.extend([add.clone(), W::Drop]);
    begin(col, width, c);
    for &(field_name, ty) in COLUMNS {
        let prefix = if ty == "Z" || field_name == "Nullable" {
            "is"
        } else {
            "get"
        };
        c.push(W::LocalGet(list));
        field(class, META, 0, c);
        c.extend([
            W::LocalGet(col),
            W::I32Const(1),
            W::I32Add,
            W::Call(virtual_call(
                api(META_API),
                &format!("{prefix}{field_name}"),
                &format!("(I){ty}"),
                l,
            )?),
        ]);
        convert(class, ty, true, l, c)?;
        c.extend([add.clone(), W::Drop]);
    }
    end(col, c);
    size(class, l, c)?;
    c.push(W::LocalSet(n));
    begin(index, n, c);
    c.push(W::LocalGet(list));
    field(class, FLAGS, 0, c);
    c.extend([
        W::LocalGet(index),
        W::Call(call_get),
        W::Call(virtual_call(Builtin::Number, "intValue", "()I", l)?),
        W::LocalTee(flag),
    ]);
    convert(class, "I", true, l, c)?;
    c.extend([add.clone(), W::Drop]);
    begin(col, width, c);
    for source in [ORIGINALS, ROWS] {
        if source == ORIGINALS {
            c.extend([
                W::LocalGet(flag),
                W::I32Const(2),
                W::I32And,
                W::If(BlockType::Empty),
            ]);
        }
        c.push(W::LocalGet(list));
        field(class, source, 0, c);
        c.extend([
            W::LocalGet(index),
            W::Call(call_get),
            W::LocalTee(temp),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            NIL,
            W::Else,
            W::LocalGet(temp),
            cast(array),
            W::LocalGet(col),
            W::ArrayGet(array),
            W::End,
            W::LocalTee(temp),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            NIL,
            W::Else,
            W::LocalGet(temp),
            W::RefTestNonNull(HeapType::Concrete(l.builtin_instance(Builtin::Date))),
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(temp),
            W::Call(virtual_call(Builtin::Date, "getTime", "()J", l)?),
            W::Call(static_call(
                class,
                Builtin::Wrapper(Primitive::Long),
                "toString",
                "(J)Ljava/lang/String;",
                l,
            )?),
            W::Else,
            W::LocalGet(temp),
            W::Call(virtual_call(
                Builtin::Object,
                "toString",
                "()Ljava/lang/String;",
                l,
            )?),
            W::End,
            W::End,
            add.clone(),
            W::Drop,
        ]);
        if source == ORIGINALS {
            c.push(W::LocalGet(list));
            field(class, ROWS, 0, c);
            c.extend([
                W::LocalGet(index),
                W::Call(call_get),
                cast(array),
                W::LocalGet(width),
                W::LocalGet(col),
                W::I32Add,
                W::ArrayGet(array),
                add.clone(),
                W::Drop,
                W::End,
            ]);
        }
    }
    end(col, c);
    end(index, c);
    let output = l.classes.load(if chars { "[C" } else { "[B" })?;
    let writer = if chars {
        Builtin::Writer(writers::Class::Writer)
    } else {
        Builtin::OutputStream
    };
    c.extend([
        W::LocalGet(list),
        W::Call(virtual_call(LIST, "toArray", "()[Ljava/lang/Object;", l)?),
        cast(array),
        W::I32Const(chars as i32),
        W::I32Const(0),
        W::ArrayNewDefault(output),
        W::I32Const(i32::from(l.classes.target_release())),
        W::Call(l.import(Import::RowSetXmlStore)),
        W::LocalTee(temp),
        W::RefIsNull,
    ]);
    reject(l, c);
    threads::store(class, 0, rowbase::DELETED, W::I32Const(1), c);
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(n),
        W::I32Const(1),
        W::I32Add,
        set(class, POS),
        W::LocalGet(out),
        W::LocalGet(temp),
        W::I32Const(0),
        W::LocalGet(temp),
        cast(output),
        W::ArrayLen,
        W::Call(virtual_call(
            writer,
            "write",
            if chars { "([CII)V" } else { "([BII)V" },
            l,
        )?),
        W::LocalGet(out),
        W::Call(virtual_call(writer, "flush", "()V", l)?),
    ]);
    Ok(vec![PAYLOAD, I, I, I, I, I, PAYLOAD, PAYLOAD])
}

const SLOTS: u32 = 5;
const INDEX: u32 = 6;
const WIDTH: u32 = 7;
const COLUMN: u32 = 8;
const FLAGS_VALUE: u32 = 9;
const METADATA: u32 = 10;
const ORIGINAL: u32 = 11;
const UPDATED: u32 = 12;
const VALUE: u32 = 13;
const KIND: u32 = 14;
const NEW_VALUE: u32 = 15;
const ROW_LIST: u32 = 16;
const ORIGINAL_LIST: u32 = 17;
const FLAG_LIST: u32 = 18;

fn next(array: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(SLOTS),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
    ]);
}
fn read<R: Read + Seek>(
    class: u32,
    chars: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = l.classes.load(ROW)?;
    let keys = l.classes.load("[I")?;
    let text = l.classes.load("[C")?;
    let string = l.runtime_string();
    c.extend([W::LocalGet(1), W::RefIsNull]);
    reject(l, c);
    documents::read_stream(1, 2, chars, l, c)?;
    c.extend([
        W::I32Const(chars as i32),
        W::I32Const(0),
        W::ArrayNewDefault(text),
        W::Call(concat::word("", l)),
        cast(string),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::Call(l.import(Import::RowSetXmlLoad)),
        W::LocalTee(SLOTS),
        W::RefIsNull,
    ]);
    reject(l, c);
    for &(slot, ty) in PROPS {
        c.extend([W::LocalGet(0), cast(class)]);
        next(array, c);
        convert(class, ty, false, l, c)?;
        c.push(set(class, slot));
    }
    next(array, c);
    convert(class, "I", false, l, c)?;
    c.extend([
        W::LocalTee(WIDTH),
        W::ArrayNewDefault(keys),
        W::LocalSet(VALUE),
    ]);
    begin(COLUMN, WIDTH, c);
    c.extend([W::LocalGet(VALUE), cast(keys), W::LocalGet(COLUMN)]);
    next(array, c);
    convert(class, "I", false, l, c)?;
    c.push(W::ArraySet(keys));
    end(COLUMN, c);
    threads::store(class, 0, KEYS, W::LocalGet(VALUE), c);
    // OpenJDK reads type names with the bootstrap loader only.
    let map = Builtin::Collections(Coll::HashMap);
    create(map, VALUE, l, c)?;
    c.push(W::Drop);
    next(array, c);
    convert(class, "I", false, l, c)?;
    c.extend([W::LocalSet(WIDTH), W::Block(BlockType::Empty)]);
    exceptions::open_catch(c);
    begin(COLUMN, WIDTH, c);
    c.push(W::LocalGet(VALUE));
    next(array, c);
    next(array, c);
    c.extend([
        W::I32Const(1),
        NIL,
        W::Call(static_call(
            class,
            Builtin::Class,
            "forName",
            "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
            l,
        )?),
        W::Call(virtual_call(
            map,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Drop,
    ]);
    end(COLUMN, c);
    c.push(W::Br(2));
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(NEW_VALUE),
        W::RefTestNonNull(HeapType::Concrete(
            l.builtin_instance(Builtin::ClassNotFoundException),
        )),
    ]);
    reject(l, c);
    c.extend([W::LocalGet(NEW_VALUE), W::Throw(exceptions::TAG), W::End]);
    threads::store(class, 0, rowbase::TYPE_MAP, W::LocalGet(VALUE), c);
    create(META_IMPL, METADATA, l, c)?;
    next(array, c);
    convert(class, "I", false, l, c)?;
    c.extend([
        W::LocalTee(WIDTH),
        W::Call(virtual_call(META_IMPL, "setColumnCount", "(I)V", l)?),
    ]);
    begin(COLUMN, WIDTH, c);
    for &(name, ty) in COLUMNS {
        c.extend([
            W::LocalGet(METADATA),
            W::LocalGet(COLUMN),
            W::I32Const(1),
            W::I32Add,
        ]);
        next(array, c);
        convert(class, ty, false, l, c)?;
        c.push(W::Call(virtual_call(
            META_IMPL,
            &format!("set{name}"),
            &format!("(I{ty})V"),
            l,
        )?));
    }
    end(COLUMN, c);
    for list in [ROW_LIST, ORIGINAL_LIST, FLAG_LIST] {
        create(LIST, list, l, c)?;
        c.push(W::Drop);
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(SLOTS),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
    ]);
    next(array, c);
    convert(class, "I", false, l, c)?;
    c.extend([
        W::LocalSet(FLAGS_VALUE),
        W::LocalGet(WIDTH),
        W::ArrayNewDefault(array),
        W::LocalSet(ORIGINAL),
        W::LocalGet(FLAGS_VALUE),
        W::I32Const(2),
        W::I32And,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(WIDTH),
        W::I32Const(2),
        W::I32Mul,
        W::ArrayNewDefault(array),
        W::Else,
        W::LocalGet(ORIGINAL),
        W::End,
        W::LocalSet(UPDATED),
    ]);
    begin(COLUMN, WIDTH, c);
    c.extend([
        W::LocalGet(METADATA),
        W::LocalGet(COLUMN),
        W::I32Const(1),
        W::I32Add,
        W::Call(virtual_call(META_IMPL, "getColumnType", "(I)I", l)?),
        W::LocalSet(KIND),
    ]);
    for row in [ORIGINAL, UPDATED] {
        if row == UPDATED {
            c.extend([
                W::LocalGet(FLAGS_VALUE),
                W::I32Const(2),
                W::I32And,
                W::If(BlockType::Empty),
                W::LocalGet(UPDATED),
                cast(array),
                W::LocalGet(WIDTH),
                W::LocalGet(COLUMN),
                W::I32Add,
            ]);
            next(array, c);
            c.push(W::ArraySet(array));
        }
        next(array, c);
        c.extend([
            W::LocalTee(VALUE),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        typed_cell(class, l, c)?;
        c.extend([
            W::LocalGet(row),
            cast(array),
            W::LocalGet(COLUMN),
            W::LocalGet(VALUE),
            W::ArraySet(array),
            W::End,
        ]);
        if row == UPDATED {
            c.push(W::End);
        }
    }
    end(COLUMN, c);
    for (list, local) in [
        (ROW_LIST, UPDATED),
        (ORIGINAL_LIST, ORIGINAL),
        (FLAG_LIST, FLAGS_VALUE),
    ] {
        c.extend([W::LocalGet(list), W::LocalGet(local)]);
        if list == FLAG_LIST {
            c.push(W::Call(static_call(
                class,
                INTEGER,
                "valueOf",
                "(I)Ljava/lang/Integer;",
                l,
            )?));
        }
        c.extend([
            W::Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?),
            W::Drop,
        ]);
    }
    c.extend([W::Br(0), W::End, W::End]);
    for (slot, local) in [
        (META, METADATA),
        (ROWS, ROW_LIST),
        (ORIGINALS, ORIGINAL_LIST),
        (FLAGS, FLAG_LIST),
    ] {
        threads::store(class, 0, slot, W::LocalGet(local), c);
    }
    for slot in [POS, INSERT, WAS_NULL] {
        threads::store(class, 0, slot, W::I32Const(0), c);
    }
    threads::store(class, 0, BUFFER, NIL, c);
    cursor::notify(class, "notifyRowSetChanged", l, c)?;
    Ok(vec![
        PAYLOAD,
        ValType::Ref(RefType::EXTERNREF),
        I,
        PAYLOAD,
        I,
        I,
        I,
        I,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        I,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn typed_cell<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    for (kind, p) in [
        (-7, Primitive::Boolean),
        (16, Primitive::Boolean),
        (-6, Primitive::Short),
        (5, Primitive::Short),
        (4, Primitive::Int),
        (-5, Primitive::Long),
        (7, Primitive::Float),
        (6, Primitive::Float),
        (8, Primitive::Double),
    ] {
        c.extend([
            W::LocalGet(KIND),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(VALUE),
            W::Call(static_call(
                class,
                Builtin::Wrapper(p),
                "valueOf",
                &format!("(Ljava/lang/String;)L{};", p.wrapper()),
                l,
            )?),
            W::LocalSet(VALUE),
            W::End,
        ]);
    }
    for (kind, owner) in [
        (2, api("java/math/BigDecimal")),
        (3, api("java/math/BigDecimal")),
        (91, Builtin::Sql(sql::Class::Date)),
        (92, Builtin::Sql(sql::Class::Time)),
        (93, Builtin::Sql(sql::Class::Timestamp)),
    ] {
        let ty = l.builtin_instance(owner);
        let desc = if kind < 4 {
            "(Ljava/lang/String;)V"
        } else {
            "(J)V"
        };
        let init = l
            .construct(
                class,
                &MethodRef {
                    class: owner.name().into(),
                    name: "<init>".into(),
                    descriptor: desc.into(),
                },
                ty,
                ty,
            )?
            .expect("SQL value constructor");
        c.extend([
            W::LocalGet(KIND),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::StructNewDefault(ty),
            W::LocalTee(NEW_VALUE),
            W::LocalGet(VALUE),
        ]);
        if kind >= 4 {
            c.push(W::Call(static_call(
                class,
                Builtin::Wrapper(Primitive::Long),
                "parseLong",
                "(Ljava/lang/String;)J",
                l,
            )?));
        }
        c.extend([
            W::Call(init),
            W::LocalGet(NEW_VALUE),
            W::LocalSet(VALUE),
            W::End,
        ]);
    }
    Ok(())
}
