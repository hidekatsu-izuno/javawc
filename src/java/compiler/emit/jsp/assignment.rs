//! JSP EL assignment returns the original RHS object. Evaluate it once,
//! before resolving the destination, including for right-associative chains.
use super::*;
use crate::java::classfile::{PRIVATE, STATIC};

const ASSIGN: &str = "(Ljavawc/pages/PageScope;Ljakarta/servlet/http/HttpServletRequest;Ljava/lang/String;Ljava/lang/Object;)V";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";

pub(super) fn emit(
    pool: &mut Pool,
    code: &mut Code,
    helpers: &mut Helpers<'_>,
    target: &Value,
    value: &Value,
) -> Result<()> {
    value.emit_raw(pool, code, helpers)?;
    helpers.properties.assignment(target, value);
    code.op(&[0x59], 1, 2)?;
    if let Value::Lookup(name) = target {
        if helpers.deferred_names.contains(name) {
            helpers.deferred_context(pool, code)?;
            literal(pool, code, name)?;
            return code.indexed(
                0xb8,
                pool.member(10, iteration::DEFERRED, "assign", "(Ljava/lang/Object;Ljakarta/servlet/jsp/PageContext;Ljava/lang/String;)V")?,
                3,
                0,
            );
        }
        if !helpers.methods.iter().any(|m| m.name == "assignAttribute") {
            helpers
                .methods
                .push(assign_attribute(pool, helpers.session)?);
        }
        helpers.load_page_map(pool, code)?;
        code.op(&[0x5f, 0x2b], 2, 3)?;
        code.op(&[0x5f], 2, 2)?;
        literal(pool, code, name)?;
        code.op(&[0x5f], 2, 2)?;
        return code.indexed(
            0xb8,
            pool.member(10, helpers.name, "assignAttribute", ASSIGN)?,
            4,
            0,
        );
    }
    if matches!(
        target,
        Value::Member(..) | Value::ScopedMember(..) | Value::Index(..)
    ) {
        match target {
            Value::Member(name, key) => {
                helpers.lookup(pool, code, name)?;
                helpers
                    .properties
                    .register(&Value::Lookup(name.clone()), true, key);
                literal(pool, code, key)?;
            }
            Value::ScopedMember(base, key) => {
                base.emit_raw(pool, code, helpers)?;
                helpers.properties.register(base, true, key);
                literal(pool, code, key)?;
            }
            Value::Index(base, key) => {
                helpers.properties.register_names(base, true, key);
                base.emit_raw(pool, code, helpers)?;
                key.emit_raw(pool, code, helpers)?;
            }
            _ => unreachable!(),
        }
        helpers.properties.write = true;
        if !helpers.methods.iter().any(|m| m.name == "assignMember") {
            helpers.methods.push(assign_member(pool, helpers.name)?);
        }
        return code.indexed(
            0xb8,
            pool.member(10, helpers.name, "assignMember", MEMBER)?,
            3,
            0,
        );
    }
    let key = match target {
        Value::PageAttribute(key) => {
            helpers.load_page_map(pool, code)?;
            key
        }
        Value::Attribute(key) => {
            RequestMap::Request.emit(pool, code, helpers)?;
            key
        }
        Value::SessionAttribute(key) => {
            RequestMap::Session.emit(pool, code, helpers)?;
            key
        }
        Value::ApplicationAttribute(key) => {
            RequestMap::Application.emit(pool, code, helpers)?;
            key
        }
        _ => anyhow::bail!("unsupported EL assignment target"),
    };
    code.op(&[0x5f], 2, 2)?;
    key.emit(pool, code, helpers)?;
    code.op(&[0x5f], 2, 2)?;
    interface(code, pool.member(11, "java/util/Map", "put", PUT)?, 3, 1)?;
    code.op(&[0x57], 1, 0)
}

