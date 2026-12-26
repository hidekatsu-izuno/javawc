//! Optimistic write-back over the guest connection. All values are bound.
//! Match the entire original row in the DML itself to avoid a read/write gap.
//! INSERT relies on the database to check the complete key atomically.
use super::*;

const SYNC: Builtin = Builtin::RowBase(rowbase::Class::ProviderError);
const EMPTY: BlockType = BlockType::Empty;
const TABLE_NAME: u32 = 3;
const TEXT: u32 = 5;
const MARKERS: u32 = 6;
const ROW_INDEX: u32 = 7;
const ROW_COUNT: u32 = 8;
const VALUES: u32 = 9;
const OLD: u32 = 11;
const NAME: u32 = 12;
const WIDTH: u32 = 15;
const COL: u32 = 16;
const FLAGS_NOW: u32 = 17;
const PARAM_INDEX: u32 = 18;
const AUTO: u32 = 19;
const STARTED: u32 = 20;
const NAMES: u32 = 21;
const UPDATED: u32 = 22;
const DELETED: u32 = 23;
const EXECUTING: u32 = 24;
const METADATA: u32 = 25;
const QUOTE: u32 = 26;
const CONFLICTS: u32 = 27;
const INSERT_SQL: u32 = 28;
const SNAPSHOTS: u32 = 29;
const LABELS: u32 = 30;
const KEY_LIST: u32 = 31;
const KEY_COUNT: u32 = 32;
const KEY_INDEX: u32 = 33;
const DATA: u32 = 34;
const CURRENT: u32 = 35;
const DRIVER: &str = "java/sql/DatabaseMetaData";

type Code = Vec<W<'static>>;

fn literal<R: Read + Seek>(s: &str, l: &mut Linker<R>) -> W<'static> {
    W::Call(concat::word(s, l))
}

fn require<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) {
    c.extend([W::I32Eqz, W::If(EMPTY)]);
    throw(SYNC, l, c);
    c.push(W::End);
}

// Driver metadata is optional on the common unqualified ASCII path.
// Share it across schema, catalog and all columns in one write-back.
fn driver_metadata<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        W::LocalGet(METADATA),
        W::RefIsNull,
        W::If(EMPTY),
        W::LocalGet(DB),
        call(CON, "getMetaData", "()Ljava/sql/DatabaseMetaData;", l)?,
        W::LocalTee(METADATA),
        W::RefIsNull,
        W::I32Eqz,
    ]);
    require(l, c);
    c.push(W::End);
    Ok(())
}

fn identifier<R: Read + Seek>(local: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let matches = virtual_call(Builtin::String, "matches", "(Ljava/lang/String;)Z", l)?;
    c.extend([W::LocalGet(local), W::RefIsNull, W::If(EMPTY)]);
    throw(SYNC, l, c);
    c.extend([
        W::End,
        W::Block(EMPTY),
        W::LocalGet(local),
        literal("[A-Za-z_][A-Za-z_0-9]*", l),
        W::Call(matches),
        W::BrIf(0),
        // Only quote a single name. Reject delimiters, pre-quoted SQL,
        // comments outside quotes, controls and qualified expressions.
        W::LocalGet(local),
        literal(r"[\p{L}\p{Nd}_][\p{L}\p{M}\p{Nd}_ -]*", l),
        W::Call(matches),
    ]);
    require(l, c);
    c.extend([W::LocalGet(QUOTE), W::RefIsNull, W::If(EMPTY)]);
    driver_metadata(l, c)?;
    c.extend([
        W::LocalGet(METADATA),
        call(
            DRIVER,
            "getIdentifierQuoteString",
            "()Ljava/lang/String;",
            l,
        )?,
        W::LocalTee(QUOTE),
        W::RefIsNull,
        W::I32Eqz,
    ]);
    require(l, c);
    // JDBC specifies one space when identifier quoting is unavailable.
    c.extend([W::LocalGet(QUOTE), literal("[\"`]", l), W::Call(matches)]);
    require(l, c);
    c.extend([
        W::End,
        W::LocalGet(QUOTE),
        W::LocalGet(local),
        W::LocalGet(QUOTE),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(local),
        W::End,
    ]);
    Ok(())
}

