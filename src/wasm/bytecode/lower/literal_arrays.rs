use std::{collections::BTreeMap, iter};

use crate::java::classfile::{ClassFile, MethodRef, Number, STATIC};

use super::super::{
    Value,
    arrays::Element,
    boxing::Primitive,
    decode::{CallKind, Op},
    resource::lookup,
};

const MAX_NAMES: usize = 32;

// Match a straight-line wrapper returning Proxy.newProxyInstance(loader,
// new Class<?>[]{firstParameter}, handler). Keep the actual invocation and
// the dynamic fallback, including validation of the loader and handler.
pub(in crate::wasm::bytecode) fn forwards_proxy_interface(
    file: &ClassFile,
    target: &MethodRef,
) -> bool {
    let Some(method) = file.methods.iter().find(|m| {
        m.name == target.name && m.descriptor == target.descriptor
    }) else {
        return false;
    };
    let Some(code) = &method.code else {
        return false;
    };
    if !code.handlers.is_empty() || code.bytes.len() > 64 {
        return false;
    }
    let Ok(ops) = super::decode::instructions(file, &code.bytes) else {
        return false;
    };
    let Some(start) = ops.len().checked_sub(9) else {
        return false;
    };
    let slot = u16::from(method.access & STATIC == 0);
    if ops[..start].iter().any(|(_, op)| op.ends_block() || matches!(op, Op::Store(..))) {
        return false;
    }
    matches!(class_array(&ops[start..]).as_deref(), Some([Op::Load(Value::Ref(_), local)]) if *local == slot)
        && matches!(&ops[start + 6..],
            [(_, Op::Load(Value::Ref(_), _)),
             (_, Op::Call { kind: CallKind::Static, method, .. }),
             (_, Op::Return(Some(Value::Ref(_))))]
             if method.class == "java/lang/reflect/Proxy"
                && method.name == "newProxyInstance"
                && method.descriptor == "(Ljava/lang/ClassLoader;[Ljava/lang/Class;Ljava/lang/reflect/InvocationHandler;)Ljava/lang/Object;")
}

pub(super) struct LiteralArray {
    assignment: usize,
    pub producers: Vec<usize>,
    pub reads: Vec<usize>,
}

/// Find the ordered class literals in complete Class[] initializers.
pub(super) fn proxy_interfaces<'a>(
    instructions: &'a [(usize, Op)],
    starts: &[usize],
    mut register_rmi: impl FnMut(Vec<String>),
) -> Vec<(Vec<&'a str>, Option<usize>)> {
    let mut lists = Vec::new();
    for (start, end) in starts.iter().copied().zip(
        starts
            .iter()
            .copied()
            .skip(1)
            .chain(iter::once(instructions.len())),
    ) {
        let block = &instructions[start..end];
        for index in 0..block.len() {
            if matches!(block[index].1, Op::Call { ref method, .. } if method.name == "loadProxyClass")
                && let Some(names) = rmi_proxy(&block[..=index])
            {
                register_rmi(names);
            }
            // JMX builds its own Class[] and may append NotificationEmitter.
            // Keep the ordered pair for literal interfaces in standalone images.
            if let [
                (_, Op::ClassLiteral { name, .. }),
                (_, Op::Call { kind: CallKind::Static, method, .. }), ..
            ] = &block[index..]
                && method.class == "java/lang/management/ManagementFactory"
                && (method.name == "newPlatformMXBeanProxy"
                    || (matches!(method.name.as_str(), "getPlatformMXBean" | "getPlatformMXBeans")
                        && method.descriptor.starts_with("(Ljavax/management/MBeanServerConnection;")))
            {
                lists.push((vec![name.as_str()], None));
                lists.push((vec![name.as_str(), "javax/management/NotificationEmitter"], None));
            }
            if let [
                (_, Op::ClassLiteral { name, .. }),
                (_, flag @ (Op::Constant(Number::Int(_)) | Op::Load(Value::Int, _))),
                (_, Op::Call { kind: CallKind::Static, method, .. }), ..
            ] = &block[index..]
                && !matches!(flag, Op::Constant(Number::Int(0)))
                && matches!((method.class.as_str(), method.name.as_str()),
                    ("javax/management/JMX", "newMBeanProxy" | "newMXBeanProxy")
                    | ("javax/management/MBeanServerInvocationHandler", "newProxyInstance"))
            {
                lists.push((vec![name.as_str(), "javax/management/NotificationEmitter"], None));
            }
            if let Some(interfaces) = class_initializer(&block[index..]) {
                // A complete fresh array passed immediately in this block has no
                // escaping alias and cannot be mutated before getProxyClass.
                let after = &block[index + 2 + 4 * interfaces.len()..];
                let call = match after.first() {
                    Some((
                        offset,
                        Op::Call {
                            kind: CallKind::Static,
                            method,
                            ..
                        },
                    )) if method.class == "java/lang/reflect/Proxy"
                        && method.name == "getProxyClass"
                        && method.descriptor
                            == "(Ljava/lang/ClassLoader;[Ljava/lang/Class;)Ljava/lang/Class;" =>
                    {
                        Some(*offset)
                    }
                    _ => None,
                };
                // newProxyInstance also takes a handler. Retain the literal
                // list as a fast path when loading a handler or constructing
                // a lambda immediately after the array. A mutable list still
                // goes through the loader-aware factory.
                let handler_call = matches!(after,
                    [(_, Op::Load(Value::Ref(_), _) | Op::InvokeDynamic(_)),
                     (_, Op::Call { kind: CallKind::Static, method, .. }), ..]
                    if method.class == "java/lang/reflect/Proxy"
                        && method.name == "newProxyInstance"
                        && method.descriptor == "(Ljava/lang/ClassLoader;[Ljava/lang/Class;Ljava/lang/reflect/InvocationHandler;)Ljava/lang/Object;"
                );
                if call.is_some() || handler_call || interfaces.len() >= 2 {
                    lists.push((interfaces, call));
                }
            }
        }
    }
    lists
}

