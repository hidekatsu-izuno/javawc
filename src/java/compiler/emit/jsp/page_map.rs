//! Only pages exposing pageScope as a whole need arbitrary runtime keys.
//! A loop must enumerate a snapshot since it binds its own variables here.
use super::{
    CONTEXT, Code, Helpers, Member, Pool, REQ, VerificationType as Type, functions, interface,
    literal, scopes::SESSION,
};
use crate::java::classfile::{FINAL, PRIVATE, PUBLIC};
use anyhow::Result;

pub(super) const VIEW: &str = "javawc/pages/PageScope";
const BASE: &str = "java/util/AbstractMap";
const MAP: &str = "java/util/HashMap";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const CTOR: &str = "(Ljava/util/Map;)V";
const SOURCES: &str = "Ljava/util/Map;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";

impl Helpers<'_> {
    pub(super) fn init_page_map(
        &mut self,
        pool: &mut Pool,
        code: &mut Code,
        locals: &mut Vec<Type>,
        error_context: bool,
        custom_tags: bool,
    ) -> Result<()> {
        let slot = u16::try_from(locals.len())?;
        self.page_map = Some(slot);
        locals.push(Type::Object(pool.class(VIEW)?));
        // Expose the page's initial JSP attributes and a separate, read-only
        // view of the corresponding EL pageContext properties.
        let context = slot + 1;
        code.indexed(0xbb, pool.class(MAP)?, 0, 1)?;
        code.op(&[0x59], 1, 2)?;
        code.indexed(0xb7, pool.member(10, MAP, "<init>", "()V")?, 1, 0)?;
        code.local(0x3a, context, 1, 0)?;
        // Bind both the page context and the scope manager to this
        // request. Removing a page attribute must not detach its source.
        code.indexed(0xbb, pool.class(VIEW)?, 0, 1)?;
        code.op(&[0x59], 1, 2)?;
        code.local(0x19, context, 0, 1)?;
        code.indexed(0xb7, pool.member(10, VIEW, "<init>", CTOR)?, 2, 0)?;
        code.local(0x3a, slot, 1, 0)?;
        for (name, property) in [
            ("Out", "out"),
            ("Request", "request"),
            ("Response", "response"),
            ("Session", "session"),
            ("Page", "page"),
            ("Config", "servletConfig"),
            ("Application", "servletContext"),
        ] {
            match name {
                "Out" => code.op(&[0x2d], 0, 1)?,
                "Request" => code.op(&[0x2b], 0, 1)?,
                "Response" => code.op(&[0x2c], 0, 1)?,
                "Page" => code.op(&[0x2a], 0, 1)?,
                "Config" => {
                    code.op(&[0x2a], 0, 1)?;
                    code.indexed(
                        0xb6,
                        pool.member(
                            10,
                            super::super::servlet::HTTP,
                            "getServletConfig",
                            "()Ljakarta/servlet/ServletConfig;",
                        )?,
                        1,
                        1,
                    )?;
                }
                "Session" if !self.session => continue,
                "Session" => {
                    super::scopes::receiver(pool, code, super::Scope::Session)?;
                }
                "Application" => {
                    super::scopes::receiver(pool, code, super::Scope::Application)?;
                }
                _ => unreachable!(),
            }
            code.op(&[0x59], 1, 2)?;
            store(pool, code, slot, &format!("jakarta.servlet.jsp.jsp{name}"))?;
            code.local(0x19, context, 0, 1)?;
            code.op(&[0x5f], 2, 2)?;
            literal(pool, code, property)?;
            code.op(&[0x5f], 2, 2)?;
            code.indexed(0xb6, pool.member(10, MAP, "put", PUT)?, 3, 1)?;
            code.op(&[0x57], 1, 0)?;
        }
        if error_context {
            for (key, method, ty) in [
                ("exception", "pageException", "java/lang/Throwable"),
                (
                    "errorData",
                    "pageErrorData",
                    "jakarta/servlet/jsp/ErrorData",
                ),
            ] {
                code.local(0x19, context, 0, 1)?;
                literal(pool, code, key)?;
                code.op(&[0x2a, 0x2b], 0, 2)?;
                code.indexed(
                    0xb6,
                    pool.member(10, super::BASE, method, &format!("(L{REQ};)L{ty};"))?,
                    2,
                    1,
                )?;
                code.indexed(0xb6, pool.member(10, MAP, "put", PUT)?, 3, 1)?;
                code.op(&[0x57], 1, 0)?;
            }
        }
        // Keep a private handle for temporary changes to out during invoke().
        // The same slot becomes the TagContext immediately after initialization.
        if custom_tags {
            code.local(0x19, context, 0, 1)?;
            code.local(0x3a, context + 1, 1, 0)?;
        }
        code.local(0x19, context, 0, 1)?;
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
        code.op(&[0x59], 1, 2)?;
        code.local(0x3a, context, 1, 0)?;
        locals.push(Type::Object(pool.class("java/util/Map")?));
        store(pool, code, slot, "jakarta.servlet.jsp.jspPageContext")?;
        // Jasper exposes an opaque, page-local resolver identity during
        // enumeration. The AOT getters themselves need no resolver object.
        code.indexed(0xbb, pool.class("java/lang/Object")?, 0, 1)?;
        code.op(&[0x59], 1, 2)?;
        code.indexed(
            0xb7,
            pool.member(10, "java/lang/Object", "<init>", "()V")?,
            1,
            0,
        )?;
        store(
            pool,
            code,
            slot,
            "jakarta.servlet.jsp.el.ImplicitObjectELResolver$ScopeManager",
        )
    }
    pub(super) fn load_page_context(&mut self, code: &mut Code) -> Result<()> {
        self.load_input(code, self.page_map.expect("pageScope local") + 1, false)
    }
    pub(super) fn load_page_map(&mut self, pool: &mut Pool, code: &mut Code) -> Result<()> {
        self.load_input(code, self.page_map.expect("pageScope local"), false)?;
        if self.captures.is_some() {
            code.indexed(0xc0, pool.class(VIEW)?, 1, 1)?;
        }
        Ok(())
    }
}
pub(super) fn store(pool: &mut Pool, code: &mut Code, slot: u16, key: &str) -> Result<()> {
    code.local(0x19, slot, 0, 1)?;
    code.op(&[0x5f], 2, 2)?;
    literal(pool, code, key)?;
    code.op(&[0x5f], 2, 2)?;
    code.indexed(0xb6, pool.member(10, VIEW, "assign", PUT)?, 3, 1)?;
    code.op(&[0x57], 1, 0)
}
pub(super) fn get(pool: &mut Pool, code: &mut Code) -> Result<()> {
    code.indexed(0xb6, pool.member(10, VIEW, "get", GET)?, 2, 1)
}

