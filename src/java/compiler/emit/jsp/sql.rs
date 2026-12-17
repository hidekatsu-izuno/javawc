//! Translate JSTL SQL statements into JDBC calls. Parameter values are
//! collected in body order and never become part of the SQL text.
use super::{VerificationType as Type, *};

pub(crate) const ISOLATION_LEVELS: [(&str, u8); 4] = [
    ("read_uncommitted", 1),
    ("read_committed", 2),
    ("repeatable_read", 4),
    ("serializable", 8),
];
const CONTROL: &str = "javawc/internal/JstlDataSource";
const DS: &str = "javax/sql/DataSource";
const CONNECTION: &str = "java/sql/Connection";
const STATEMENT: &str = "java/sql/PreparedStatement";
const LIST: &str = "java/util/ArrayList";
const OBJECT: &str = "java/lang/Object";

pub(super) fn resolve(pool: &mut Pool, code: &mut Code) -> Result<()> {
    code.indexed(
        0xb8,
        pool.member(
            10,
            "javawc/internal/JstlDataSource",
            "resolve",
            "(Ljava/lang/Object;)Ljavax/sql/DataSource;",
        )?,
        1,
        1,
    )
}

pub(crate) struct Update {
    pub bounds: Option<(Value, Option<Value>)>,
    pub source: Option<Value>,
    pub sql: Option<Value>,
    pub var: Option<(String, Scope)>,
}

impl Update {
    pub(super) fn emit(
        &self,
        body: &[Part],
        pool: &mut Pool,
        code: &mut Code,
        h: &mut Helpers<'_>,
        locals: &[Type],
        max: &mut u16,
    ) -> Result<()> {
        let mut state = locals.to_vec();
        let base = u16::try_from(state.len())?;
        *max = (*max).max(u16::try_from(state.len() + 3)?);
        let tx = h.transactions.last().copied();
        if let Some(slot) = tx {
            code.local(0x19, slot, 0, 1)?
        } else if let Some(source) = &self.source {
            source.emit_raw(pool, code, h)?
        } else {
            code.op(&[0x01], 0, 1)?
        }
        code.local(0x3a, base, 1, 0)?;
        state.push(Type::Object(pool.class(OBJECT)?));
        if self.source.is_none() && tx.is_none() {
            formatting::config(pool, code, h, &state, base, "sql.dataSource")?;
        }
        code.indexed(0xbb, pool.class(LIST)?, 0, 1)?;
        code.op(&[0x59], 1, 2)?;
        code.indexed(0xb7, pool.member(10, LIST, "<init>", "()V")?, 1, 0)?;
        code.local(0x3a, base + 1, 1, 0)?;
        state.push(Type::Object(pool.class(LIST)?));
        let parent = h.sql_args.replace(base + 1);
        if let Some(sql) = &self.sql {
            sql.emit(pool, code, h)?;
            code.local(0x3a, base + 2, 1, 0)?;
            state.push(Type::Object(pool.class("java/lang/String")?));
            render(pool, code, h, body, &state, max, Sink::Discard)?;
        } else {
            capture::rendered(body, pool, code, h, &state, max)?;
            code.local(0x3a, base + 2, 1, 0)?;
        }
        h.sql_args = parent;
        if let Some((_, None)) = &self.bounds {
            if state.len() == locals.len() + 2 {
                state.push(Type::Object(pool.class("java/lang/String")?))
            }
            *max = (*max).max(u16::try_from(locals.len() + 4)?);
            code.op(&[0x01], 0, 1)?;
            code.local(0x3a, base + 3, 1, 0)?;
            state.push(Type::Object(pool.class(OBJECT)?));
            formatting::config(pool, code, h, &state, base + 3, "sql.maxRows")?;
            code.local(0x19, base + 3, 0, 1)?;
            let mut default = Code::default();
            literal(pool, &mut default, "-1")?;
            default.local(0x3a, base + 3, 1, 0)?;
            functions::skip(code, 0xc7, &state, default)?;
        }
        code.local(0x19, base, 0, 1)?;
        let owner = if tx.is_some() { CONNECTION } else { DS };
        if tx.is_some() {
            code.indexed(0xc0, pool.class(CONNECTION)?, 1, 1)?;
        } else {
            resolve(pool, code)?;
        }
        code.local(0x19, base + 1, 0, 1)?;
        code.local(0x19, base + 2, 0, 1)?;
        if let Some((start, limit)) = &self.bounds {
            for number in [start, limit.as_ref().unwrap_or(&Value::Saved(base + 3))] {
                number.emit(pool, code, h)?;
                h.call(pool, code, "index", "(Ljava/lang/String;)I", 1)?;
            }
            let desc = format!(
                "(L{owner};Ljava/util/ArrayList;Ljava/lang/String;II)Ljakarta/servlet/jsp/jstl/sql/Result;"
            );
            h.call(
                pool,
                code,
                if tx.is_some() { "txQuery" } else { "sqlQuery" },
                &desc,
                5,
            )?;
        } else {
            let desc =
                format!("(L{owner};Ljava/util/ArrayList;Ljava/lang/String;)Ljava/lang/Integer;");
            h.call(
                pool,
                code,
                if tx.is_some() {
                    "txUpdate"
                } else {
                    "sqlUpdate"
                },
                &desc,
                3,
            )?;
        }
        if let Some((key, scope)) = &self.var {
            code.local(0x3a, base, 1, 0)?;
            h.variable(
                pool,
                code,
                locals,
                key,
                Some(*scope),
                Some(&Value::Saved(base)),
            )
        } else {
            code.op(&[0x57], 1, 0)
        }
    }
}

