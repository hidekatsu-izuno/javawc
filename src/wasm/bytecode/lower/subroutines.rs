//! Expand old finally subroutines by call site before emitting structured Wasm.

use std::collections::VecDeque;

use crate::java::classfile::ExceptionHandler;

use super::*;

pub(super) struct Expanded {
    pub instructions: Vec<(usize, Op)>,
    pub origins: Vec<usize>,
    pub handlers: Vec<ExceptionHandler>,
    pub frames: BTreeMap<usize, Frame>,
    pub fallthrough: BTreeMap<usize, usize>,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Point {
    offset: usize,
    activation: usize,
}

impl Point {
    fn at(self, offset: usize) -> Self {
        Self { offset, ..self }
    }
}

struct Call {
    caller: Point,
    target: usize,
    resume: usize,
}

#[derive(Default)]
struct Calls {
    active: Vec<Call>,
    sites: BTreeMap<Point, usize>,
    returns: HashMap<usize, usize>,
    returning_subroutines: HashMap<usize, usize>,
}

impl Calls {
    fn enter(&mut self, caller: Point, target: usize, resume: usize) -> Result<Point> {
        if let Some(&activation) = self.sites.get(&caller) {
            return Ok(Point {
                offset: target,
                activation,
            });
        }
        let mut parent = caller.activation;
        while parent != 0 {
            let outer = &self.active[parent - 1];
            ensure!(
                outer.target != target,
                "recursive jsr subroutine at bytecode offset {target}"
            );
            parent = outer.caller.activation;
        }
        self.active.push(Call {
            caller,
            target,
            resume,
        });
        let activation = self.active.len();
        self.sites.insert(caller, activation);
        Ok(Point {
            offset: target,
            activation,
        })
    }

    fn leave(
        &mut self,
        origin: usize,
        mut active: usize,
        address: usize,
    ) -> Result<(Point, Vec<usize>)> {
        let mut expired = Vec::new();
        while active != 0 {
            expired.push(active);
            let call = &self.active[active - 1];
            if active == address {
                let ret = self.returns.entry(call.caller.offset).or_insert(origin);
                ensure!(
                    *ret == origin,
                    "multiple ret instructions for jsr at bytecode offset {}",
                    call.caller.offset
                );
                let subroutine = self
                    .returning_subroutines
                    .entry(origin)
                    .or_insert(call.target);
                ensure!(
                    *subroutine == call.target,
                    "ret at bytecode offset {origin} returns from different subroutines"
                );
                return Ok((call.caller.at(call.resume), expired));
            }
            active = call.caller.activation;
        }
        bail!("ret at bytecode offset {origin} requires an active return address")
    }

