//! JSP actions append parameters to the target query in source order. Unlike
//! JSTL c:param the encoding belongs to the request, not the response.
use super::{Code, Helpers, Pool, REQ, Value, VerificationType, functions, interface, literal};
use anyhow::Result;

const STRING: &str = "java/lang/String";
const BUILDER: &str = "java/lang/StringBuilder";
const UNARY: &str = "(Ljava/lang/String;)Ljava/lang/String;";

pub(super) fn start(pool: &mut Pool, code: &mut Code, locals: &[VerificationType]) -> Result<()> {
    code.op(&[0x2a], 0, 1)?;
    code.op(&[0x10, b'?'], 0, 1)?;
    code.indexed(0xb6, pool.member(10, STRING, "indexOf", "(I)I")?, 2, 1)?;
    let concat = pool.member(10, STRING, "concat", UNARY)?;
    let mut finish = |code: &mut Code, separator: &str| -> Result<()> {
        code.op(&[0x2a], 0, 1)?;
        literal(pool, code, separator)?;
        code.indexed(0xb6, concat, 2, 1)?;
        code.op(&[0xb0], 1, 0)
    };
    let mut existing = Code::default();
    finish(&mut existing, "&")?;
    functions::skip(code, 0x9e, locals, existing)?;
    finish(code, "?")
}

fn encode(pool: &mut Pool, code: &mut Code) -> Result<()> {
    code.op(&[0x2b], 0, 1)?;
    interface(
        code,
        pool.member(11, REQ, "getCharacterEncoding", "()Ljava/lang/String;")?,
        1,
        1,
    )?;
    literal(pool, code, "ISO-8859-1")?;
    code.indexed(
        0xb8,
        pool.member(
            10,
            "java/util/Objects",
            "toString",
            "(Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/String;",
        )?,
        2,
        1,
    )?;
    code.indexed(
        0xb8,
        pool.member(
            10,
            "java/net/URLEncoder",
            "encode",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        )?,
        2,
        1,
    )
}

fn safe(text: &str) -> bool {
    text.bytes()
        .all(|c| c.is_ascii_alphanumeric() || b".-*_".contains(&c))
}

pub(super) fn target(
    pool: &mut Pool,
    code: &mut Code,
    helpers: &mut Helpers<'_>,
    page: &Value,
    params: &[(String, Value)],
) -> Result<()> {
    if params.is_empty() {
        return page.emit(pool, code, helpers);
    }
    // Fold adjacent constant fragments. Only values requiring the runtime
    // request charset or EL evaluation need an encoder call.
    let mut pending = String::new();
    let mut started = false;
    let append = pool.member(
        10,
        BUILDER,
        "append",
        "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
    )?;
    if let Value::Literal(path) = page {
        pending.push_str(path);
        pending.push(if path.find('?').is_some_and(|i| i > 0) {
            '&'
        } else {
            '?'
        });
    } else {
        code.indexed(0xbb, pool.class(BUILDER)?, 0, 1)?;
        code.op(&[0x59], 1, 2)?;
        page.emit(pool, code, helpers)?;
        helpers.call(pool, code, "dispatchStart", UNARY, 1)?;
        code.indexed(
            0xb7,
            pool.member(10, BUILDER, "<init>", "(Ljava/lang/String;)V")?,
            2,
            0,
        )?;
        started = true;
    }
    for (i, (name, value)) in params.iter().enumerate() {
        if i != 0 {
            pending.push('&');
        }
        for key in [true, false] {
            if !key {
                pending.push('=');
            }
            let text = if key {
                Some(name)
            } else if let Value::Literal(s) = value {
                Some(s)
            } else {
                None
            };
            if let Some(s) = text
                && safe(s)
            {
                pending.push_str(s);
                continue;
            }
            if !started {
                code.indexed(0xbb, pool.class(BUILDER)?, 0, 1)?;
                code.op(&[0x59], 1, 2)?;
                code.indexed(0xb7, pool.member(10, BUILDER, "<init>", "()V")?, 1, 0)?;
                started = true;
            }
            if !pending.is_empty() {
                literal(pool, code, &pending)?;
                code.indexed(0xb6, append, 2, 1)?;
                pending.clear();
            }
            if key {
                literal(pool, code, name)?;
            } else {
                value.emit(pool, code, helpers)?;
            }
            encode(pool, code)?;
            code.indexed(0xb6, append, 2, 1)?;
        }
    }
    if !started {
        return literal(pool, code, &pending);
    }
    if !pending.is_empty() {
        literal(pool, code, &pending)?;
        code.indexed(0xb6, append, 2, 1)?;
    }
    code.indexed(
        0xb6,
        pool.member(10, BUILDER, "toString", "()Ljava/lang/String;")?,
        1,
        1,
    )
}
