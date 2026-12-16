//! Lower a translated JSP to a servlet using the compiler's classfile writer.
use super::classfile::{Code, Member, Pool, StackMap, VerificationType};
use super::servlet::{REQ, RES, SERVICE, constructor, finish, interface, literal, method};
use anyhow::Result;

mod functions;
use functions::{Function, Helpers};

pub(crate) enum Part {
    Text(String),
    Expression(Value),
    Choose {
        branches: Vec<(Vec<Part>, Value, Vec<Part>)>,
        otherwise: Option<(Vec<Part>, Vec<Part>)>,
    },
    Dispatch {
        page: Value,
        forward: bool,
        flush: bool,
    },
}

pub(crate) enum Value {
    Literal(String),
    Equal {
        left: Option<Box<Value>>,
        right: Option<Box<Value>>,
        negate: bool,
    },
    Function(Function, Vec<Value>),
    Output {
        value: Box<Value>,
        default: Option<Box<Value>>,
        escape: bool,
    },
    Empty {
        value: Box<Value>,
        negate: bool,
    },
    Parameter(String),
    ParameterValues(String),
    Header(String),
    Attribute(String),
    ApplicationAttribute(String),
    InitParameter(String),
    RequestProperty(&'static str),
}

const CONTEXT: &str = "jakarta/servlet/ServletContext";
pub(crate) fn servlet(
    name: &str,
    release: u16,
    content_type: &str,
    session: bool,
    parts: &[Part],
) -> Result<Vec<u8>> {
    let mut helpers = Helpers {
        name,
        methods: vec![],
    };
    let mut pool = Pool::default();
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
    let locals = [name, REQ, RES, "java/io/PrintWriter"]
        .map(|class| pool.class(class).map(VerificationType::Object));
    let locals = locals.into_iter().collect::<Result<Vec<_>>>()?;
    let mut max_locals = 4;
    if render(
        &mut pool,
        &mut get,
        &mut helpers,
        parts,
        &locals,
        &mut max_locals,
    )? {
        get.op(&[0xb1], 0, 0)?;
    }
    let mut post = Code::default();
    post.op(&[0x2a, 0x2b, 0x2c], 0, 3)?;
    post.indexed(0xb6, pool.member(10, name, "doGet", SERVICE)?, 3, 0)?;
    post.op(&[0xb1], 0, 0)?;
    helpers.methods.extend([
        constructor(&mut pool)?,
        method("doGet", get, max_locals)?,
        method("doPost", post, 3)?,
    ]);
    finish(pool, name, release, &helpers.methods)
}

fn jump(code: &mut Code) -> Result<usize> {
    let offset = code.position();
    code.op(&[0xc8, 0, 0, 0, 0], 0, 0)?;
    Ok(offset)
}

fn frame(code: &mut Code, locals: &[VerificationType]) {
    code.add_frames(vec![StackMap {
        offset: code.position(),
        locals: locals.to_vec(),
        stack: vec![],
    }]);
}

// A forward returns from the entire page, even inside a conditional.
fn render(
    pool: &mut Pool,
    get: &mut Code,
    helpers: &mut Helpers<'_>,
    parts: &[Part],
    locals: &[VerificationType],
    max_locals: &mut u16,
) -> Result<bool> {
    let write_string = pool.member(10, "java/io/PrintWriter", "write", "(Ljava/lang/String;)V")?;
    for part in parts {
        match part {
            Part::Choose {
                branches,
                otherwise,
            } => {
                // Jasper emits the whitespace between all branches even after
                // a match. Keep a local per nested choice to skip later tests.
                let slot = u16::try_from(locals.len())?;
                *max_locals = (*max_locals).max(slot + 1);
                get.op(&[0x03], 0, 1)?;
                get.local(0x36, slot, 1, 0)?;
                let mut state = locals.to_vec();
                state.push(VerificationType::Integer);
                for (space, test, body) in branches {
                    render(pool, get, helpers, space, &state, max_locals)?;
                    get.local(0x15, slot, 0, 1)?;
                    get.op(&[0x99, 0, 8], 1, 0)?;
                    let already_matched = jump(get)?;
                    frame(get, &state);
                    test.emit(pool, get, helpers)?;
                    get.indexed(
                        0xb8,
                        pool.member(
                            10,
                            "java/lang/Boolean",
                            "parseBoolean",
                            "(Ljava/lang/String;)Z",
                        )?,
                        1,
                        1,
                    )?;
                    // The selected body can exceed the signed short branch range.
                    get.op(&[0x9a, 0, 8], 1, 0)?; // ifne over goto_w
                    let miss = jump(get)?;
                    frame(get, &state);
                    get.op(&[0x04], 0, 1)?;
                    get.local(0x36, slot, 1, 0)?;
                    render(pool, get, helpers, body, &state, max_locals)?;
                    for exit in [miss, already_matched] {
                        get.patch_jump(exit, exit + 1, get.position())?;
                    }
                    frame(get, &state);
                }
                if let Some((space, body)) = otherwise {
                    render(pool, get, helpers, space, &state, max_locals)?;
                    get.local(0x15, slot, 0, 1)?;
                    get.op(&[0x99, 0, 8], 1, 0)?;
                    let skip = jump(get)?;
                    frame(get, &state);
                    render(pool, get, helpers, body, &state, max_locals)?;
                    get.patch_jump(skip, skip + 1, get.position())?;
                    frame(get, &state);
                }
                // Separate this frame from the enclosing branch's join.
                get.op(&[0x00], 0, 0)?;
            }
            Part::Text(text) => {
                // Bound the modified UTF-8 length without splitting a scalar.
                let mut rest = text.as_str();
                while !rest.is_empty() {
                    let (chunk, tail) = rest.split_at(rest.floor_char_boundary(30000));
                    get.op(&[0x2d], 0, 1)?;
                    literal(pool, get, chunk)?;
                    get.indexed(0xb6, write_string, 2, 0)?;
                    rest = tail;
                }
            }
            Part::Expression(value) => {
                get.op(&[0x2d], 0, 1)?;
                value.emit(pool, get, helpers)?;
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
                page.emit(pool, get, helpers)?;
                interface(
                    get,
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
                    get,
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
                    get.op(&[0xb1], 0, 0)?;
                    return Ok(false);
                }
            }
        }
    }
    Ok(true)
}

impl Value {
    fn emit(&self, pool: &mut Pool, code: &mut Code, helpers: &mut Helpers<'_>) -> Result<()> {
        self.emit_or(pool, code, helpers, None)
    }