fn close(pool: &mut Pool, code: &mut Code, slot: u16, ty: &str) -> Result<()> {
    code.local(0x19, slot, 0, 1)?;
    if ty == CONNECTION {
        code.indexed(
            0xb8,
            pool.member(10, CONTROL, "close", "(Ljava/sql/Connection;)V")?,
            1,
            0,
        )
    } else {
        interface(code, pool.member(11, ty, "close", "()V")?, 1, 0)
    }
}

const JSP_ERROR: &str = "jakarta/servlet/jsp/JspException";
const TAG_ERROR: &str = "jakarta/servlet/jsp/JspTagException";

fn invalid(pool: &mut Pool, error: &str) -> Result<Code> {
    let mut fail = Code::default();
    fail.indexed(0xbb, pool.class(error)?, 0, 1)?;
    fail.op(&[0x59], 1, 2)?;
    fail.indexed(0xb7, pool.member(10, error, "<init>", "()V")?, 1, 0)?;
    fail.op(&[0xbf], 1, 0)?;
    Ok(fail)
}

// Validate with trim(), but pass the original statement to JDBC.
fn validate(pool: &mut Pool, code: &mut Code, state: &[Type], query: bool) -> Result<()> {
    code.op(&[0x2c], 0, 1)?;
    code.indexed(
        0xb6,
        pool.member(10, "java/lang/String", "trim", "()Ljava/lang/String;")?,
        1,
        1,
    )?;
    code.indexed(
        0xb6,
        pool.member(10, "java/lang/String", "length", "()I")?,
        1,
        1,
    )?;
    functions::skip(code, 0x9a, state, invalid(pool, TAG_ERROR)?)?;
    if query {
        for (slot, bound) in [(3, 0x03), (4, 0x02)] {
            // startRow >= 0 and maxRows >= -1.
            let fail = invalid(pool, JSP_ERROR)?;
            code.local(0x15, slot, 0, 1)?;
            code.op(&[bound], 0, 1)?;
            let [hi, lo] = i16::try_from(fail.position() + 3)?.to_be_bytes();
            code.op(&[0xa2, hi, lo], 2, 0)?;
            code.append(fail)?;
            frame(code, state);
        }
    }
    Ok(())
}

