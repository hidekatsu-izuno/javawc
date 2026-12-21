//! JSTL localization. Bundle scopes and parameter collectors are lexical,
//! while the request locale and conditional parameters remain dynamic.
use super::super::classfile::ExceptionHandler;
use super::{VerificationType as Type, functions::skip, *};

pub(super) const CONTEXT_CLASS: &str = "jakarta/servlet/jsp/jstl/fmt/LocalizationContext";
const GET_LOCALE: &str = "()Ljava/util/Locale;";
const BUNDLE: &str = "java/util/ResourceBundle";
const LIST: &str = "java/util/ArrayList";
const STRING: &str = "java/lang/String";
const CONCAT: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const LOCALE: &str = "java/util/Locale";

fn empty_context(pool: &mut Pool, code: &mut Code) -> Result<()> {
    code.indexed(0xbb, pool.class(CONTEXT_CLASS)?, 0, 1)?;
    code.op(&[0x59], 1, 2)?;
    code.indexed(0xb7, pool.member(10, CONTEXT_CLASS, "<init>", "()V")?, 1, 0)?;
    code.op(&[0xb0], 1, 0)
}

pub(super) fn load(pool: &mut Pool, code: &mut Code, locals: &mut Vec<Type>) -> Result<()> {
    locals[0] = Type::Object(pool.class("java/lang/Object")?);
    locals[1] = Type::Object(pool.class(LOCALE)?);
    code.op(&[0x2a], 0, 1)?;
    let mut empty = Code::default();
    empty_context(pool, &mut empty)?;
    skip(code, 0xc7, locals, empty)?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc1, pool.class(STRING)?, 1, 1)?;
    let mut existing = Code::default();
    existing.op(&[0x2a], 0, 1)?;
    existing.indexed(0xc0, pool.class(CONTEXT_CLASS)?, 1, 1)?;
    existing.op(&[0xb0], 1, 0)?;
    skip(code, 0x9a, locals, existing)?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc0, pool.class(STRING)?, 1, 1)?;
    code.op(&[0x2b], 0, 1)?;
    // Locale fallback belongs to JSTL. Never let the VM default language
    // win an earlier lookup ahead of another request preference.
    let control = "java/util/ResourceBundle$Control";
    code.indexed(
        0xb2,
        pool.member(9, control, "FORMAT_DEFAULT", "Ljava/util/List;")?,
        0,
        1,
    )?;
    code.indexed(
        0xb8,
        pool.member(
            10,
            control,
            "getNoFallbackControl",
            "(Ljava/util/List;)Ljava/util/ResourceBundle$Control;",
        )?,
        1,
        1,
    )?;
    let start = code.position();
    code.indexed(
        0xb8,
        pool.member(
            10,
            BUNDLE,
            "getBundle",
            "(Ljava/lang/String;Ljava/util/Locale;Ljava/util/ResourceBundle$Control;)Ljava/util/ResourceBundle;",
        )?,
        3,
        1,
    )?;
    let end = code.position();
    code.op(&[0x4d], 1, 0)?;
    locals.push(Type::Object(pool.class(BUNDLE)?));
    // A language-only match retains the preferred locale (fr_FR for fr).
    // A root-only bundle contributes no locale to other formatting actions.
    code.op(&[0x2c], 0, 1)?;
    code.indexed(
        0xb6,
        pool.member(10, BUNDLE, "getLocale", GET_LOCALE)?,
        1,
        1,
    )?;
    code.indexed(
        0xb6,
        pool.member(10, LOCALE, "getLanguage", "()Ljava/lang/String;")?,
        1,
        1,
    )?;
    code.indexed(0xb6, pool.member(10, STRING, "isEmpty", "()Z")?, 1, 1)?;
    let mut root = Code::default();
    root.op(&[0x01, 0x4c], 0, 0)?;
    skip(code, 0x99, locals, root)?;
    code.indexed(0xbb, pool.class(CONTEXT_CLASS)?, 0, 1)?;
    code.op(&[0x59, 0x2c, 0x2b], 1, 4)?;
    code.indexed(
        0xb7,
        pool.member(
            10,
            CONTEXT_CLASS,
            "<init>",
            "(Ljava/util/ResourceBundle;Ljava/util/Locale;)V",
        )?,
        3,
        0,
    )?;
    code.op(&[0xb0], 1, 0)?;
    missing_handler(pool, code, &locals[..2], start, end)?;
    empty_context(pool, code)
}

