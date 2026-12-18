//! Resolve the enclosing formatting context at the point the action runs.
//! Date and number actions share scope, locale, body and result handling.
use super::super::{
    Code, Helpers, Part, Pool, Scope, Sink, Value, VerificationType as Type, capture, frame,
    functions::skip, jump, literal,
};
use anyhow::Result;

const FORMAT: &str = "java/text/DateFormat";
const DATE: &str = "java/util/Date";
const TEXT: &str = "()Ljava/lang/String;";

pub(crate) struct FormatSpec {
    pub parse: bool,
    pub parse_locale: Option<Value>,
    pub value: Option<Value>,
    pub options: FormatKind,
    pub pattern: Option<Value>,

    pub var: Option<(String, Scope)>,
}

pub(crate) enum FormatKind {
    Date {
        ty: Option<Value>,
        date: Option<Value>,
        time: Option<Value>,
        zone: Option<Value>,
    },
    Number(Box<super::NumberOptions>),
}

// Only consult wider scopes if the preceding scope did not supply a value.
pub(in super::super) fn config(
    pool: &mut Pool,
    code: &mut Code,
    helpers: &mut Helpers<'_>,
    state: &[Type],
    slot: u16,
    key: &str,
) -> Result<()> {
    let key = if key.starts_with("sql.") {
        format!("jakarta.servlet.jsp.jstl.{key}")
    } else {
        format!("jakarta.servlet.jsp.jstl.fmt.{key}")
    };
    for (suffix, attr) in [
        ("page", Value::PageAttribute as fn(Box<Value>) -> Value),
        ("request", Value::Attribute),
        ("session", Value::SessionAttribute),
        ("application", Value::ApplicationAttribute),
        ("", Value::InitParameter),
    ] {
        if suffix == "session" && !helpers.session {
            continue;
        }
        let name = if suffix.is_empty() {
            key.clone()
        } else {
            format!("{key}.{suffix}")
        };
        code.local(0x19, slot, 0, 1)?;
        let mut read = Code::default();
        attr(Box::new(Value::Literal(name))).emit_raw(pool, &mut read, helpers)?;
        read.local(0x3a, slot, 1, 0)?;
        skip(code, 0xc7, state, read)?;
    }
    Ok(())
}