    fn edge(&self, point: Point, target: usize, membership: &Membership) -> (Point, Vec<usize>) {
        let mut active = point.activation;
        let mut owner = active;
        let mut path = Vec::new();
        let mut expired = 0;
        // A shared exception handler or branch can leave several subroutines.
        // The oldest active subroutine that owns the target supplies its frame.
        while active != 0 {
            let call = &self.active[active - 1];
            if membership.subroutines[&call.target].contains(&target) {
                owner = active;
                expired = path.len();
            }
            path.push(active);
            active = call.caller.activation;
        }
        if membership.main.contains(&target) {
            owner = 0;
            expired = path.len();
        }
        path.truncate(expired);
        (
            Point {
                offset: target,
                activation: owner,
            },
            path,
        )
    }
}

struct Block {
    start: usize,
    end: usize,
}

fn blocks(instructions: &[(usize, Op)], code: &Code) -> Result<BTreeMap<usize, Block>> {
    let mut offsets = BTreeSet::from([0]);
    for handler in &code.handlers {
        offsets.extend([handler.start, handler.target]);
        if handler.end < code.bytes.len() {
            offsets.insert(handler.end);
        }
    }
    for (index, (_, operation)) in instructions.iter().enumerate() {
        offsets.extend(operation.targets());
        if let Op::Jsr { resume, .. } = operation {
            offsets.insert(*resume);
        }
        if operation.ends_block()
            && let Some(&(next, _)) = instructions.get(index + 1)
        {
            offsets.insert(next);
        }
    }
    let starts = offsets
        .into_iter()
        .map(|offset| {
            let start = instructions
                .binary_search_by_key(&offset, |(pc, _)| *pc)
                .map_err(|_| {
                    anyhow::anyhow!("block at offset {offset} does not start on an instruction")
                })?;
            Ok((offset, start))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(starts
        .iter()
        .enumerate()
        .map(|(index, &(offset, start))| {
            let end = starts
                .get(index + 1)
                .map_or(instructions.len(), |&(_, next)| next);
            (offset, Block { start, end })
        })
        .collect())
}

struct Membership {
    main: BTreeSet<usize>,
    subroutines: BTreeMap<usize, BTreeSet<usize>>,
}

impl Membership {
    fn new(
        instructions: &[(usize, Op)],
        blocks: &BTreeMap<usize, Block>,
        handlers: &[ExceptionHandler],
    ) -> Self {
        let reachable = |entry| {
            let mut seen = BTreeSet::new();
            let mut pending = vec![entry];
            while let Some(offset) = pending.pop() {
                if !seen.insert(offset) {
                    continue;
                }
                let block = &blocks[&offset];
                pending.extend(
                    handlers
                        .iter()
                        .filter(|handler| (handler.start..handler.end).contains(&offset))
                        .map(|handler| handler.target),
                );
                let last = &instructions[block.end - 1].1;
                match last {
                    Op::Jsr { resume, .. } => pending.push(*resume),
                    Op::Ret(_) | Op::Return(_) | Op::Throw => {}
                    operation => {
                        pending.extend(operation.targets());
                        if !matches!(operation, Op::Jump(_) | Op::Switch(_)) {
                            pending.extend(instructions.get(block.end).map(|(next, _)| *next));
                        }
                    }
                }
            }
            seen
        };
        let roots: BTreeSet<_> = instructions
            .iter()
            .filter_map(|(_, op)| {
                if let Op::Jsr { target, .. } = op {
                    Some(*target)
                } else {
                    None
                }
            })
            .collect();
        Self {
            main: reachable(0),
            subroutines: roots
                .into_iter()
                .map(|root| (root, reachable(root)))
                .collect(),
        }
    }
}

enum Transfer {
    Enter { target: Point },
    Leave { target: Point },
}

struct Plan {
    transfer: Option<Transfer>,
    fallthrough: Option<Point>,
    branches: BTreeMap<usize, Point>,
    handlers: Vec<Point>,
}

pub(super) fn expand<R: Read + Seek>(
    instructions: &[(usize, Op)],
    method: &Code,
    initial: &Frame,
    (owner, current, signature, link): (u32, &MethodRef, &Signature, &mut Linker<R>),
    allocations: &BTreeMap<usize, Allocation>,
) -> Result<Expanded> {
    let blocks = blocks(instructions, method)?;
    let membership = Membership::new(instructions, &blocks, &method.handlers);
    let handlers = method
        .handlers
        .iter()
        .map(|handler| Ok((handler, link.catch_type(handler.class.as_deref())?)))
        .collect::<Result<Vec<_>>>()?;
    let entry = Point {
        offset: 0,
        activation: 0,
    };
    let mut frames = BTreeMap::from([(entry, initial.clone())]);
    let mut queue = VecDeque::from([entry]);
    let mut queued = BTreeSet::from([entry]);
    let mut plans = BTreeMap::new();
    let mut calls = Calls::default();
    let mut scratch = Instructions::new();

    while let Some(point) = queue.pop_front() {
        queued.remove(&point);
        let block = &blocks[&point.offset];
        let mut frame = frames[&point].clone();
        let mut locals = Locals::new(signature);
        let active: Vec<_> = handlers
            .iter()
            .copied()
            .filter(|(handler, _)| (handler.start..handler.end).contains(&point.offset))
            .map(|(handler, caught)| (calls.edge(point, handler.target, &membership), caught))
            .collect();
        let mut flow = Flow::Next;
        let mut transfer = None;
        for (offset, operation) in &instructions[block.start..block.end] {
            if !active.is_empty() {
                let receiver = legacy_frames::failed_receiver(&frame, operation, link)?;
                for ((target, expired), caught) in &active {
                    let mut failed = legacy_frames::exception_frame(&frame, *caught, receiver)?;
                    failed.expire_subroutines(expired);
                    legacy_frames::merge(
                        *target,
                        failed,
                        &mut frames,
                        &mut queue,
                        &mut queued,
                        link,
                    )?;
                }
            }
            match operation {
                Op::Jsr { target, resume } => {
                    let target = calls.enter(point.at(*offset), *target, *resume)?;
                    frame.push(Value::ReturnAddress(target.activation))?;
                    transfer = Some(Transfer::Enter { target });
                }
                Op::Ret(slot) => {
                    let Value::ReturnAddress(address) = frame.local(*slot)? else {
                        bail!(
                            "ret at bytecode offset {offset} requires a return address in local {slot}"
                        );
                    };
                    let (target, expired) = calls.leave(*offset, point.activation, address)?;
                    frame.expire_subroutines(&expired);
                    let (target, expired) = calls.edge(target, target.offset, &membership);
                    frame.expire_subroutines(&expired);
                    transfer = Some(Transfer::Leave { target });
                }
                _ => {
                    scratch.clear();
                    flow = emit(
                        (*offset, operation, false, None, 0),
                        &mut frame,
                        &mut locals,
                        (owner, current, signature, link),
                        allocations,
                        &BTreeMap::new(),
                        None,
                        None,
                        &mut scratch,
                    )
                    .with_context(|| format!("inferring frame from bytecode offset {offset}"))?;
                }
            }
        }

        let mut fallthrough = None;
        let mut branches = BTreeMap::new();
        if let Some(Transfer::Enter { target } | Transfer::Leave { target }) = &transfer {
            legacy_frames::merge(*target, frame, &mut frames, &mut queue, &mut queued, link)?;
        } else {
            for destination in instructions[block.end - 1].1.targets() {
                let (target, expired) = calls.edge(point, destination, &membership);
                let mut incoming = frame.clone();
                incoming.expire_subroutines(&expired);
                branches.insert(destination, target);
                legacy_frames::merge(target, incoming, &mut frames, &mut queue, &mut queued, link)?;
            }
            if matches!(flow, Flow::Next | Flow::Conditional(_)) {
                let next = instructions
                    .get(block.end)
                    .context("method falls through end of Code")?
                    .0;
                let (target, expired) = calls.edge(point, next, &membership);
                frame.expire_subroutines(&expired);
                fallthrough = Some(target);
                legacy_frames::merge(target, frame, &mut frames, &mut queue, &mut queued, link)?;
            }
        }
        plans.insert(
            point,
            Plan {
                transfer,
                fallthrough,
                branches,
                handlers: active.into_iter().map(|((target, _), _)| target).collect(),
            },
        );
    }

    materialize(instructions, &method.handlers, &blocks, frames, plans)
}

fn materialize(
    instructions: &[(usize, Op)],
    handlers: &[ExceptionHandler],
    blocks: &BTreeMap<usize, Block>,
    frames: BTreeMap<Point, Frame>,
    mut plans: BTreeMap<Point, Plan>,
) -> Result<Expanded> {
    let mut count = 0;
    let mut addresses = BTreeMap::new();
    for &point in frames.keys() {
        addresses.insert(point, count);
        let block = &blocks[&point.offset];
        count += block.end - block.start;
    }
    ensure!(
        count <= i32::MAX as usize,
        "expanded subroutine code is too large"
    );
    let mut expanded = Expanded {
        instructions: Vec::with_capacity(count),
        origins: Vec::with_capacity(count),
        handlers: Vec::new(),
        frames: BTreeMap::new(),
        fallthrough: BTreeMap::new(),
    };
    for (point, frame) in frames {
        let start = addresses[&point];
        let block = &blocks[&point.offset];
        let plan = plans
            .remove(&point)
            .context("subroutine block has no verified control flow")?;
        expanded.frames.insert(start, frame);
        if let Some(next) = plan.fallthrough {
            expanded.fallthrough.insert(start, addresses[&next]);
        }
        let address = |target| addresses[&plan.branches[&target]];
        for (index, (offset, operation)) in instructions[block.start..block.end].iter().enumerate()
        {
            let operation = match operation {
                Op::Jsr { .. } => {
                    let Some(Transfer::Enter { target }) = plan.transfer else {
                        unreachable!("checked jsr")
                    };
                    Op::EnterSubroutine {
                        address: target.activation,
                        target: addresses[&target],
                    }
                }
                Op::Ret(_) => {
                    let Some(Transfer::Leave { target }) = plan.transfer else {
                        unreachable!("checked ret")
                    };
                    Op::Jump(addresses[&target])
                }
                operation => {
                    let mut operation = operation.clone();
                    match &mut operation {
                        Op::Jump(target) | Op::Branch { target, .. } => *target = address(*target),
                        Op::Switch(switch) => {
                            switch.default = address(switch.default);
                            match &mut switch.cases {
                                SwitchCases::Table { targets, .. } => {
                                    for target in targets {
                                        *target = address(*target);
                                    }
                                }
                                SwitchCases::Lookup(cases) => {
                                    for (_, target) in cases {
                                        *target = address(*target);
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                    operation
                }
            };
            expanded.instructions.push((start + index, operation));
            expanded.origins.push(*offset);
        }
        for handler in handlers
            .iter()
            .filter(|handler| (handler.start..handler.end).contains(&point.offset))
            .zip(plan.handlers)
        {
            let (handler, target) = handler;
            expanded.handlers.push(ExceptionHandler {
                start,
                end: start + block.end - block.start,
                target: addresses[&target],
                class: handler.class.clone(),
            });
        }
    }
    Ok(expanded)
}