fn missing_handler(
    pool: &mut Pool,
    code: &mut Code,
    locals: &[Type],
    start: usize,
    end: usize,
) -> Result<()> {
    let target = code.position();
    let class = pool.class("java/util/MissingResourceException")?;
    code.add_handlers(vec![ExceptionHandler {
        start,
        end,
        target,
        class,
        annotations: Default::default(),
    }]);
    code.add_frames(vec![StackMap {
        offset: target,
        locals: locals.to_vec(),
        stack: vec![Type::Object(class)],
    }]);
    code.enter_block(1);
    code.op(&[0x57], 1, 0)
}

pub(super) fn lookup(pool: &mut Pool, code: &mut Code, locals: &mut Vec<Type>) -> Result<()> {
    locals[0] = Type::Object(pool.class(CONTEXT_CLASS)?);
    locals[3] = Type::Object(pool.class(LIST)?);
    code.op(&[0x2b], 0, 1)?;
    code.indexed(0xb6, pool.member(10, STRING, "isEmpty", "()Z")?, 1, 1)?;
    let mut empty = Code::default();
    literal(pool, &mut empty, "??????")?;
    empty.op(&[0xb0], 1, 0)?;
    skip(code, 0x99, locals, empty)?;
    let concat = pool.member(10, STRING, "concat", CONCAT)?;
    code.op(&[0x2c, 0x2b], 0, 2)?;
    code.indexed(0xb6, concat, 2, 1)?;
    code.op(&[0x4c], 1, 0)?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(
        0xb6,
        pool.member(
            10,
            CONTEXT_CLASS,
            "getResourceBundle",
            "()Ljava/util/ResourceBundle;",
        )?,
        1,
        1,
    )?;
    code.local(0x3a, 4, 1, 0)?;
    locals.push(Type::Object(pool.class(BUNDLE)?));
    code.local(0x19, 4, 0, 1)?;
    let mut empty = Code::default();
    missing_key(pool, &mut empty)?;
    skip(code, 0xc7, locals, empty)?;
    code.local(0x19, 4, 0, 1)?;
    code.op(&[0x2b], 0, 1)?;
    let start = code.position();
    code.indexed(0xb6, pool.member(10, BUNDLE, "getString", CONCAT)?, 2, 1)?;
    let end = code.position();
    let handler_locals = locals.clone();
    code.op(&[0x4c], 1, 0)?;
    for branch in [0xc7, 0x99] {
        code.op(&[0x2d], 0, 1)?;
        if branch == 0x99 {
            code.indexed(0xb6, pool.member(10, LIST, "isEmpty", "()Z")?, 1, 1)?;
        }
        let mut plain = Code::default();
        plain.op(&[0x2b], 0, 1)?;
        plain.op(&[0xb0], 1, 0)?;
        skip(code, branch, locals, plain)?;
    }
    code.op(&[0x2a], 0, 1)?;
    code.indexed(
        0xb6,
        pool.member(10, CONTEXT_CLASS, "getLocale", GET_LOCALE)?,
        1,
        1,
    )?;
    code.op(&[0x4d], 1, 0)?;
    locals[2] = Type::Object(pool.class(LOCALE)?);
    code.op(&[0x2c], 0, 1)?;
    let mut fallback = Code::default();
    fallback.indexed(
        0xb8,
        pool.member(10, LOCALE, "getDefault", GET_LOCALE)?,
        0,
        1,
    )?;
    fallback.op(&[0x4d], 1, 0)?;
    skip(code, 0xc7, locals, fallback)?;
    let fmt = "java/text/MessageFormat";
    code.indexed(0xbb, pool.class(fmt)?, 0, 1)?;
    code.op(&[0x59, 0x2b, 0x2c], 1, 4)?;
    code.indexed(
        0xb7,
        pool.member(10, fmt, "<init>", "(Ljava/lang/String;Ljava/util/Locale;)V")?,
        3,
        0,
    )?;
    code.op(&[0x2d], 0, 1)?;
    code.indexed(
        0xb6,
        pool.member(10, LIST, "toArray", "()[Ljava/lang/Object;")?,
        1,
        1,
    )?;
    code.indexed(
        0xb6,
        pool.member(
            10,
            "java/text/Format",
            "format",
            "(Ljava/lang/Object;)Ljava/lang/String;",
        )?,
        2,
        1,
    )?;
    code.op(&[0xb0], 1, 0)?;
    missing_handler(pool, code, &handler_locals, start, end)?;
    missing_key(pool, code)
}