fn cell(row: u32, array: u32, c: &mut Code) {
    c.extend([
        W::LocalGet(row),
        cast(array),
        W::LocalGet(COL),
        W::ArrayGet(array),
        W::LocalSet(VALUE),
    ]);
}

fn column(c: &mut Code) {
    c.extend([W::LocalGet(COL), W::I32Const(1), W::I32Add]);
}

fn bind<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        W::LocalGet(PARAM_INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(PARAM_INDEX),
        W::LocalGet(VALUE),
        W::RefIsNull,
        W::If(EMPTY),
        W::LocalGet(STATEMENT),
        W::LocalGet(PARAM_INDEX),
    ]);
    field(class, META, 0, c);
    column(c);
    c.extend([
        call(META_API, "getColumnType", "(I)I", l)?,
        call(PREP, "setNull", "(II)V", l)?,
        W::Else,
        W::LocalGet(STATEMENT),
        W::LocalGet(PARAM_INDEX),
        W::LocalGet(VALUE),
        call(PREP, "setObject", "(ILjava/lang/Object;)V", l)?,
        W::End,
    ]);
    Ok(())
}

// The first result column identifies the source schema and catalog even
// when setTableName overrides the bare table name. A missing qualifier
// must not introduce a separator or trigger a driver metadata lookup.
fn qualify<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let trim = virtual_call(Builtin::String, "trim", "()Ljava/lang/String;", l)?;
    let empty = virtual_call(Builtin::String, "isEmpty", "()Z", l)?;
    c.extend([W::LocalGet(TABLE_NAME), W::RefIsNull, W::I32Eqz]);
    require(l, c);
    c.extend([
        W::LocalGet(TABLE_NAME),
        W::Call(trim),
        W::LocalSet(TABLE_NAME),
    ]);
    identifier(TABLE_NAME, l, c)?;
    for key in ["getSchemaName", "getCatalogName"] {
        c.push(W::Block(EMPTY));
        field(class, META, 0, c);
        c.extend([
            W::I32Const(1),
            call(META_API, key, "(I)Ljava/lang/String;", l)?,
            W::LocalTee(NAME),
            W::RefIsNull,
            W::BrIf(0),
            W::LocalGet(NAME),
            W::Call(trim),
            W::LocalTee(NAME),
            W::Call(empty),
            W::BrIf(0),
        ]);
        identifier(NAME, l, c)?;
        if key == "getSchemaName" {
            c.extend([
                W::LocalGet(NAME),
                literal(".", l),
                W::LocalGet(TABLE_NAME),
                W::Call(l.concatenate_strings(3)),
            ]);
        } else {
            driver_metadata(l, c)?;
            c.extend([
                W::LocalGet(METADATA),
                call(DRIVER, "getCatalogSeparator", "()Ljava/lang/String;", l)?,
                W::LocalTee(TEXT),
                W::RefIsNull,
                W::I32Eqz,
            ]);
            require(l, c);
            // Only accept known catalog delimiters in generated SQL.
            c.extend([
                W::LocalGet(TEXT),
                literal("[.:]", l),
                W::Call(virtual_call(
                    Builtin::String,
                    "matches",
                    "(Ljava/lang/String;)Z",
                    l,
                )?),
            ]);
            require(l, c);
            c.extend([
                W::LocalGet(METADATA),
                call(DRIVER, "isCatalogAtStart", "()Z", l)?,
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(NAME),
                W::LocalGet(TEXT),
                W::LocalGet(TABLE_NAME),
                W::Call(l.concatenate_strings(3)),
                W::Else,
                W::LocalGet(TABLE_NAME),
                W::LocalGet(TEXT),
                W::LocalGet(NAME),
                W::Call(l.concatenate_strings(3)),
                W::End,
            ]);
        }
        c.extend([W::LocalSet(TABLE_NAME), W::End]);
    }
    Ok(())
}

