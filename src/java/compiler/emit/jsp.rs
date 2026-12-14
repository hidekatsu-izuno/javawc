//! Lower a translated JSP to a servlet using the compiler's classfile writer.
use super::classfile::{ClassHeader, Code, Member, Pool, write};
use crate::java::classfile::{FINAL, PROTECTED, PUBLIC};
use anyhow::Result;

pub(crate) enum Part {
    Text(String),
    Expression(Value),
    Dispatch {
        page: Value,
        forward: bool,
        flush: bool,
    },
}

pub(crate) enum Value {
    Literal(String),
    EmptyString { value: Box<Value>, negate: bool },
    Parameter(String),
    Header(String),
    Attribute(String),
    ApplicationAttribute(String),
    InitParameter(String),
    RequestProperty(&'static str),
}

const CONTEXT: &str = "jakarta/servlet/ServletContext";
const HTTP: &str = "jakarta/servlet/http/HttpServlet";
const REQ: &str = "jakarta/servlet/http/HttpServletRequest";
const RES: &str = "jakarta/servlet/http/HttpServletResponse";
const SERVICE: &str =
    "(Ljakarta/servlet/http/HttpServletRequest;Ljakarta/servlet/http/HttpServletResponse;)V";

fn method(name: &str, code: Code, locals: u16) -> Result<Member> {
    let init = name == "<init>";
    Ok(Member {
        name: name.into(),
        descriptor: if init { "()V" } else { SERVICE }.into(),
        access: if init { PUBLIC } else { PROTECTED },
        body: Some(code.body(locals, vec![], vec![])?),
        annotations: Default::default(),
        exceptions: vec![],
        parameters: vec![],
        signature: None,
    })
}

fn interface(code: &mut Code, index: u16, args: u8, result: u16) -> Result<()> {
    let [hi, lo] = index.to_be_bytes();
    code.op(&[0xb9, hi, lo, args, 0], args.into(), result)
}

fn literal(pool: &mut Pool, code: &mut Code, value: &str) -> Result<()> {
    code.indexed(
        0x13,
        pool.string(&value.encode_utf16().collect::<Vec<_>>())?,
        0,
        1,
    )
}

pub(crate) fn servlet(
    name: &str,
    release: u16,
    content_type: &str,
    session: bool,
    parts: &[Part],
) -> Result<Vec<u8>> {
    let mut pool = Pool::default();
    let mut init = Code::default();
    init.op(&[0x2a], 0, 1)?;
    init.indexed(0xb7, pool.member(10, HTTP, "<init>", "()V")?, 1, 0)?;
    init.op(&[0xb1], 0, 0)?;
    let mut get = Code::default();
    get.op(&[0x2c], 0, 1)?;
    literal(&mut pool, &mut get, content_type)?;
    interface(
        &mut get,
        pool.member(11, RES, "setContentType", "(Ljava/lang/String;)V")?,
        2,
        0,
    )?;
    if session {
        get.op(&[0x2b], 0, 1)?;
        interface(
            &mut get,
            pool.member(
                11,
                REQ,
                "getSession",
                "()Ljakarta/servlet/http/HttpSession;",
            )?,
            1,
            1,
        )?;
        get.op(&[0x57], 1, 0)?;
    }
    get.op(&[0x2c], 0, 1)?;
    interface(
        &mut get,
        pool.member(11, RES, "getWriter", "()Ljava/io/PrintWriter;")?,
        1,
        1,
    )?;
    get.op(&[0x4e], 1, 0)?;
    let write_string = pool.member(10, "java/io/PrintWriter", "write", "(Ljava/lang/String;)V")?;
    for part in parts {
        match part {
            Part::Text(text) => {
                // Bound the modified UTF-8 length without splitting a scalar.
                let mut rest = text.as_str();
                while !rest.is_empty() {
                    let (chunk, tail) = rest.split_at(rest.floor_char_boundary(30000));
                    get.op(&[0x2d], 0, 1)?;
                    literal(&mut pool, &mut get, chunk)?;
                    get.indexed(0xb6, write_string, 2, 0)?;
                    rest = tail;
                }
            }
            Part::Expression(value) => {
                get.op(&[0x2d], 0, 1)?;
                value.emit(&mut pool, &mut get)?;
                get.indexed(0xb6, write_string, 2, 0)?;
            }
            Part::Dispatch {
                page,
                forward,
                flush,
            } => {
                if *flush {
                    get.op(&[0x2d], 0, 1)?;
                    get.indexed(
                        0xb6,
                        pool.member(10, "java/io/PrintWriter", "flush", "()V")?,
                        1,
                        0,
                    )?;
                }
                get.op(&[0x2b], 0, 1)?;
                page.emit(&mut pool, &mut get)?;
                interface(
                    &mut get,
                    pool.member(
                        11,
                        REQ,
                        "getRequestDispatcher",
                        "(Ljava/lang/String;)Ljakarta/servlet/RequestDispatcher;",
                    )?,
                    2,
                    1,
                )?;
                get.op(&[0x2b, 0x2c], 0, 2)?;
                let method = if *forward { "forward" } else { "include" };
                interface(
                    &mut get,
                    pool.member(
                        11,
                        "jakarta/servlet/RequestDispatcher",
                        method,
                        "(Ljakarta/servlet/ServletRequest;Ljakarta/servlet/ServletResponse;)V",
                    )?,
                    3,
                    0,
                )?;
                if *forward {
                    break;
                }
            }
        }
    }
    get.op(&[0xb1], 0, 0)?;
    let mut post = Code::default();
    post.op(&[0x2a, 0x2b, 0x2c], 0, 3)?;
    post.indexed(0xb6, pool.member(10, name, "doGet", SERVICE)?, 3, 0)?;
    post.op(&[0xb1], 0, 0)?;
    write(
        pool,
        ClassHeader {
            name,
            superclass: Some(HTTP),
            interfaces: &[],
            signature: None,
            record: None,
            permits: None,
            inner_classes: &[],
            enclosing: None,
            nest_host: None,
            nest_members: &[],
            major: 44 + release,
            access: PUBLIC | FINAL | 0x20,
            runtime_binding: false,
            field_constants: None,
            visible_annotations: &[],
            invisible_annotations: &[],
            annotation_defaults: None,
            type_annotations: None,
        },
        &[],
        &[
            method("<init>", init, 1)?,
            method("doGet", get, 4)?,
            method("doPost", post, 3)?,
        ],
    )
}

impl Value {
    fn emit(&self, pool: &mut Pool, code: &mut Code) -> Result<()> {
        if let Self::EmptyString { value, negate } = self {
            // String-valued properties already map a missing value to "".
            value.emit(pool, code)?;
            code.indexed(
                0xb6,
                pool.member(10, "java/lang/String", "isEmpty", "()Z")?,
                1,
                1,
            )?;
            if *negate {
                code.op(&[0x04], 0, 1)?; // iconst_1
                code.op(&[0x82], 2, 1)?; // ixor
            }
            return code.indexed(
                0xb8,
                pool.member(10, "java/lang/Boolean", "toString", "(Z)Ljava/lang/String;")?,
                1,
                1,
            );
        }
        if let Self::Literal(text) = self {
            return literal(pool, code, text);
        }
        code.op(&[0x2b], 0, 1)?;
        if let Self::RequestProperty(getter) = self {
            interface(
                code,
                pool.member(11, REQ, getter, "()Ljava/lang/String;")?,
                1,
                1,
            )?;
        } else {
            const STRING: &str = "(Ljava/lang/String;)Ljava/lang/String;";
            const OBJECT: &str = "(Ljava/lang/String;)Ljava/lang/Object;";
            let (owner, key, getter, desc) = match self {
                Self::Parameter(key) => (REQ, key, "getParameter", STRING),
                Self::Header(key) => (REQ, key, "getHeader", STRING),
                Self::Attribute(key) => (REQ, key, "getAttribute", OBJECT),
                Self::ApplicationAttribute(key) => (CONTEXT, key, "getAttribute", OBJECT),
                Self::InitParameter(key) => (CONTEXT, key, "getInitParameter", STRING),
                Self::Literal(_) | Self::EmptyString { .. } | Self::RequestProperty(_) => {
                    unreachable!()
                }
            };
            if owner == CONTEXT {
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
            }
            literal(pool, code, key)?;
            interface(code, pool.member(11, owner, getter, desc)?, 2, 1)?;
        }
        literal(pool, code, "")?;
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
        )
    }
}