fn missing_key(pool: &mut Pool, code: &mut Code) -> Result<()> {
    let concat = pool.member(10, STRING, "concat", CONCAT)?;
    literal(pool, code, "???")?;
    code.op(&[0x2b], 0, 1)?;
    code.indexed(0xb6, concat, 2, 1)?;
    literal(pool, code, "???")?;
    code.indexed(0xb6, concat, 2, 1)?;
    code.op(&[0xb0], 1, 0)
}

const LOAD: &str =
    "(Ljava/lang/Object;Ljava/util/Locale;)Ljakarta/servlet/jsp/jstl/fmt/LocalizationContext;";
const SELECT: &str = "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljakarta/servlet/http/HttpServletRequest;)Ljakarta/servlet/jsp/jstl/fmt/LocalizationContext;";

// Keep the enumeration and fallback branches out of individual tag sites.
// Local 0 holds the base name, 1 and 2 the configured and fallback locales,
// 3 the request, 4 the enumeration and 5 the candidate context.
pub(super) fn select(
    owner: &str,
    pool: &mut Pool,
    code: &mut Code,
    locals: &mut Vec<Type>,
) -> Result<()> {
    let enumeration = "java/util/Enumeration";
    let load = pool.member(10, owner, "fmtBundle", LOAD)?;
    let locale = pool.member(10, owner, "fmtLocale", formatting::LOCALE_DESC)?;
    locals[..3].fill(Type::Object(pool.class("java/lang/Object")?));
    locals[3] = Type::Object(pool.class(REQ)?);
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc1, pool.class(STRING)?, 1, 1)?;
    let mut existing = Code::default();
    existing.op(&[0x2a, 0x01], 0, 2)?;
    existing.indexed(0xb8, load, 2, 1)?;
    existing.op(&[0xb0], 1, 0)?;
    skip(code, 0x9a, locals, existing)?;
    for slot in [4, 5] {
        code.op(&[0x01], 0, 1)?;
        code.local(0x3a, slot, 1, 0)?;
    }
    locals.push(Type::Object(pool.class(enumeration)?));
    locals.push(Type::Object(pool.class(CONTEXT_CLASS)?));
    let try_locale = |pool: &mut Pool, block: &mut Code, slot: Option<u16>| -> Result<()> {
        block.op(&[0x2a], 0, 1)?;
        if let Some(slot) = slot {
            block.local(0x19, slot, 0, 1)?;
            literal(pool, block, "")?;
            block.indexed(0xb8, locale, 2, 1)?;
        } else {
            block.local(0x19, 4, 0, 1)?;
            interface(
                block,
                pool.member(11, enumeration, "nextElement", "()Ljava/lang/Object;")?,
                1,
                1,
            )?;
            block.indexed(0xc0, pool.class(LOCALE)?, 1, 1)?;
        }
        block.indexed(0xb8, load, 2, 1)?;
        block.local(0x3a, 5, 1, 0)?;
        block.local(0x19, 5, 0, 1)?;
        block.indexed(
            0xb6,
            pool.member(10, CONTEXT_CLASS, "getLocale", GET_LOCALE)?,
            1,
            1,
        )?;
        let mut found = Code::default();
        found.local(0x19, 5, 0, 1)?;
        found.op(&[0xb0], 1, 0)?;
        skip(block, 0xc6, locals, found)?;
        block.op(&[0x00], 0, 0)
    };
    code.op(&[0x2b], 0, 1)?;
    let mut configured = Code::default();
    try_locale(pool, &mut configured, Some(1))?;
    skip(code, 0xc6, locals, configured)?;
    // A configured locale replaces the entire Accept-Language list.
    code.op(&[0x2b], 0, 1)?;
    let mut request = Code::default();
    request.op(&[0x2d], 0, 1)?;
    literal(pool, &mut request, "Accept-Language")?;
    interface(
        &mut request,
        pool.member(11, REQ, "getHeader", CONCAT)?,
        2,
        1,
    )?;
    let mut prefs = Code::default();
    prefs.op(&[0x2d], 0, 1)?;
    interface(
        &mut prefs,
        pool.member(11, REQ, "getLocales", "()Ljava/util/Enumeration;")?,
        1,
        1,
    )?;
    prefs.local(0x3a, 4, 1, 0)?;
    let start = prefs.position();
    frame(&mut prefs, locals);
    prefs.local(0x19, 4, 0, 1)?;
    interface(
        &mut prefs,
        pool.member(11, enumeration, "hasMoreElements", "()Z")?,
        1,
        1,
    )?;
    prefs.op(&[0x9a, 0, 8], 1, 0)?;
    let end = jump(&mut prefs)?;
    frame(&mut prefs, locals);
    try_locale(pool, &mut prefs, None)?;
    let back = jump(&mut prefs)?;
    prefs.patch_jump(back, back + 1, start)?;
    prefs.patch_jump(end, end + 1, prefs.position())?;
    frame(&mut prefs, locals);
    prefs.op(&[0x00], 0, 0)?;
    skip(&mut request, 0xc6, locals, prefs)?;
    request.op(&[0x00], 0, 0)?;
    skip(code, 0xc7, locals, request)?;
    code.op(&[0x2c], 0, 1)?;
    let mut fallback = Code::default();
    try_locale(pool, &mut fallback, Some(2))?;
    skip(code, 0xc6, locals, fallback)?;
    // A failed language match already returned the root or an empty context.
    code.local(0x19, 5, 0, 1)?;
    let mut reuse = Code::default();
    reuse.local(0x19, 5, 0, 1)?;
    reuse.op(&[0xb0], 1, 0)?;
    skip(code, 0xc6, locals, reuse)?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(
        0xb2,
        pool.member(9, LOCALE, "ROOT", "Ljava/util/Locale;")?,
        0,
        1,
    )?;
    code.indexed(0xb8, load, 2, 1)?;
    code.op(&[0xb0], 1, 0)
}

