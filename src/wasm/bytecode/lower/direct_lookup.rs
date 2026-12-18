//! After verification, replace non-escaping symbolic lookups.
//! Preserve every original bytecode offset, including the argument and call.
use super::*;

fn descriptor(op: &Op) -> Option<String> {
    match op {
        Op::Field {
            field,
            write: false,
            is_static: true,
            ..
        } if field.name == "TYPE" && field.descriptor == "Ljava/lang/Class;" => Some(
            super::super::boxing::Primitive::by_wrapper(&field.class)?
                .descriptor()
                .to_owned(),
        ),
        Op::ClassLiteral { name, .. } if name.starts_with('[') => Some(name.clone()),
        Op::ClassLiteral { name, .. } => Some(format!("L{name};")),
        _ => None,
    }
}

pub(super) fn call(op: &Op, owner: &str, name: &str, desc: &str, is_static: bool) -> bool {
    matches!(op, Op::Call { kind, method, interface: false, .. }
        if matches!((kind, is_static), (CallKind::Static, true) | (CallKind::Virtual, false))
            && method.class == owner && method.name == name && method.descriptor == desc)
}

const HANDLE: &str = "Ljava/lang/invoke/MethodHandle;";

#[derive(PartialEq, Eq, Hash)]
pub(in crate::wasm::bytecode) struct Forward {
    pub(in crate::wasm::bytecode) helper: MethodRef,
    bindings: Vec<Binding>,
}

#[derive(PartialEq, Eq, Hash)]
struct Binding {
    argument: usize,
    descriptor_offset: usize,
    target: MethodRef,
    interface: bool,
    edits: Vec<(usize, usize)>,
}

fn replace_call(op: &mut Op, target: &MethodRef, is_virtual: bool, is_interface: bool) {
    let Op::Call {
        kind,
        method,
        interface,
        ..
    } = op
    else {
        unreachable!()
    };
    *kind = if is_virtual {
        CallKind::Virtual
    } else {
        CallKind::Static
    };
    *interface = is_interface;
    method.clone_from(target);
}

impl Forward {
    pub(in crate::wasm::bytecode) fn omitted_parameters(&self) -> u32 {
        self.bindings
            .iter()
            .fold(0, |mask, binding| mask | (1 << binding.argument))
    }

    // Positions refer to the original method, before any other rewrites.
    pub(super) fn apply(&self, ops: &mut [(usize, Op)]) {
        for binding in &self.bindings {
            for &(receiver, invoke) in &binding.edits {
                ops[receiver].1 = Op::Nop;
                replace_call(
                    &mut ops[invoke].1,
                    &binding.target,
                    false,
                    binding.interface,
                );
            }
        }
    }
}

struct Site {
    find: usize,
    arity: usize,
    target: MethodRef,
    virtual_descriptor: Option<String>,
}

