//! Emit handlers after rendering their bodies. The classfile handler order
//! gives nested catches and loop cleanup priority over the enclosing catch.
use super::super::classfile::ExceptionHandler;
use super::*;

pub(super) fn handler(
    pool: &mut Pool,
    code: &mut Code,
    locals: &[VerificationType],
    start: usize,
    end: usize,
) -> Result<()> {
    typed(pool, code, locals, start, end, "java/lang/Throwable")
}

pub(super) fn typed(
    pool: &mut Pool,
    code: &mut Code,
    locals: &[VerificationType],
    start: usize,
    end: usize,
    exception: &str,
) -> Result<()> {
    let class = pool.class(exception)?;
    let target = code.position();
    code.add_handlers(vec![ExceptionHandler {
        start,
        end,
        target,
        class,
        annotations: Default::default(),
    }]);
    code.add_frames(vec![StackMap {
        offset: target,
        locals: locals.to_vec(),
        stack: vec![VerificationType::Object(class)],
    }]);
    code.enter_block(1);
    Ok(())
}

pub(super) fn emit(
    var: Option<&str>,
    body: &[Part],
    pool: &mut Pool,
    code: &mut Code,
    helpers: &mut Helpers<'_>,
    locals: &[VerificationType],
    max_locals: &mut u16,
    sink: Sink,
) -> Result<()> {
    let start = code.position();
    let outer = std::mem::replace(&mut helpers.protected, true);
    let continues = render(pool, code, helpers, body, locals, max_locals, sink)?;
    helpers.protected = outer;
    let end = code.position();
    if continues && let Some(key) = var {
        code.op(&[0x01], 0, 1)?;
        helpers.store_page(pool, code, key)?;
    }
    if start == end {
        return Ok(());
    }
    let done = continues.then(|| jump(code)).transpose()?;
    handler(pool, code, locals, start, end)?;
    if let Some(key) = var {
        helpers.store_page(pool, code, key)?;
    } else {
        code.op(&[0x57], 1, 0)?;
    }
    if let Some(done) = done {
        code.patch_jump(done, done + 1, code.position())?;
        frame(code, locals);
        code.op(&[0x00], 0, 0)?;
    }
    Ok(())
}

// The normal path has already branched past this handler. Catch only the
// expected API failure and keep its identity for EL's exception.cause.
pub(super) fn wrap(
    pool: &mut Pool,
    code: &mut Code,
    locals: &[VerificationType],
    range: std::ops::Range<usize>,
    exception: &str,
    wrapper: &str,
) -> Result<()> {
    typed(pool, code, locals, range.start, range.end, exception)?;
    code.indexed(0xbb, pool.class(wrapper)?, 0, 1)?;
    // cause,new -> new,cause,new -> new,new,cause
    code.op(&[0x5a, 0x5f], 2, 3)?;
    code.indexed(
        0xb7,
        pool.member(10, wrapper, "<init>", "(Ljava/lang/Throwable;)V")?,
        2,
        0,
    )?;
    code.op(&[0xbf], 1, 0)
}
