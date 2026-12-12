use std::{collections::BTreeMap, iter};

use crate::java::classfile::Number;

use super::super::{
    Value,
    arrays::Element,
    decode::{CallKind, Op},
    resource::lookup,
};

const MAX_NAMES: usize = 32;

pub(super) struct LiteralArray<'a> {
    assignment: usize,
    pub names: Vec<&'a [u16]>,
    pub reads: Vec<usize>,
}

/// Find the ordered class literals in complete Class[] initializers.
pub(super) fn proxy_interfaces<'a>(
    instructions: &'a [(usize, Op)],
    starts: &[usize],
) -> Vec<Vec<&'a str>> {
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
            if let Some(interfaces) = class_initializer(&block[index..]) {
                lists.push(interfaces);
            }
        }
    }
    lists
}

fn class_initializer(instructions: &[(usize, Op)]) -> Option<Vec<&str>> {
    let [
        (_, Op::Constant(Number::Int(count))),
        (_, Op::NewReferenceArray { component, .. }),
        contents @ ..,
    ] = instructions
    else {
        return None;
    };
    let count = usize::try_from(*count).ok()?;
    if component != "java/lang/Class" || !(2..=u16::MAX as usize).contains(&count) {
        return None;
    }
    let contents = contents.get(..count * 4)?;
    let mut interfaces = vec![None; count];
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
            (
                _,
                Op::ClassLiteral {
                    name: interface, ..
                },
            ),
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
        *interfaces.get_mut(usize::try_from(*element).ok()?)? = Some(interface.as_str());
    }
    interfaces.into_iter().collect()
}

/// Recognize fresh, fully initialized arrays that can never escape a JVM local.
pub(super) fn analyze<'a>(
    instructions: &'a [(usize, Op)],
    starts: &[usize],
    parameter_slots: usize,
) -> Vec<LiteralArray<'a>> {
    if !instructions.iter().any(|(_, op)| {
        matches!(op, Op::Call { kind, method, .. } if
            matches!(kind, CallKind::Static) && lookup::is_caller_for_name(method)
            || method.class == "java/lang/Class" && matches!(method.name.as_str(),
                "getMethod" | "getDeclaredMethod" | "getField" | "getDeclaredField")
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

fn initializer(instructions: &[(usize, Op)]) -> Option<(u16, LiteralArray<'_>)> {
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
    let (assignment, Op::Store(Value::Ref(_), slot)) = contents.get(count * 4)? else {
        return None;
    };
    let mut names = Vec::with_capacity(count);
    for (index, entry) in contents[..count * 4].chunks_exact(4).enumerate() {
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
    Some((
        *slot,
        LiteralArray {
            assignment: *assignment,
            names,
            reads: Vec::new(),
        },
    ))
}