impl Site {
    fn helper(
        &self,
        class: &ClassFile,
        method: &MethodRef,
        signature: &Signature,
        argument: usize,
    ) -> Option<Binding> {
        use crate::java::classfile::{INTERFACE, NATIVE, PRIVATE, STATIC, SYNCHRONIZED};
        if class.name != method.class
            || class.access & INTERFACE != 0
            || method.name.starts_with('<')
            || signature.params.len() > 32
        {
            return None;
        }
        // Wasm indexes arguments by value. JVM locals count long and double
        // twice, and the descriptor uses a variable number of bytes per type.
        let mut tail = method.descriptor.strip_prefix('(')?;
        let mut slot = 0;
        for _ in 0..argument {
            let ty = super::super::read_value(&mut tail, &mut |_| Ok(OBJECT)).ok()?;
            slot += ty.slots() as u16;
        }
        if !tail.starts_with(HANDLE) {
            return None;
        }
        let descriptor_offset = method.descriptor.len() - tail.len();
        let helper = class
            .methods
            .iter()
            .find(|m| m.name == method.name && m.descriptor == method.descriptor)?;
        if helper.access & (PRIVATE | STATIC | NATIVE | SYNCHRONIZED) != PRIVATE | STATIC {
            return None;
        }
        let body = helper.code.as_ref()?;
        if body.bytes.len() > 512 || !body.handlers.is_empty() {
            return None;
        }
        let ops = decode::instructions(class, &body.bytes).ok()?;
        if ops
            .iter()
            .any(|(_, op)| matches!(op, Op::Jsr { .. } | Op::Ret(_)))
        {
            return None;
        }
        // Only frame offsets matter here. Do not load any referenced classes.
        let frames = read_stack_maps(body, signature, &mut |tag, input| {
            if matches!(tag, 7 | 8) {
                input.u16()?;
            }
            Ok(Value::Ref(OBJECT))
        })
        .ok()?;
        let uses = local_uses(&ops).remove(&slot)?;
        if uses.writes != 0 || uses.reads.is_empty() {
            return None;
        }
        let mut edits = Vec::new();
        for receiver in uses.reads {
            if !matches!(ops[receiver].1, Op::Load(Value::Ref(_), index) if index == slot) {
                return None;
            }
            let (invoke, _) = self.invocation(&ops, receiver, &frames, None)?;
            edits.push((receiver, invoke));
        }
        Some(Binding {
            argument,
            descriptor_offset,
            target: self.target.clone(),
            interface: false,
            edits,
        })
    }

    // Verification establishes operand types. Track only the number of
    // values above the handle (a long or double is one value). No allowed
    // operation can duplicate, store or consume the receiver before invoke.
    fn invocation(
        &self,
        ops: &[(usize, Op)],
        receiver: usize,
        frames: &BTreeMap<usize, Frame>,
        caller: Option<&ClassFile>,
    ) -> Option<(usize, Option<Binding>)> {
        let mut start = receiver + 1;
        if self.virtual_descriptor.is_some() {
            // Keep the non-null Java receiver. Argument expressions may
            // only consume values above it, just as for the handle itself.
            let (offset, op) = ops.get(start)?;
            if !matches!(op, Op::Load(Value::Ref(_), 0)) || frames.contains_key(offset) {
                return None;
            }
            start += 1;
        }
        let mut depth = 0usize;
        for (index, (offset, op)) in ops.iter().enumerate().skip(start) {
            // A different path could supply another receiver or arguments.
            if frames.contains_key(offset) {
                return None;
            }
            let consumed = match op {
                Op::Load(..)
                | Op::Constant(_)
                | Op::Null
                | Op::String(_)
                | Op::ClassLiteral { .. } => 0,
                Op::Field {
                    write: false,
                    is_static,
                    ..
                } => usize::from(!is_static),
                Op::ArrayLength | Op::Cast { .. } => 1,
                Op::ArrayAccess { write: false, .. } | Op::Divide { .. } | Op::Compare(..) => 2,
                Op::Numeric { right, .. } => 1 + usize::from(right.is_some()),
                Op::Call { kind, method, .. } => {
                    if method.class == "java/lang/invoke/MethodHandle" {
                        return (depth == self.arity
                            && call(
                                op,
                                "java/lang/invoke/MethodHandle",
                                "invokeExact",
                                self.virtual_descriptor
                                    .as_deref()
                                    .unwrap_or(&self.target.descriptor),
                                false,
                            ))
                        .then_some((index, None));
                    }
                    // Parsing the shape must not resolve or initialize any classes.
                    let signature = Signature::parse(&method.descriptor, |_| Ok(OBJECT)).ok()?;
                    if signature.params.len() > depth
                        && self.virtual_descriptor.is_none()
                        && matches!(
                            op,
                            Op::Call {
                                kind: CallKind::Static,
                                interface: false,
                                ..
                            }
                        )
                    {
                        let argument = signature.params.len() - depth - 1;
                        return Some((
                            index,
                            Some(self.helper(caller?, method, &signature, argument)?),
                        ));
                    }
                    signature.result?;
                    signature.params.len() + usize::from(!matches!(kind, CallKind::Static))
                }
                _ => return None,
            };
            depth = depth.checked_sub(consumed)? + 1;
        }
        None
    }
}

