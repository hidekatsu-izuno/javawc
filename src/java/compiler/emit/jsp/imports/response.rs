//! Response wrappers used by local c:import. The dispatcher sees the same
//! request/response chain as jsp:include, but writes into a private buffer.
use super::super::super::servlet::finish_class;
use super::super::{Code, Member, Pool, VerificationType as Type, functions::skip, literal};
use crate::java::classfile::{PRIVATE, PUBLIC};
use anyhow::Result;

pub(in super::super) const RESPONSE: &str = "javawc/pages/ImportResponse";
pub(in super::super) const STREAM: &str = "javawc/pages/ImportStream";
pub(super) const CTOR: &str = "(Ljakarta/servlet/http/HttpServletResponse;)V";
pub(super) const TEXT: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const WRAPPER: &str = "jakarta/servlet/http/HttpServletResponseWrapper";
const OUTPUT: &str = "jakarta/servlet/ServletOutputStream";
const BYTES: &str = "java/io/ByteArrayOutputStream";
const CHARS: &str = "java/io/StringWriter";
const WRITER: &str = "java/io/PrintWriter";
const EMPTY: &str = "()V";

fn field(name: &str, desc: &str) -> Member {
    Member {
        name: name.into(),
        descriptor: desc.into(),
        access: PRIVATE,
        body: None,
        annotations: Default::default(),
        exceptions: vec![],
        parameters: vec![],
        signature: None,
    }
}
fn method(name: &str, desc: &str, code: Code, n: u16) -> Result<Member> {
    Ok(Member {
        access: PUBLIC,
        body: Some(code.body(n, vec![], vec![])?),
        ..field(name, desc)
    })
}
fn new_instance(pool: &mut Pool, code: &mut Code, ty: &str) -> Result<()> {
    code.indexed(0xbb, pool.class(ty)?, 0, 1)?;
    code.op(&[0x59], 1, 2)?;
    code.indexed(0xb7, pool.member(10, ty, "<init>", EMPTY)?, 1, 0)
}
fn fail(pool: &mut Pool, error: &str) -> Result<Code> {
    let mut bad = Code::default();
    new_instance(pool, &mut bad, error)?;
    bad.op(&[0xbf], 1, 0)?;
    Ok(bad)
}
fn get(code: &mut Code, field: u16) -> Result<()> {
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xb4, field, 1, 1)
}

pub(in super::super) fn stream(release: u16) -> Result<Vec<u8>> {
    let mut pool = Pool::default();
    let buffer = pool.member(9, STREAM, "buffer", "Ljava/io/ByteArrayOutputStream;")?;
    let mut init = Code::default();
    init.op(&[0x2a], 0, 1)?;
    init.indexed(0xb7, pool.member(10, OUTPUT, "<init>", EMPTY)?, 1, 0)?;
    init.op(&[0x2a], 0, 1)?;
    new_instance(&mut pool, &mut init, BYTES)?;
    init.indexed(0xb5, buffer, 2, 0)?;
    init.op(&[0xb1], 0, 0)?;
    let mut methods = vec![method("<init>", EMPTY, init, 1)?];
    for (desc, ops) in [("(I)V", &[0x1b][..]), ("([BII)V", &[0x2b, 0x1c, 0x1d][..])] {
        let mut write = Code::default();
        get(&mut write, buffer)?;
        let n = ops.len() as u16;
        write.op(ops, 0, n)?;
        write.indexed(0xb6, pool.member(10, BYTES, "write", desc)?, 1 + n, 0)?;
        write.op(&[0xb1], 0, 0)?;
        methods.push(method("write", desc, write, 1 + n)?);
    }
    let mut ready = Code::default();
    ready.op(&[0x04], 0, 1)?;
    ready.op(&[0xac], 1, 0)?;
    methods.push(method("isReady", "()Z", ready, 1)?);
    methods.push(method(
        "setWriteListener",
        "(Ljakarta/servlet/WriteListener;)V",
        fail(&mut pool, "java/lang/IllegalStateException")?,
        2,
    )?);
    let mut text = Code::default();
    get(&mut text, buffer)?;
    text.op(&[0x2b], 0, 1)?;
    text.indexed(0xb6, pool.member(10, BYTES, "toString", TEXT)?, 2, 1)?;
    text.op(&[0xb0], 1, 0)?;
    methods.push(method("text", TEXT, text, 2)?);
    finish_class(
        pool,
        STREAM,
        OUTPUT,
        release,
        &[field("buffer", "Ljava/io/ByteArrayOutputStream;")],
        &methods,
    )
}