pub(in super::super) fn preferred_locale(
    pool: &mut Pool,
    code: &mut Code,
    helpers: &mut Helpers<'_>,
    state: &[Type],
    locale: u16,
    numeric: bool,
) -> Result<()> {
    if let Some((context, _)) = helpers.bundle {
        code.local(0x19, locale, 0, 1)?;
        let mut enclosing = Code::default();
        enclosing.local(0x19, context, 0, 1)?;
        enclosing.indexed(
            0xb6,
            pool.member(
                10,
                super::super::messages::CONTEXT_CLASS,
                "getLocale",
                "()Ljava/util/Locale;",
            )?,
            1,
            1,
        )?;
        enclosing.local(0x3a, locale, 1, 0)?;
        skip(code, 0xc7, state, enclosing)?;
    }
    // Explicit parseLocale and an enclosing bundle supply the actual
    // locale. Only preferences and fallbackLocale need inventory matching.
    code.local(0x19, locale, 0, 1)?;
    let mut preferences = Code::default();
    let choose = pool.member(
        10,
        "javawc/internal/JstlFormat",
        if numeric {
            "numberLocale"
        } else {
            "dateLocale"
        },
        "(Ljava/util/Locale;Ljakarta/servlet/http/HttpServletRequest;)Ljava/util/Locale;",
    )?;
    for (key, request) in [("locale", true), ("fallbackLocale", false)] {
        let mut candidate = Code::default();
        config(pool, &mut candidate, helpers, state, locale, key)?;
        candidate.local(0x19, locale, 0, 1)?;
        let mut convert = Code::default();
        convert.local(0x19, locale, 0, 1)?;
        literal(pool, &mut convert, "")?;
        helpers.call(pool, &mut convert, "fmtLocale", super::LOCALE_DESC, 2)?;
        convert.local(0x3a, locale, 1, 0)?;
        skip(&mut candidate, 0xc6, state, convert)?;
        candidate.local(0x19, locale, 0, 1)?;
        candidate.indexed(0xc0, pool.class("java/util/Locale")?, 1, 1)?;
        candidate.op(&[if request { 0x2b } else { 0x01 }], 0, 1)?;
        candidate.indexed(0xb8, choose, 2, 1)?;
        candidate.local(0x3a, locale, 1, 0)?;
        if request {
            preferences.append(candidate)?;
        } else {
            preferences.local(0x19, locale, 0, 1)?;
            skip(&mut preferences, 0xc7, state, candidate)?;
            preferences.op(&[0x00], 0, 0)?;
        }
    }
    skip(code, 0xc7, state, preferences)?;
    Ok(())
}
impl FormatSpec {
    fn formatter(
        &self,
        pool: &mut Pool,
        code: &mut Code,
        helpers: &mut Helpers<'_>,
        locale: u16,
    ) -> Result<()> {
        let FormatKind::Date { ty, date, time, .. } = &self.options else {
            unreachable!()
        };
        let tag = if self.parse {
            "parseDate"
        } else {
            "formatDate"
        };
        if let Some(ty) = ty {
            ty.emit(pool, code, helpers)?;
            date.as_ref()
                .expect("dynamic date style")
                .emit(pool, code, helpers)?;
            time.as_ref()
                .expect("dynamic time style")
                .emit(pool, code, helpers)?;
            code.local(0x19, locale, 0, 1)?;
            literal(pool, code, tag)?;
            helpers.call(pool, code, "fmtDateFactory", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/util/Locale;Ljava/lang/String;)Ljava/text/DateFormat;", 5)?;
        } else {
            let mut count = 1;
            for (attr, style) in [("dateStyle", date), ("timeStyle", time)] {
                let Some(style) = style else { continue };
                if let Value::Integer(index @ 0..=3) = style {
                    code.op(&[0x03 + *index as u8], 0, 1)?;
                } else {
                    style.emit(pool, code, helpers)?;
                    literal(pool, code, tag)?;
                    literal(pool, code, attr)?;
                    helpers.call(pool, code, "fmtStyle", super::STYLE_DESC, 3)?;
                }
                count += 1;
            }
            let name = match (date, time) {
                (Some(_), Some(_)) => "getDateTimeInstance",
                (None, _) => "getTimeInstance",
                _ => "getDateInstance",
            };
            code.local(0x19, locale, 0, 1)?;
            let desc = if count == 3 {
                "(IILjava/util/Locale;)Ljava/text/DateFormat;"
            } else {
                "(ILjava/util/Locale;)Ljava/text/DateFormat;"
            };
            code.indexed(0xb8, pool.member(10, FORMAT, name, desc)?, count, 1)?;
        }
        if self.parse {
            code.op(&[0x59, 0x03], 1, 3)?;
            code.indexed(0xb6, pool.member(10, FORMAT, "setLenient", "(Z)V")?, 2, 0)?;
        }
        if let Some(pattern) = &self.pattern {
            let simple = "java/text/SimpleDateFormat";
            code.indexed(0xc0, pool.class(simple)?, 1, 1)?;
            code.op(&[0x59], 1, 2)?;
            pattern.emit(pool, code, helpers)?;
            code.indexed(
                0xb6,
                pool.member(10, simple, "applyPattern", "(Ljava/lang/String;)V")?,
                2,
                0,
            )?;
        }
        Ok(())
    }