// Resolve an unqualified name in scope order at the time of assignment.
// New names go in page scope. The other scopes keep Servlet callbacks.
fn assign_attribute(pool: &mut Pool, session: bool) -> Result<Member> {
    let mut code = Code::default();
    let locals = [page_map::VIEW, REQ, "java/lang/String", "java/lang/Object"]
        .map(|name| pool.class(name).map(VerificationType::Object))
        .into_iter()
        .collect::<Result<Vec<_>>>()?;
    let store_page = |pool: &mut Pool| -> Result<Code> {
        let mut block = Code::default();
        block.op(&[0x2a, 0x2c, 0x2d], 0, 3)?;
        block.indexed(0xb6, pool.member(10, page_map::VIEW, "assign", PUT)?, 3, 1)?;
        block.op(&[0x57, 0xb1], 1, 0)?;
        Ok(block)
    };
    code.op(&[0x2a, 0x2c], 0, 2)?;
    page_map::get(pool, &mut code)?;
    functions::skip(&mut code, 0xc6, &locals, store_page(pool)?)?;
    for scope in [Scope::Request, Scope::Session, Scope::Application] {
        if scope == Scope::Session && !session {
            continue;
        }
        let owner = scopes::receiver(pool, &mut code, scope)?;
        code.op(&[0x2c], 0, 1)?;
        interface(
            &mut code,
            pool.member(
                11,
                owner,
                "getAttribute",
                "(Ljava/lang/String;)Ljava/lang/Object;",
            )?,
            2,
            1,
        )?;
        let mut block = Code::default();
        scopes::receiver(pool, &mut block, scope)?;
        block.op(&[0x2c, 0x2d], 0, 2)?;
        interface(
            &mut block,
            pool.member(
                11,
                owner,
                "setAttribute",
                "(Ljava/lang/String;Ljava/lang/Object;)V",
            )?,
            3,
            0,
        )?;
        block.op(&[0xb1], 0, 0)?;
        functions::skip(&mut code, 0xc6, &locals, block)?;
    }
    code.append(store_page(pool)?)?;
    Ok(Member {
        name: "assignAttribute".into(),
        descriptor: ASSIGN.into(),
        access: PRIVATE | STATIC,
        body: Some(code.body(4, vec![], vec![])?),
        annotations: Default::default(),
        exceptions: vec![],
        parameters: vec![],
        signature: None,
    })
}

const MEMBER: &str = "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)V";
// Caller leaves the original RHS below the arguments. Only the compiled
// application's setter dispatch needs to be local to this servlet.
fn assign_member(pool: &mut Pool, owner: &str) -> Result<Member> {
    let mut code = Code::default();
    let locals = [VerificationType::Object(pool.class("java/lang/Object")?); 3];
    code.op(&[0x2b, 0x2c, 0x2a], 0, 3)?;
    code.indexed(
        0xb8,
        pool.member(
            10,
            "javawc/internal/ElIndex",
            "tryAssign",
            "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Z",
        )?,
        3,
        1,
    )?;
    code.op(&[0x99, 0, 4], 1, 0)?;
    code.op(&[0xb1], 0, 0)?;
    frame(&mut code, &locals);
    code.op(&[0x2b, 0x2c], 0, 2)?;
    code.indexed(
        0xb8,
        pool.member(
            10,
            "java/lang/String",
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
        )?,
        1,
        1,
    )?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(
        0xb8,
        pool.member(
            10,
            owner,
            "writeProperty",
            "(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/Object;)Ljava/lang/Object;",
        )?,
        3,
        1,
    )?;
    code.op(&[0x57, 0xb1], 1, 0)?;
    Ok(Member {
        name: "assignMember".into(),
        descriptor: MEMBER.into(),
        access: PRIVATE | STATIC,
        body: Some(code.body(3, vec![], vec![])?),
        annotations: Default::default(),
        exceptions: vec![],
        parameters: vec![],
        signature: None,
    })
}
