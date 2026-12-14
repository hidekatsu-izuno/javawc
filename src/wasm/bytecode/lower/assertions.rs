//! Remove javac assertion regions after verification, before linking calls.
//! Keep original offsets for diagnostics and the surrounding exception table.
use super::*;
use crate::java::classfile::{FINAL, Number, STATIC, SYNTHETIC};

fn flag(class: &ClassFile, field: &MethodRef) -> bool {
    const MASK: u16 = STATIC | FINAL | SYNTHETIC;
    field.class == class.name
        && field.descriptor == "Z"
        && field.name.starts_with("$assertionsDisabled")
        && class
            .fields
            .iter()
            .any(|f| f.name == field.name && f.descriptor == "Z" && f.access & MASK == MASK)
}

fn ifne(op: &Op) -> Option<usize> {
    if let Op::Branch {
        target,
        comparison:
            Comparison::Int {
                unary: true,
                instruction: W::I32Ne,
            },
    } = op
    {
        Some(*target)
    } else {
        None
    }
}

// javac initializes the synthetic field to !TopLevel.class.desiredAssertionStatus().
// Keep the field and its write so reflective reads see the disabled state.
fn initializer(class: &ClassFile, ops: &[(usize, Op)]) -> bool {
    let [
        (_, Op::ClassLiteral { .. }),
        (
            _,
            Op::Call {
                kind: CallKind::Virtual,
                method,
                ..
            },
        ),
        (_, branch),
        (_, Op::Constant(Number::Int(1))),
        (_, Op::Jump(store)),
        (zero, Op::Constant(Number::Int(0))),
        (
            write,
            Op::Field {
                field,
                is_static: true,
                write: true,
                ..
            },
        ),
        ..,
    ] = ops
    else {
        return false;
    };
    method.class == "java/lang/Class"
        && method.name == "desiredAssertionStatus"
        && method.descriptor == "()Z"
        && ifne(branch) == Some(*zero)
        && store == write
        && flag(class, field)
}

fn isolated(ops: &[(usize, Op)], method: &Code, start: usize, end: usize) -> bool {
    let first = ops[start].0;
    let limit = ops[end].0;
    let inside = |target| first < target && target < limit;
    !method
        .handlers
        .iter()
        .any(|h| inside(h.target) || inside(h.start) || inside(h.end))
        && !ops[..start]
            .iter()
            .chain(&ops[end..])
            .any(|(_, op)| op.targets().any(inside))
        && ops[start..end]
            .iter()
            .all(|(_, op)| op.targets().all(|dest| first <= dest && dest <= limit))
}

pub(super) fn strip<R: Read + Seek>(
    class: &ClassFile,
    method: &Code,
    current: &MethodRef,
    ops: &mut [(usize, Op)],
    frames: &mut BTreeMap<usize, Frame>,
    link: &mut Linker<R>,
) -> bool {
    let mut removed = false;
    let mut i = 0;
    while i + 1 < ops.len() {
        let init = i == 0 && current.name == "<clinit>" && initializer(class, ops);
        let end = if init {
            6
        } else {
            let start = i;
            i += 1;
            let Op::Field {
                field,
                is_static: true,
                write: false,
                ..
            } = &ops[start].1
            else {
                continue;
            };
            if !field.name.starts_with("$assertionsDisabled") {
                continue;
            }
            let Some(target) = ifne(&ops[i].1) else {
                continue;
            };
            let Ok(end) = ops.binary_search_by_key(&target, |(pc, _)| *pc) else {
                continue;
            };
            if end < start + 6 {
                continue;
            }
            let [
                ..,
                (
                    _,
                    Op::Call {
                        kind: CallKind::Special,
                        method: ctor,
                        ..
                    },
                ),
                (_, Op::Throw),
            ] = &ops[start..end]
            else {
                continue;
            };
            if ctor.class != "java/lang/AssertionError"
                || ctor.name != CONSTRUCTOR
                || !ops[i + 1..end].iter().any(|(_, op)| {
                    matches!(op, Op::New { name, .. } if name == "java/lang/AssertionError")
                })
            {
                continue;
            }
            // Interface assertions may read a flag on a synthetic companion.
            if !flag(class, field)
                && !(field.class != class.name
                    && link
                        .classes
                        .load(&field.class)
                        .ok()
                        .and_then(|id| link.classes.file(id))
                        .is_some_and(|owner| owner.access & SYNTHETIC != 0 && flag(&owner, field)))
            {
                continue;
            }
            i = start;
            end
        };
        if !isolated(ops, method, i, end) {
            i += 1;
            continue;
        }
        let first = ops[i].0;
        let limit = ops[end].0;
        frames.retain(|&pc, _| pc <= first || pc >= limit);
        for (_, op) in &mut ops[i..end] {
            *op = Op::Nop;
        }
        if init {
            ops[i].1 = Op::Constant(Number::Int(1));
            frames.remove(&limit);
        }
        removed = true;
        i = end;
    }
    removed
}
