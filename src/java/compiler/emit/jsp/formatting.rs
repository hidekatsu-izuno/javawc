//! JSTL formatting actions lowered directly to Servlet calls.
use super::{Code, Helpers, Pool, REQ, Value, VerificationType, functions, interface, literal};
use anyhow::Result;

fn set_encoding(
    pool: &mut Pool,
    code: &mut Code,
    locals: &[VerificationType],
    setter: u16,
) -> Result<()> {
    let start = code.position();
    interface(code, setter, 2, 0)?;
    let done = super::jump(code)?;
    super::catching::wrap(
        pool,
        code,
        locals,
        start..done,
        "java/io/UnsupportedEncodingException",
        "jakarta/servlet/jsp/JspTagException",
    )?;
    code.patch_jump(done, done + 1, code.position())?;
    super::frame(code, locals);
    code.op(&[0x00], 0, 0)
}

pub(super) fn request_encoding(
    pool: &mut Pool,
    code: &mut Code,
    helpers: &mut Helpers<'_>,
    locals: &[VerificationType],
    value: Option<&Value>,
) -> Result<()> {
    let setter = pool.member(11, REQ, "setCharacterEncoding", "(Ljava/lang/String;)V")?;
    if let Some(value) = value {
        code.op(&[0x2b], 0, 1)?;
        value.emit(pool, code, helpers)?;
        return set_encoding(pool, code, locals, setter);
    }

    // With no explicit value an existing request encoding wins. Only
    // consult the session if the request actually needs a default.
    code.op(&[0x2b], 0, 1)?;
    interface(
        code,
        pool.member(11, REQ, "getCharacterEncoding", "()Ljava/lang/String;")?,
        1,
        1,
    )?;
    let mut fallback = Code::default();
    if helpers.session {
        fallback.op(&[0x2b], 0, 1)?;
        helpers.session_value(
            pool,
            &mut fallback,
            &Value::Literal("jakarta.servlet.jsp.jstl.fmt.request.charset".into()),
        )?;
        fallback.indexed(0xc0, pool.class("java/lang/String")?, 1, 1)?;
        literal(pool, &mut fallback, "ISO-8859-1")?;
        fallback.indexed(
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
        set_encoding(pool, &mut fallback, locals, setter)?;
    } else {
        // PageContext.getAttribute(key, SESSION_SCOPE) on a sessionless page.
        let class = "java/lang/IllegalStateException";
        fallback.indexed(0xbb, pool.class(class)?, 0, 1)?;
        fallback.op(&[0x59], 1, 2)?;
        fallback.indexed(0xb7, pool.member(10, class, "<init>", "()V")?, 1, 0)?;
        fallback.op(&[0xbf], 1, 0)?;
    }
    functions::skip(code, 0xc7, locals, fallback)?;
    code.op(&[0x00], 0, 0)
}

pub(super) const ZONE: &str = "java/util/TimeZone";

fn from_id(pool: &mut Pool, code: &mut Code) -> Result<()> {
    code.indexed(
        0xb8,
        pool.member(
            10,
            ZONE,
            "getTimeZone",
            "(Ljava/lang/String;)Ljava/util/TimeZone;",
        )?,
        1,
        1,
    )
}

pub(super) fn time_zone(
    pool: &mut Pool,
    code: &mut Code,
    helpers: &mut Helpers<'_>,
    value: &Value,
) -> Result<()> {
    match value {
        Value::Literal(id) => literal(pool, code, id)?,
        Value::Null => literal(pool, code, "GMT")?,
        _ => {
            value.emit_raw(pool, code, helpers)?;
            return helpers.call(
                pool,
                code,
                "fmtTimeZone",
                "(Ljava/lang/Object;)Ljava/util/TimeZone;",
                1,
            );
        }
    }
    from_id(pool, code)
}

pub(super) fn resolve_zone(
    pool: &mut Pool,
    code: &mut Code,
    locals: &[VerificationType],
) -> Result<()> {
    // Empty and unknown IDs already resolve to GMT in TimeZone.getTimeZone.
    code.op(&[0x2a], 0, 1)?;
    let mut missing = Code::default();
    literal(pool, &mut missing, "GMT")?;
    from_id(pool, &mut missing)?;
    missing.op(&[0xb0], 1, 0)?;
    functions::skip(code, 0xc7, locals, missing)?;

    code.op(&[0x2a], 0, 1)?;
    let string = pool.class("java/lang/String")?;
    code.indexed(0xc1, string, 1, 1)?;
    let mut text = Code::default();
    text.op(&[0x2a], 0, 1)?;
    text.indexed(0xc0, string, 1, 1)?;
    from_id(pool, &mut text)?;
    text.op(&[0xb0], 1, 0)?;
    functions::skip(code, 0x99, locals, text)?;

    // Reuse the supplied TimeZone object, including caller modifications.
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc0, pool.class(ZONE)?, 1, 1)?;
    code.op(&[0xb0], 1, 0)
}

