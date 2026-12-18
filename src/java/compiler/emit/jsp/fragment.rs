//! Keep the page's local layout in a separate render method. The adapter
//! captures the live scope objects, while invoke supplies the current writer.
use super::{
    Code, Helpers, Part, Pool, Sink, VerificationType as Type, closure::member, finish_class,
};
use crate::java::classfile::{FINAL, PRIVATE, PUBLIC, SYNTHETIC};
use anyhow::{Result, bail, ensure};

const BASE: &str = "javawc/internal/CompiledFragment";
const WRITER: usize = 3;

pub(super) fn create(
    parts: &[Part],
    classic: bool,
    pool: &mut Pool,
    caller: &mut Code,
    h: &mut Helpers<'_>,
    locals: &[Type],
    max_locals: &mut u16,
) -> Result<()> {
    ensure!(locals.len() < 255, "too many locals in JSP tag body");
    let parent = locals.len() as u16;
    caller.op(&[0x59], 1, 2)?;
    caller.local(0x3a, parent, 1, 0)?;
    *max_locals = (*max_locals).max(parent + 1);
    let mut state = locals.to_vec();
    state[WRITER] = Type::Object(pool.class("jakarta/servlet/jsp/JspWriter")?);
    state.push(Type::Object(pool.class(if classic {
        "jakarta/servlet/jsp/tagext/Tag"
    } else {
        "jakarta/servlet/jsp/tagext/SimpleTag"
    })?));
    let mut body = Code::default();
    let mut max = parent + 1;
    let previous = h.fragment_parent.replace((parent, classic));
    let continues = super::render(pool, &mut body, h, parts, &state, &mut max, Sink::Response)?;
    h.fragment_parent = previous;
    if continues {
        body.op(&[0xb1], 0, 0)?;
    }

    let name = format!("{}$Fragment{}", h.name, h.methods.len());
    let target = format!("fragment{}", h.methods.len());
    let mut desc = String::from("(");
    let mut ctor = String::from("(");
    let mut cp = Pool::default();
    let mut fields = Vec::new();
    let mut init = Code::default();
    let mut invoke = Code::default();
    init.op(&[0x2a], 0, 1)?;
    // Omitting the writer cancels the extra receiver slot after slot 3.
    init.local(0x19, h.page_map.expect("tag context") + 2, 0, 1)?;
    init.indexed(
        0xb7,
        cp.member(10, BASE, "<init>", "(Ljavawc/internal/TagContext;)V")?,
        2,
        0,
    )?;
    caller.indexed(0xbb, pool.class(&name)?, 0, 1)?;
    caller.op(&[0x59], 1, 2)?;
    for (i, ty) in state.iter().enumerate() {
        let (load, d) = match ty {
            Type::Object(index) => (0x19, pool.class_descriptor(*index)?),
            Type::Integer => (0x15, "I".to_owned()),
            _ => bail!("unsupported local in JSP tag body at slot {i}"),
        };
        if i != 0 {
            desc.push_str(&d);
        }
        if i == WRITER {
            invoke.op(&[0x2b], 0, 1)?;
            continue;
        }
        ctor.push_str(&d);
        let key = format!("v{i}");
        fields.push(member(&key, &d, PRIVATE | FINAL, None)?);
        let field = cp.member(9, &name, &key, &d)?;
        caller.local(load, i as u16, 0, 1)?;
        init.op(&[0x2a], 0, 1)?;
        init.local(load, fields.len() as u16, 0, 1)?;
        init.indexed(0xb5, field, 2, 0)?;
        invoke.op(&[0x2a], 0, 1)?;
        invoke.indexed(0xb4, field, 1, 1)?;
    }
    desc.push_str(")V");
    ctor.push_str(")V");
    h.methods.push(member(
        &target,
        &desc,
        FINAL | SYNTHETIC,
        Some((body, max)),
    )?);
    let count = state.len() as u16;
    caller.indexed(0xb7, pool.member(10, &name, "<init>", &ctor)?, count, 0)?;
    init.op(&[0xb1], 0, 0)?;
    invoke.indexed(0xb6, cp.member(10, h.name, &target, &desc)?, count, 0)?;
    invoke.op(&[0xb1], 0, 0)?;
    let methods = [
        member("<init>", &ctor, PUBLIC, Some((init, count)))?,
        member(
            "render",
            "(Ljakarta/servlet/jsp/JspWriter;)V",
            PUBLIC,
            Some((invoke, 2)),
        )?,
    ];
    let bytes = finish_class(cp, &name, BASE, h.release, &fields, &methods)?;
    h.generated.insert(name, bytes);
    Ok(())
}