    fn emit_or(
        &self,
        pool: &mut Pool,
        code: &mut Code,
        helpers: &mut Helpers<'_>,
        default: Option<&Value>,
    ) -> Result<()> {
        if let Self::Function(function, args) = self {
            return function.emit(args, pool, code, helpers);
        }
        if let Self::Output {
            value,
            default,
            escape,
        } = self
        {
            value.emit_or(pool, code, helpers, default.as_deref())?;
            if *escape {
                // Escape ampersands first, so generated references stay intact.
                let replace = pool.member(
                    10,
                    "java/lang/String",
                    "replace",
                    "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Ljava/lang/String;",
                )?;
                for (from, to) in [
                    ("&", "&amp;"),
                    ("<", "&lt;"),
                    (">", "&gt;"),
                    ("'", "&#039;"),
                    ("\"", "&#034;"),
                ] {
                    literal(pool, code, from)?;
                    literal(pool, code, to)?;
                    code.indexed(0xb6, replace, 3, 1)?;
                }
            }
            return Ok(());
        }
        if let Self::Equal {
            left,
            right,
            negate,
        } = self
        {
            for arg in [left, right] {
                match arg.as_deref() {
                    None => code.op(&[0x01], 0, 1)?,
                    Some(
                        value @ (Self::Parameter(_)
                        | Self::Header(_)
                        | Self::InitParameter(_)
                        | Self::RequestProperty(_)
                        | Self::Attribute(_)
                        | Self::ApplicationAttribute(_)),
                    ) => value.emit_property(pool, code)?,
                    Some(other) => other.emit(pool, code, helpers)?,
                }
            }
            code.indexed(
                0xb8,
                pool.member(
                    10,
                    "java/util/Objects",
                    "equals",
                    "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                )?,
                2,
                1,
            )?;
            return boolean(pool, code, *negate);
        }
        if let Self::Empty { value, negate } = self {
            if value.object_property() {
                value.emit_property(pool, code)?;
                helpers.call(pool, code, "empty", "(Ljava/lang/Object;)Z", 1)?;
            } else {
                value.emit(pool, code, helpers)?;
                code.indexed(
                    0xb6,
                    pool.member(10, "java/lang/String", "isEmpty", "()Z")?,
                    1,
                    1,
                )?;
            }
            return boolean(pool, code, *negate);
        }
        if let Self::Literal(text) = self {
            return literal(pool, code, text);
        }
        self.emit_property(pool, code)?;
        if let Some(default) = default {
            default.emit(pool, code, helpers)?;
        } else {
            literal(pool, code, "")?;
        }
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

    fn object_property(&self) -> bool {
        matches!(
            self,
            Self::Attribute(_) | Self::ApplicationAttribute(_) | Self::ParameterValues(_)
        )
    }

    // Keep the runtime type for EL operators and functions which inspect it.
    fn emit_property(&self, pool: &mut Pool, code: &mut Code) -> Result<()> {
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
                Self::ParameterValues(key) => (
                    REQ,
                    key,
                    "getParameterValues",
                    "(Ljava/lang/String;)[Ljava/lang/String;",
                ),
                Self::Parameter(key) => (REQ, key, "getParameter", STRING),
                Self::Header(key) => (REQ, key, "getHeader", STRING),
                Self::Attribute(key) => (REQ, key, "getAttribute", OBJECT),
                Self::ApplicationAttribute(key) => (CONTEXT, key, "getAttribute", OBJECT),
                Self::InitParameter(key) => (CONTEXT, key, "getInitParameter", STRING),
                Self::Literal(_)
                | Self::Function(..)
                | Self::Output { .. }
                | Self::Equal { .. }
                | Self::Empty { .. }
                | Self::RequestProperty(_) => {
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
        Ok(())
    }
}

fn boolean(pool: &mut Pool, code: &mut Code, negate: bool) -> Result<()> {
    if negate {
        code.op(&[0x04], 0, 1)?;
        code.op(&[0x82], 2, 1)?;
    }
    code.indexed(
        0xb8,
        pool.member(10, "java/lang/Boolean", "toString", "(Z)Ljava/lang/String;")?,
        1,
        1,
    )
}