fn recognize(ops: &[(usize, Op)]) -> Option<Site> {
    let [
        (_, lookup),
        (_, Op::ClassLiteral { name: owner, .. }),
        (_, Op::String(name)),
        (_, result),
        (_, next),
        ..,
    ] = ops
    else {
        return None;
    };
    if !call(
        lookup,
        "java/lang/invoke/MethodHandles",
        "lookup",
        "()Ljava/lang/invoke/MethodHandles$Lookup;",
        true,
    ) {
        return None;
    }
    let result = descriptor(result)?;
    let mut params = Vec::new();
    let mut factory = 4;
    if let Some(first) = descriptor(next) {
        params.push(first);
        factory += 1;
    }
    // javac emits a fresh Class[] for the remaining varargs. An explicit
    // Class[] may also specify the entire parameter list. No aliases escape.
    let array = literal_arrays::class_array(&ops[factory..]);
    let factory_type = match (params.is_empty(), array.is_some()) {
        (true, false) => "(Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
        (false, false) => "(Ljava/lang/Class;Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
        (true, true) => "(Ljava/lang/Class;[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
        (false, true) => {
            "(Ljava/lang/Class;Ljava/lang/Class;[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;"
        }
    };
    if let Some(entries) = array {
        factory += 2 + 4 * entries.len();
        for entry in entries {
            params.push(descriptor(entry)?);
        }
    }
    let desc = format!("({}){result}", params.concat());
    let lookup = &ops.get(factory + 1)?.1;
    let is_virtual = matches!(lookup, Op::Call {method, ..} if method.name == "findVirtual");
    if !call(
        &ops[factory].1,
        "java/lang/invoke/MethodType",
        "methodType",
        factory_type,
        true,
    ) || !call(
        lookup,
        "java/lang/invoke/MethodHandles$Lookup",
        if is_virtual {
            "findVirtual"
        } else {
            "findStatic"
        },
        "(Ljava/lang/Class;Ljava/lang/String;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/MethodHandle;",
        false,
    ) {
        return None;
    }
    let name = String::from_utf16(name).ok()?;
    if name.starts_with('<') {
        return None;
    }
    Some(Site {
        find: factory + 1,
        arity: params.len(),
        virtual_descriptor: is_virtual.then(|| format!("(L{owner};{}", &desc[1..])),
        target: MethodRef {
            class: owner.clone(),
            name,
            descriptor: desc,
        },
    })
}

#[derive(Default)]
struct Uses {
    writes: usize,
    reads: Vec<usize>,
}

// A non-parameter slot with one store has a unique definition on every
// verified path to a load, including loop back edges. Reject slot reuse.
fn local_uses(ops: &[(usize, Op)]) -> HashMap<u16, Uses> {
    let mut slots = HashMap::<u16, Uses>::new();
    for (i, (_, op)) in ops.iter().enumerate() {
        match op {
            Op::Load(_, slot) => slots.entry(*slot).or_default().reads.push(i),
            Op::Store(kind, slot) => {
                slots.entry(*slot).or_default().writes += 1;
                if kind.slots() == 2 {
                    slots.entry(*slot + 1).or_default().writes += 1;
                }
            }
            Op::Increment(slot, _) => slots.entry(*slot).or_default().writes += 1,
            _ => {}
        }
    }
    slots
}