pub(super) fn generate(release: u16) -> Result<Vec<u8>> {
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
    let desc = "Ljava/util/HashMap;";
    let field = pool.member(9, VIEW, "attributes", desc)?;
    let sources = pool.member(9, VIEW, "sources", SOURCES)?;
    let mut init = Code::default();
    init.op(&[0x2a], 0, 1)?;
    init.indexed(0xb7, pool.member(10, BASE, "<init>", "()V")?, 1, 0)?;
    init.op(&[0x2a], 0, 1)?;
    init.indexed(0xbb, pool.class(MAP)?, 0, 1)?;
    init.op(&[0x59], 1, 2)?;
    init.indexed(0xb7, pool.member(10, MAP, "<init>", "()V")?, 1, 0)?;
    init.indexed(0xb5, field, 2, 0)?;
    init.op(&[0x2a, 0x2b], 0, 2)?;
    init.indexed(0xb5, sources, 2, 0)?;
    init.op(&[0xb1], 0, 0)?;
    let mut methods = vec![member(
        "<init>",
        CTOR,
        PUBLIC,
        Some(init.body(2, vec![], vec![])?),
    )];
    // The PageContext owns local removal. EL Map.remove, in contrast,
    // must also remove the name from all lower scopes.
    let mut local = Code::default();
    local.op(&[0x2a], 0, 1)?;
    local.indexed(0xb4, field, 1, 1)?;
    local.op(&[0xb0], 1, 0)?;
    methods.push(member(
        "localBindings",
        "()Ljava/util/Map;",
        PUBLIC,
        Some(local.body(1, vec![], vec![])?),
    ));
    for (name, desc, n) in [
        ("get", GET, 2),
        ("remove", GET, 2),
        ("put", PUT, 3),
        ("assign", PUT, 3),
        ("size", "()I", 1),
        ("containsKey", "(Ljava/lang/Object;)Z", 2),
        ("containsValue", "(Ljava/lang/Object;)Z", 2),
        ("entrySet", "()Ljava/util/Set;", 1),
        ("keySet", "()Ljava/util/Set;", 1),
        ("values", "()Ljava/util/Collection;", 1),
    ] {
        let mut code = Code::default();
        if n == 3 {
            code.op(&[0x2c], 0, 1)?;
            let mut remove = Code::default();
            remove.op(&[0x2a, 0x2b], 0, 2)?;
            if name == "assign" {
                // Local tag cleanup (including loop and catch variables)
                // never removes a binding from a lower scope.
                remove.op(&[0x5f], 2, 2)?;
                remove.indexed(0xb4, field, 1, 1)?;
                remove.op(&[0x5f], 2, 2)?;
                remove.indexed(0xb6, pool.member(10, MAP, "remove", GET)?, 2, 1)?;
                remove.op(&[0x57, 0x01], 1, 1)?;
            } else {
                remove.indexed(0xb6, pool.member(10, VIEW, "remove", GET)?, 2, 1)?;
            }
            remove.op(&[0xb0], 1, 0)?;
            let object = Type::Object(pool.class("java/lang/Object")?);
            functions::skip(
                &mut code,
                0xc7,
                &[Type::Object(pool.class(VIEW)?), object, object],
                remove,
            )?;
        }
        let copy = matches!(name, "entrySet" | "keySet" | "values");
        if copy {
            code.indexed(0xbb, pool.class(MAP)?, 0, 1)?;
            code.op(&[0x59], 1, 2)?;
        }
        code.op(&[0x2a], 0, 1)?;
        code.indexed(0xb4, field, 1, 1)?;
        if copy {
            code.indexed(
                0xb7,
                pool.member(10, MAP, "<init>", "(Ljava/util/Map;)V")?,
                2,
                0,
            )?;
        }
        if n >= 2 {
            code.op(&[0x2b], 0, 1)?;
        }
        if n == 3 {
            code.op(&[0x2c], 0, 1)?;
        }
        code.indexed(
            0xb6,
            pool.member(10, MAP, if name == "assign" { "put" } else { name }, desc)?,
            n,
            1,
        )?;
        if matches!(name, "put" | "remove" | "assign") {
            code.op(&[0x57], 1, 0)?;
            if name == "remove" {
                // ScopeMap.remove calls the unqualified PageContext removal.
                for (property, owner) in [
                    ("request", REQ),
                    ("session", SESSION),
                    ("servletContext", CONTEXT),
                ] {
                    code.op(&[0x2a], 0, 1)?;
                    code.indexed(0xb4, sources, 1, 1)?;
                    literal(&mut pool, &mut code, property)?;
                    interface(
                        &mut code,
                        pool.member(11, "java/util/Map", "get", GET)?,
                        2,
                        1,
                    )?;
                    code.indexed(0xc0, pool.class(owner)?, 1, 1)?;
                    code.op(&[0x4d], 1, 0)?;
                    code.op(&[0x2c], 0, 1)?;
                    let mut clear = Code::default();
                    clear.op(&[0x2c, 0x2b], 0, 2)?;
                    clear.indexed(0xc0, pool.class("java/lang/String")?, 1, 1)?;
                    interface(
                        &mut clear,
                        pool.member(11, owner, "removeAttribute", "(Ljava/lang/String;)V")?,
                        2,
                        0,
                    )?;
                    functions::skip(
                        &mut code,
                        0xc6,
                        &[
                            Type::Object(pool.class(VIEW)?),
                            Type::Object(pool.class("java/lang/Object")?),
                            Type::Object(pool.class(owner)?),
                        ],
                        clear,
                    )?;
                }
            }
            code.op(&[0x01], 0, 1)?;
        }
        code.op(&[if desc.ends_with(';') { 0xb0 } else { 0xac }], 1, 0)?;
        methods.push(member(
            name,
            desc,
            PUBLIC,
            Some(code.body(if name == "remove" { 3 } else { n }, vec![], vec![])?),
        ));
    }
    super::super::servlet::finish_class(
        pool,
        VIEW,
        BASE,
        release,
        &[
            member("attributes", desc, PRIVATE | FINAL, None),
            member("sources", SOURCES, PRIVATE | FINAL, None),
        ],
        &methods,
    )
}