fn statement_error(pool: &mut Pool, code: &mut Code, slot: u16) -> Result<()> {
    code.local(0x3a, slot, 1, 0)?;
    code.indexed(0xbb, pool.class(JSP_ERROR)?, 0, 1)?;
    code.op(&[0x59], 1, 2)?;
    code.op(&[0x2c], 0, 1)?;
    let concat = pool.member(
        10,
        "java/lang/String",
        "concat",
        "(Ljava/lang/String;)Ljava/lang/String;",
    )?;
    literal(pool, code, ": ")?;
    code.indexed(0xb6, concat, 2, 1)?;
    code.local(0x19, slot, 0, 1)?;
    code.indexed(
        0xb6,
        pool.member(
            10,
            "java/lang/Throwable",
            "getMessage",
            "()Ljava/lang/String;",
        )?,
        1,
        1,
    )?;
    code.indexed(
        0xb8,
        pool.member(
            10,
            "java/lang/String",
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
        )?,
        1,
        1,
    )?;
    code.indexed(0xb6, concat, 2, 1)?;
    code.local(0x19, slot, 0, 1)?;
    code.indexed(
        0xb7,
        pool.member(
            10,
            JSP_ERROR,
            "<init>",
            "(Ljava/lang/String;Ljava/lang/Throwable;)V",
        )?,
        3,
        0,
    )?;
    code.op(&[0xbf], 1, 0)
}

// Install inner handlers first. A failure while preparing the statement
// still closes the connection. An exception during statement cleanup also
// passes through the outer handler.
pub(super) fn execute(
    pool: &mut Pool,
    code: &mut Code,
    state: &mut Vec<Type>,
    query: bool,
    borrowed: bool,
) -> Result<()> {
    if query {
        state[3] = Type::Integer;
        state[4] = Type::Integer;
    }
    let db = state.len() as u16;
    let statement = db + 1;
    let index = db + 2;
    let i = index as u8;
    state[0] = Type::Object(pool.class(if borrowed { CONNECTION } else { DS })?);
    state[1] = Type::Object(pool.class(LIST)?);
    code.op(&[0x2a], 0, 1)?;
    if !borrowed {
        open(pool, code, false)?;
    }
    code.local(0x3a, db, 1, 0)?;
    state.push(Type::Object(pool.class(CONNECTION)?));
    let connected = code.position();
    validate(pool, code, state, query)?;
    let preparing = code.position();
    code.local(0x19, db, 0, 1)?;
    code.op(&[0x2c], 0, 1)?;
    interface(
        code,
        pool.member(
            11,
            CONNECTION,
            "prepareStatement",
            "(Ljava/lang/String;)Ljava/sql/PreparedStatement;",
        )?,
        2,
        1,
    )?;
    code.local(0x3a, statement, 1, 0)?;
    state.push(Type::Object(pool.class(STATEMENT)?));
    let prepared = code.position();
    code.op(&[0x03, 0x36, i], 0, 0)?;
    state.push(Type::Integer);
    let start = code.position();
    frame(code, state);
    code.op(&[0x15, i, 0x2b], 0, 2)?;
    code.indexed(0xb6, pool.member(10, LIST, "size", "()I")?, 1, 1)?;
    code.op(&[0xa1, 0, 8], 2, 0)?;
    let done = jump(code)?;
    frame(code, state);
    code.local(0x19, statement, 0, 1)?;
    code.op(&[0x15, i, 0x04], 0, 2)?;
    code.op(&[0x60], 2, 1)?;
    code.op(&[0x2b, 0x15, i], 0, 2)?;
    code.indexed(
        0xb6,
        pool.member(10, LIST, "get", "(I)Ljava/lang/Object;")?,
        2,
        1,
    )?;
    interface(
        code,
        pool.member(11, STATEMENT, "setObject", "(ILjava/lang/Object;)V")?,
        3,
        0,
    )?;
    code.op(&[0x84, i, 1], 0, 0)?;
    let back = jump(code)?;
    code.patch_jump(back, back + 1, start)?;
    code.patch_jump(done, done + 1, code.position())?;
    frame(code, state);
    code.local(0x19, statement, 0, 1)?;
    if query {
        interface(
            code,
            pool.member(11, STATEMENT, "executeQuery", "()Ljava/sql/ResultSet;")?,
            1,
            1,
        )?;
        code.local(0x15, 3, 0, 1)?;
        code.local(0x15, 4, 0, 1)?;
        code.indexed(
            0xb8,
            pool.member(
                10,
                "javawc/internal/SqlResult",
                "read",
                "(Ljava/sql/ResultSet;II)Ljakarta/servlet/jsp/jstl/sql/Result;",
            )?,
            3,
            1,
        )?;
        code.local(0x3a, index, 1, 0)?;
        state[index as usize] = Type::Object(pool.class("jakarta/servlet/jsp/jstl/sql/Result")?);
    } else {
        interface(
            code,
            pool.member(11, STATEMENT, "executeUpdate", "()I")?,
            1,
            1,
        )?;
        code.local(0x36, index, 1, 0)?;
    }
    let end = code.position();
    close(pool, code, statement, STATEMENT)?;
    let success = jump(code)?;
    catching::handler(pool, code, &state[..index as usize], prepared, end)?;
    code.local(0x3a, index, 1, 0)?;
    close(pool, code, statement, STATEMENT)?;
    code.local(0x19, index, 0, 1)?;
    code.op(&[0xbf], 1, 0)?;
    let failed = code.position();
    catching::handler(pool, code, &state[..statement as usize], preparing, failed)?;
    statement_error(pool, code, index)?;
    if !borrowed {
        let end = code.position();
        catching::handler(pool, code, &state[..statement as usize], connected, end)?;
        code.local(0x3a, index, 1, 0)?;
        close(pool, code, db, CONNECTION)?;
        code.local(0x19, index, 0, 1)?;
        code.op(&[0xbf], 1, 0)?;
    }
    code.patch_jump(success, success + 1, code.position())?;
    frame(code, state);
    if !borrowed {
        close(pool, code, db, CONNECTION)?;
    }
    if query {
        code.local(0x19, index, 0, 1)?;
        return code.op(&[0xb0], 1, 0);
    }
    code.local(0x15, index, 0, 1)?;
    code.indexed(
        0xb8,
        pool.member(10, "java/lang/Integer", "valueOf", "(I)Ljava/lang/Integer;")?,
        1,
        1,
    )?;
    code.op(&[0xb0], 1, 0)
}