    pub(in super::super) fn emit(
        &self,
        body: &[Part],
        pool: &mut Pool,
        code: &mut Code,
        helpers: &mut Helpers<'_>,
        locals: &[Type],
        max_locals: &mut u16,
        sink: Sink,
    ) -> Result<()> {
        let result_slot = u16::try_from(locals.len())?;
        let numeric = matches!(self.options, FormatKind::Number(_));
        *max_locals = (*max_locals).max(u16::try_from(locals.len() + 4)?);
        let locale = result_slot + 1;
        let zone = result_slot + 2;
        let fmt = result_slot + 3;
        let mut state = locals.to_vec();
        let object = Type::Object(pool.class("java/lang/Object")?);
        let input = if self.parse {
            "java/lang/String"
        } else if numeric {
            "java/lang/Object"
        } else {
            DATE
        };
        if self.parse || numeric {
            if let Some(value) = &self.value {
                if self.parse {
                    value.emit(pool, code, helpers)?;
                } else {
                    value.emit_raw(pool, code, helpers)?;
                }
                if !body.is_empty() {
                    // The tag evaluates its body even when value takes precedence.
                    code.local(0x3a, result_slot, 1, 0)?;
                    let mut saved = state.clone();
                    saved.push(Type::Object(pool.class(input)?));
                    super::super::render(
                        pool,
                        code,
                        helpers,
                        body,
                        &saved,
                        max_locals,
                        Sink::Discard,
                    )?;
                    code.local(0x19, result_slot, 0, 1)?;
                }
            } else {
                capture::trimmed(body, pool, code, helpers, &state, max_locals)?;
            }
        } else {
            self.value
                .as_ref()
                .expect("validated formatDate value")
                .emit_raw(pool, code, helpers)?;
            code.indexed(0xc0, pool.class(DATE)?, 1, 1)?;
        }
        if numeric && !self.parse {
            helpers.call(
                pool,
                code,
                "fmtNumber",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                1,
            )?;
        }
        code.local(0x3a, result_slot, 1, 0)?;
        state.push(Type::Object(pool.class(input)?));
        code.local(0x19, result_slot, 0, 1)?;
        if self.parse {
            code.indexed(0xb6, pool.member(10, input, "isEmpty", "()Z")?, 1, 1)?;
            code.op(&[0x99, 0, 8], 1, 0)?;
        } else {
            code.op(&[0xc7, 0, 8], 1, 0)?;
        }
        let missing = jump(code)?;
        frame(code, &state);
        if let Some(explicit) = &self.parse_locale {
            explicit.emit_raw(pool, code, helpers)?;
        } else {
            code.op(&[0x01], 0, 1)?;
        }
        code.local(0x3a, locale, 1, 0)?;
        state.push(object);
        if self.parse_locale.is_some() {
            clear_empty(pool, code, &state, locale)?;
        }
        preferred_locale(pool, code, helpers, &state, locale, numeric)?;
        code.local(0x19, locale, 0, 1)?;
        code.op(&[0xc7, 0, 8], 1, 0)?;
        let plain = jump(code)?;
        frame(code, &state);
        code.local(0x19, locale, 0, 1)?;
        literal(pool, code, "")?;
        helpers.call(pool, code, "fmtLocale", super::LOCALE_DESC, 2)?;
        code.local(0x3a, locale, 1, 0)?;
        if !self.parse {
            super::response_locale(pool, code, helpers.session, locale)?;
        }
        let output = if !self.parse {
            "java/lang/String"
        } else if numeric {
            "java/lang/Number"
        } else {
            DATE
        };
        let formatting_start = code.position();
        match &self.options {
            FormatKind::Number(options) => options.emit(
                pool,
                code,
                helpers,
                self.parse,
                self.pattern.as_ref(),
                locale,
                result_slot,
            )?,
            FormatKind::Date {
                zone: zone_value, ..
            } => {
                self.formatter(pool, code, helpers, locale)?;
                code.local(0x3a, fmt, 1, 0)?;
                if let Some(value) = zone_value {
                    value.emit_raw(pool, code, helpers)?;
                } else {
                    code.op(&[0x01], 0, 1)?;
                }
                code.local(0x3a, zone, 1, 0)?;
                state.extend([object, Type::Object(pool.class(FORMAT)?)]);
                if zone_value.is_some() {
                    clear_empty(pool, code, &state, zone)?;
                }
                if let Some(enclosing) = helpers.zone {
                    code.local(0x19, zone, 0, 1)?;
                    let mut inherit = Code::default();
                    inherit.local(0x19, enclosing, 0, 1)?;
                    inherit.local(0x3a, zone, 1, 0)?;
                    skip(code, 0xc7, &state, inherit)?;
                } else {
                    config(pool, code, helpers, &state, zone, "timeZone")?;
                }
                code.local(0x19, zone, 0, 1)?;
                let mut apply = Code::default();
                apply.local(0x19, fmt, 0, 1)?;
                super::time_zone(pool, &mut apply, helpers, &Value::Saved(zone))?;
                apply.indexed(
                    0xb6,
                    pool.member(10, FORMAT, "setTimeZone", "(Ljava/util/TimeZone;)V")?,
                    2,
                    0,
                )?;
                skip(code, 0xc6, &state, apply)?;
                code.local(0x19, fmt, 0, 1)?;
                code.local(0x19, result_slot, 0, 1)?;
                let (method, desc) = if self.parse {
                    ("parse", "(Ljava/lang/String;)Ljava/util/Date;")
                } else {
                    ("format", "(Ljava/util/Date;)Ljava/lang/String;")
                };
                code.indexed(0xb6, pool.member(10, FORMAT, method, desc)?, 2, 1)?;
            }
        }
        code.local(0x3a, result_slot, 1, 0)?;
        let formatted = jump(code)?;
        if self.parse {
            super::super::catching::typed(
                pool,
                code,
                &state[..locals.len() + 2],
                formatting_start,
                formatted,
                "java/text/ParseException",
            )?;
            // The input slot still holds the evaluated string on failure.
            // Preserve the original cause without evaluating the EL again.
            code.local(0x3a, locale, 1, 0)?;
            let error = "jakarta/servlet/jsp/JspException";
            code.indexed(0xbb, pool.class(error)?, 0, 1)?;
            code.op(&[0x59], 1, 2)?;
            code.local(0x19, result_slot, 0, 1)?;
            parse_message(pool, code, numeric)?;
            code.local(0x19, locale, 0, 1)?;
            code.indexed(
                0xb7,
                pool.member(
                    10,
                    error,
                    "<init>",
                    "(Ljava/lang/String;Ljava/lang/Throwable;)V",
                )?,
                3,
                0,
            )?;
            code.op(&[0xbf], 1, 0)?;
        }
        code.patch_jump(plain, plain + 1, code.position())?;
        frame(code, &state[..locals.len() + 2]);
        if self.parse {
            // Parsing requires a locale. Formatting can fall back to Date.toString.
            let error = "jakarta/servlet/jsp/JspException";
            code.indexed(0xbb, pool.class(error)?, 0, 1)?;
            code.op(&[0x59], 1, 2)?;
            code.op(&[0x01], 0, 1)?;
            parse_message(pool, code, numeric)?;
            code.indexed(
                0xb7,
                pool.member(10, error, "<init>", "(Ljava/lang/String;)V")?,
                2,
                0,
            )?;
            code.op(&[0xbf], 1, 0)?;
        } else {
            code.local(0x19, result_slot, 0, 1)?;
            code.indexed(
                0xb6,
                pool.member(10, "java/lang/Object", "toString", TEXT)?,
                1,
                1,
            )?;
            code.local(0x3a, result_slot, 1, 0)?;
        }
        code.patch_jump(formatted, formatted + 1, code.position())?;
        state.truncate(locals.len());
        state.push(Type::Object(pool.class(output)?));
        frame(code, &state);
        if let Some((key, scope)) = &self.var {
            helpers.variable(
                pool,
                code,
                &state,
                key,
                Some(*scope),
                Some(&Value::Saved(result_slot)),
            )?;
        } else {
            sink.load(code)?;
            code.local(0x19, result_slot, 0, 1)?;
            if self.parse {
                code.indexed(
                    0xb6,
                    pool.member(10, "java/lang/Object", "toString", TEXT)?,
                    1,
                    1,
                )?;
            }
            sink.write(pool, code)?;
        }
        let done = jump(code)?;
        code.patch_jump(missing, missing + 1, code.position())?;
        frame(code, locals);
        if let Some((key, scope)) = &self.var {
            helpers.variable(pool, code, locals, key, Some(*scope), None)?;
        }
        code.op(&[0x00], 0, 0)?;
        code.patch_jump(done, done + 1, code.position())?;
        frame(code, locals);
        code.op(&[0x00], 0, 0)
    }
}

fn clear_empty(pool: &mut Pool, code: &mut Code, state: &[Type], slot: u16) -> Result<()> {
    literal(pool, code, "")?;
    code.local(0x19, slot, 0, 1)?;
    code.indexed(
        0xb6,
        pool.member(10, "java/lang/String", "equals", "(Ljava/lang/Object;)Z")?,
        2,
        1,
    )?;
    let mut clear = Code::default();
    clear.op(&[0x01], 0, 1)?;
    clear.local(0x3a, slot, 1, 0)?;
    skip(code, 0x99, state, clear)?;
    Ok(())
}

fn parse_message(pool: &mut Pool, code: &mut Code, numeric: bool) -> Result<()> {
    literal(
        pool,
        code,
        if numeric { "parseNumber" } else { "parseDate" },
    )?;
    code.op(&[0x01], 0, 1)?;
    super::message(pool, code)
}