fn sql<R: Read + Seek>(class: u32, array: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    // Prepare the column names once, independently of the number of rows.
    count(class, l, c)?;
    c.push(W::LocalTee(WIDTH));
    require(l, c);
    field(class, TABLE, 0, c);
    c.extend([W::LocalTee(TABLE_NAME), W::RefIsNull, W::If(EMPTY)]);
    field(class, META, 0, c);
    c.extend([
        W::I32Const(1),
        call(META_API, "getTableName", "(I)Ljava/lang/String;", l)?,
        W::LocalSet(TABLE_NAME),
        W::End,
    ]);
    qualify(class, l, c)?;
    c.extend([
        W::LocalGet(WIDTH),
        W::ArrayNewDefault(array),
        W::LocalSet(NAMES),
    ]);
    begin(COL, WIDTH, c);
    field(class, META, 0, c);
    column(c);
    c.extend([
        call(META_API, "getColumnName", "(I)Ljava/lang/String;", l)?,
        W::LocalSet(NAME),
    ]);
    identifier(NAME, l, c)?;
    c.extend([
        W::LocalGet(NAMES),
        cast(array),
        W::LocalGet(COL),
        W::LocalGet(NAME),
        W::ArraySet(array),
    ]);
    end(COL, c);
    Ok(())
}

// An insert supplies every column. An update supplies only the columns
// marked by updateXXX, never an unchanged key or generated value.
fn selected(array: u32, c: &mut Code) {
    c.extend([
        W::LocalGet(UPDATED),
        W::If(BlockType::Result(I)),
        W::LocalGet(VALUES),
        cast(array),
        W::ArrayLen,
        W::LocalGet(WIDTH),
        W::I32GtU,
        W::If(BlockType::Result(I)),
        W::LocalGet(VALUES),
        cast(array),
        W::LocalGet(WIDTH),
        W::LocalGet(COL),
        W::I32Add,
        W::ArrayGet(array),
        W::RefIsNull,
        W::I32Eqz,
        W::Else,
        W::I32Const(1),
        W::End,
        W::Else,
        W::I32Const(1),
        W::End,
        W::If(EMPTY),
    ]);
}

// Allocate only on the first conflict. Keep original row numbers even when
// successful and unchanged rows separate conflicts in the same transaction.
fn record_conflict<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let bytes = l.classes.load("[B")?;
    c.extend([
        W::LocalGet(CONFLICTS),
        W::RefIsNull,
        W::If(EMPTY),
        W::LocalGet(ROW_COUNT),
        W::ArrayNewDefault(bytes),
        W::LocalSet(CONFLICTS),
        W::End,
        W::LocalGet(CONFLICTS),
        cast(bytes),
        W::LocalGet(ROW_INDEX),
        // Zero denotes no conflict. Encode UPDATE, DELETE, INSERT as 1, 2, 3.
        W::I32Const(2),
        W::I32Const(1),
        W::I32Const(3),
        W::LocalGet(UPDATED),
        W::Select,
        W::LocalGet(DELETED),
        W::Select,
        W::ArraySet(bytes),
    ]);
    Ok(())
}

fn predicate<R: Read + Seek>(index: u32, array: u32, l: &mut Linker<R>, c: &mut Code) {
    cell(OLD, array, c);
    c.extend([
        W::LocalGet(TEXT),
        W::LocalGet(index),
        W::If(BlockType::Result(PAYLOAD)),
        literal(" AND ", l),
        W::Else,
        literal(" WHERE ", l),
        W::End,
        W::LocalGet(NAMES),
        cast(array),
        W::LocalGet(COL),
        W::ArrayGet(array),
        W::LocalGet(VALUE),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        literal(" IS NULL", l),
        W::Else,
        literal(" = ?", l),
        W::End,
        W::Call(l.concatenate_strings(4)),
        W::LocalSet(TEXT),
    ]);
}

mod conflict;
mod resolve;
pub(in crate::wasm::bytecode) use resolve::resolve_conflict;
const SAVED: u32 = 36;
const LOCAL_COPY: u32 = 37;

