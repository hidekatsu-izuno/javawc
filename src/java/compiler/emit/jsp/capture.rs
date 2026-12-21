//! Render tag bodies in the current servlet frame, sharing page variables.
//! Only the output destination changes when entering a nested body.
use super::*;

const BUILDER: &str = "java/lang/StringBuilder";

#[derive(Clone, Copy)]
pub(super) enum Sink {
    Response,
    Discard,
    Buffer(u16),
}

impl Sink {
    pub(super) fn out(
        self,
        value: &Value,
        default: Option<&Value>,
        escape: &Value,
        saved_flag: Option<u16>,
        pool: &mut Pool,
        code: &mut Code,
        helpers: &mut Helpers<'_>,
    ) -> Result<()> {
        if matches!(self, Self::Discard) {
            code.op(&[0x01], 0, 1)?;
        } else {
            self.load(code)?;
        }
        value.emit_raw(pool, code, helpers)?;
        if let Some(default) = default {
            default.emit(pool, code, helpers)?;
        } else {
            code.op(&[0x01], 0, 1)?;
        }
        if let Some(slot) = saved_flag {
            code.local(0x15, slot, 0, 1)?;
        } else {
            escape.test(pool, code, helpers)?;
        }
        code.indexed(
            0xb8,
            pool.member(
                10,
                "javawc/internal/JstlFormat",
                "writeOut",
                "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/String;Z)V",
            )?,
            4,
            0,
        )
    }

    pub(super) fn load(self, code: &mut Code) -> Result<()> {
        match self {
            Self::Discard => Ok(()),
            Self::Response => code.op(&[0x2d], 0, 1),
            Self::Buffer(slot) => code.local(0x19, slot, 0, 1),
        }
    }

    pub(super) fn write(self, pool: &mut Pool, code: &mut Code) -> Result<()> {
        match self {
            Self::Discard => code.op(&[0x57], 1, 0),
            Self::Response => code.indexed(
                0xb6,
                pool.member(
                    10,
                    "jakarta/servlet/jsp/JspWriter",
                    "write",
                    "(Ljava/lang/String;)V",
                )?,
                2,
                0,
            ),
            Self::Buffer(_) => {
                code.indexed(
                    0xb6,
                    pool.member(
                        10,
                        BUILDER,
                        "append",
                        "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
                    )?,
                    2,
                    1,
                )?;
                code.op(&[0x57], 1, 0)
            }
        }
    }
}

impl Capture {
    pub(super) fn emit(
        &self,
        body: &[Part],
        pool: &mut Pool,
        code: &mut Code,
        helpers: &mut Helpers<'_>,
        locals: &[VerificationType],
        max_locals: &mut u16,
        sink: Sink,
    ) -> Result<()> {
        let slot = u16::try_from(locals.len())?;
        *max_locals = (*max_locals).max(u16::try_from(locals.len() + 1)?);
        let mut state = locals.to_vec();
        state.push(VerificationType::Object(pool.class("java/lang/Object")?));
        // Evaluate attributes before the body. In particular, a nested
        // c:set must not change the escape decision already made by c:out.
        let mut flag = None;
        if let Self::Output(value, escape) = self {
            if let Some(value) = value {
                value.emit_raw(pool, code, helpers)?;
            } else {
                code.op(&[0x01], 0, 1)?;
            }
            code.local(0x3a, slot, 1, 0)?;
            if !matches!(escape, Value::Boolean(_)) {
                *max_locals = (*max_locals).max(u16::try_from(locals.len() + 2)?);
                escape.test(pool, code, helpers)?;
                code.local(0x36, slot + 1, 1, 0)?;
                state.push(VerificationType::Integer);
                flag = Some(slot + 1);
            }
        }
        // A non-null value, including an empty string, suppresses the body.
        let skip = if matches!(self, Self::Output(Some(_), _)) {
            code.local(0x19, slot, 0, 1)?;
            code.op(&[0xc6, 0, 8], 1, 0)?;
            let skip = jump(code)?;
            frame(code, &state);
            Some(skip)
        } else {
            None
        };
        let body_locals = if flag.is_some() {
            state.as_slice()
        } else {
            locals
        };
        trimmed(body, pool, code, helpers, body_locals, max_locals)?;
        code.local(0x3a, slot, 1, 0)?;
        if let Some(skip) = skip {
            code.patch_jump(skip, skip + 1, code.position())?;
            frame(code, &state);
        }
        let saved = Value::Saved(slot);
        match self {
            Self::Set(key, scope) => {
                helpers.variable(pool, code, locals, key, *scope, Some(&saved))
            }
            Self::Output(Some(value), escape) if value.object_property() => {
                sink.out(&saved, None, escape, flag, pool, code, helpers)
            }
            Self::Output(_, escape) => {
                sink.load(code)?;
                saved.emit(pool, code, helpers)?;
                helpers.escape_xml(pool, code, escape, flag)?;
                sink.write(pool, code)
            }
        }
    }
}

// Tags with an explicit value still evaluate their bodies for side effects.
// A forward can end the whole service. The tag's unused trailing code then
// needs its own verifier frame, just like a captured body below.
pub(super) fn discarded(
    body: &[Part],
    pool: &mut Pool,
    code: &mut Code,
    helpers: &mut Helpers<'_>,
    locals: &[VerificationType],
    max_locals: &mut u16,
) -> Result<()> {
    if !render(pool, code, helpers, body, locals, max_locals, Sink::Discard)? {
        frame(code, locals);
    }
    Ok(())
}

pub(super) fn trimmed(
    body: &[Part],
    pool: &mut Pool,
    code: &mut Code,
    helpers: &mut Helpers<'_>,
    locals: &[VerificationType],
    max_locals: &mut u16,
) -> Result<()> {
    rendered(body, pool, code, helpers, locals, max_locals)?;
    code.indexed(
        0xb6,
        pool.member(10, "java/lang/String", "trim", "()Ljava/lang/String;")?,
        1,
        1,
    )
}

pub(super) fn rendered(
    body: &[Part],
    pool: &mut Pool,
    code: &mut Code,
    helpers: &mut Helpers<'_>,
    locals: &[VerificationType],
    max_locals: &mut u16,
) -> Result<()> {
    let slot = u16::try_from(locals.len())?;
    *max_locals = (*max_locals).max(u16::try_from(locals.len() + 1)?);
    // A single c:out can still stream a Reader. Bypassing the sink would
    // coerce the Reader to its object identity instead of consuming it.
    if let [Part::Expression(value)] = body
        && !matches!(value, Value::Output { value, .. } if value.object_property())
    {
        value.emit(pool, code, helpers)?;
    } else {
        let builder = pool.class(BUILDER)?;
        code.indexed(0xbb, builder, 0, 1)?;
        code.op(&[0x59], 1, 2)?;
        code.indexed(0xb7, pool.member(10, BUILDER, "<init>", "()V")?, 1, 0)?;
        code.local(0x3a, slot, 1, 0)?;
        let mut buffered = locals.to_vec();
        buffered.push(VerificationType::Object(builder));
        if !render(
            pool,
            code,
            helpers,
            body,
            &buffered,
            max_locals,
            Sink::Buffer(slot),
        )? {
            // An unconditional forward has returned from the whole page.
            // The unused conversion starts a separate verifier block.
            frame(code, &buffered);
        }
        code.local(0x19, slot, 0, 1)?;
        code.indexed(
            0xb6,
            pool.member(10, BUILDER, "toString", "()Ljava/lang/String;")?,
            1,
            1,
        )?;
    }
    Ok(())
}
