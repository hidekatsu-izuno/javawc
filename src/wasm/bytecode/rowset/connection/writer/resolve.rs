//! Optimistic SyncResolver write-back. Only the final choice touches JDBC.
use super::*;

const CONTEXT: u32 = 3;
const PENDING: u32 = 6;
const INDEX0: u32 = 7;
const CHOICES: u32 = 9;
const CHOICE: u32 = 12;
const OWNED: u32 = 17;
const POINT: u32 = 22;
const STATE: u32 = 23;

fn slot(local: u32, i: i32, array: u32, c: &mut Code) {
    c.extend([
        W::LocalGet(local),
        cast(array),
        W::I32Const(i),
        W::ArrayGet(array),
    ]);
}

fn select<R: Read + Seek>(class: u32, array: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    rowbase::current_snapshot(class, array, STATE, INDEX0, l, c);
    for (i, dest) in [(0, PENDING), (1, OLD), (2, CHOICES)] {
        slot(STATE, i, array, c);
        c.push(W::LocalSet(dest));
    }
    c.extend([
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(INDEX0),
        W::LocalGet(PENDING),
        cast(array),
        W::ArrayLen,
        W::LocalTee(WIDTH),
        W::I32GeU,
    ]);
    rowbase::reject("Invalid column", l, c);
    c.extend([
        W::LocalGet(PENDING),
        cast(array),
        W::LocalGet(INDEX0),
        W::ArrayGet(array),
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Or,
    ]);
    rowbase::reject("No outstanding conflict or null choice", l, c);
    // Match the reference provider's string comparison, but bind the actual
    // captured JDBC value, never a caller-supplied lookalike.
    let string = l.object_to_string()?;
    c.extend([
        W::LocalGet(2),
        W::Call(string),
        W::LocalSet(TEXT),
        NIL,
        W::LocalSet(DB),
        W::Block(EMPTY),
    ]);
    for i in [2, 1] {
        slot(STATE, i, array, c);
        c.extend([
            cast(array),
            W::LocalGet(INDEX0),
            W::ArrayGet(array),
            W::LocalTee(CHOICE),
            W::RefIsNull,
            W::I32Eqz,
            W::If(EMPTY),
            W::LocalGet(CHOICE),
            W::Call(string),
            W::LocalGet(TEXT),
            W::Call(l.string_equals()),
            W::BrIf(1),
            W::End,
        ]);
    }
    throw(SQL, l, c);
    c.push(W::End);
    begin(COL, WIDTH, c);
    cell(PENDING, array, c);
    c.extend([
        W::LocalGet(COL),
        W::LocalGet(INDEX0),
        W::I32Ne,
        W::LocalGet(VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::If(EMPTY),
        W::LocalGet(CHOICES),
        cast(array),
        W::LocalGet(INDEX0),
        W::LocalGet(CHOICE),
        W::ArraySet(array),
    ]);
    clear(array, c);
    c.extend([W::Return, W::End]);
    end(COL, c);
    Ok(())
}

fn clear(array: u32, c: &mut Code) {
    c.extend([
        W::LocalGet(PENDING),
        cast(array),
        W::LocalGet(INDEX0),
        NIL,
        W::ArraySet(array),
    ]);
}

// The last column stays pending until the transaction succeeds.
fn chosen(array: u32, c: &mut Code) {
    c.extend([
        W::LocalGet(COL),
        W::LocalGet(INDEX0),
        W::I32Eq,
        W::If(EMPTY),
        W::LocalGet(CHOICE),
        W::LocalSet(VALUE),
        W::Else,
    ]);
    cell(CHOICES, array, c);
    c.extend([
        W::End,
        W::LocalGet(VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
    ]);
}

fn update<R: Read + Seek>(array: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.push(literal("UPDATE ", l));
    slot(CONTEXT, 0, array, c);
    c.extend([
        literal(" SET ", l),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(TEXT),
    ]);
    slot(CONTEXT, 1, array, c);
    c.push(W::LocalSet(NAMES));
    begin(COL, WIDTH, c);
    chosen(array, c);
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
        literal(" = ?", l),
        W::Call(l.concatenate_strings(4)),
        W::LocalSet(TEXT),
        W::I32Const(1),
        W::LocalSet(PARAM_INDEX),
        W::End,
    ]);
    end(COL, c);
    begin(COL, WIDTH, c);
    predicate(COL, array, l, c);
    end(COL, c);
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
    for decisions in [true, false] {
        begin(COL, WIDTH, c);
        if decisions {
            chosen(array, c);
        } else {
            cell(OLD, array, c);
            c.extend([W::LocalGet(VALUE), W::RefIsNull, W::I32Eqz, W::If(EMPTY)]);
        }
        c.extend([
            W::LocalGet(STATEMENT),
            W::LocalGet(PARAM_INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalTee(PARAM_INDEX),
            W::LocalGet(VALUE),
            call(PREP, "setObject", "(ILjava/lang/Object;)V", l)?,
            W::End,
        ]);
        end(COL, c);
    }
    c.extend([
        W::LocalGet(STATEMENT),
        call(PREP, "executeUpdate", "()I", l)?,
        W::I32Const(1),
        W::I32Ne,
    ]);
    rowbase::reject("Expected exactly one row during conflict resolution", l, c);
    c.extend([
        W::LocalGet(STATEMENT),
        NIL,
        W::LocalSet(STATEMENT),
        call(STMT, "close", "()V", l)?,
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn resolve_conflict<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let array = l.classes.load(ROW)?;
    select(class, array, l, c)?;
    field(class, rowbase::WRITE_CONTEXT, 0, c);
    c.extend([W::LocalSet(CONTEXT), W::Block(EMPTY)]);
    exceptions::open_catch(c);
    slot(CONTEXT, 2, array, c);
    c.extend([
        W::LocalTee(DB),
        W::RefIsNull,
        W::LocalTee(OWNED),
        W::If(EMPTY),
    ]);
    slot(CONTEXT, 3, array, c);
    c.push(W::LocalSet(TEXT));
    for i in 0..3 {
        slot(TEXT, i, array, c);
    }
    c.extend([
        W::Call(static_call(
            class,
            Builtin::Sql(sql::Class::DriverManager),
            "getConnection",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/sql/Connection;",
            l,
        )?),
        W::LocalSet(DB),
        W::End,
        W::LocalGet(DB),
        W::RefIsNull,
    ]);
    rowbase::reject("No connection for conflict resolution", l, c);
    // Never commit or roll back the caller's work. If savepoints aren't
    // supported fail before issuing the UPDATE.
    c.extend([
        W::LocalGet(DB),
        call(CON, "getAutoCommit", "()Z", l)?,
        W::LocalTee(AUTO),
        W::If(EMPTY),
        W::LocalGet(DB),
        W::I32Const(0),
        call(CON, "setAutoCommit", "(Z)V", l)?,
        W::Else,
        W::LocalGet(OWNED),
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(DB),
        call(CON, "setSavepoint", "()Ljava/sql/Savepoint;", l)?,
        W::LocalTee(POINT),
        W::RefIsNull,
    ]);
    rowbase::reject("No savepoint for conflict resolution", l, c);
    c.extend([W::End, W::End, W::I32Const(1), W::LocalSet(STARTED)]);
    update(array, l, c)?;
    let release = call(CON, "releaseSavepoint", "(Ljava/sql/Savepoint;)V", l)?;
    c.extend([
        W::LocalGet(POINT),
        W::RefIsNull,
        W::If(EMPTY),
        W::LocalGet(DB),
        call(CON, "commit", "()V", l)?,
        W::Else,
        W::LocalGet(DB),
        W::LocalGet(POINT),
        release.clone(),
        W::End,
        W::Br(2),
    ]);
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
    c.extend([
        W::End,
        W::LocalGet(STARTED),
        W::If(EMPTY),
        W::I32Const(0),
        W::LocalSet(STARTED),
    ]);
    // A failed rollback must not be followed by an implicit commit.
    ignore_sql(
        [
            W::LocalGet(POINT),
            W::RefIsNull,
            W::If(EMPTY),
            W::LocalGet(DB),
            call(CON, "rollback", "()V", l)?,
            W::Else,
            W::LocalGet(DB),
            W::LocalGet(POINT),
            call(CON, "rollback", "(Ljava/sql/Savepoint;)V", l)?,
            W::LocalGet(DB),
            W::LocalGet(POINT),
            release,
            W::End,
            W::I32Const(1),
            W::LocalSet(STARTED),
        ],
        l,
        c,
    );
    c.extend([
        W::End,
        W::End,
        W::LocalGet(OWNED),
        W::If(EMPTY),
        W::LocalGet(DB),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
    ]);
    ignore_sql([W::LocalGet(DB), call(CON, "close", "()V", l)?], l, c);
    c.extend([
        W::End,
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
        W::LocalGet(ERROR),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(ERROR),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    clear(array, c);
    // Release the captured values for this row while retaining null getters.
    for i in 1..3 {
        c.extend([
            W::LocalGet(STATE),
            cast(array),
            W::I32Const(i),
            NIL,
            W::ArraySet(array),
        ]);
    }
    Ok(vec![
        PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I, I, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD,
        PAYLOAD, I, I, I, I, I, I, PAYLOAD, PAYLOAD, PAYLOAD,
    ])
}
