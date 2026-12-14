//! Recognize javac's single-resource return and rethrow paths. Only remove
//! the cleanup after checking the original handler frames and both calls.
use super::*;
use crate::java::classfile::{FINAL, PUBLIC, STATIC, SYNCHRONIZED};

fn close(op: &Op) -> Option<&MethodRef> {
    match op {
        Op::Call {
            kind: CallKind::Virtual,
            method,
            interface: false,
            ..
        } if method.name == "close" && method.descriptor == "()V" => Some(method),
        _ => None,
    }
}

pub(super) fn cleanup<R: Read + Seek>(
    method: &Code,
    ops: &[(usize, Op)],
    allocations: &BTreeMap<usize, Allocation>,
    link: &Linker<R>,
) -> Option<(usize, usize)> {
    let [body, cleanup] = method.handlers.as_slice() else {
        return None;
    };
    if body.class.as_deref() != Some("java/lang/Throwable")
        || cleanup.class != body.class
        || link.classes.shared_builtin_state()
    {
        return None;
    }
    let at = |pc| ops.binary_search_by_key(&pc, |(offset, _)| *offset).ok();
    let start = at(body.start)?;
    let end = at(body.end)?;
    let handler = at(body.target)?;
    if !(start < end && end < handler) {
        return None;
    }

    // The resource is the newly initialized object itself, not a parameter
    // that could be null. No jump can bypass its store or enter cleanup.
    let [
        (new_pc, Op::New { name, .. }),
        (
            _,
            Op::Duplicate {
                width: 1,
                beneath: 0,
            },
        ),
        args @ ..,
        (
            _,
            Op::Call {
                kind: CallKind::Special,
                method: ctor,
                interface: false,
                ..
            },
        ),
        (_, Op::Store(Value::Ref(_), slot)),
    ] = &ops[..start]
    else {
        return None;
    };
    if ctor.name != CONSTRUCTOR
        || ctor.class != *name
        || args.iter().any(|(_, op)| {
            !matches!(
                op,
                Op::Load(..) | Op::Constant(_) | Op::String(_) | Op::Null
            )
        })
        || ops[start..end].iter().any(|(_, op)| {
            op.ends_block()
                || matches!(op,
            Op::Store(ty, index) if *index <= *slot && usize::from(*slot - *index) < ty.slots())
        })
    {
        return None;
    }
    let [
        (_, Op::Load(Value::Ref(_), resource)),
        (_, normal),
        rest @ ..,
    ] = &ops[end..handler]
    else {
        return None;
    };
    if slot != resource
        || !matches!(
            rest,
            [(_, Op::Return(None))] | [(_, Op::Load(..)), (_, Op::Return(Some(_)))]
        )
    {
        return None;
    }
    let target = close(normal)?;
    let [
        (_, Op::Store(Value::Ref(_), primary)),
        (from, Op::Load(Value::Ref(_), retry)),
        (_, exceptional),
        (to, Op::Jump(rethrow)),
        (caught, Op::Store(Value::Ref(_), secondary)),
        (_, Op::Load(Value::Ref(_), receiver)),
        (_, Op::Load(Value::Ref(_), argument)),
        (
            _,
            Op::Call {
                kind: CallKind::Virtual,
                method: add,
                interface: false,
                ..
            },
        ),
        (resume, Op::Load(Value::Ref(_), thrown)),
        (_, Op::Throw),
    ] = &ops[handler..]
    else {
        return None;
    };
    if cleanup.start != *from
        || cleanup.end != *to
        || cleanup.target != *caught
        || resume != rethrow
        || primary == slot
        || retry != slot
        || primary != receiver
        || secondary != argument
        || primary != thrown
        || close(exceptional)? != target
        || add.class != "java/lang/Throwable"
        || add.name != "addSuppressed"
        || add.descriptor != "(Ljava/lang/Throwable;)V"
        || target.class != *name
    {
        return None;
    }

    let allocation = allocations.get(new_pc)?;
    if allocation.deferred || link.classes.defined_identity(allocation.class).is_some() {
        return None;
    }
    let file = link.classes.file(allocation.class)?;
    let declared = file
        .methods
        .iter()
        .find(|m| m.name == target.name && m.descriptor == target.descriptor)?;
    if declared.access & (STATIC | SYNCHRONIZED | PUBLIC) != PUBLIC
        || declared.code.as_ref()?.bytes != [0xb1]
        || (file.access | declared.access) & FINAL == 0
    {
        return None;
    }
    Some((end, handler))
}