pub(in super::super) fn response(release: u16) -> Result<Vec<u8>> {
    let mut pool = Pool::default();
    let fields = [
        field("chars", "Ljava/io/StringWriter;"),
        field("stream", "Ljavawc/pages/ImportStream;"),
        field("status", "I"),
    ];
    let [chars, stream, status] = fields
        .each_ref()
        .map(|f| pool.member(9, RESPONSE, &f.name, &f.descriptor));
    let (chars, stream, status) = (chars?, stream?, status?);
    let this = Type::Object(pool.class(RESPONSE)?);
    let mut init = Code::default();
    init.op(&[0x2a, 0x2b], 0, 2)?;
    init.indexed(0xb7, pool.member(10, WRAPPER, "<init>", CTOR)?, 2, 0)?;
    init.op(&[0x2a, 0x11, 0, 200], 0, 2)?;
    init.indexed(0xb5, status, 2, 0)?;
    init.op(&[0xb1], 0, 0)?;
    let mut methods = vec![method("<init>", CTOR, init, 2)?];
    let mut set = Code::default();
    set.op(&[0x2a, 0x1b], 0, 2)?;
    set.indexed(0xb5, status, 2, 0)?;
    set.op(&[0xb1], 0, 0)?;
    methods.push(method("setStatus", "(I)V", set, 2)?);
    // Allocate exactly one of the character and byte buffers on first use.
    for (name, desc, ty, selected, other) in [
        ("getWriter", "()Ljava/io/PrintWriter;", CHARS, chars, stream),
        (
            "getOutputStream",
            "()Ljakarta/servlet/ServletOutputStream;",
            STREAM,
            stream,
            chars,
        ),
    ] {
        let mut body = Code::default();
        get(&mut body, other)?;
        skip(
            &mut body,
            0xc6,
            &[this],
            fail(&mut pool, "java/lang/IllegalStateException")?,
        )?;
        get(&mut body, selected)?;
        let mut allocate = Code::default();
        allocate.op(&[0x2a], 0, 1)?;
        new_instance(&mut pool, &mut allocate, ty)?;
        allocate.indexed(0xb5, selected, 2, 0)?;
        skip(&mut body, 0xc7, &[this], allocate)?;
        if ty == CHARS {
            body.indexed(0xbb, pool.class(WRITER)?, 0, 1)?;
            body.op(&[0x59], 1, 2)?;
            get(&mut body, chars)?;
            body.indexed(
                0xb7,
                pool.member(10, WRITER, "<init>", "(Ljava/io/Writer;)V")?,
                2,
                0,
            )?;
        } else {
            get(&mut body, stream)?;
        }
        body.op(&[0xb0], 1, 0)?;
        methods.push(method(name, desc, body, 1)?);
    }
    let state = [this, Type::Object(pool.class("java/lang/String")?)];
    let mut text = Code::default();
    get(&mut text, status)?;
    text.op(&[0x10, 100], 0, 1)?;
    text.op(&[0x6c], 2, 1)?;
    text.op(&[0x05], 0, 1)?;
    text.op(&[0x64], 2, 1)?;
    skip(
        &mut text,
        0x99,
        &state,
        fail(&mut pool, "java/io/IOException")?,
    )?;
    get(&mut text, chars)?;
    let mut written = Code::default();
    get(&mut written, chars)?;
    written.indexed(
        0xb6,
        pool.member(10, CHARS, "toString", "()Ljava/lang/String;")?,
        1,
        1,
    )?;
    written.op(&[0xb0], 1, 0)?;
    skip(&mut text, 0xc6, &state, written)?;
    get(&mut text, stream)?;
    let mut empty = Code::default();
    literal(&mut pool, &mut empty, "")?;
    empty.op(&[0xb0], 1, 0)?;
    skip(&mut text, 0xc7, &state, empty)?;
    text.op(&[0x2b], 0, 1)?;
    text.indexed(
        0xb6,
        pool.member(10, "java/lang/String", "isEmpty", "()Z")?,
        1,
        1,
    )?;
    let mut default = Code::default();
    literal(&mut pool, &mut default, "ISO-8859-1")?;
    default.op(&[0x4c], 1, 0)?;
    skip(&mut text, 0x99, &state, default)?;
    get(&mut text, stream)?;
    text.op(&[0x2b], 0, 1)?;
    text.indexed(0xb6, pool.member(10, STREAM, "text", TEXT)?, 2, 1)?;
    text.op(&[0xb0], 1, 0)?;
    methods.push(method("text", TEXT, text, 2)?);
    finish_class(pool, RESPONSE, WRAPPER, release, &fields, &methods)
}
