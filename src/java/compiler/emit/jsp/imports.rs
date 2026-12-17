//! c:import acquires its source at the tag's execution point. Translation
//! never opens a URL or reads a page out of its Servlet dispatch chain.
use super::{VerificationType as Type, functions::skip, *};
pub(super) mod remote;
mod response;
use response::{RESPONSE, STREAM};

pub(crate) struct Import {
    pub encoding: Option<Value>,
    pub reader: bool,
}

const STRING: &str = "java/lang/String";
const READER: &str = "java/io/Reader";
const DISPATCHER: &str = "jakarta/servlet/RequestDispatcher";
pub(super) const DESC: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljakarta/servlet/http/HttpServletRequest;Ljakarta/servlet/http/HttpServletResponse;)Ljava/lang/String;";

pub(super) fn generate(
    classes: &mut std::collections::BTreeMap<String, Vec<u8>>,
    release: u16,
) -> Result<()> {
    if !classes.contains_key(RESPONSE) {
        classes.insert(RESPONSE.into(), response::response(release)?);
        classes.insert(STREAM.into(), response::stream(release)?);
    }
    Ok(())
}

fn fail(pool: &mut Pool, ty: &str) -> Result<Code> {
    let mut code = Code::default();
    code.indexed(0xbb, pool.class(ty)?, 0, 1)?;
    code.op(&[0x59], 1, 2)?;
    code.indexed(0xb7, pool.member(10, ty, "<init>", "()V")?, 1, 0)?;
    code.op(&[0xbf], 1, 0)?;
    Ok(code)
}

pub(super) fn validate(
    pool: &mut Pool,
    code: &mut Code,
    state: &[Type],
    base: u16,
    explicit: bool,
) -> Result<()> {
    let bad = "jakarta/servlet/jsp/JspTagException";
    if explicit {
        for offset in [0, 1] {
            code.local(0x19, base + offset, 0, 1)?;
            literal(pool, code, "/")?;
            code.indexed(
                0xb6,
                pool.member(10, STRING, "startsWith", "(Ljava/lang/String;)Z")?,
                2,
                1,
            )?;
            skip(code, 0x9a, state, fail(pool, bad)?)?;
        }
    } else {
        code.local(0x19, base, 0, 1)?;
        code.indexed(0xb6, pool.member(10, STRING, "isEmpty", "()Z")?, 1, 1)?;
        skip(code, 0x99, state, fail(pool, bad)?)?;
    }
    Ok(())
}

pub(super) fn local(pool: &mut Pool, code: &mut Code, locals: &mut Vec<Type>) -> Result<()> {
    locals[3] = Type::Object(pool.class(REQ)?);
    locals[4] = Type::Object(pool.class(RES)?);
    let dispatch = "(Ljava/lang/String;)Ljakarta/servlet/RequestDispatcher;";
    code.op(&[0x2b], 0, 1)?;
    code.op(&[0xc6, 0, 8], 1, 0)?;
    let other = jump(code)?;
    frame(code, locals);
    code.op(&[0x2d, 0x2a], 0, 2)?;
    interface(
        code,
        pool.member(11, REQ, "getRequestDispatcher", dispatch)?,
        2,
        1,
    )?;
    code.local(0x3a, 5, 1, 0)?;
    let ready = jump(code)?;
    code.patch_jump(other, other + 1, code.position())?;
    frame(code, locals);
    code.op(&[0x2d], 0, 1)?;
    interface(
        code,
        pool.member(
            11,
            REQ,
            "getServletContext",
            "()Ljakarta/servlet/ServletContext;",
        )?,
        1,
        1,
    )?;
    code.op(&[0x2b], 0, 1)?;
    interface(
        code,
        pool.member(
            11,
            CONTEXT,
            "getContext",
            "(Ljava/lang/String;)Ljakarta/servlet/ServletContext;",
        )?,
        2,
        1,
    )?;
    code.op(&[0x2a], 0, 1)?;
    interface(
        code,
        pool.member(11, CONTEXT, "getRequestDispatcher", dispatch)?,
        2,
        1,
    )?;
    code.local(0x3a, 5, 1, 0)?;
    code.patch_jump(ready, ready + 1, code.position())?;
    locals.push(Type::Object(pool.class(DISPATCHER)?));
    frame(code, locals);
    code.local(0x19, 5, 0, 1)?;
    skip(
        code,
        0xc7,
        locals,
        fail(pool, "java/io/FileNotFoundException")?,
    )?;
    code.indexed(0xbb, pool.class(RESPONSE)?, 0, 1)?;
    code.op(&[0x59], 1, 2)?;
    code.local(0x19, 4, 0, 1)?;
    code.indexed(
        0xb7,
        pool.member(10, RESPONSE, "<init>", response::CTOR)?,
        2,
        0,
    )?;
    code.local(0x3a, 6, 1, 0)?;
    locals.push(Type::Object(pool.class(RESPONSE)?));
    code.local(0x19, 5, 0, 1)?;
    code.op(&[0x2d], 0, 1)?;
    code.local(0x19, 6, 0, 1)?;
    interface(
        code,
        pool.member(
            11,
            DISPATCHER,
            "include",
            "(Ljakarta/servlet/ServletRequest;Ljakarta/servlet/ServletResponse;)V",
        )?,
        3,
        0,
    )?;
    code.local(0x19, 6, 0, 1)?;
    code.op(&[0x2c], 0, 1)?;
    code.indexed(
        0xb6,
        pool.member(10, RESPONSE, "text", response::TEXT)?,
        2,
        1,
    )?;
    code.op(&[0xb0], 1, 0)
}

