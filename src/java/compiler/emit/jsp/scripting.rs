//! A scriptlet can keep Java locals and control flow on the Java stack
//! while a generated method evaluates intervening EL and JSTL actions.
use super::*;

const PARAMETERS: &str = "(Ljakarta/servlet/http/HttpServletRequest;Ljakarta/servlet/http/HttpServletResponse;Ljakarta/servlet/jsp/JspWriter;Ljava/lang/Object;Ljava/lang/Object;Ljakarta/servlet/jsp/PageContext;Ljava/lang/Object;)";

pub(super) fn fragment(
    fragment: &ScriptFragment,
    pool: &mut Pool,
    helpers: &mut Helpers<'_>,
    service: &[VerificationType],
) -> Result<()> {
    // The script superclass is compiled from source. Keep generated
    // implementation types out of its class path and restore the service's
    // local types here before branching or writing any stack-map frames.
    let id = fragment.id;
    let parts = fragment.parts.as_slice();
    let count = if helpers.invocation.is_some() { 8 } else { 7 };
    let locals = &service[..count];
    let mut code = Code::default();
    // Slot 3 already has the declared JspWriter type. A buffered classic
    // tag supplies BodyContent here instead of the page's initial writer.
    for (slot, ty) in locals.iter().enumerate().skip(4) {
        let VerificationType::Object(class) = ty else {
            anyhow::bail!("invalid JSP script context slot {slot}")
        };
        code.local(0x19, slot as u16, 0, 1)?;
        code.indexed(0xc0, *class, 1, 1)?;
        code.local(0x3a, slot as u16, 1, 0)?;
    }
    let mut state = locals.to_vec();
    state[3] = VerificationType::Object(pool.class("jakarta/servlet/jsp/JspWriter")?);
    let mut descriptor = PARAMETERS.to_owned();
    let parent = helpers.fragment_parent;
    let xml = helpers.script_xml;
    if fragment.parent || fragment.xml || fragment.arguments != ScriptArguments::None {
        descriptor.pop();
        if state.len() == 7 {
            state.push(VerificationType::Object(pool.class("java/lang/Object")?));
        }
        if fragment.parent {
            descriptor.push_str("Ljakarta/servlet/jsp/tagext/Tag;");
            helpers.fragment_parent = Some((state.len() as u16, true));
            state.push(VerificationType::Object(
                pool.class("jakarta/servlet/jsp/tagext/Tag")?,
            ));
        }
        if fragment.xml {
            descriptor.push_str("Ljava/lang/Object;");
            helpers.script_xml = Some(state.len() as u16);
            state.push(VerificationType::Object(pool.class("java/lang/Object")?));
        }
        match fragment.arguments {
            ScriptArguments::None => {}
            ScriptArguments::Direct(count) => {
                for _ in 0..count {
                    descriptor.push_str("Ljava/lang/String;");
                    state.push(VerificationType::Object(pool.class("java/lang/String")?));
                }
            }
            ScriptArguments::TagFile => {
                descriptor.push_str("[Ljava/lang/Object;");
                state.push(VerificationType::Object(pool.class("[Ljava/lang/Object;")?));
            }
            ScriptArguments::TagAttribute { text } => {
                descriptor.push_str("Ljava/lang/Object;");
                state.push(VerificationType::Object(pool.class("java/lang/Object")?));
                if text {
                    descriptor.push_str("Ljava/lang/String;");
                    state.push(VerificationType::Object(pool.class("java/lang/String")?));
                }
            }
            ScriptArguments::Array => {
                descriptor.push_str("[Ljava/lang/String;");
                state.push(VerificationType::Object(pool.class("[Ljava/lang/String;")?));
            }
        }
        descriptor.push(')');
    }
    let saved = std::mem::take(&mut helpers.script_beans);
    // Keep the original local even if the initialization body replaces the
    // attribute. Re-reading the scope after rendering would lose that identity.
    let bean_slot = if let [Part::UseBean(name, _, _, ty, _)] = parts {
        let slot = u16::try_from(state.len())?;
        state.push(VerificationType::Object(pool.class(ty)?));
        helpers.script_beans.insert(name.clone(), slot);
        code.op(&[0x01], 0, 1)?;
        code.local(0x3a, slot, 1, 0)?;
        descriptor.push_str(&format!("L{ty};"));
        Some(slot)
    } else {
        descriptor.push_str(match &fragment.value {
            Some(ScriptValue::Raw(_) | ScriptValue::Loop(_) | ScriptValue::BeanLookup(..) | ScriptValue::Classic(_)) => {
                "Ljava/lang/Object;"
            }
            Some(ScriptValue::Attribute(_)) => "Ljava/lang/String;",
            Some(ScriptValue::Bound(_)) => "I",
            Some(ScriptValue::Test(_)) => "Z",
            None if fragment.control => "Z",
            None => "V",
        });
        None
    };
    let mut max_locals = u16::try_from(state.len())?.max(8);
    let outer = std::mem::replace(&mut helpers.script_control, fragment.control);
    if let Some(value) = &fragment.value {
        match value {
            ScriptValue::Attribute(value) => {
                match value.as_ref() {
                    ActionValue::Direct(value) => value.emit(pool, &mut code, helpers)?,
                    ActionValue::Body(body) => {
                        let value = attribute_body(body, pool, &mut code, helpers, &state, &mut max_locals)?;
                        value.emit(pool, &mut code, helpers)?;
                    }
                }
                code.op(&[0xb0], 1, 0)?;
            }
            ScriptValue::Raw(value) => {
                value.emit_raw(pool, &mut code, helpers)?;
                code.op(&[0xb0], 1, 0)?;
            }
            ScriptValue::Classic(handler) => {
                handler.prepare(pool, &mut code, helpers, &state, &mut max_locals)?;
                code.op(&[0xb0], 1, 0)?;
            }
            ScriptValue::BeanLookup(id, scope, class, ty) => {
                property::lookup_bean(id, *scope, class.as_deref(), ty, pool, &mut code, helpers)?;
                code.op(&[0xb0], 1, 0)?;
            }
            ScriptValue::Loop(spec) => {
                script_loop_methods(spec, pool, helpers)?;
                spec.cursor(pool, &mut code, helpers)?;
                code.op(&[0xb0], 1, 0)?;
            }
            ScriptValue::Test(test) => {
                test.test(pool, &mut code, helpers)?;
                code.op(&[0xac], 1, 0)?;
            }
            ScriptValue::Bound(bound) => {
                bound.emit_integer_argument(pool, &mut code, helpers)?;
                code.op(&[0xac], 1, 0)?;
            }
        }
    } else if render(
        pool,
        &mut code,
        helpers,
        parts,
        &state,
        &mut max_locals,
        Sink::Response,
    )? {
        if let Some(slot) = bean_slot {
            code.local(0x19, slot, 0, 1)?;
            code.op(&[0xb0], 1, 0)?;
        } else if fragment.control {
            code.op(&[0x03], 0, 1)?;
            code.op(&[0xac], 1, 0)?;
        } else {
            code.op(&[0xb1], 0, 0)?;
        }
    }
    helpers.script_control = outer;
    helpers.fragment_parent = parent;
    helpers.script_xml = xml;
    helpers.script_beans = saved;
    helpers.methods.push(closure::member(
        &format!("_unjwRender{id}"),
        &descriptor,
        crate::java::classfile::PROTECTED | crate::java::classfile::FINAL,
        Some((code, max_locals)),
    )?);
    Ok(())
}

