//! Scalar replacement and conditional materialization of final two-field objects.
//! Match after ordinary lowering so verification, access checks and class
//! initialization are retained. Leave placeholders for source mapping.
use super::*;
use crate::java::classfile::{FINAL, STATIC, SYNCHRONIZED};

type Instruction = (usize, Op);

struct ComponentField {
    symbol: MethodRef,
    kind: Value,
}

fn fields(file: &ClassFile, descriptor: &str) -> Option<[ComponentField; 2]> {
    if file.access & FINAL == 0
        || file.super_class.as_deref() != Some("java/lang/Object")
        || !file.interfaces.is_empty()
        || file.methods.iter().any(|m| m.name == "finalize")
    {
        return None;
    }
    let ctor = file
        .methods
        .iter()
        .find(|m| m.name == CONSTRUCTOR && m.descriptor == descriptor)?;
    let body = ctor.code.as_ref()?;
    if ctor.access & (STATIC | SYNCHRONIZED) != 0
        || !body.handlers.is_empty()
        || body.bytes.len() > 32
    {
        return None;
    }
    let ops = decode::instructions(file, &body.bytes).ok()?;
    let [
        (_, Op::Load(Value::Ref(_), 0)),
        (
            _,
            Op::Call {
                kind: CallKind::Special,
                method,
                interface: false,
                ..
            },
        ),
        (_, Op::Load(Value::Ref(_), 0)),
        (_, Op::Load(first_kind, 1)),
        (
            _,
            Op::Field {
                field: first,
                write: true,
                is_static: false,
                ..
            },
        ),
        (_, Op::Load(Value::Ref(_), 0)),
        (_, Op::Load(second_kind, second_slot)),
        (
            _,
            Op::Field {
                field: second,
                write: true,
                is_static: false,
                ..
            },
        ),
        (_, Op::Return(None)),
    ] = ops.as_slice()
    else {
        return None;
    };
    if method.class != "java/lang/Object"
        || method.name != CONSTRUCTOR
        || method.descriptor != "()V"
        || first == second
        || *second_slot != 1 + first_kind.slots() as u16
        || descriptor != format!("({}{})V", first.descriptor, second.descriptor)
        || file
            .fields
            .iter()
            .filter(|f| f.access & STATIC == 0)
            .count()
            != 2
    {
        return None;
    }
    for (field, kind) in [(first, first_kind), (second, second_kind)] {
        let expected = match field.descriptor.as_str() {
            "I" => Value::Int,
            "J" => Value::Long,
            "F" => Value::Float,
            "D" => Value::Double,
            desc if desc.starts_with(['L', '[']) => Value::Ref(OBJECT),
            _ => return None,
        };
        if field.class != file.name
            || expected != *kind
            || !file.fields.iter().any(|f| {
                f.name == field.name
                    && f.descriptor == field.descriptor
                    && f.access & (FINAL | STATIC) == FINAL
            })
        {
            return None;
        }
    }
    Some([
        ComponentField {
            symbol: first.clone(),
            kind: *first_kind,
        },
        ComponentField {
            symbol: second.clone(),
            kind: *second_kind,
        },
    ])
}

// The receiver is exact, its class has already been initialized and the
// original call has passed access and linkage checks. Require the whole
// body to be a direct read. In particular, do not drop a monitor or a
// user-defined null check, conversion or callback.
fn getter(file: &ClassFile, target: &MethodRef, fields: &[ComponentField; 2]) -> Option<usize> {
    let method = file
        .methods
        .iter()
        .find(|m| m.name == target.name && m.descriptor == target.descriptor)?;
    let body = method.code.as_ref()?;
    if method.access & (STATIC | SYNCHRONIZED) != 0
        || !body.handlers.is_empty()
        || body.bytes.len() > 8
    {
        return None;
    }
    let ops = decode::instructions(file, &body.bytes).ok()?;
    let [
        (_, Op::Load(Value::Ref(_), 0)),
        (
            _,
            Op::Field {
                field,
                write: false,
                is_static: false,
                ..
            },
        ),
        (_, Op::Return(Some(kind))),
    ] = ops.as_slice()
    else {
        return None;
    };
    fields.iter().position(|f| {
        !f.kind.is_reference()
            && f.symbol == *field
            && f.kind == *kind
            && target.descriptor.strip_prefix("()") == Some(field.descriptor.as_str())
    })
}