pub(super) fn parameter(
    value: Option<&Value>,
    body: &[Part],
    pool: &mut Pool,
    code: &mut Code,
    h: &mut Helpers<'_>,
    locals: &[Type],
    max: &mut u16,
) -> Result<()> {
    let slot = u16::try_from(locals.len())?;
    *max = (*max).max(u16::try_from(locals.len() + 2)?);
    let mut state = locals.to_vec();
    if let Some(value) = value {
        value.emit_raw(pool, code, h)?
    } else {
        code.op(&[0x01], 0, 1)?
    }
    code.local(0x3a, slot, 1, 0)?;
    state.push(Type::Object(pool.class(OBJECT)?));
    if !body.is_empty() {
        capture::trimmed(body, pool, code, h, &state, max)?;
        code.local(0x3a, slot + 1, 1, 0)?;
        state.push(Type::Object(pool.class("java/lang/String")?));
        code.local(0x19, slot, 0, 1)?;
        let mut fallback = Code::default();
        fallback.local(0x19, slot + 1, 0, 1)?;
        fallback.indexed(
            0xb6,
            pool.member(10, "java/lang/String", "length", "()I")?,
            1,
            1,
        )?;
        let mut save = Code::default();
        save.local(0x19, slot + 1, 0, 1)?;
        save.local(0x3a, slot, 1, 0)?;
        functions::skip(&mut fallback, 0x99, &state, save)?;
        fallback.op(&[0x00], 0, 0)?;
        functions::skip(code, 0xc7, &state, fallback)?;
    }
    code.local(0x19, h.sql_args.expect("validated sql:param"), 0, 1)?;
    code.local(0x19, slot, 0, 1)?;
    code.indexed(
        0xb6,
        pool.member(10, LIST, "add", "(Ljava/lang/Object;)Z")?,
        2,
        1,
    )?;
    code.op(&[0x57], 1, 0)
}

