//! The implicit cookie map selects the first cookie of each name. A
//! subscript can search the request's cached array without building a map.
use super::Member;
use super::{Code, Helpers, Pool, REQ, Value, VerificationType as Type, frame, interface, jump};
use crate::java::classfile::{FINAL, PRIVATE, PUBLIC, STATIC};
use anyhow::Result;

pub(super) const VIEW: &str = "javawc/pages/CookieMap";
const FACTORY: &str = "([Ljakarta/servlet/http/Cookie;)Ljava/util/Map;";

pub(super) const COOKIE: &str = "jakarta/servlet/http/Cookie";
const ARRAY: &str = "[Ljakarta/servlet/http/Cookie;";
const MAP: &str = "java/util/HashMap";
const STRING: &str = "java/lang/String";

// Inspect the cached array directly for empty and length. Repeated
// names count separately even though a lookup selects only the first.
pub(super) fn request_array(pool: &mut Pool, code: &mut Code) -> Result<()> {
    code.op(&[0x2b], 0, 1)?;
    interface(
        code,
        pool.member(11, REQ, "getCookies", "()[Ljakarta/servlet/http/Cookie;")?,
        1,
        1,
    )
}

pub(super) fn emit(
    pool: &mut Pool,
    code: &mut Code,
    helpers: &mut Helpers<'_>,
    key: Option<&Value>,
) -> Result<()> {
    helpers.properties.cookies = true;
    request_array(pool, code)?;
    if let Some(key) = key {
        key.emit(pool, code, helpers)?;
        helpers.call(
            pool,
            code,
            "findCookie",
            "([Ljakarta/servlet/http/Cookie;Ljava/lang/String;)Ljakarta/servlet/http/Cookie;",
            2,
        )
    } else {
        helpers.cookie_map = true;
        code.indexed(0xb8, pool.member(10, VIEW, "from", FACTORY)?, 1, 1)
    }
}

pub(super) fn lookup(
    pool: &mut Pool,
    code: &mut Code,
    locals: &mut Vec<Type>,
    map: bool,
) -> Result<()> {
    locals[0] = Type::Object(pool.class(ARRAY)?);
    if map {
        code.op(&[0x2a], 0, 1)?;
        let mut empty = Code::default();
        empty.indexed(
            0xb8,
            pool.member(10, "java/util/Collections", "emptyMap", "()Ljava/util/Map;")?,
            0,
            1,
        )?;
        empty.op(&[0xb0], 1, 0)?;
        super::functions::skip(code, 0xc7, locals, empty)?;
        code.indexed(0xbb, pool.class(VIEW)?, 0, 1)?;
        code.op(&[0x59, 0x2a], 1, 3)?;
        code.op(&[0xbe], 1, 1)?;
        code.indexed(0xb7, pool.member(10, VIEW, "<init>", "(I)V")?, 2, 0)?;
        code.op(&[0x4c], 1, 0)?;
        locals.push(Type::Object(pool.class(MAP)?));
    }
    code.op(&[0x03], 0, 1)?;
    code.op(&[0x3d], 1, 0)?;
    locals.push(Type::Integer);
    let missing = if map {
        None
    } else {
        code.op(&[0x2a], 0, 1)?;
        code.op(&[0xc7, 0, 8], 1, 0)?;
        Some(jump(code)?)
    };
    let start = code.position();
    frame(code, locals);
    code.op(&[0x1c, 0x2a], 0, 2)?;
    code.op(&[0xbe], 1, 1)?;
    code.op(&[0xa1, 0, 8], 2, 0)?;
    let end = jump(code)?;
    frame(code, locals);
    code.op(&[0x2b], 0, 1)?;
    let element = |code: &mut Code| -> Result<()> {
        code.op(&[0x2a, 0x1c], 0, 2)?;
        code.op(&[0x32], 2, 1)
    };
    element(code)?;
    code.indexed(
        0xb6,
        pool.member(10, COOKIE, "getName", "()Ljava/lang/String;")?,
        1,
        1,
    )?;
    if map {
        element(code)?;
        code.indexed(
            0xb6,
            pool.member(
                10,
                MAP,
                "putIfAbsent",
                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            )?,
            3,
            1,
        )?;
        code.op(&[0x57], 1, 0)?;
    } else {
        code.indexed(
            0xb6,
            pool.member(10, STRING, "equals", "(Ljava/lang/Object;)Z")?,
            2,
            1,
        )?;
        code.op(&[0x99, 0, 7], 1, 0)?;
        element(code)?;
        code.op(&[0xb0], 1, 0)?;
        frame(code, locals);
    }
    code.op(&[0x84, 2, 1], 0, 0)?;
    let back = jump(code)?;
    code.patch_jump(back, back + 1, start)?;
    for exit in missing.into_iter().chain([end]) {
        code.patch_jump(exit, exit + 1, code.position())?;
    }
    frame(code, locals);
    if map {
        code.op(&[0x2b], 0, 1)?;
        code.indexed(
            0xb8,
            pool.member(
                10,
                "java/util/Collections",
                "unmodifiableMap",
                "(Ljava/util/Map;)Ljava/util/Map;",
            )?,
            1,
            1,
        )?;
    } else {
        code.op(&[0x01], 0, 1)?;
    }
    code.op(&[0xb0], 1, 0)
}

// The JSP cookie view counts occurrences, but lookup and iteration expose
// one entry per name. Keep that exception local to a read-only wrapper.
// Emit one class per WAR only if a page materializes the whole map.
pub(super) fn map_class(release: u16) -> Result<Vec<u8>> {
    let mut pool = Pool::default();
    let member = |name: &str, descriptor: &str, access, body| Member {
        name: name.into(),
        descriptor: descriptor.into(),
        access,
        body,
        annotations: Default::default(),
        exceptions: vec![],
        parameters: vec![],
        signature: None,
    };
    let count = pool.member(9, VIEW, "occurrences", "I")?;
    let mut init = Code::default();
    init.op(&[0x2a], 0, 1)?;
    init.indexed(0xb7, pool.member(10, MAP, "<init>", "()V")?, 1, 0)?;
    init.op(&[0x2a, 0x1b], 0, 2)?;
    init.indexed(0xb5, count, 2, 0)?;
    init.op(&[0xb1], 0, 0)?;
    let mut size = Code::default();
    size.op(&[0x2a], 0, 1)?;
    size.indexed(0xb4, count, 1, 1)?;
    size.op(&[0xac], 1, 0)?;
    let mut factory = Code::default();
    let mut locals = vec![Type::Object(pool.class(ARRAY)?)];
    lookup(&mut pool, &mut factory, &mut locals, true)?;
    super::super::servlet::finish_class(
        pool,
        VIEW,
        MAP,
        release,
        &[member("occurrences", "I", PRIVATE | FINAL, None)],
        &[
            member(
                "<init>",
                "(I)V",
                PRIVATE,
                Some(init.body(2, vec![], vec![])?),
            ),
            member("size", "()I", PUBLIC, Some(size.body(1, vec![], vec![])?)),
            member(
                "from",
                FACTORY,
                PUBLIC | STATIC,
                Some(factory.body(3, vec![], vec![])?),
            ),
        ],
    )
}