pub(super) fn reader(
    key: &str,
    body: &[Part],
    pool: &mut Pool,
    code: &mut Code,
    h: &mut Helpers<'_>,
    locals: &[Type],
    max: &mut u16,
    sink: Sink,
) -> Result<bool> {
    let slot = u16::try_from(locals.len())?;
    code.local(0x19, slot, 0, 1)?;
    h.store_page(pool, code, key)?;
    let mut state = locals.to_vec();
    state.push(Type::Object(pool.class(READER)?));
    let start = code.position();
    let outer = std::mem::replace(&mut h.protected, true);
    h.readers.push((key.into(), slot));
    let continues = render(pool, code, h, body, &state, max, sink)?;
    h.readers.pop();
    h.protected = outer;
    let end = code.position();
    if continues {
        close(pool, code, h, key, slot)?;
    }
    if start != end {
        let done = continues.then(|| jump(code)).transpose()?;
        catching::handler(pool, code, &state, start, end)?;
        close(pool, code, h, key, slot)?;
        code.op(&[0xbf], 1, 0)?;
        if let Some(done) = done {
            code.patch_jump(done, done + 1, code.position())?;
            frame(code, locals);
            code.op(&[0x00], 0, 0)?;
        }
    }
    Ok(continues)
}

fn close(pool: &mut Pool, code: &mut Code, h: &Helpers<'_>, key: &str, slot: u16) -> Result<()> {
    code.op(&[0x01], 0, 1)?;
    h.store_page(pool, code, key)?;
    code.local(0x19, slot, 0, 1)?;
    code.indexed(0xb6, pool.member(10, READER, "close", "()V")?, 1, 0)
}

// JSP forward and JSTL redirect return directly from the generated method.
pub(super) fn close_before_return(pool: &mut Pool, code: &mut Code, h: &Helpers<'_>) -> Result<()> {
    for (key, slot) in h.readers.iter().rev() {
        close(pool, code, h, key, *slot)?;
    }
    super::sql::before_return(pool, code, h)
}

fn known_absolute(value: &Value) -> Option<bool> {
    let (prefix, complete) = match value {
        Value::Literal(s) => (s, true),
        Value::Composite(parts) => match parts.first() {
            Some(Value::Literal(s)) => (s, false),
            _ => return None,
        },
        _ => return None,
    };
    for b in prefix.bytes() {
        if b == b':' {
            return Some(true);
        }
        if !b.is_ascii_alphanumeric() && !b"+.-".contains(&b) {
            return Some(false);
        }
    }
    complete.then_some(false)
}

// Include only reachable acquisition paths for literal URLs. Dynamic
// attributes are classified once, after evaluation of nested parameters.
pub(super) fn acquire(
    pool: &mut Pool,
    code: &mut Code,
    h: &mut Helpers<'_>,
    state: &[Type],
    base: u16,
    url: &Url,
    reader: bool,
) -> Result<()> {
    let absolute = if url.context.is_some() {
        Some(false)
    } else {
        known_absolute(&url.value)
    };
    if absolute.is_none() {
        code.local(0x19, base, 0, 1)?;
        code.indexed(
            0xb8,
            pool.member(10, url::RUNTIME, "jstlAbsolute", "(Ljava/lang/String;)Z")?,
            1,
            1,
        )?;
        code.op(&[0x99, 0, 8], 1, 0)?;
    }
    let external = absolute.is_none().then(|| jump(code)).transpose()?;
    if external.is_some() {
        frame(code, state);
    }
    if absolute != Some(true) {
        for i in 0..3 {
            code.local(0x19, base + i, 0, 1)?;
        }
        code.op(&[0x2b, 0x2c], 0, 2)?;
        h.call(pool, code, "importLocal", DESC, 5)?;
        code.local(0x3a, base, 1, 0)?;
        if reader {
            let ty = "java/io/StringReader";
            code.indexed(0xbb, pool.class(ty)?, 0, 1)?;
            code.op(&[0x59], 1, 2)?;
            code.local(0x19, base, 0, 1)?;
            code.indexed(
                0xb7,
                pool.member(10, ty, "<init>", "(Ljava/lang/String;)V")?,
                2,
                0,
            )?;
            code.local(0x3a, base, 1, 0)?;
        }
    }
    if absolute != Some(false) {
        let done = if let Some(branch) = external {
            let done = jump(code)?;
            code.patch_jump(branch, branch + 1, code.position())?;
            frame(code, state);
            Some(done)
        } else {
            None
        };
        code.local(0x19, base, 0, 1)?;
        code.local(0x19, base + 2, 0, 1)?;
        h.call(pool, code, "importOpen", remote::OPEN, 2)?;
        if !reader {
            h.call(pool, code, "importRead", remote::READ, 1)?;
        }
        code.local(0x3a, base, 1, 0)?;
        if let Some(done) = done {
            code.patch_jump(done, done + 1, code.position())?;
            let mut text = state.to_vec();
            if reader {
                text[usize::from(base)] = Type::Object(pool.class(READER)?);
            }
            frame(code, &text);
            code.op(&[0x00], 0, 0)?;
        }
    }
    Ok(())
}
