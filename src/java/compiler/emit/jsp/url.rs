//! Compile URL and redirect bodies in source order. The nearest enclosing
//! URL owns the parameter buffer, even inside a condition or iteration.
use super::*;

pub(super) const RUNTIME: &str = "javawc/internal/ArchiveDefaultServlet";
const STRING: &str = "java/lang/String";
const BUILDER: &str = "java/lang/StringBuilder";
pub(crate) const PARAM_DESC: &str =
    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;";
pub(crate) const URL_DESC: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ZLjakarta/servlet/http/HttpServletResponse;)Ljava/lang/String;";

pub(crate) struct Url {
    pub value: Value,
    pub context: Option<Value>,
    pub var: Option<(String, Option<Scope>)>,
    pub redirect: bool,
    pub import: Option<Import>,
}

impl Url {
    pub(super) fn emit(
        &self,
        body: &[Part],
        pool: &mut Pool,
        code: &mut Code,
        helpers: &mut Helpers<'_>,
        locals: &[VerificationType],
        max_locals: &mut u16,
        sink: Sink,
    ) -> Result<bool> {
        let base = u16::try_from(locals.len())?;
        let reader = self.import.as_ref().is_some_and(|i| i.reader);
        let params = !reader && !body.is_empty();
        let query = base
            .checked_add(if self.import.is_some() { 3 } else { 2 })
            .ok_or_else(|| anyhow::anyhow!("too many JSP locals"))?;
        *max_locals = (*max_locals).max(u16::try_from(usize::from(query) + 1)?);
        self.value.emit(pool, code, helpers)?;
        code.local(0x3a, base, 1, 0)?;
        if let Some(context) = &self.context {
            context.emit(pool, code, helpers)?;
        } else if self.import.is_some() {
            code.op(&[0x01], 0, 1)?;
        } else {
            code.op(&[0x2b], 0, 1)?;
            interface(
                code,
                pool.member(11, REQ, "getContextPath", "()Ljava/lang/String;")?,
                1,
                1,
            )?;
        }
        code.local(0x3a, base + 1, 1, 0)?;
        let mut state = locals.to_vec();
        state.extend([VerificationType::Object(pool.class(STRING)?); 2]);
        if let Some(import) = &self.import {
            if let Some(encoding) = &import.encoding {
                encoding.emit(pool, code, helpers)?;
            } else {
                literal(pool, code, "")?;
            }
            code.local(0x3a, base + 2, 1, 0)?;
            state.push(VerificationType::Object(pool.class(STRING)?));
            imports::validate(pool, code, &state, base, self.context.is_some())?;
        }
        if params {
            let builder = pool.class(BUILDER)?;
            state.push(VerificationType::Object(builder));
            code.indexed(0xbb, builder, 0, 1)?;
            code.op(&[0x59], 1, 2)?;
            code.indexed(0xb7, pool.member(10, BUILDER, "<init>", "()V")?, 1, 0)?;
            code.local(0x3a, query, 1, 0)?;
            let outer = helpers.query.replace(query);
            let output = if self.import.is_some() {
                sink
            } else {
                Sink::Discard
            };
            let continues = render(pool, code, helpers, body, &state, max_locals, output)?;
            helpers.query = outer;
            if !continues {
                return Ok(false);
            }
        }
        if self.import.is_none() || params {
            code.local(0x19, base, 0, 1)?;
            if self.import.is_some() {
                literal(pool, code, "")?;
            } else {
                code.local(0x19, base + 1, 0, 1)?;
            }
            if params {
                code.local(0x19, query, 0, 1)?;
                code.indexed(
                    0xb6,
                    pool.member(10, BUILDER, "toString", "()Ljava/lang/String;")?,
                    1,
                    1,
                )?;
            } else {
                code.op(&[0x01], 0, 1)?;
            }
            let explicit = self.context.is_some() && self.import.is_none();
            code.op(&[if explicit { 0x04 } else { 0x03 }, 0x2c], 0, 2)?;
            let name = if self.import.is_some() {
                "jstlImportUrl"
            } else if self.redirect {
                "jstlRedirect"
            } else {
                "jstlUrl"
            };
            code.indexed(0xb8, pool.member(10, RUNTIME, name, URL_DESC)?, 5, 1)?;
            code.local(0x3a, base, 1, 0)?;
        }
        if let Some(import) = &self.import {
            imports::acquire(pool, code, helpers, &state, base, self, reader)?;
            if import.reader {
                let key = &self.var.as_ref().expect("validated varReader").0;
                return imports::reader(key, body, pool, code, helpers, locals, max_locals, sink);
            }
        }
        if self.redirect {
            code.op(&[0x2c], 0, 1)?;
            code.local(0x19, base, 0, 1)?;
            interface(
                code,
                pool.member(11, RES, "sendRedirect", "(Ljava/lang/String;)V")?,
                2,
                0,
            )?;
            imports::close_before_return(pool, code, helpers)?;
            code.op(&[0xb1], 0, 0)?;
            return Ok(false);
        }
        if let Some((key, scope)) = &self.var {
            helpers.variable(pool, code, locals, key, *scope, Some(&Value::Saved(base)))?;
        } else {
            sink.load(code)?;
            code.local(0x19, base, 0, 1)?;
            sink.write(pool, code)?;
        }
        Ok(true)
    }
}

pub(super) fn parameter(
    name: &Value,
    value: Option<&Value>,
    body: &[Part],
    pool: &mut Pool,
    code: &mut Code,
    helpers: &mut Helpers<'_>,
    locals: &[VerificationType],
    max_locals: &mut u16,
) -> Result<()> {
    let query = helpers.query.expect("validated parameter parent");
    let slot = u16::try_from(locals.len())?;
    *max_locals = (*max_locals).max(u16::try_from(locals.len() + 2)?);
    name.emit(pool, code, helpers)?;
    code.local(0x3a, slot, 1, 0)?;
    if let Some(value) = value {
        value.emit(pool, code, helpers)?;
    } else {
        let mut state = locals.to_vec();
        state.push(VerificationType::Object(pool.class(STRING)?));
        capture::trimmed(body, pool, code, helpers, &state, max_locals)?;
    }
    code.local(0x3a, slot + 1, 1, 0)?;
    code.local(0x19, query, 0, 1)?;
    code.local(0x19, slot, 0, 1)?;
    code.local(0x19, slot + 1, 0, 1)?;
    code.op(&[0x2c], 0, 1)?;
    interface(
        code,
        pool.member(11, RES, "getCharacterEncoding", "()Ljava/lang/String;")?,
        1,
        1,
    )?;
    code.indexed(
        0xb8,
        pool.member(10, RUNTIME, "jstlParameter", PARAM_DESC)?,
        3,
        1,
    )?;
    Sink::Buffer(query).write(pool, code)
}
