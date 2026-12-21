//! JSP actions append parameters to the target query in source order. Unlike
//! JSTL c:param the encoding belongs to the request, not the response.
use super::{
    ActionValue, Code, Helpers, Pool, REQ, Value, VerificationType, functions, interface, literal,
};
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

// A folded query can exceed CONSTANT_Utf8 even if every attribute fits.
// Modified UTF-8 takes at most twice the original UTF-8 byte count.
const CHUNK: usize = 30_000;

fn append_literal(pool: &mut Pool, code: &mut Code, append: u16, mut text: &str) -> Result<()> {
    while !text.is_empty() {
        let (piece, rest) = text.split_at(text.floor_char_boundary(CHUNK));
        literal(pool, code, piece)?;
        code.indexed(0xb6, append, 2, 1)?;
        text = rest;
    }
    Ok(())
}

fn builder(pool: &mut Pool, code: &mut Code) -> Result<()> {
    code.indexed(0xbb, pool.class(BUILDER)?, 0, 1)?;
    code.op(&[0x59], 1, 2)?;
    code.indexed(0xb7, pool.member(10, BUILDER, "<init>", "()V")?, 1, 0)
}

pub(super) fn target(
    pool: &mut Pool,
    code: &mut Code,
    helpers: &mut Helpers<'_>,
    page: &Value,
    params: &[(String, ActionValue)],
    locals: &[VerificationType],
    max_locals: &mut u16,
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
            } else if let ActionValue::Direct(Value::Literal(s)) = value {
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
                builder(pool, code)?;
                started = true;
            }
            if !pending.is_empty() {
                append_literal(pool, code, append, &pending)?;
                pending.clear();
            }
            if key {
                literal(pool, code, name)?;
            } else {
                match value {
                    ActionValue::Direct(value) => value.emit(pool, code, helpers)?,
                    ActionValue::Body(parts) => {
                        // Save the partially assembled URL before rendering.
                        // JSP 5.6 applies the same form encoding to both forms.
                        let slot = u16::try_from(locals.len())?;
                        code.local(0x3a, slot, 1, 0)?;
                        let mut saved = locals.to_vec();
                        saved.push(VerificationType::Object(pool.class(BUILDER)?));
                        super::capture::rendered(parts, pool, code, helpers, &saved, max_locals)?;
                        code.local(0x19, slot, 0, 1)?;
                        code.op(&[0x5f], 2, 2)?;
                    }
                }
            }
            encode(pool, code)?;
            code.indexed(0xb6, append, 2, 1)?;
        }
    }
    if !started {
        if pending.len() <= CHUNK
            || (pending.len() <= 65535 && pending.is_ascii() && !pending.contains('\0'))
        {
            return literal(pool, code, &pending);
        }
        builder(pool, code)?;
    }
    append_literal(pool, code, append, &pending)?;
    code.indexed(
        0xb6,
        pool.member(10, BUILDER, "toString", "()Ljava/lang/String;")?,
        1,
        1,
    )
}

// The request and fully evaluated path are on the stack. A captured tag body
// has its own destination, so even flush=true must leave the page untouched.
pub(super) fn invoke(
    pool: &mut Pool,
    code: &mut Code,
    forward: bool,
    flush: bool,
    sink: super::Sink,
    locals: &[VerificationType],
    max_locals: &mut u16,
) -> Result<()> {
    use super::Sink;
    const INCLUDE: &str = "javawc/internal/PageIncludeResponse";
    const PRINT: &str = "java/io/PrintWriter";
    const CAPTURE: &str = "java/io/StringWriter";
    let captured = !matches!(sink, Sink::Response);
    let slot = u16::try_from(locals.len())?;
    if !forward && flush && !captured {
        code.op(&[0x2d], 0, 1)?;
        code.indexed(
            0xb6,
            pool.member(10, "jakarta/servlet/jsp/JspWriter", "flush", "()V")?,
            1,
            0,
        )?;
    }
    interface(
        code,
        pool.member(
            11,
            REQ,
            "getRequestDispatcher",
            "(Ljava/lang/String;)Ljakarta/servlet/RequestDispatcher;",
        )?,
        2,
        1,
    )?;
    if forward {
        // Discard the uncommitted page buffer.
        code.op(&[0x2b, 0x2c], 0, 2)?;
    } else {
        code.op(&[0x2b], 0, 1)?;
        code.indexed(0xbb, pool.class(INCLUDE)?, 0, 1)?;
        code.op(&[0x59, 0x2c], 1, 3)?;
        code.indexed(0xbb, pool.class(PRINT)?, 0, 1)?;
        code.op(&[0x59], 1, 2)?;
        if captured {
            *max_locals = (*max_locals).max(u16::try_from(locals.len() + 1)?);
            code.indexed(0xbb, pool.class(CAPTURE)?, 0, 1)?;
            code.op(&[0x59], 1, 2)?;
            code.indexed(0xb7, pool.member(10, CAPTURE, "<init>", "()V")?, 1, 0)?;
            code.op(&[0x59], 1, 2)?;
            code.local(0x3a, slot, 1, 0)?;
        } else {
            code.op(&[0x2d], 0, 1)?;
        }
        code.indexed(
            0xb7,
            pool.member(10, PRINT, "<init>", "(Ljava/io/Writer;)V")?,
            2,
            0,
        )?;
        code.indexed(
            0xb7,
            pool.member(
                10,
                INCLUDE,
                "<init>",
                "(Ljakarta/servlet/http/HttpServletResponse;Ljava/io/PrintWriter;)V",
            )?,
            3,
            0,
        )?;
    }
    let method = if forward { "forward" } else { "include" };
    interface(
        code,
        pool.member(
            11,
            "jakarta/servlet/RequestDispatcher",
            method,
            "(Ljakarta/servlet/ServletRequest;Ljakarta/servlet/ServletResponse;)V",
        )?,
        3,
        0,
    )?;
    if !forward && matches!(sink, Sink::Buffer(_)) {
        sink.load(code)?;
        code.local(0x19, slot, 0, 1)?;
        code.indexed(
            0xb6,
            pool.member(10, CAPTURE, "toString", "()Ljava/lang/String;")?,
            1,
            1,
        )?;
        sink.write(pool, code)?;
    }
    Ok(())
}
