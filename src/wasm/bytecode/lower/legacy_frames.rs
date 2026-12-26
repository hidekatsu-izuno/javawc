//! Infer block entry types for old classfiles that predate StackMapTable.

use std::collections::{VecDeque, btree_map::Entry};

use super::*;

pub(super) fn infer<R: Read + Seek>(
    instructions: &[(usize, Op)],
    leaders: &[usize],
    starts: &[usize],
    method: &Code,
    initial: &Frame,
    (owner, current, signature, link): (u32, &MethodRef, &Signature, &mut Linker<R>),
    allocations: &BTreeMap<usize, Allocation>,
) -> Result<BTreeMap<usize, Frame>> {
    let handlers = method
        .handlers
        .iter()
        .map(|handler| Ok((handler, link.catch_type(handler.class.as_deref())?)))
        .collect::<Result<Vec<_>>>()?;
    let blocks: BTreeMap<_, _> = leaders.iter().copied().zip(0..).collect();
    let mut frames = BTreeMap::from([(0, initial.clone())]);
    let mut queue = VecDeque::from([0]);
    let mut queued = BTreeSet::from([0]);
    let mut scratch_code = Instructions::new();

    while let Some(offset) = queue.pop_front() {
        queued.remove(&offset);
        let block = blocks[&offset];
        let mut frame = frames[&offset].clone();
        let mut scratch_locals = Locals::new(signature);
        let active: Vec<_> = handlers
            .iter()
            .filter(|(handler, _)| (handler.start..handler.end).contains(&offset))
            .copied()
            .collect();
        let start = starts[block];
        let end = starts.get(block + 1).copied().unwrap_or(instructions.len());
        let mut flow = Flow::Next;
        let mut targets = None;
        for (offset, operation) in &instructions[start..end] {
            if !active.is_empty() {
                let receiver = failed_receiver(&frame, operation, link)?;
                for &(handler, caught) in &active {
                    merge(
                        handler.target,
                        exception_frame(&frame, caught, receiver)?,
                        &mut frames,
                        &mut queue,
                        &mut queued,
                        link,
                    )?;
                }
            }
            scratch_code.clear();
            flow = emit(
                (*offset, operation, false, None, 0),
                &mut frame,
                &mut scratch_locals,
                (owner, current, signature, link),
                allocations,
                &BTreeMap::new(),
                None,
                None,
                &mut scratch_code,
            )
            .with_context(|| format!("inferring frame from bytecode offset {offset}"))?;
            targets = Some(operation.targets());
        }
        for target in targets.into_iter().flatten() {
            merge(
                target,
                frame.clone(),
                &mut frames,
                &mut queue,
                &mut queued,
                link,
            )?;
        }
        if matches!(flow, Flow::Next | Flow::Conditional(_)) {
            let next = *leaders
                .get(block + 1)
                .context("method falls through end of Code")?;
            merge(next, frame, &mut frames, &mut queue, &mut queued, link)?;
        }
    }
    Ok(frames)
}

pub(super) fn failed_receiver<R: Read + Seek>(
    frame: &Frame,
    operation: &Op,
    link: &mut Linker<R>,
) -> Result<Option<Value>> {
    let Op::Call {
        kind: CallKind::Special,
        method,
        ..
    } = operation
    else {
        return Ok(None);
    };
    if method.name != CONSTRUCTOR {
        return Ok(None);
    }
    let arguments = link.signature(&method.descriptor)?.params.len();
    let receiver = frame
        .stack
        .len()
        .checked_sub(arguments + 1)
        .map(|index| frame.stack[index])
        .context("constructor receiver missing")?;
    Ok(matches!(receiver, Value::Uninitialized { .. }).then_some(receiver))
}

pub(super) fn exception_frame(
    frame: &Frame,
    caught: u32,
    receiver: Option<Value>,
) -> Result<Frame> {
    let mut frame = frame.clone();
    frame.stack.clear();
    frame.hints.clear();
    frame.local_hints.clear();
    frame.slots = 0;
    if let Some(receiver) = receiver {
        // A constructor that threw did not make any of its aliases initialized.
        for local in &mut frame.locals {
            if *local == Some(receiver) {
                *local = None;
            }
        }
    }
    frame.push(Value::Ref(caught))?;
    Ok(frame)
}

pub(super) fn merge<R: Read + Seek, K: Copy + Ord + std::fmt::Debug>(
    target: K,
    mut incoming: Frame,
    frames: &mut BTreeMap<K, Frame>,
    queue: &mut VecDeque<K>,
    queued: &mut BTreeSet<K>,
    link: &mut Linker<R>,
) -> Result<()> {
    let changed = match frames.entry(target) {
        Entry::Vacant(entry) => {
            incoming.hints.clear();
            incoming.local_hints.clear();
            entry.insert(incoming);
            true
        }
        Entry::Occupied(mut entry) => join(entry.get_mut(), &incoming, link)
            .with_context(|| format!("frame merge at {target:?}"))?,
    };
    if changed && queued.insert(target) {
        queue.push_back(target);
    }
    Ok(())
}

fn join<R: Read + Seek>(
    current: &mut Frame,
    incoming: &Frame,
    link: &mut Linker<R>,
) -> Result<bool> {
    ensure!(
        current.uninitialized_this == incoming.uninitialized_this,
        "inconsistent constructor initialization state at control-flow merge"
    );
    ensure!(
        current.stack.len() == incoming.stack.len() && current.slots == incoming.slots,
        "inconsistent operand stack at control-flow merge"
    );
    let mut changed = false;
    for (position, local) in current.locals.iter_mut().enumerate() {
        let merged = match (*local, incoming.locals.get(position).copied().flatten()) {
            (Some(left), Some(right)) => join_value(left, right, link)?,
            _ => None,
        };
        changed |= *local != merged;
        *local = merged;
    }
    for (operand, &other) in current.stack.iter_mut().zip(&incoming.stack) {
        let merged = join_value(*operand, other, link)?
            .context("inconsistent operand types at control-flow merge")?;
        changed |= *operand != merged;
        *operand = merged;
    }
    Ok(changed)
}

fn join_value<R: Read + Seek>(
    left: Value,
    right: Value,
    link: &mut Linker<R>,
) -> Result<Option<Value>> {
    Ok(match (left, right) {
        (left, right) if left == right => Some(left),
        (Value::Null, value @ Value::Ref(_)) | (value @ Value::Ref(_), Value::Null) => Some(value),
        (Value::Ref(left), Value::Ref(right)) => {
            Some(Value::Ref(common_reference(left, right, link)?))
        }
        _ => None,
    })
}

fn common_reference<R: Read + Seek>(left: u32, right: u32, link: &mut Linker<R>) -> Result<u32> {
    if link.classes.is_assignable(left, right) {
        return Ok(right);
    }
    if link.classes.is_assignable(right, left) {
        return Ok(left);
    }
    if let (Some(Component::Reference(left)), Some(Component::Reference(right))) =
        (link.classes.component(left), link.classes.component(right))
    {
        let element = common_reference(left, right, link)?;
        let name = link.classes.name(element);
        let array = if name.starts_with('[') {
            format!("[{name}")
        } else {
            format!("[L{name};")
        };
        return link.classes.verification_type(&array);
    }
    Ok(link
        .classes
        .ancestors(left)
        .find(|&ancestor| link.classes.is_subclass(right, ancestor))
        .unwrap_or(OBJECT))
}