fn resolve(
    pool: &mut Pool,
    code: &mut Code,
    h: &mut Helpers<'_>,
    state: &mut Vec<Type>,
    base: Option<&Value>,
) -> Result<()> {
    let slot = u16::try_from(state.len())?;
    let object = Type::Object(pool.class("java/lang/Object")?);
    if let Some(value) = base {
        value.emit_raw(pool, code, h)?;
    } else {
        code.op(&[0x01], 0, 1)?;
    }
    code.local(0x3a, slot, 1, 0)?;
    state.push(object);
    if base.is_none() {
        formatting::config(pool, code, h, state, slot, "localizationContext")?;
    }
    for (offset, key) in [(1, "locale"), (2, "fallbackLocale")] {
        code.op(&[0x01], 0, 1)?;
        code.local(0x3a, slot + offset, 1, 0)?;
        state.push(object);
        formatting::config(pool, code, h, state, slot + offset, key)?;
    }
    for (name, desc) in [("fmtLocale", formatting::LOCALE_DESC), ("fmtBundle", LOAD)] {
        if !h.methods.iter().any(|m| m.name == name) {
            h.methods
                .push(functions::helper(h.name, pool, name, desc, 2)?);
        }
    }
    for offset in 0..3 {
        code.local(0x19, slot + offset, 0, 1)?;
    }
    code.op(&[0x2b], 0, 1)?;
    h.call(pool, code, "fmtSelect", SELECT, 4)?;
    code.local(0x3a, slot, 1, 0)?;
    state.truncate(usize::from(slot) + 1);
    state[slot as usize] = Type::Object(pool.class(CONTEXT_CLASS)?);
    code.local(0x19, slot, 0, 1)?;
    code.indexed(
        0xb6,
        pool.member(10, CONTEXT_CLASS, "getLocale", GET_LOCALE)?,
        1,
        1,
    )?;
    code.local(0x3a, slot + 1, 1, 0)?;
    code.local(0x19, slot + 1, 0, 1)?;
    let mut apply = Code::default();
    formatting::response_locale(pool, &mut apply, h.session, slot + 1)?;
    skip(code, 0xc6, state, apply)?;
    Ok(())
}