pub(super) fn fold<R: Read + Seek>(
    class: &ClassFile,
    owner: u32,
    link: &mut Linker<R>,
    ops: &mut [(usize, Op)],
    frames: &BTreeMap<usize, Frame>,
    signature: &Signature,
    has_this: bool,
) -> HashMap<usize, u32> {
    let mut forwarded = HashMap::new();
    if class.name.starts_with("java/") {
        return forwarded;
    }
    let mut locals = None;
    let mut pending_calls = BTreeMap::<usize, Vec<(usize, Binding)>>::new();
    for i in 0..ops.len().saturating_sub(6) {
        if !matches!(&ops[i].1, Op::Call { method, .. } if method.name == "lookup") {
            continue;
        }
        let Some(site) = recognize(&ops[i..]) else {
            continue;
        };
        let is_virtual = site.virtual_descriptor.is_some();
        if is_virtual
            && (!has_this
                || site.target.class != class.name
                || locals
                    .get_or_insert_with(|| local_uses(ops))
                    .get(&0)
                    .is_some_and(|slot| slot.writes != 0))
        {
            continue;
        }
        let find = i + site.find;
        let stored = matches!(ops.get(find + 1), Some((_, Op::Store(Value::Ref(_), _))));
        let end = find + usize::from(stored);
        if frames.range(ops[i + 1].0..=ops[end].0).next().is_some() {
            continue;
        }
        let receivers = if let Op::Store(Value::Ref(_), slot) = ops[end].1 {
            if usize::from(slot) < signature.params.iter().map(|v| v.slots()).sum::<usize>() {
                continue;
            }
            let uses = &locals.get_or_insert_with(|| local_uses(ops))[&slot];
            if uses.writes != 1 || uses.reads.is_empty() {
                continue;
            }
            uses.reads.as_slice()
        } else {
            std::slice::from_ref(&find)
        };
        // Check all uses before editing any. One escape, adaptation, alias
        // or mismatched descriptor requires preserving the original handle.
        let Some(invocations) = receivers
            .iter()
            .map(|&r| site.invocation(ops, r, frames, Some(class)))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        let Some(is_interface) = link.fixed_method_lookup(owner, &site.target, is_virtual) else {
            continue;
        };
        if invocations.iter().any(|(index, binding)| {
            binding.is_some()
                && !matches!(&ops[*index].1, Op::Call { method, .. }
                if link.fixed_method_lookup(owner, method, false) == Some(false))
        }) {
            continue;
        }
        // Keep potentially failing class literals at the original bytecode
        // offsets. The verified factory shape has at most two consecutive
        // literals, each run followed by a now-dead operation to pop them.
        // A stored handle still needs a reference slot at later stack maps.
        let mut pending = 0;
        for (_, op) in &mut ops[i..=find] {
            if matches!(op, Op::ClassLiteral { name, .. } if name != &class.name
                && !matches!(name.as_str(), "java/lang/String" | "java/lang/Object"))
            {
                pending += 1;
            } else if pending != 0 {
                *op = Op::Drop(std::mem::take(&mut pending));
            } else {
                *op = Op::Nop;
            }
        }
        if stored {
            ops[find].1 = Op::Null;
        }
        for (&receiver, (invoke, binding)) in receivers.iter().zip(invocations) {
            if let Some(mut binding) = binding {
                // Keep the original stack shape until all handles passed to
                // this call have been analyzed, including repeated arguments.
                ops[receiver].1 = Op::Null;
                binding.interface = is_interface;
                pending_calls
                    .entry(invoke)
                    .or_default()
                    .push((receiver, binding));
            } else {
                if stored {
                    ops[receiver].1 = Op::Nop;
                }
                replace_call(&mut ops[invoke].1, &site.target, is_virtual, is_interface);
            }
        }
    }
    for (invoke, pending) in pending_calls {
        let mut bindings = Vec::with_capacity(pending.len());
        for (receiver, binding) in pending {
            ops[receiver].1 = Op::Nop;
            bindings.push(binding);
        }
        // Canonicalize by position so lookup order does not duplicate entries.
        bindings.sort_unstable_by_key(|binding| binding.argument);
        let (pc, Op::Call { method, .. }) = &mut ops[invoke] else {
            unreachable!()
        };
        let helper = method.clone();
        // Narrow only the Wasm call signature. Never resolve it as an overload.
        for binding in bindings.iter().rev() {
            let start = binding.descriptor_offset;
            method
                .descriptor
                .replace_range(start..start + HANDLE.len(), "");
        }
        forwarded.insert(*pc, link.forward_entry(Forward { helper, bindings }));
    }
    forwarded
}