// A successful forward or redirect must skip the service's final drain.
// Let Java unwind its finally clauses normally, without throwing a signal
// through user catch blocks. Resource cleanup happens before we report it.
pub(super) fn stop_page(pool: &mut Pool, code: &mut Code, helpers: &Helpers<'_>) -> Result<()> {
    imports::close_before_return(pool, code, helpers)?;
    if helpers.script_control {
        code.op(&[0x04], 0, 1)?;
        code.op(&[0xac], 1, 0)
    } else {
        code.op(&[0xb1], 0, 0)
    }
}

// The generated script superclass sees Object, never the internal status
// implementation. Bridge to the same per-page helpers used by ordinary tags.
fn script_loop_methods(spec: &Iteration, pool: &mut Pool, helpers: &mut Helpers<'_>) -> Result<()> {
    use super::iteration::{HAS, ITEM, STATUS_IMPL};
    use crate::java::classfile::{FINAL, PROTECTED};

    if spec.items.is_some() && !helpers.methods.iter().any(|m| m.name == "_unjwHas") {
        for (bridge, name, desc, ret) in [
            ("_unjwHas", "hasItem", HAS, 0xac),
            ("_unjwTake", "takeItem", ITEM, 0xb0),
            ("_unjwSkip", "discardItems", ITEM, 0xb0),
        ] {
            let mut code = Code::default();
            code.op(&[0x2b, 0x1c], 0, 2)?;
            helpers.call(pool, &mut code, name, desc, 2)?;
            code.op(&[ret], 1, 0)?;
            helpers.methods.push(closure::member(
                bridge,
                desc,
                PROTECTED | FINAL,
                Some((code, 3)),
            )?);
        }
    }
    if spec.status.is_some() && !helpers.methods.iter().any(|m| m.name == "_unjwNewStatus") {
        let mut code = Code::default();
        code.indexed(0xbb, pool.class(STATUS_IMPL)?, 0, 1)?;
        code.op(&[0x59, 0x2b, 0x2c, 0x2d], 1, 5)?;
        code.indexed(
            0xb7,
            pool.member(
                10,
                STATUS_IMPL,
                "<init>",
                "(Ljava/lang/Integer;Ljava/lang/Integer;Ljava/lang/Integer;)V",
            )?,
            4,
            0,
        )?;
        code.op(&[0xb0], 1, 0)?;
        helpers.methods.push(closure::member(
            "_unjwNewStatus",
            "(Ljava/lang/Integer;Ljava/lang/Integer;Ljava/lang/Integer;)Ljava/lang/Object;",
            PROTECTED | FINAL,
            Some((code, 4)),
        )?);
        let mut code = Code::default();
        code.op(&[0x2b], 0, 1)?;
        code.indexed(0xc0, pool.class(STATUS_IMPL)?, 1, 1)?;
        code.op(&[0x2c], 0, 1)?;
        for slot in 3..=6 {
            code.local(0x15, slot, 0, 1)?;
        }
        code.indexed(
            0xb6,
            pool.member(10, STATUS_IMPL, "update", "(Ljava/lang/Object;IIZZ)V")?,
            6,
            0,
        )?;
        code.op(&[0xb1], 0, 0)?;
        helpers.methods.push(closure::member(
            "_unjwUpdate",
            "(Ljava/lang/Object;Ljava/lang/Object;IIZZ)V",
            PROTECTED | FINAL,
            Some((code, 7)),
        )?);
    }
    Ok(())
}
