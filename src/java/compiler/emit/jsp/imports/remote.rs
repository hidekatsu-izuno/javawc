//! Absolute URLs use the runtime URLConnection and Java charset decoders.
//! Reader bodies consume the connection incrementally, without a String copy.
use super::*;

const URL: &str = "java/net/URL";
const CONN: &str = "java/net/URLConnection";
const HTTP: &str = "java/net/HttpURLConnection";
const INPUT: &str = "java/io/InputStream";
const DECODER: &str = "java/io/InputStreamReader";
const WRITER: &str = "java/io/StringWriter";
pub(super) const OPEN: &str = "(Ljava/lang/String;Ljava/lang/String;)Ljava/io/Reader;";
pub(super) const READ: &str = "(Ljava/io/Reader;)Ljava/lang/String;";

pub(in super::super) fn open(
    pool: &mut Pool,
    code: &mut Code,
    locals: &mut Vec<Type>,
) -> Result<()> {
    code.indexed(0xbb, pool.class(URL)?, 0, 1)?;
    code.op(&[0x59, 0x2a], 1, 3)?;
    code.indexed(
        0xb7,
        pool.member(10, URL, "<init>", "(Ljava/lang/String;)V")?,
        2,
        0,
    )?;
    code.indexed(
        0xb6,
        pool.member(10, URL, "openConnection", "()Ljava/net/URLConnection;")?,
        1,
        1,
    )?;
    code.op(&[0x4d, 0x2c], 1, 1)?;
    locals.push(Type::Object(pool.class(CONN)?));
    code.indexed(
        0xb6,
        pool.member(10, CONN, "getInputStream", "()Ljava/io/InputStream;")?,
        1,
        1,
    )?;
    code.op(&[0x4e], 1, 0)?;
    locals.push(Type::Object(pool.class(INPUT)?));
    let start = code.position();
    code.op(&[0x2c], 0, 1)?;
    code.indexed(0xc1, pool.class(HTTP)?, 1, 1)?;
    let mut http = Code::default();
    http.op(&[0x2c], 0, 1)?;
    http.indexed(0xc0, pool.class(HTTP)?, 1, 1)?;
    http.indexed(0xb6, pool.member(10, HTTP, "getResponseCode", "()I")?, 1, 1)?;
    http.op(&[0x10, 100], 0, 1)?;
    http.op(&[0x6c], 2, 1)?;
    http.op(&[0x05], 0, 1)?;
    http.op(&[0x64], 2, 1)?;
    skip(&mut http, 0x99, locals, fail(pool, "java/io/IOException")?)?;
    http.op(&[0x00], 0, 0)?;
    skip(code, 0x99, locals, http)?;
    code.op(&[0x2b, 0x2c], 0, 2)?;
    code.indexed(
        0xb6,
        pool.member(10, CONN, "getContentType", "()Ljava/lang/String;")?,
        1,
        1,
    )?;
    code.op(&[0x01], 0, 1)?;
    code.indexed(
        0xb8,
        pool.member(10, url::RUNTIME, "jstlCharset", PARAM_DESC)?,
        3,
        1,
    )?;
    code.op(&[0x4c], 1, 0)?;
    code.indexed(0xbb, pool.class(DECODER)?, 0, 1)?;
    code.op(&[0x59, 0x2d, 0x2b], 1, 4)?;
    code.indexed(
        0xb7,
        pool.member(
            10,
            DECODER,
            "<init>",
            "(Ljava/io/InputStream;Ljava/lang/String;)V",
        )?,
        3,
        0,
    )?;
    let end = code.position();
    code.op(&[0xb0], 1, 0)?;
    catching::handler(pool, code, locals, start, end)?;
    code.op(&[0x2d], 0, 1)?;
    code.indexed(0xb6, pool.member(10, INPUT, "close", "()V")?, 1, 0)?;
    code.op(&[0xbf], 1, 0)
}

pub(in super::super) fn read(
    pool: &mut Pool,
    code: &mut Code,
    locals: &mut Vec<Type>,
) -> Result<()> {
    locals[0] = Type::Object(pool.class(READER)?);
    let start = code.position();
    code.indexed(0xbb, pool.class(WRITER)?, 0, 1)?;
    code.op(&[0x59], 1, 2)?;
    code.indexed(0xb7, pool.member(10, WRITER, "<init>", "()V")?, 1, 0)?;
    code.op(&[0x4c], 1, 0)?;
    code.op(&[0x11, 0x10, 0], 0, 1)?;
    code.op(&[0xbc, 5], 1, 1)?;
    code.op(&[0x4d], 1, 0)?;
    locals.extend([
        Type::Object(pool.class(WRITER)?),
        Type::Object(pool.class("[C")?),
    ]);
    let next = code.position();
    frame(code, locals);
    code.op(&[0x2a, 0x2c], 0, 2)?;
    code.indexed(0xb6, pool.member(10, READER, "read", "([C)I")?, 2, 1)?;
    code.op(&[0x3e, 0x1d], 1, 1)?;
    locals.push(Type::Integer);
    code.op(&[0x9c, 0, 8], 1, 0)?;
    let done = jump(code)?;
    frame(code, locals);
    code.op(&[0x2b, 0x2c, 0x03, 0x1d], 0, 4)?;
    code.indexed(0xb6, pool.member(10, WRITER, "write", "([CII)V")?, 4, 0)?;
    let back = jump(code)?;
    code.patch_jump(back, back + 1, next)?;
    let end = code.position();
    code.patch_jump(done, done + 1, end)?;
    frame(code, locals);
    let close = pool.member(10, READER, "close", "()V")?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xb6, close, 1, 0)?;
    code.op(&[0x2b], 0, 1)?;
    code.indexed(
        0xb6,
        pool.member(10, WRITER, "toString", "()Ljava/lang/String;")?,
        1,
        1,
    )?;
    code.op(&[0xb0], 1, 0)?;
    catching::handler(pool, code, &locals[..1], start, end)?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xb6, close, 1, 0)?;
    code.op(&[0xbf], 1, 0)
}