/// Only an immediate, complete Class[] initializer proves the argument list.
/// Keep the bytecode that loads each Class and performs the lookup: the JVM
/// still checks loader identity, access and linkage at runtime.
pub(super) fn lookup_parameters(block: &[(usize, Op)]) -> Option<String> {
    let (
        (
            _,
            Op::Call {
                kind: CallKind::Virtual,
                method,
                ..
            },
        ),
        before,
    ) = block.split_last()?
    else {
        return None;
    };
    if method.class != "java/lang/Class"
        || !matches!(
            (method.name.as_str(), method.descriptor.as_str()),
            (
                "getConstructor" | "getDeclaredConstructor",
                "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;"
            ) | (
                "getMethod" | "getDeclaredMethod",
                "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;"
            )
        )
    {
        return None;
    }
    // Walk backwards over javac's dup, index, class, aastore sequences.
    let mut array = before;
    while matches!(
        array.last(),
        Some((
            _,
            Op::ArrayAccess {
                element: Element::Reference,
                write: true
            }
        ))
    ) {
        array = array.get(..array.len().checked_sub(4)?)?;
    }
    let start = array.len().checked_sub(2)?;
    let entries = class_array(&before[start..])?;
    if start + 2 + 4 * entries.len() != before.len() {
        return None;
    }
    let mut descriptor = String::from("(");
    for entry in entries {
        match entry {
            Op::ClassLiteral { name, .. } if name.starts_with('[') => descriptor.push_str(name),
            Op::ClassLiteral { name, .. } => {
                descriptor.push('L');
                descriptor.push_str(name);
                descriptor.push(';');
            }
            Op::Field {
                field,
                is_static: true,
                write: false,
                ..
            } if field.name == "TYPE" && field.descriptor == "Ljava/lang/Class;" => {
                let primitive = Primitive::by_wrapper(&field.class)?;
                if primitive == Primitive::Void {
                    return None;
                }
                descriptor.push_str(primitive.descriptor());
            }
            _ => return None,
        }
    }
    // Java reflection selects by parameter types alone. Keep all return
    // types for covariant overrides and compiler-generated bridge methods.
    descriptor.push(')');
    Some(descriptor)
}