pub(super) fn emit(
    part: &Part,
    pool: &mut Pool,
    code: &mut Code,
    h: &mut Helpers<'_>,
    locals: &[Type],
    max: &mut u16,
    sink: Sink,
) -> Result<()> {
    let slot = u16::try_from(locals.len())?;
    *max = (*max).max(u16::try_from(locals.len() + 3)?);
    let mut state = locals.to_vec();
    let string = Type::Object(pool.class(STRING)?);
    match part {
        Part::SetBundle(base, key, scope) => {
            resolve(pool, code, h, &mut state, Some(base))?;
            return h.variable(
                pool,
                code,
                locals,
                key,
                Some(*scope),
                Some(&Value::Saved(slot)),
            );
        }
        Part::Bundle(base, prefix, body) => {
            resolve(pool, code, h, &mut state, Some(base))?;
            if let Some(value) = prefix {
                value.emit(pool, code, h)?;
            } else {
                literal(pool, code, "")?;
            }
            code.local(0x3a, slot + 1, 1, 0)?;
            state.push(string);
            let outer = h.bundle.replace((slot, slot + 1));
            capture::rendered(body, pool, code, h, &state, max)?;
            h.bundle = outer;
        }
        Part::MessageParam(value, body) => {
            let list = h.message_args.expect("validated fmt:param");
            if let Some(value) = value {
                value.emit_raw(pool, code, h)?;
                if !body.is_empty() {
                    code.local(0x3a, slot, 1, 0)?;
                    state.push(Type::Object(pool.class("java/lang/Object")?));
                    capture::discarded(body, pool, code, h, &state, max)?;
                    code.local(0x19, slot, 0, 1)?;
                }
            } else {
                capture::trimmed(body, pool, code, h, locals, max)?;
            }
            code.local(0x19, list, 0, 1)?;
            code.op(&[0x5f], 2, 2)?;
            code.indexed(
                0xb6,
                pool.member(10, LIST, "add", "(Ljava/lang/Object;)Z")?,
                2,
                1,
            )?;
            return code.op(&[0x57], 1, 0);
        }
        Part::Message(key, explicit, var, body) => {
            let inherited = h.bundle.filter(|_| explicit.is_none());
            if let Some((bundle, _)) = inherited {
                code.local(0x19, bundle, 0, 1)?;
                code.local(0x3a, slot, 1, 0)?;
                state.push(Type::Object(pool.class(CONTEXT_CLASS)?));
            } else {
                resolve(pool, code, h, &mut state, explicit.as_ref())?;
            }
            if let Some(key) = key {
                key.emit(pool, code, h)?;
            } else {
                code.op(&[0x01], 0, 1)?;
            }
            code.local(0x3a, slot + 1, 1, 0)?;
            state.push(string);
            if body.is_empty() {
                code.op(&[0x01], 0, 1)?;
            } else {
                code.indexed(0xbb, pool.class(LIST)?, 0, 1)?;
                code.op(&[0x59], 1, 2)?;
                code.indexed(0xb7, pool.member(10, LIST, "<init>", "()V")?, 1, 0)?;
            }
            code.local(0x3a, slot + 2, 1, 0)?;
            state.push(Type::Object(pool.class(LIST)?));
            if !body.is_empty() || key.is_none() {
                let outer = h.message_args.replace(slot + 2);
                if key.is_none() {
                    capture::trimmed(body, pool, code, h, &state, max)?;
                    code.local(0x3a, slot + 1, 1, 0)?;
                } else {
                    capture::discarded(body, pool, code, h, &state, max)?;
                }
                h.message_args = outer;
            }
            code.local(0x19, slot, 0, 1)?;
            code.local(0x19, slot + 1, 0, 1)?;
            if let Some((_, prefix)) = inherited {
                code.local(0x19, prefix, 0, 1)?;
            } else {
                literal(pool, code, "")?;
            }
            code.local(0x19, slot + 2, 0, 1)?;
            h.call(pool,code,"fmtMessage","(Ljakarta/servlet/jsp/jstl/fmt/LocalizationContext;Ljava/lang/String;Ljava/lang/String;Ljava/util/ArrayList;)Ljava/lang/String;",4)?;
            if let Some((key, scope)) = var {
                code.local(0x3a, slot, 1, 0)?;
                return h.variable(
                    pool,
                    code,
                    locals,
                    key,
                    Some(*scope),
                    Some(&Value::Saved(slot)),
                );
            }
        }
        _ => unreachable!(),
    }
    code.local(0x3a, slot, 1, 0)?;
    sink.load(code)?;
    code.local(0x19, slot, 0, 1)?;
    sink.write(pool, code)
}