pub(super) fn date(
    value: &Value,
    kind: &Value,
    pool: &mut Pool,
    code: &mut Code,
    h: &mut Helpers<'_>,
) -> Result<()> {
    code.local(0x19, h.sql_args.expect("validated sql:dateParam"), 0, 1)?;
    value.emit_raw(pool, code, h)?;
    code.indexed(0xc0, pool.class("java/util/Date")?, 1, 1)?;
    kind.emit(pool, code, h)?;
    h.call(
        pool,
        code,
        "sqlDate",
        "(Ljava/util/Date;Ljava/lang/String;)Ljava/lang/Object;",
        2,
    )?;
    code.indexed(
        0xb6,
        pool.member(10, LIST, "add", "(Ljava/lang/Object;)Z")?,
        2,
        1,
    )?;
    code.op(&[0x57], 1, 0)
}

pub(super) fn convert_date(pool: &mut Pool, code: &mut Code, state: &mut [Type]) -> Result<()> {
    const DATE: &str = "java/util/Date";
    state[0] = Type::Object(pool.class(DATE)?);
    code.op(&[0x2a], 0, 1)?;
    let mut empty = Code::default();
    empty.op(&[0x01, 0xb0], 0, 0)?;
    functions::skip(code, 0xc7, state, empty)?;
    for (kind, ty) in [
        ("timestamp", "java/sql/Timestamp"),
        ("date", "java/sql/Date"),
        ("time", "java/sql/Time"),
    ] {
        literal(pool, code, kind)?;
        code.op(&[0x2b], 0, 1)?;
        code.indexed(
            0xb6,
            pool.member(
                10,
                "java/lang/String",
                "equalsIgnoreCase",
                "(Ljava/lang/String;)Z",
            )?,
            2,
            1,
        )?;
        let mut convert = Code::default();
        convert.op(&[0x2a], 0, 1)?;
        convert.indexed(0xc1, pool.class(ty)?, 1, 1)?;
        // Preserve nanoseconds when the supplied value already is a Timestamp.
        let mut same = Code::default();
        same.op(&[0x2a, 0xb0], 0, 0)?;
        functions::skip(&mut convert, 0x99, state, same)?;
        convert.indexed(0xbb, pool.class(ty)?, 0, 1)?;
        convert.op(&[0x59, 0x2a], 1, 3)?;
        convert.indexed(0xb6, pool.member(10, DATE, "getTime", "()J")?, 1, 2)?;
        convert.indexed(0xb7, pool.member(10, ty, "<init>", "(J)V")?, 3, 0)?;
        convert.op(&[0xb0], 1, 0)?;
        functions::skip(code, 0x99, state, convert)?;
    }
    let error = JSP_ERROR;
    code.indexed(0xbb, pool.class(error)?, 0, 1)?;
    code.op(&[0x59, 0x2b], 1, 3)?;
    code.indexed(
        0xb7,
        pool.member(10, error, "<init>", "(Ljava/lang/String;)V")?,
        2,
        0,
    )?;
    code.op(&[0xbf], 1, 0)
}

fn open(pool: &mut Pool, code: &mut Code, transaction: bool) -> Result<()> {
    let name = if transaction {
        "openTransaction"
    } else {
        "open"
    };
    code.indexed(
        0xb8,
        pool.member(
            10,
            CONTROL,
            name,
            "(Ljavax/sql/DataSource;)Ljava/sql/Connection;",
        )?,
        1,
        1,
    )
}

fn commit(pool: &mut Pool, code: &mut Code, slot: u16) -> Result<()> {
    code.local(0x19, slot, 0, 1)?;
    code.indexed(
        0xb8,
        pool.member(10, CONTROL, "commit", "(Ljava/sql/Connection;)V")?,
        1,
        0,
    )
}

fn restore(pool: &mut Pool, code: &mut Code, slot: u16, rollback: bool) -> Result<()> {
    let name = if rollback { "rollback" } else { "restore" };
    code.local(0x19, slot, 0, 1)?;
    code.local(0x15, slot + 1, 0, 1)?;
    code.indexed(
        0xb8,
        pool.member(10, CONTROL, name, "(Ljava/sql/Connection;I)V")?,
        2,
        0,
    )
}