fn class_initializer(instructions: &[(usize, Op)]) -> Option<Vec<&str>> {
    class_array(instructions)?
        .into_iter()
        .map(|entry| match entry {
            Op::ClassLiteral { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect()
}

pub(super) fn class_array(instructions: &[(usize, Op)]) -> Option<Vec<&Op>> {
    let [
        (_, Op::Constant(Number::Int(count))),
        (_, Op::NewReferenceArray { component, .. }),
        contents @ ..,
    ] = instructions
    else {
        return None;
    };
    let count = usize::try_from(*count).ok()?;
    if component != "java/lang/Class" || count > u16::MAX as usize {
        return None;
    }
    let contents = contents.get(..count * 4)?;
    let mut elements = vec![None; count];
    for entry in contents.chunks_exact(4) {
        let [
            (
                _,
                Op::Duplicate {
                    width: 1,
                    beneath: 0,
                },
            ),
            (_, Op::Constant(Number::Int(element))),
            (_, value),
            (
                _,
                Op::ArrayAccess {
                    element: Element::Reference,
                    write: true,
                },
            ),
        ] = entry
        else {
            return None;
        };
        *elements.get_mut(usize::try_from(*element).ok()?)? = Some(value);
    }
    elements.into_iter().collect()
}

/// Recognize fresh, fully initialized arrays that can never escape a JVM local.
pub(super) fn analyze(
    instructions: &[(usize, Op)],
    starts: &[usize],
    parameter_slots: usize,
) -> Vec<LiteralArray> {
    if !instructions.iter().any(|(_, op)| {
        matches!(op, Op::Call { kind, method, .. } if
            matches!(kind, CallKind::Static) && lookup::is_caller_for_name(method)
            || method.class == "java/lang/Class" && matches!(method.name.as_str(),
                "getMethod" | "getDeclaredMethod" | "getField" | "getDeclaredField"
                | "getConstructor" | "getDeclaredConstructor" | "newInstance")
            || method.class == "java/lang/invoke/MethodHandles$Lookup")
    }) {
        return Vec::new();
    }
    let blocks = || {
        starts
            .iter()
            .copied()
            .zip(
                starts
                    .iter()
                    .copied()
                    .skip(1)
                    .chain(iter::once(instructions.len())),
            )
            .map(|(start, end)| &instructions[start..end])
    };
    let mut candidates = BTreeMap::new();
    for block in blocks() {
        for index in 0..block.len() {
            if let Some((slot, candidate)) = initializer(&block[index..])
                && usize::from(slot) >= parameter_slots
            {
                candidates.insert(slot, candidate);
            }
        }
    }
    if candidates.is_empty() {
        return Vec::new();
    }
    // javac copies an array to a fresh local for enhanced for. Track direct
    // local copies, checking every alias against the same escape rules.
    let mut aliases: BTreeMap<_, _> = candidates
        .iter()
        .map(|(&slot, array)| (slot, (slot, array.assignment)))
        .collect();
    for block in blocks() {
        for pair in block.windows(2) {
            if let [
                (_, Op::Load(Value::Ref(_), source)),
                (offset, Op::Store(Value::Ref(_), dest)),
            ] = pair
                && usize::from(*dest) >= parameter_slots
                && let Some(&(root, _)) = aliases.get(source)
            {
                aliases.entry(*dest).or_insert((root, *offset));
            }
        }
    }
    // A verifier-valid read of a non-parameter local with one assignment must
    // have executed that assignment. Reject other writes and every use that
    // could expose the array, including uses across a basic-block boundary.
    for block in blocks() {
        for (index, (offset, operation)) in block.iter().enumerate() {
            match operation {
                Op::Store(value, slot) => {
                    if let Some(&(root, assignment)) = aliases.get(slot)
                        && assignment != *offset
                    {
                        candidates.remove(&root);
                    }
                    if value.slots() == 2
                        && let Some(next) = slot.checked_add(1)
                        && let Some(&(root, _)) = aliases.get(&next)
                    {
                        candidates.remove(&root);
                    }
                }
                Op::Increment(slot, _) => {
                    if let Some(&(root, _)) = aliases.get(slot) {
                        candidates.remove(&root);
                    }
                }
                Op::Load(value, slot) => {
                    let Some(&(root, _)) = aliases.get(slot) else {
                        continue;
                    };
                    let Some(candidate) = candidates.get_mut(&root) else {
                        continue;
                    };
                    let next = &block[index + 1..];
                    if matches!(value, Value::Ref(_)) {
                        match next {
                            [(_, Op::ArrayLength), ..] => continue,
                            [(offset, Op::Store(Value::Ref(_), dest)), ..]
                                if aliases.get(dest) == Some(&(root, *offset)) =>
                            {
                                continue;
                            }
                            [
                                (_, Op::Load(Value::Int, _) | Op::Constant(Number::Int(_))),
                                (
                                    read,
                                    Op::ArrayAccess {
                                        element: Element::Reference,
                                        write: false,
                                    },
                                ),
                                ..,
                            ] => {
                                candidate.reads.push(*read);
                                continue;
                            }
                            _ => {}
                        }
                    }
                    candidates.remove(&root);
                }
                _ => {}
            }
        }
    }
    candidates
        .into_values()
        .filter(|candidate| !candidate.reads.is_empty())
        .collect()
}

fn initializer(instructions: &[(usize, Op)]) -> Option<(u16, LiteralArray)> {
    let [
        (_, Op::Constant(Number::Int(count))),
        (_, Op::NewReferenceArray { component, .. }),
        tail @ ..,
    ] = instructions
    else {
        return None;
    };
    let count = usize::try_from(*count).ok()?;
    if !(1..=MAX_NAMES).contains(&count)
        || !matches!(component.as_str(), "java/lang/String" | "java/lang/Class")
    {
        return None;
    }
    let mut rest = tail;
    let mut producers = Vec::with_capacity(count);
    for i in 0..count {
        let [
            (
                _,
                Op::Duplicate {
                    width: 1,
                    beneath: 0,
                },
            ),
            (_, Op::Constant(Number::Int(index))),
            values @ ..,
        ] = rest
        else {
            return None;
        };
        if *index != i as i32 {
            return None;
        }
        let (offset, after) = match (component.as_str(), values) {
            ("java/lang/String", [(offset, Op::String(_)), after @ ..])
            | ("java/lang/Class", [(offset, Op::ClassLiteral { .. }), after @ ..]) => {
                (*offset, after)
            }
            (
                "java/lang/String",
                [
                    (_, Op::ClassLiteral { .. }),
                    (
                        offset,
                        Op::Call {
                            kind: CallKind::Virtual,
                            method,
                            ..
                        },
                    ),
                    after @ ..,
                ],
            ) if method.class == "java/lang/Class"
                && method.name == "getName"
                && method.descriptor == "()Ljava/lang/String;" =>
            {
                (*offset, after)
            }
            _ => return None,
        };
        let [
            (
                _,
                Op::ArrayAccess {
                    element: Element::Reference,
                    write: true,
                },
            ),
            next @ ..,
        ] = after
        else {
            return None;
        };
        producers.push(offset);
        rest = next;
    }
    let (assignment, Op::Store(Value::Ref(_), slot)) = rest.first()? else {
        return None;
    };
    Some((
        *slot,
        LiteralArray {
            assignment: *assignment,
            producers,
            reads: Vec::new(),
        },
    ))
}

fn string_literals(instructions: &[(usize, Op)]) -> Option<Vec<&[u16]>> {
    let [
        (_, Op::Constant(Number::Int(count))),
        (_, Op::NewReferenceArray { component, .. }),
        contents @ ..,
    ] = instructions
    else {
        return None;
    };
    let count = usize::try_from(*count).ok()?;
    if component != "java/lang/String" || !(1..=MAX_NAMES).contains(&count) {
        return None;
    }
    let contents = contents.get(..count * 4)?;
    let mut names = Vec::with_capacity(count);
    for (index, entry) in contents.chunks_exact(4).enumerate() {
        let [
            (
                _,
                Op::Duplicate {
                    width: 1,
                    beneath: 0,
                },
            ),
            (_, Op::Constant(Number::Int(element))),
            (_, Op::String(name)),
            (
                _,
                Op::ArrayAccess {
                    element: Element::Reference,
                    write: true,
                },
            ),
        ] = entry
        else {
            return None;
        };
        if *element != index as i32 {
            return None;
        }
        names.push(name.as_slice());
    }
    Some(names)
}

/// Register a candidate shape only. The RMI provider still chooses the actual
/// loader and verifies visibility, interface identity and order at runtime.
fn rmi_proxy(instructions: &[(usize, Op)]) -> Option<Vec<String>> {
    let [
        prefix @ ..,
        (_, Op::Null | Op::Load(Value::Ref(_), _)),
        (_, Op::Call { method, .. }),
    ] = instructions
    else {
        return None;
    };
    if !matches!(
        method.class.as_str(),
        "java/rmi/server/RMIClassLoader" | "java/rmi/server/RMIClassLoaderSpi"
    ) || method.name != "loadProxyClass"
        || method.descriptor
            != "(Ljava/lang/String;[Ljava/lang/String;Ljava/lang/ClassLoader;)Ljava/lang/Class;"
    {
        return None;
    }
    let start = prefix.len().saturating_sub(2 + 4 * MAX_NAMES);
    let pos = prefix[start..]
        .iter()
        .rposition(|(_, op)| matches!(op, Op::NewReferenceArray { .. }))?;
    let array = &prefix[(start + pos).checked_sub(1)?..];
    let names = string_literals(array)?;
    if array.len() != 2 + names.len() * 4 {
        return None;
    }
    names
        .into_iter()
        .map(|units| {
            let name = String::from_utf16(units).ok()?;
            if name.is_empty() || name.contains(['/', ';', '[']) {
                return None;
            }
            Some(name.replace('.', "/"))
        })
        .collect()
}