mod number;
mod spec;
pub(crate) use number::NumberOptions;
pub(super) use number::numeric;
pub(super) use spec::config;
pub(crate) use spec::{FormatKind, FormatSpec};

mod locale;
pub(super) use locale::{resolve_locale, response_locale, set_locale};
pub(super) const LOCALE_DESC: &str = "(Ljava/lang/Object;Ljava/lang/String;)Ljava/util/Locale;";

// Dynamic type/style names need one dispatch helper per page. Static
// attributes select the factory and style constants at translation time.
pub(super) const STYLE_DESC: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)I";

fn message(pool: &mut Pool, code: &mut Code) -> Result<()> {
    code.indexed(
        0xb8,
        pool.member(
            10,
            "javawc/internal/JstlFormat",
            "formatMessage",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        )?,
        3,
        1,
    )
}

pub(super) fn factory(
    owner: &str,
    name: &str,
    pool: &mut Pool,
    code: &mut Code,
    locals: &mut [VerificationType],
) -> Result<()> {
    let labels: &[&str] = match name {
        "fmtStyle" => &["full", "long", "medium", "short", "default"],
        "fmtNumberFactory" => &["number", "currency", "percent"],
        _ => &["date", "time", "both"],
    };
    if name != "fmtStyle" {
        let locale = locals.len() - 2;
        locals[locale] = VerificationType::Object(pool.class("java/util/Locale")?);
    }
    let equals = pool.member(
        10,
        "java/lang/String",
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
    )?;
    for (index, &label) in labels.iter().enumerate() {
        literal(pool, code, label)?;
        code.op(&[0x2a], 0, 1)?;
        code.indexed(0xb6, equals, 2, 1)?;
        let mut matched = Code::default();
        match name {
            "fmtStyle" => {
                let style = if label == "default" { 2 } else { index as u8 };
                matched.op(&[0x03 + style], 0, 1)?;
                matched.op(&[0xac], 1, 0)?;
            }
            "fmtNumberFactory" => {
                let method = [
                    "getNumberInstance",
                    "getCurrencyInstance",
                    "getPercentInstance",
                ][index];
                matched.op(&[0x2b], 0, 1)?;
                matched.indexed(
                    0xb8,
                    pool.member(
                        10,
                        "java/text/NumberFormat",
                        method,
                        "(Ljava/util/Locale;)Ljava/text/NumberFormat;",
                    )?,
                    1,
                    1,
                )?;
                matched.op(&[0xb0], 1, 0)?;
            }
            _ => {
                let style = pool.member(10, owner, "fmtStyle", STYLE_DESC)?;
                if label != "time" {
                    matched.op(&[0x2b], 0, 1)?;
                    matched.local(0x19, 4, 0, 1)?;
                    literal(pool, &mut matched, "dateStyle")?;
                    matched.indexed(0xb8, style, 3, 1)?;
                }
                if label != "date" {
                    matched.op(&[0x2c], 0, 1)?;
                    matched.local(0x19, 4, 0, 1)?;
                    literal(pool, &mut matched, "timeStyle")?;
                    matched.indexed(0xb8, style, 3, 1)?;
                }
                let method = ["getDateInstance", "getTimeInstance", "getDateTimeInstance"][index];
                let (desc, count) = if label == "both" {
                    ("(IILjava/util/Locale;)Ljava/text/DateFormat;", 3)
                } else {
                    ("(ILjava/util/Locale;)Ljava/text/DateFormat;", 2)
                };
                matched.op(&[0x2d], 0, 1)?;
                matched.indexed(
                    0xb8,
                    pool.member(10, "java/text/DateFormat", method, desc)?,
                    count,
                    1,
                )?;
                matched.op(&[0xb0], 1, 0)?;
            }
        }
        functions::skip(code, 0x99, locals, matched)?;
    }
    let error = "jakarta/servlet/jsp/JspException";
    code.indexed(0xbb, pool.class(error)?, 0, 1)?;
    code.op(&[0x59, 0x2a], 1, 3)?;
    if name == "fmtStyle" {
        code.op(&[0x2b, 0x2c], 0, 2)?;
    } else {
        code.local(0x19, u16::try_from(locals.len() - 1)?, 0, 1)?;
        literal(pool, code, "type")?;
    }
    message(pool, code)?;
    code.indexed(
        0xb7,
        pool.member(10, error, "<init>", "(Ljava/lang/String;)V")?,
        2,
        0,
    )?;
    code.op(&[0xbf], 1, 0)
}