pub(super) fn before_return(pool: &mut Pool, code: &mut Code, h: &Helpers<'_>) -> Result<()> {
    for &slot in h.transactions.iter().rev() {
        commit(pool, code, slot)?;
        restore(pool, code, slot, false)?;
        close(pool, code, slot, CONNECTION)?;
    }
    Ok(())
}

pub(super) fn transaction(
    source: Option<&Value>,
    isolation: Option<&Value>,
    body: &[Part],
    pool: &mut Pool,
    code: &mut Code,
    h: &mut Helpers<'_>,
    locals: &[Type],
    max: &mut u16,
    sink: Sink,
) -> Result<bool> {
    let mut state = locals.to_vec();
    let constant = match isolation {
        Some(Value::Literal(text)) => ISOLATION_LEVELS
            .iter()
            .find(|(name, _)| *name == text.as_str())
            .map(|(_, level)| *level),
        _ => None,
    };
    // A failing attribute setter must not acquire a connection.
    if let Some(level) = isolation
        && constant.is_none()
    {
        level.emit(pool, code, h)?;
        code.indexed(
            0xb8,
            pool.member(
                10,
                "javawc/internal/JstlDataSource",
                "isolation",
                "(Ljava/lang/String;)I",
            )?,
            1,
            1,
        )?;
        code.local(0x36, u16::try_from(state.len())?, 1, 0)?;
        state.push(Type::Integer);
    }
    let slot = u16::try_from(state.len())?;
    *max = (*max).max(u16::try_from(state.len() + 3)?);
    if let Some(value) = source {
        value.emit_raw(pool, code, h)?;
    } else {
        code.op(&[0x01], 0, 1)?;
        code.local(0x3a, slot, 1, 0)?;
        state.push(Type::Object(pool.class(OBJECT)?));
        formatting::config(pool, code, h, &state, slot, "sql.dataSource")?;
        state.pop();
        code.local(0x19, slot, 0, 1)?;
    }
    resolve(pool, code)?;
    open(pool, code, true)?;
    code.local(0x3a, slot, 1, 0)?;
    state.push(Type::Object(pool.class(CONNECTION)?));
    let connected = code.position();
    code.local(0x19, slot, 0, 1)?;
    if let Some(level) = constant {
        code.op(&[0x10, level], 0, 1)?;
    } else if isolation.is_some() {
        code.local(0x15, slot - 1, 0, 1)?;
    } else {
        code.op(&[0x03], 0, 1)?;
    }
    code.indexed(
        0xb8,
        pool.member(10, CONTROL, "begin", "(Ljava/sql/Connection;I)I")?,
        2,
        1,
    )?;
    code.local(0x36, slot + 1, 1, 0)?;
    state.push(Type::Integer);
    let active = code.position();
    h.transactions.push(slot);
    let outer = std::mem::replace(&mut h.protected, true);
    let continues = render(pool, code, h, body, &state, max, sink)?;
    h.protected = outer;
    h.transactions.pop();
    if continues {
        commit(pool, code, slot)?
    }
    let committed = code.position();
    let done = if continues {
        restore(pool, code, slot, false)?;
        Some(jump(code)?)
    } else {
        None
    };
    if active < committed {
        catching::handler(pool, code, &state, active, committed)?;
        code.local(0x3a, slot + 2, 1, 0)?;
        restore(pool, code, slot, true)?;
        code.local(0x19, slot + 2, 0, 1)?;
        code.op(&[0xbf], 1, 0)?;
    }
    // Never enable auto-commit after an unsuccessful rollback.
    catching::handler(
        pool,
        code,
        &state[..slot as usize + 1],
        connected,
        code.position(),
    )?;
    code.local(0x3a, slot + 2, 1, 0)?;
    close(pool, code, slot, CONNECTION)?;
    code.local(0x19, slot + 2, 0, 1)?;
    code.op(&[0xbf], 1, 0)?;
    if let Some(done) = done {
        code.patch_jump(done, done + 1, code.position())?;
        frame(code, &state);
        close(pool, code, slot, CONNECTION)?;
    }
    Ok(continues)
}
