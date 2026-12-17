//! JSP implicit maps. Delegate every get to the source, so header
//! names are case insensitive and the Servlet controls array identity.
use super::{
    CONTEXT, Code, Helpers, Member, Pool, REQ, VerificationType as Type, frame, functions,
    interface, jump,
};
use super::{
    Scope,
    scopes::{SESSION, receiver},
};
use crate::java::classfile::{FINAL, PRIVATE, PUBLIC};
use anyhow::Result;

const BASE: &str = "java/util/AbstractMap";
const MAP: &str = "java/util/HashMap";
const ENUM: &str = "java/util/Enumeration";
const STRING: &str = "java/lang/String";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const HEADER_VALUES: &str = "(Ljava/util/Enumeration;)[Ljava/lang/String;";

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) enum RequestMap {
    Parameter,
    ParameterValues,
    InitParameter,
    Header,
    HeaderValues,
    Request,
    Session,
    Sessionless,
    Application,
}

impl RequestMap {
    pub(super) fn class(self) -> &'static str {
        match self {
            Self::Request => "javawc/pages/RequestScope",
            Self::Session => "javawc/pages/SessionScope",
            Self::Sessionless => "javawc/pages/SessionlessScope",
            Self::Application => "javawc/pages/ApplicationScope",
            Self::Parameter => "javawc/pages/ParameterMap",
            Self::ParameterValues => "javawc/pages/ParameterValuesMap",
            Self::InitParameter => "javawc/pages/InitParameterMap",
            Self::Header => "javawc/pages/HeaderMap",
            Self::HeaderValues => "javawc/pages/HeaderValuesMap",
        }
    }
    fn scope(self) -> Scope {
        match self {
            Self::Application | Self::InitParameter => Scope::Application,
            Self::Session => Scope::Session,
            _ => Scope::Request,
        }
    }

    fn owner(self) -> &'static str {
        match self.scope() {
            Scope::Application => CONTEXT,
            Scope::Session => SESSION,
            Scope::Request => REQ,
            Scope::Page => unreachable!(),
        }
    }

    fn writable(self) -> bool {
        matches!(
            self,
            Self::Request | Self::Session | Self::Application | Self::Sessionless
        )
    }

    pub(super) fn emit(
        self,
        pool: &mut Pool,
        code: &mut Code,
        helpers: &mut Helpers<'_>,
    ) -> Result<()> {
        if self == Self::Session && !helpers.session {
            return Self::Sessionless.emit(pool, code, helpers);
        }
        helpers.request_maps.insert(self);
        code.indexed(0xbb, pool.class(self.class())?, 0, 1)?;
        code.op(&[0x59], 1, 2)?;
        receiver(pool, code, self.scope())?;
        code.indexed(
            0xb7,
            pool.member(
                10,
                self.class(),
                "<init>",
                &format!("(L{};)V", self.owner()),
            )?,
            2,
            0,
        )?;
        if self.writable() {
            return Ok(());
        }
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
        )
    }

    pub(super) fn generate(self, release: u16) -> Result<Vec<u8>> {
        let mut pool = Pool::default();
        let class = self.class();
        let owner = self.owner();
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
        let descriptor = format!("L{owner};");
        let source = pool.member(9, class, "source", &descriptor)?;
        let mut init = Code::default();
        init.op(&[0x2a], 0, 1)?;
        init.indexed(0xb7, pool.member(10, BASE, "<init>", "()V")?, 1, 0)?;
        init.op(&[0x2a, 0x2b], 0, 2)?;
        init.indexed(0xb5, source, 2, 0)?;
        init.op(&[0xb1], 0, 0)?;
        let mut methods = vec![member(
            "<init>",
            &format!("({descriptor})V"),
            PUBLIC,
            Some(init.body(2, vec![], vec![])?),
        )];

        if self.writable() {
            for (name, desc, put) in [
                (
                    "put",
                    "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                    true,
                ),
                ("remove", GET, false),
            ] {
                let body = self.update(&mut pool, source, put)?;
                methods.push(member(
                    name,
                    desc,
                    PUBLIC,
                    Some(body.body(if put { 3 } else { 2 }, vec![], vec![])?),
                ));
            }
        }
        let mut get = Code::default();
        if self == Self::Sessionless {
            get.op(&[0x01], 0, 1)?;
            get.op(&[0xb0], 1, 0)?;
        } else {
            get.op(&[0x2b], 0, 1)?;
            get.indexed(0xc1, pool.class(STRING)?, 1, 1)?;
            let mut missing = Code::default();
            missing.op(&[0x01], 0, 1)?;
            missing.op(&[0xb0], 1, 0)?;
            functions::skip(
                &mut get,
                0x9a,
                &[
                    Type::Object(pool.class(class)?),
                    Type::Object(pool.class("java/lang/Object")?),
                ],
                missing,
            )?;
            get.op(&[0x2a], 0, 1)?;
            get.indexed(0xb4, source, 1, 1)?;
            get.op(&[0x2b], 0, 1)?;
            get.indexed(0xc0, pool.class(STRING)?, 1, 1)?;
            let text = "(Ljava/lang/String;)Ljava/lang/String;";
            let (getter, desc) = match self {
                Self::Request | Self::Application | Self::Session => {
                    ("getAttribute", "(Ljava/lang/String;)Ljava/lang/Object;")
                }
                Self::Sessionless => unreachable!(),
                Self::Parameter => ("getParameter", text),
                Self::InitParameter => ("getInitParameter", text),
                Self::ParameterValues => (
                    "getParameterValues",
                    "(Ljava/lang/String;)[Ljava/lang/String;",
                ),
                Self::Header => ("getHeader", text),
                Self::HeaderValues => ("getHeaders", "(Ljava/lang/String;)Ljava/util/Enumeration;"),
            };
            interface(&mut get, pool.member(11, owner, getter, desc)?, 2, 1)?;
            if self == Self::HeaderValues {
                methods.push(functions::helper(
                    class,
                    &mut pool,
                    "headerValues",
                    HEADER_VALUES,
                    1,
                )?);
                get.indexed(
                    0xb8,
                    pool.member(10, class, "headerValues", HEADER_VALUES)?,
                    1,
                    1,
                )?;
            }
            get.op(&[0xb0], 1, 0)?;
        }
        methods.push(member(
            "get",
            GET,
            PUBLIC,
            Some(get.body(2, vec![], vec![])?),
        ));
        for (name, desc) in [
            ("size", "()I"),
            ("entrySet", "()Ljava/util/Set;"),
            ("keySet", "()Ljava/util/Set;"),
            ("values", "()Ljava/util/Collection;"),
        ] {
            let code = self.enumerate(&mut pool, source, name, desc)?;
            methods.push(member(
                name,
                desc,
                PUBLIC,
                Some(code.body(3, vec![], vec![])?),
            ));
        }
        super::super::servlet::finish_class(
            pool,
            class,
            BASE,
            release,
            &[member("source", &descriptor, PRIVATE | FINAL, None)],
            &methods,
        )
    }

    // ScopeMap writes delegate to the container and return null. On a
    // sessionless page only a non-null write may create an HTTP session.
    fn update(self, pool: &mut Pool, source: u16, put: bool) -> Result<Code> {
        let mut code = Code::default();
        code.op(&[0x2b], 0, 1)?;
        code.indexed(
            0xb8,
            pool.member(10, "java/util/Objects", "requireNonNull", GET)?,
            1,
            1,
        )?;
        code.indexed(0xc0, pool.class(STRING)?, 1, 1)?;
        code.op(&[0x4c], 1, 0)?;
        if self == Self::Sessionless && put {
            code.op(&[0x2c], 0, 1)?;
            let mut done = Code::default();
            done.op(&[0x01], 0, 1)?;
            done.op(&[0xb0], 1, 0)?;
            functions::skip(
                &mut code,
                0xc7,
                &[
                    Type::Object(pool.class(self.class())?),
                    Type::Object(pool.class(STRING)?),
                    Type::Object(pool.class("java/lang/Object")?),
                ],
                done,
            )?;
        }
        if put || self != Self::Sessionless {
            code.op(&[0x2a], 0, 1)?;
            code.indexed(0xb4, source, 1, 1)?;
            let owner = if self == Self::Sessionless {
                interface(
                    &mut code,
                    pool.member(
                        11,
                        REQ,
                        "getSession",
                        "()Ljakarta/servlet/http/HttpSession;",
                    )?,
                    1,
                    1,
                )?;
                SESSION
            } else {
                self.owner()
            };
            code.op(&[0x2b], 0, 1)?;
            if put {
                code.op(&[0x2c], 0, 1)?;
                interface(
                    &mut code,
                    pool.member(
                        11,
                        owner,
                        "setAttribute",
                        "(Ljava/lang/String;Ljava/lang/Object;)V",
                    )?,
                    3,
                    0,
                )?;
            } else {
                interface(
                    &mut code,
                    pool.member(11, owner, "removeAttribute", "(Ljava/lang/String;)V")?,
                    2,
                    0,
                )?;
            }
        }
        code.op(&[0x01], 0, 1)?;
        code.op(&[0xb0], 1, 0)?;
        Ok(code)
    }

    // Count names without materializing any values. For collection views,
    // collect the current entries once per enumeration.
    fn enumerate(self, pool: &mut Pool, source: u16, name: &str, desc: &str) -> Result<Code> {
        let names = match self {
            Self::Request | Self::Session | Self::Application | Self::Sessionless => {
                "getAttributeNames"
            }
            Self::Parameter | Self::ParameterValues => "getParameterNames",
            Self::InitParameter => "getInitParameterNames",
            Self::Header | Self::HeaderValues => "getHeaderNames",
        };
        let mut code = Code::default();
        let count = name == "size";
        let accumulator = if count {
            code.op(&[0x03, 0x3c], 0, 0)?;
            Type::Integer
        } else {
            code.indexed(0xbb, pool.class(MAP)?, 0, 1)?;
            code.op(&[0x59], 1, 2)?;
            code.indexed(0xb7, pool.member(10, MAP, "<init>", "()V")?, 1, 0)?;
            code.op(&[0x4c], 1, 0)?;
            Type::Object(pool.class(MAP)?)
        };
        if self == Self::Sessionless {
            code.indexed(
                0xb8,
                pool.member(
                    10,
                    "java/util/Collections",
                    "emptyEnumeration",
                    "()Ljava/util/Enumeration;",
                )?,
                0,
                1,
            )?;
        } else {
            code.op(&[0x2a], 0, 1)?;
            code.indexed(0xb4, source, 1, 1)?;
            interface(
                &mut code,
                pool.member(11, self.owner(), names, "()Ljava/util/Enumeration;")?,
                1,
                1,
            )?;
        }
        code.op(&[0x4d], 1, 0)?;
        let locals = [
            Type::Object(pool.class(self.class())?),
            accumulator,
            Type::Object(pool.class(ENUM)?),
        ];
        let start = code.position();
        frame(&mut code, &locals);
        code.op(&[0x2c], 0, 1)?;
        interface(
            &mut code,
            pool.member(11, ENUM, "hasMoreElements", "()Z")?,
            1,
            1,
        )?;
        code.op(&[0x9a, 0, 8], 1, 0)?;
        let end = jump(&mut code)?;
        frame(&mut code, &locals);
        if !count {
            code.op(&[0x2b], 0, 1)?;
        }
        code.op(&[0x2c], 0, 1)?;
        interface(
            &mut code,
            pool.member(11, ENUM, "nextElement", "()Ljava/lang/Object;")?,
            1,
            1,
        )?;
        if count {
            code.op(&[0x57, 0x84, 1, 1], 1, 0)?;
        } else {
            if name == "keySet" {
                code.op(&[0x01], 0, 1)?;
            } else {
                code.op(&[0x59, 0x2a, 0x5f], 1, 3)?;
                code.indexed(0xb6, pool.member(10, self.class(), "get", GET)?, 2, 1)?;
            }
            code.indexed(
                0xb6,
                pool.member(
                    10,
                    MAP,
                    "put",
                    "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                )?,
                3,
                1,
            )?;
            code.op(&[0x57], 1, 0)?;
        }
        let back = jump(&mut code)?;
        code.patch_jump(back, back + 1, start)?;
        code.patch_jump(end, end + 1, code.position())?;
        frame(&mut code, &locals);
        if count {
            code.op(&[0x1b], 0, 1)?;
            code.op(&[0xac], 1, 0)?;
        } else {
            code.op(&[0x2b], 0, 1)?;
            code.indexed(0xb6, pool.member(10, MAP, name, desc)?, 1, 1)?;
            code.op(&[0xb0], 1, 0)?;
        }
        Ok(code)
    }
}