// Only the fallthrough of a forward branch can enter this region. Materialize
// once on that edge, then let all subsequent uses read the ordinary reference.
pub(super) struct Materialize {
    class: u32,
    ctor: u32,
    base: u32,
    local: u32,
}

impl Materialize {
    pub(super) fn emit(self, code: &mut Instructions) {
        code.extend([
            W::StructNewDefault(self.class),
            W::LocalSet(self.local),
            W::LocalGet(self.local),
            W::LocalGet(self.base),
            W::LocalGet(self.base + 1),
            W::Call(self.ctor),
        ]);
    }
}

fn exclusive_edge(ops: &[Instruction], next: usize, last: usize) -> bool {
    let (_, Op::Branch { target, .. }) = &ops[next - 1] else {
        return false;
    };
    let first = ops[next].0;
    let end = ops[last].0;
    if *target <= end {
        return false;
    }
    // No other entry (including a back edge to the allocation), and no
    // jump past the materialization from outside the guarded region.
    !ops.iter().enumerate().any(|(source, (_, op))| {
        op.targets().any(|dest| {
            dest == first || (dest > first && dest <= end && !(next..=last).contains(&source))
        })
    })
}

pub(super) fn replace<R: Read + Seek>(
    ops: &[Instruction],
    start: usize,
    offsets: &[usize],
    analysis: &mut lifetime::Analysis,
    link: &Linker<R>,
    locals: &mut Locals,
    code: &mut [W<'static>],
) -> Vec<Materialize> {
    let mut pending = Vec::new();
    for (i, (_, op)) in ops[start..start + offsets.len() - 1].iter().enumerate() {
        if let Op::New { name, .. } = op
            && let Some(plan) = replace_site(
                ops,
                start + i,
                &offsets[i..],
                name,
                link,
                locals,
                code,
                analysis.get(ops[start + i].0),
            )
        {
            pending.push(plan);
        }
    }
    pending
}

// Return the work that remains for the successor block. Fully eliminated
// allocations, like unmodified sites, require no deferred instructions.
fn replace_site<R: Read + Seek>(
    ops: &[Instruction],
    site: usize,
    offsets: &[usize],
    name: &str,
    link: &Linker<R>,
    locals: &mut Locals,
    code: &mut [W<'static>],
    diagnostic: Option<&mut lifetime::Site>,
) -> Option<Materialize> {
    let block = &ops[site..site + offsets.len() - 1];
    let at = |i: usize| &code[offsets[i]..offsets[i + 1]];
    let [W::Call(_), W::StructNewDefault(class)] = at(0) else {
        return None;
    };
    if link.arena_class(*class).is_some() {
        return None;
    }
    if block.len() < 8
        || !matches!(at(1),
        [W::LocalSet(a), W::LocalGet(b), W::LocalGet(c)] if a == b && b == c)
        || !matches!(
            block[1].1,
            Op::Duplicate {
                width: 1,
                beneath: 0
            }
        )
    {
        return None;
    }
    let mut call = 2;
    while let Some((_, Op::Load(_, _) | Op::Null | Op::Constant(_) | Op::Numeric { .. })) =
        block.get(call)
    {
        call += 1;
    }
    let [
        (
            _,
            Op::Call {
                kind: CallKind::Special,
                method,
                interface: false,
                ..
            },
        ),
        (_, Op::Store(Value::Ref(_), slot)),
        ..,
    ] = &block[call..]
    else {
        return None;
    };
    let [W::Call(target)] = at(call) else {
        return None;
    };
    if method.class != name
        || method.name != CONSTRUCTOR
        || !link.direct_method(*target, method)
        || link.classes.defined_identity(*class).is_some()
    {
        return None;
    }
    let [W::LocalSet(local)] = at(call + 1) else {
        return None;
    };
    let (class_id, ctor, local) = (*class, *target, *local);
    let file = link.classes.file(*class)?;
    let fields = fields(&file, &method.descriptor)?;
    let mut reads = Vec::new();
    let mut last_external = None;
    // Require one definition. Every reference use outside this block
    // must be dominated by the same conditional materialization.
    for (index, (_, op)) in ops.iter().enumerate() {
        match op {
            Op::Store(_, id) if id == slot && index != site + call + 1 => return None,
            Op::Load(Value::Ref(_), id) if id == slot => {
                let i = index.checked_sub(site)?;
                if i >= block.len() {
                    last_external = Some(index);
                    continue;
                }
                if i <= call + 1 {
                    return None;
                }
                if !matches!(at(i), [W::LocalGet(_)]) {
                    return None;
                }
                let field = match (&block.get(i + 1)?.1, at(i + 1)) {
                    (
                        Op::Field {
                            field,
                            write: false,
                            is_static: false,
                            ..
                        },
                        [
                            W::RefCastNonNull(_),
                            W::StructGet {
                                struct_type_index, ..
                            },
                        ],
                    ) if struct_type_index == class => {
                        fields.iter().position(|f| f.symbol == *field)?
                    }
                    (
                        Op::Call {
                            kind: CallKind::Virtual,
                            method,
                            interface: false,
                            ..
                        },
                        [W::Call(target)],
                    ) if method.class == name
                        && (link.exact_virtual_method(*target, *class, method)
                            || link.direct_method(*target, method)) =>
                    {
                        getter(&file, method, &fields)?
                    }
                    _ => return None,
                };
                reads.push((i, field));
            }
            _ => {}
        }
    }
    if reads.is_empty() {
        return None;
    }
    if let Some(last) = last_external {
        let next = site + block.len();
        // Keep reference components local to a single block so their
        // temporary roots can be cleared immediately after the final read.
        if fields.iter().any(|f| f.kind.is_reference())
            || local < locals.params
            || !exclusive_edge(ops, next, last)
        {
            return None;
        }
        // Do not move allocation across observable work or a throwing
        // operation. Each field access here must be one of our proven reads.
        for (pos, (_, op)) in block
            .iter()
            .enumerate()
            .take(block.len() - 1)
            .skip(call + 2)
        {
            match op {
                Op::Load(Value::Int, _)
                | Op::Store(Value::Int, _)
                | Op::Increment(..)
                | Op::Constant(crate::java::classfile::Number::Int(_))
                | Op::Numeric {
                    left: Value::Int,
                    output: Value::Int,
                    ..
                } => {}
                Op::Load(Value::Ref(_), id) if id == slot => {}
                Op::Field { .. } | Op::Call { .. } if reads.iter().any(|(i, _)| i + 1 == pos) => {}
                _ => return None,
            }
        }
    }
    let mut last_read = [None; 2];
    for &(i, field) in &reads {
        last_read[field] = Some(i);
    }
    let needed = last_read.map(|last| last.is_some() || last_external.is_some());
    if let Some(info) = diagnostic {
        let last = reads.last()?.0;
        info.scalar("scalar_object", block[last + 1].0);
        info.fields = fields
            .iter()
            .zip(needed)
            .filter(|(_, keep)| *keep)
            .map(|(f, _)| f.symbol.name.clone())
            .collect();
        if last_external.is_some() {
            info.decision = "conditional_object";
            info.materialize_at = Some(ops[site + block.len()].0);
            info.max_live_objects = None;
            info.reference_uses = ops[site + block.len()..]
                .iter()
                .filter_map(|(pc, op)| {
                    matches!(op, Op::Load(Value::Ref(_), id) if id == slot).then_some(*pc)
                })
                .collect();
        }
    }
    let base = locals.params + locals.extra.len() as u32;
    // Evaluate both arguments in order, then immediately discard components
    // that have no consumer. A dead reference must not become a new GC root.
    code[offsets[0] + 1..offsets[2]].fill(W::Nop);
    let mut slots = [base; 2];
    for (i, component) in fields.iter().enumerate() {
        slots[i] = locals.params + locals.extra.len() as u32;
        code[offsets[call + 1 - i]] = if needed[i] {
            locals.extra.push(component.kind.wasm());
            W::LocalSet(slots[i])
        } else {
            W::Drop
        };
    }
    for (i, field) in reads {
        code[offsets[i]] = W::LocalGet(slots[field]);
        let get = &mut code[offsets[i + 1]..offsets[i + 2]];
        get.fill(W::Nop);
        if fields[field].kind.is_reference() && last_read[field] == Some(i) {
            get[0] = W::RefNull(NULL_REF);
            get[1] = W::LocalSet(slots[field]);
        }
    }
    last_external.map(|_| {
        // Drop the previous iteration's root even when this one never escapes.
        code[offsets[0] + 1] = W::RefNull(NULL_REF);
        code[offsets[0] + 2] = W::LocalSet(local);
        Materialize {
            class: class_id,
            ctor,
            base,
            local,
        }
    })
}