// ResourceBundleELResolver precedes bean introspection. Return the original
// object (including non-String entries), and mark only a missing key.
pub(super) fn read_entry(pool: &mut Pool, code: &mut Code, locals: &[Type]) -> Result<()> {
    let bundle = pool.class(BUNDLE)?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc1, bundle, 1, 1)?;
    let mut read = Code::default();
    // readProperty already receives a String. Only the indexed resolver
    // accepts an arbitrary key whose toString can execute application code.
    if locals[1] != Type::Object(pool.class(STRING)?) {
        read.op(&[0x2b], 0, 1)?;
        read.indexed(
            0xb6,
            pool.member(10, "java/lang/Object", "toString", "()Ljava/lang/String;")?,
            1,
            1,
        )?;
        read.op(&[0x4c], 1, 0)?;
    }
    read.op(&[0x2a], 0, 1)?;
    read.indexed(0xc0, bundle, 1, 1)?;
    read.op(&[0x2b], 0, 1)?;
    let start = read.position();
    read.indexed(
        0xb6,
        pool.member(
            10,
            BUNDLE,
            "getObject",
            "(Ljava/lang/String;)Ljava/lang/Object;",
        )?,
        2,
        1,
    )?;
    let end = read.position();
    read.op(&[0xb0], 1, 0)?;
    let mut state = locals.to_vec();
    state[1] = Type::Object(pool.class(STRING)?);
    missing_handler(pool, &mut read, &state, start, end)?;
    missing_key(pool, &mut read)?;
    skip(code, 0x99, locals, read)
}