fn write<R: Read + Seek>(class: u32, array: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let get = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?;
    for (slot, dest) in [(ROWS, VALUES), (ORIGINALS, OLD)] {
        field(class, slot, 0, c);
        c.extend([W::LocalGet(ROW_INDEX), W::Call(get), W::LocalSet(dest)]);
    }
    c.extend([
        W::LocalGet(FLAGS_NOW),
        W::I32Const(4),
        W::I32And,
        W::LocalSet(DELETED),
        W::LocalGet(FLAGS_NOW),
        W::I32Const(1),
        W::I32And,
        W::I32Eqz,
        W::LocalGet(DELETED),
        W::I32Eqz,
        W::I32And,
        W::LocalSet(UPDATED),
        // Every insert in this acceptChanges call supplies the same columns.
        // Share only the immutable SQL, keeping statement lifetime per row.
        W::Block(EMPTY),
        W::LocalGet(FLAGS_NOW),
        W::I32Const(1),
        W::I32And,
        W::If(EMPTY),
        W::LocalGet(INSERT_SQL),
        W::LocalTee(TEXT),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(1),
        W::End,
        W::LocalGet(DELETED),
        W::If(BlockType::Result(PAYLOAD)),
        literal("DELETE FROM ", l),
        W::Else,
        W::LocalGet(UPDATED),
        W::If(BlockType::Result(PAYLOAD)),
        literal("UPDATE ", l),
        W::Else,
        literal("INSERT INTO ", l),
        W::End,
        W::End,
        W::LocalGet(TABLE_NAME),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(TEXT),
        W::LocalGet(DELETED),
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(TEXT),
        W::LocalGet(UPDATED),
        W::If(BlockType::Result(PAYLOAD)),
        literal(" SET ", l),
        W::Else,
        literal(" (", l),
        W::End,
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(TEXT),
        literal(") VALUES (", l),
        W::LocalSet(MARKERS),
        W::I32Const(0),
        W::LocalSet(PARAM_INDEX),
    ]);
    begin(COL, WIDTH, c);
    selected(array, c);
    c.extend([
        W::LocalGet(TEXT),
        W::LocalGet(PARAM_INDEX),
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
        W::LocalGet(UPDATED),
        W::If(EMPTY),
        W::LocalGet(TEXT),
        literal(" = ?", l),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(TEXT),
        W::Else,
        W::LocalGet(MARKERS),
        W::LocalGet(COL),
        W::If(BlockType::Result(PAYLOAD)),
        literal(", ?", l),
        W::Else,
        literal("?", l),
        W::End,
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(MARKERS),
        W::End,
    ]);
    c.extend([W::I32Const(1), W::LocalSet(PARAM_INDEX), W::End]);
    end(COL, c);
    c.extend([
        W::End,
        W::LocalGet(FLAGS_NOW),
        W::I32Const(1),
        W::I32And,
        W::If(EMPTY),
        W::LocalGet(TEXT),
        W::LocalGet(MARKERS),
        literal(")", l),
        W::Call(l.concatenate_strings(3)),
        W::LocalTee(INSERT_SQL),
        W::LocalSet(TEXT),
        W::Else,
    ]);
    begin(COL, WIDTH, c);
    predicate(COL, array, l, c);
    end(COL, c);
    c.extend([
        W::End,
        W::End,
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
        W::LocalGet(DELETED),
        W::I32Eqz,
        W::If(EMPTY),
    ]);
    begin(COL, WIDTH, c);
    selected(array, c);
    cell(VALUES, array, c);
    bind(class, l, c)?;
    c.push(W::End);
    end(COL, c);
    c.extend([
        W::End,
        W::LocalGet(FLAGS_NOW),
        W::I32Const(1),
        W::I32And,
        W::I32Eqz,
        W::If(EMPTY),
    ]);
    begin(COL, WIDTH, c);
    cell(OLD, array, c);
    c.extend([W::LocalGet(VALUE), W::RefIsNull, W::I32Eqz, W::If(EMPTY)]);
    bind(class, l, c)?;
    c.push(W::End);
    end(COL, c);
    c.extend([
        W::End,
        W::I32Const(1),
        W::LocalSet(EXECUTING),
        W::LocalGet(STATEMENT),
        call(PREP, "executeUpdate", "()I", l)?,
        W::LocalTee(PARAM_INDEX),
        W::I32Const(1),
        W::I32Ne,
        W::If(EMPTY),
        // With zero affected rows the statement made no change. Keep
        // collecting conflicts. An ambiguous write must stop immediately.
        W::LocalGet(PARAM_INDEX),
        W::If(EMPTY),
        W::I32Const(2),
        W::LocalSet(EXECUTING),
    ]);
    throw(SQL, l, c);
    c.push(W::End);
    record_conflict(l, c)?;
    c.extend([
        W::End,
        W::I32Const(0),
        W::LocalSet(EXECUTING),
        W::LocalGet(STATEMENT),
        NIL,
        W::LocalSet(STATEMENT),
        call(STMT, "close", "()V", l)?,
        W::LocalGet(PARAM_INDEX),
        W::I32Eqz,
        W::LocalGet(FLAGS_NOW),
        W::I32Const(1),
        W::I32And,
        W::I32Eqz,
        W::I32And,
        W::If(EMPTY),
    ]);
    conflict::read(class, array, l, c)?;
    c.push(W::End);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    desc: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    if desc == "()V" {
        c.push(W::LocalGet(0));
        field(class, CONNECTION, 0, c);
        c.push(call(CACHE, "acceptChanges", "(Ljava/sql/Connection;)V", l)?);
        return Ok(vec![]);
    }
    // RowSetInternal exposes the last supplied connection even when the
    // write fails. An explicit null clears it. Never retain an owned connection.
    threads::store(class, 0, CONNECTION, W::LocalGet(1), c);
    field(class, INSERT, 0, c);
    c.push(W::I32Eqz);
    require(l, c);
    size(class, l, c)?;
    c.push(W::LocalSet(ROW_COUNT));
    let array = l.classes.load(ROW)?;
    let get = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?;
    let int = virtual_call(Builtin::Number, "intValue", "()I", l)?;
    c.push(W::Block(EMPTY));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    connect(class, l, c)?;
    c.extend([
        W::Else,
        W::LocalGet(1),
        W::End,
        W::LocalTee(DB),
        W::RefIsNull,
        W::I32Eqz,
    ]);
    require(l, c);
    c.extend([
        W::LocalGet(DB),
        call(CON, "getAutoCommit", "()Z", l)?,
        W::LocalTee(AUTO),
        W::If(EMPTY),
        W::LocalGet(DB),
        W::I32Const(0),
        call(CON, "setAutoCommit", "(Z)V", l)?,
        W::End,
        W::I32Const(1),
        W::LocalSet(STARTED),
    ]);
    begin(ROW_INDEX, ROW_COUNT, c);
    field(class, FLAGS, 0, c);
    c.extend([
        W::LocalGet(ROW_INDEX),
        W::Call(get),
        W::Call(int),
        W::LocalTee(FLAGS_NOW),
        W::If(EMPTY),
        // Insert followed by delete cancels locally.
        W::LocalGet(FLAGS_NOW),
        W::I32Const(5),
        W::I32And,
        W::I32Const(5),
        W::I32Ne,
        W::If(EMPTY),
        W::LocalGet(NAMES),
        W::RefIsNull,
        W::If(EMPTY),
    ]);
    sql(class, array, l, c)?;
    c.push(W::End);
    write(class, array, l, c)?;
    c.extend([W::End, W::End]);
    end(ROW_INDEX, c);
    // Route all count conflicts through the same rollback and cleanup path.
    c.extend([W::LocalGet(CONFLICTS), W::RefIsNull, W::I32Eqz, W::If(EMPTY)]);
    throw(SQL, l, c);
    c.push(W::End);
    c.extend([W::LocalGet(DB), call(CON, "commit", "()V", l)?, W::Br(2)]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalSet(ERROR),
        W::LocalGet(STATEMENT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
    ]);
    ignore_sql(
        [W::LocalGet(STATEMENT), call(STMT, "close", "()V", l)?],
        l,
        c,
    );
    c.extend([W::End, W::LocalGet(STARTED), W::If(EMPTY)]);
    // Re-enabling auto-commit can commit pending work if rollback failed.
    c.extend([W::I32Const(0), W::LocalSet(STARTED)]);
    ignore_sql(
        [
            W::LocalGet(DB),
            call(CON, "rollback", "()V", l)?,
            W::I32Const(1),
            W::LocalSet(STARTED),
        ],
        l,
        c,
    );
    c.extend([
        W::End,
        W::End,
        W::LocalGet(DB),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(EMPTY),
    ]);
    ignore_sql([W::LocalGet(DB), call(CON, "close", "()V", l)?], l, c);
    c.extend([
        W::Else,
        W::LocalGet(AUTO),
        W::LocalGet(STARTED),
        W::I32And,
        W::If(EMPTY),
    ]);
    ignore_sql(
        [
            W::LocalGet(DB),
            W::I32Const(1),
            call(CON, "setAutoCommit", "(Z)V", l)?,
        ],
        l,
        c,
    );
    c.extend([
        W::End,
        W::End,
        W::End,
        W::LocalGet(ERROR),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(ERROR),
        W::RefTestNonNull(HeapType::Concrete(l.builtin_instance(SQL))),
        W::LocalGet(ERROR),
        W::RefTestNonNull(HeapType::Concrete(l.builtin_instance(SYNC))),
        W::I32Eqz,
        W::I32And,
        W::If(EMPTY),
        // Only a row count mismatch or an integrity constraint violation
        // identifies a conflict. Transport or syntax errors have no row.
        W::LocalGet(EXECUTING),
        W::I32Const(1),
        W::I32Eq,
        W::If(EMPTY),
        // Drivers may signal integrity violations by subtype alone,
        // including when getSQLState() is null or vendor-specific.
        W::LocalGet(ERROR),
        W::RefTestNonNull(HeapType::Concrete(
            l.builtin_instance(Builtin::Sql(sql::Class::IntegrityConstraintViolation)),
        )),
        W::LocalTee(EXECUTING),
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(ERROR),
        W::Call(virtual_call(SQL, "getSQLState", "()Ljava/lang/String;", l)?),
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(VALUE),
        literal("23", l),
        W::Call(virtual_call(
            Builtin::String,
            "startsWith",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::LocalSet(EXECUTING),
        W::End,
        W::End,
        W::End,
        W::LocalGet(EXECUTING),
        W::If(EMPTY),
    ]);
    record_conflict(l, c)?;
    let resolver = l.builtin_instance(Builtin::RowBase(rowbase::Class::ResolverImpl));
    c.extend([
        W::End,
        W::LocalGet(CONFLICTS),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::StructNewDefault(resolver),
        W::LocalTee(VALUE),
        cast(resolver),
        W::LocalGet(CONFLICTS),
        set(resolver, rowbase::CONFLICTS),
        W::LocalGet(VALUE),
        cast(resolver),
        W::LocalGet(SNAPSHOTS),
        set(resolver, rowbase::SNAPSHOTS),
        W::LocalGet(VALUE),
        cast(resolver),
        W::LocalGet(LABELS),
        set(resolver, rowbase::LABELS),
        W::LocalGet(SNAPSHOTS), W::RefIsNull, W::I32Eqz, W::If(EMPTY),
        W::LocalGet(VALUE), cast(resolver),
        W::LocalGet(TABLE_NAME), W::LocalGet(NAMES), W::LocalGet(1),
        W::LocalGet(1), W::RefIsNull, W::If(BlockType::Result(PAYLOAD)),
    ]);
    for slot in [rowbase::URL, rowbase::USER, rowbase::PASSWORD] {
        field(class, slot, 0, c);
    }
    c.extend([
        W::ArrayNewFixed { array_type_index: array, array_size: 3 },
        W::Else, NIL, W::End,
        W::ArrayNewFixed { array_type_index: array, array_size: 4 },
        set(resolver, rowbase::WRITE_CONTEXT),
        W::End,
        W::Else,
        NIL,
        W::LocalSet(VALUE),
        W::End,
        W::LocalGet(ERROR),
        NIL,
        literal("RowSet write failed", l),
        W::I32Const(0),
        NIL,
        NIL,
        W::I32Const(0),
        NIL,
        W::LocalGet(VALUE),
        W::StructNew(l.exception(SYNC)),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(ERROR),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    // Only publish the new baseline after commit. Walk backwards so that
    // removing a deleted row never changes the next row's index.
    c.extend([
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(ROW_COUNT),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    threads::store(class, 0, POS, W::LocalGet(ROW_COUNT), c);
    c.extend([
        W::LocalGet(ROW_COUNT),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(ROW_COUNT),
    ]);
    field(class, FLAGS, 0, c);
    c.extend([
        W::LocalGet(ROW_COUNT),
        W::Call(get),
        W::Call(int),
        W::If(EMPTY),
        W::LocalGet(0),
        call(CACHE, "setOriginalRow", "()V", l)?,
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    threads::store(class, 0, POS, W::I32Const(0), c);
    cursor::notify(class, "notifyRowSetChanged", l, c)?;
    Ok(vec![
        PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I, I, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD,
        PAYLOAD, PAYLOAD, I, I, I, I, I, I, PAYLOAD, I, I, I, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD,
        PAYLOAD, PAYLOAD, PAYLOAD, I, I, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD,
    ])
}
