//! Read the current row only after an optimistic UPDATE or DELETE missed.
use super::*;

// Keep explicit key order. CachedRowSetWriter.buildKeyDesc falls back to
// comparable original columns, not to the driver's primary key metadata.
fn keys<R: Read + Seek>(class: u32, ints: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.push(W::Block(EMPTY));
    field(class, KEYS, 0, c);
    c.extend([
        W::LocalTee(KEY_LIST),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(KEY_LIST),
        cast(ints),
        W::ArrayLen,
        W::LocalTee(KEY_COUNT),
        W::BrIf(1),
        W::End,
        W::LocalGet(WIDTH),
        W::ArrayNewDefault(ints),
        W::LocalSet(KEY_LIST),
        W::I32Const(0),
        W::LocalSet(KEY_COUNT),
    ]);
    begin(COL, WIDTH, c);
    field(class, META, 0, c);
    column(c);
    c.extend([
        call(META_API, "getColumnType", "(I)I", l)?,
        W::LocalSet(PARAM_INDEX),
        W::Block(EMPTY),
    ]);
    // CLOB, STRUCT, SQLXML, BLOB, ARRAY, OTHER
    for ty in [2005, 2002, 2009, 2004, 2003, 1111] {
        c.extend([
            W::LocalGet(PARAM_INDEX),
            W::I32Const(ty),
            W::I32Eq,
            W::BrIf(0),
        ]);
    }
    c.extend([W::LocalGet(KEY_LIST), cast(ints), W::LocalGet(KEY_COUNT)]);
    column(c);
    c.extend([
        W::ArraySet(ints),
        W::LocalGet(KEY_COUNT),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(KEY_COUNT),
        W::End,
    ]);
    end(COL, c);
    c.push(W::End);
    Ok(())
}

fn key(ints: u32, c: &mut Code) {
    begin(KEY_INDEX, KEY_COUNT, c);
    c.extend([
        W::LocalGet(KEY_LIST),
        cast(ints),
        W::LocalGet(KEY_INDEX),
        W::ArrayGet(ints),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(COL),
    ]);
}

pub(super) fn read<R: Read + Seek>(
    class: u32,
    array: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let ints = l.classes.load("[I")?;
    c.extend([
        W::Block(EMPTY),
        W::LocalGet(LABELS),
        W::RefIsNull,
        W::If(EMPTY),
    ]);
    keys(class, ints, l, c)?;
    c.extend([
        W::LocalGet(WIDTH),
        W::ArrayNewDefault(array),
        W::LocalSet(LABELS),
    ]);
    begin(COL, WIDTH, c);
    c.extend([W::LocalGet(LABELS), cast(array), W::LocalGet(COL)]);
    field(class, META, 0, c);
    column(c);
    c.extend([
        call(META_API, "getColumnName", "(I)Ljava/lang/String;", l)?,
        W::ArraySet(array),
    ]);
    end(COL, c);
    c.extend([
        W::End,
        W::LocalGet(KEY_COUNT),
        W::I32Eqz,
        W::BrIf(0),
        literal("SELECT ", l),
        W::LocalSet(TEXT),
    ]);
    begin(COL, WIDTH, c);
    c.extend([
        W::LocalGet(TEXT),
        W::LocalGet(COL),
        W::If(BlockType::Result(PAYLOAD)),
        literal(", ", l),
        W::Else,
        literal("", l),
        W::End,
        W::LocalGet(NAMES),
        cast(array),
        W::LocalGet(COL),
        W::ArrayGet(array),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(TEXT),
    ]);
    end(COL, c);
    c.extend([
        W::LocalGet(TEXT),
        literal(" FROM ", l),
        W::LocalGet(TABLE_NAME),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(TEXT),
    ]);
    key(ints, c);
    c.extend([W::LocalGet(COL), W::LocalGet(WIDTH), W::I32GeU, W::BrIf(2)]);
    predicate(KEY_INDEX, array, l, c);
    end(KEY_INDEX, c);
    c.extend([
        W::LocalGet(DB),
        W::LocalGet(TEXT),
        call(
            CON,
            "prepareStatement",
            "(Ljava/lang/String;)Ljava/sql/PreparedStatement;",
            l,
        )?,
        W::LocalSet(STATEMENT),
        W::I32Const(0),
        W::LocalSet(PARAM_INDEX),
    ]);
    key(ints, c);
    cell(OLD, array, c);
    c.extend([W::LocalGet(VALUE), W::RefIsNull, W::I32Eqz, W::If(EMPTY)]);
    bind(class, l, c)?;
    c.push(W::End);
    end(KEY_INDEX, c);
    let next = virtual_call(api(RESULT), "next", "()Z", l)?;
    c.extend([
        W::LocalGet(STATEMENT),
        call(PREP, "executeQuery", "()Ljava/sql/ResultSet;", l)?,
        W::LocalTee(DATA),
        W::Call(next),
        W::If(EMPTY),
        W::LocalGet(WIDTH),
        W::ArrayNewDefault(array),
        W::LocalSet(CURRENT),
        W::LocalGet(WIDTH),
        W::ArrayNewDefault(array),
        W::LocalSet(SAVED),
        W::LocalGet(WIDTH),
        W::ArrayNewDefault(array),
        W::LocalSet(LOCAL_COPY),
    ]);
    begin(COL, WIDTH, c);
    cell(OLD, array, c);
    c.push(W::LocalGet(DATA));
    column(c);
    c.extend([
        call(RESULT, "getObject", "(I)Ljava/lang/Object;", l)?,
        W::LocalSet(NAME),
        W::LocalGet(SAVED),
        cast(array),
        W::LocalGet(COL),
        W::LocalGet(NAME),
        W::ArraySet(array),
        W::LocalGet(NAME),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(NAME),
        W::LocalGet(VALUE),
        W::Call(virtual_call(
            Builtin::Object,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(CURRENT),
        cast(array),
        W::LocalGet(COL),
        W::LocalGet(NAME),
        W::ArraySet(array),
        W::LocalGet(LOCAL_COPY),
        cast(array),
        W::LocalGet(COL),
        W::LocalGet(VALUES),
        cast(array),
        W::LocalGet(COL),
        W::ArrayGet(array),
        W::ArraySet(array),
        W::End,
        W::End,
    ]);
    end(COL, c);
    // Never expose an arbitrary first match. Closing a JDBC Statement also
    // releases its current ResultSet on the exceptional cleanup path.
    c.extend([
        W::LocalGet(DATA),
        W::Call(next),
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(SNAPSHOTS),
        W::RefIsNull,
        W::If(EMPTY),
        W::LocalGet(ROW_COUNT),
        W::ArrayNewDefault(array),
        W::LocalSet(SNAPSHOTS),
        W::End,
        W::LocalGet(SNAPSHOTS),
        cast(array),
        W::LocalGet(ROW_INDEX),
        // Only differing columns have a local candidate. Its slot later holds
        // the user's selection, so unchanged columns never enter the SET list.
        W::LocalGet(CURRENT),
        W::LocalGet(SAVED),
        W::LocalGet(LOCAL_COPY),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 3,
        },
        W::ArraySet(array),
        W::End,
        W::End,
        W::LocalGet(DATA),
        call(RESULT, "close", "()V", l)?,
        W::LocalGet(STATEMENT),
        NIL,
        W::LocalSet(STATEMENT),
        call(STMT, "close", "()V", l)?,
        W::End,
    ]);
    Ok(())
}
