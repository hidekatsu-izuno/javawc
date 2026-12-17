//! Constant locale tags are split during translation. Dynamic tags accept
//! a Locale instance or the JSTL language-country and language_country forms.
use super::super::{
    Code, Helpers, Pool, RES, Scope, Value, VerificationType as Type, functions::skip, interface,
    literal, scopes,
};
use anyhow::Result;

const LOCALE: &str = "java/util/Locale";
const STRING: &str = "java/lang/String";
const CTOR: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";

pub(in super::super) fn response_locale(
    pool: &mut Pool,
    code: &mut Code,
    session: bool,
    slot: u16,
) -> Result<()> {
    code.op(&[0x2c], 0, 1)?;
    code.local(0x19, slot, 0, 1)?;
    interface(
        code,
        pool.member(11, RES, "setLocale", "(Ljava/util/Locale;)V")?,
        2,
        0,
    )?;
    if session {
        let owner = scopes::receiver(pool, code, Scope::Session)?;
        literal(pool, code, "jakarta.servlet.jsp.jstl.fmt.request.charset")?;
        code.op(&[0x2c], 0, 1)?;
        interface(
            code,
            pool.member(11, RES, "getCharacterEncoding", "()Ljava/lang/String;")?,
            1,
            1,
        )?;
        interface(
            code,
            pool.member(
                11,
                owner,
                "setAttribute",
                "(Ljava/lang/String;Ljava/lang/Object;)V",
            )?,
            3,
            0,
        )?;
    }
    Ok(())
}

pub(in super::super) fn set_locale(
    pool: &mut Pool,
    code: &mut Code,
    helpers: &mut Helpers<'_>,
    value: &Value,
    variant: Option<&Value>,
) -> Result<()> {
    if let Value::Literal(text) = value {
        let (language, country) = text
            .split_once('-')
            .or_else(|| text.split_once('_'))
            .unwrap_or((text, ""));
        if !language.trim().is_empty() && !text.ends_with(['-', '_']) {
            code.indexed(0xbb, pool.class(LOCALE)?, 0, 1)?;
            code.op(&[0x59], 1, 2)?;
            literal(pool, code, language)?;
            literal(pool, code, country)?;
            if let Some(value) = variant {
                value.emit(pool, code, helpers)?;
            } else {
                literal(pool, code, "")?;
            }
            return code.indexed(0xb7, pool.member(10, LOCALE, "<init>", CTOR)?, 4, 0);
        }
    }
    value.emit_raw(pool, code, helpers)?;
    if let Some(value) = variant {
        value.emit(pool, code, helpers)?;
    } else {
        literal(pool, code, "")?;
    }
    helpers.call(pool, code, "fmtLocale", super::LOCALE_DESC, 2)
}

pub(in super::super) fn resolve_locale(
    pool: &mut Pool,
    code: &mut Code,
    locals: &mut Vec<Type>,
) -> Result<()> {
    let locale = pool.class(LOCALE)?;
    let string = pool.class(STRING)?;
    let default = pool.member(10, LOCALE, "getDefault", "()Ljava/util/Locale;")?;
    let fallback = || -> Result<Code> {
        let mut block = Code::default();
        block.indexed(0xb8, default, 0, 1)?;
        block.op(&[0xb0], 1, 0)?;
        Ok(block)
    };
    code.op(&[0x2a], 0, 1)?;
    skip(code, 0xc7, locals, fallback()?)?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc1, string, 1, 1)?;
    let mut supplied = Code::default();
    supplied.op(&[0x2a], 0, 1)?;
    supplied.indexed(0xc0, locale, 1, 1)?;
    supplied.op(&[0xb0], 1, 0)?;
    skip(code, 0x9a, locals, supplied)?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc0, string, 1, 1)?;
    code.op(&[0x4b], 1, 0)?;
    locals[0] = Type::Object(string);
    code.op(&[0x2a], 0, 1)?;
    code.indexed(
        0xb6,
        pool.member(10, STRING, "trim", "()Ljava/lang/String;")?,
        1,
        1,
    )?;
    code.indexed(0xb6, pool.member(10, STRING, "isEmpty", "()Z")?, 1, 1)?;
    skip(code, 0x99, locals, fallback()?)?;
    let find = pool.member(10, STRING, "indexOf", "(I)I")?;
    code.op(&[0x2a, 0x10, b'-'], 0, 2)?;
    code.indexed(0xb6, find, 2, 1)?;
    code.op(&[0x3d], 1, 0)?;
    locals.push(Type::Integer);
    let mut underscore = Code::default();
    underscore.op(&[0x2a, 0x10, b'_'], 0, 2)?;
    underscore.indexed(0xb6, find, 2, 1)?;
    underscore.op(&[0x3d], 1, 0)?;
    code.op(&[0x1c], 0, 1)?;
    skip(code, 0x9c, locals, underscore)?;
    literal(pool, code, "")?;
    code.op(&[0x4e], 1, 0)?;
    locals.push(Type::Object(string));
    let mut split = Code::default();
    split.op(&[0x2a, 0x1c, 0x04], 0, 3)?;
    split.op(&[0x60], 2, 1)?;
    split.indexed(
        0xb6,
        pool.member(10, STRING, "substring", "(I)Ljava/lang/String;")?,
        2,
        1,
    )?;
    split.op(&[0x4e], 1, 0)?;
    split.op(&[0x2a, 0x03, 0x1c], 0, 3)?;
    split.indexed(
        0xb6,
        pool.member(10, STRING, "substring", "(II)Ljava/lang/String;")?,
        3,
        1,
    )?;
    split.op(&[0x4b], 1, 0)?;
    for op in [0x2a, 0x2d] {
        split.op(&[op], 0, 1)?;
        split.indexed(0xb6, pool.member(10, STRING, "isEmpty", "()Z")?, 1, 1)?;
        let mut bad = Code::default();
        let exception = "java/lang/IllegalArgumentException";
        bad.indexed(0xbb, pool.class(exception)?, 0, 1)?;
        bad.op(&[0x59], 1, 2)?;
        bad.indexed(0xb7, pool.member(10, exception, "<init>", "()V")?, 1, 0)?;
        bad.op(&[0xbf], 1, 0)?;
        skip(&mut split, 0x99, locals, bad)?;
    }
    split.op(&[0x00], 0, 0)?;
    code.op(&[0x1c], 0, 1)?;
    skip(code, 0x9b, locals, split)?;
    code.indexed(0xbb, locale, 0, 1)?;
    code.op(&[0x59, 0x2a, 0x2d, 0x2b], 1, 5)?;
    code.indexed(0xb7, pool.member(10, LOCALE, "<init>", CTOR)?, 4, 0)?;
    code.op(&[0xb0], 1, 0)
}
