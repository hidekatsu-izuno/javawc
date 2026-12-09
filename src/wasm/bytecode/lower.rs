use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet, HashMap},
    io::{Read, Seek},
};

use anyhow::{Context, Result, bail, ensure};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{ClassFile, Code, MethodRef, Reader},
    wasm::archive_runtime::stack_trace::Frame as TraceFrame,
};

use super::{
    Body, Signature, Value,
    arrays::{self, ARRAY_HEAP, Component, Element, Helper as ArrayHelper},
    classes::OBJECT,
    concat,
    decode::{self, CallKind, Comparison, Op, Switch, SwitchCases},
    exceptions::{self, Builtin, LinkageFailure, TAG},
    field_type,
    link::{CLASS_INITIALIZER, CONSTRUCTOR, Linker, NULL_REF, narrow},
};

type Instructions = Vec<W<'static>>;

pub(super) fn compile<R: Read + Seek>(
    class: &ClassFile,
    owner: u32,
    method: &Code,
    signature: &Signature,
    current: &MethodRef,
    link: &mut Linker<R>,
    is_static: bool,
) -> Result<Body> {
    let instructions = decode::instructions(class, &method.bytes)?;
    let mut allocations = BTreeMap::new();
    for (offset, operation) in &instructions {
        if let Op::New(class) = operation {
            let class = link
                .classes
                .load(class)
                .with_context(|| format!("bytecode offset {offset}"))?;
            allocations.insert(*offset, class);
        }
    }
    let initial = Frame::new(
        signature.params.iter().copied().map(Some),
        Vec::new(),
        method,
    )?;
    let mut next_frame = Some(initial.clone());
    let uninitialized_this = (current.name == CONSTRUCTOR).then_some(Value::Uninitialized {
        class: owner,
        allocation: None,
    });
    let mut stack_map_type = |tag, input: &mut Reader<'_>| {
        Ok(match tag {
            5 => Value::Null,
            6 => uninitialized_this.context("uninitializedThis outside constructor")?,
            7 => Value::Ref(link.classes.load(&class.class_ref(input.u16()?)?)?),
            8 => {
                let offset = usize::from(input.u16()?);
                let class = *allocations
                    .get(&offset)
                    .context("invalid uninitialized allocation site")?;
                Value::Uninitialized {
                    class,
                    allocation: Some(offset),
                }
            }
            _ => bail!("invalid StackMapTable verification type {tag}"),
        })
    };
    let frames = read_stack_maps(method, signature, &mut stack_map_type)?;
    let mut leaders = BTreeSet::from([0]);
    leaders.extend(frames.keys().copied());
    let handlers = method.handlers.iter().map(|handler| {
        let caught = link.catch_type(handler.class.as_deref())?;
        let frame = frames.get(&handler.target).context("exception handler requires a StackMapTable frame")?;
        ensure!(matches!(frame.stack.as_slice(), &[value] if link.assignable(Value::Ref(caught), value)),
            "handler at offset {} must start with a compatible exception operand", handler.target);
        leaders.extend([handler.start, handler.target]);
        if handler.end < method.bytes.len() { leaders.insert(handler.end); }
        Ok(Handler {
            start: handler.start,
            end: handler.end,
            target: handler.target,
            class: handler.class.as_ref().map(|_| caught),
            frame,
        })
    }).collect::<Result<Vec<_>>>()?;
    let mut loop_headers = BTreeSet::new();
    for (index, (offset, operation)) in instructions.iter().enumerate() {
        for target in operation.targets() {
            ensure!(
                target == 0 || frames.contains_key(&target),
                "branch from offset {offset} to {target} requires a StackMapTable frame in classfile version {}",
                class.version.major
            );
            leaders.insert(target);
            if target <= *offset {
                loop_headers.insert(target);
            }
        }
        if operation.ends_block()
            && let Some((next, _)) = instructions.get(index + 1)
        {
            leaders.insert(*next);
        }
    }
    let leaders: Vec<_> = leaders.into_iter().collect();
    let starts = leaders
        .iter()
        .map(|offset| {
            instructions
                .binary_search_by_key(offset, |(current, _)| *current)
                .map_err(|_| {
                    anyhow::anyhow!("block at offset {offset} does not start on an instruction")
                })
        })
        .collect::<Result<Vec<_>>>()?;
    let labels: BTreeMap<_, _> = leaders.iter().copied().zip(0_u32..).collect();
    let mut locals = Locals::new(signature);
    let mut code = Vec::new();
    if is_static && current.name != CLASS_INITIALIZER {
        code.push(W::Call(link.initialize(owner)));
    } else if !is_static && current.name != CONSTRUCTOR {
        code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(
            link.exception(Builtin::NullPointerException),
        ));
        code.push(W::End);
    }
    let trace_entry = code.len();
    let dispatch = leaders.len() > 1
        || instructions
            .iter()
            .any(|(_, operation)| operation.targets().next().is_some());
    let pc = dispatch.then(|| locals.index(Location::ProgramCounter, Value::Int));
    if let Some(pc) = pc {
        code.push(W::Loop(BlockType::Empty));
        code.push(W::Block(BlockType::Empty));
        code.extend((0..leaders.len()).map(|_| W::Block(BlockType::Empty)));
        code.extend([
            W::LocalGet(pc),
            W::BrTable(
                Cow::Owned((0..leaders.len() as u32).collect()),
                leaders.len() as u32,
            ),
        ]);
    }
    let mut loop_entries = Vec::new();
    let mut lines = Vec::new();
    let mut line_entries = method.lines.iter().peekable();
    let mut line = -1;
    let mut mapped_line = -1;
    for (block, &start) in starts.iter().enumerate() {
        let offset = leaders[block];
        let active: Vec<_> = handlers
            .iter()
            .filter(|handler| (handler.start..handler.end).contains(&offset))
            .collect();
        let protected = !active.is_empty();
        let depth = (leaders.len() - block) as u32;
        let mut frame = if let Some(declared) = frames.get(&offset) {
            if let Some(incoming) = &next_frame {
                incoming
                    .check_assignable(declared, |actual, expected| {
                        link.assignable(actual, expected)
                    })
                    .with_context(|| format!("fallthrough to bytecode offset {offset}"))?;
            }
            declared.clone()
        } else {
            next_frame.take().with_context(|| {
                format!("missing StackMapTable frame at bytecode offset {offset}")
            })?
        };
        next_frame = None;
        if pc.is_some() {
            code.push(W::End);
            if loop_headers.contains(&offset) {
                loop_entries.push(code.len());
            }
            if protected {
                exceptions::open_catch(&mut code);
            }
            for (depth, &ty) in frame.stack.iter().enumerate() {
                code.push(W::LocalGet(locals.index(Location::Operand(depth), ty)));
            }
        }
        let end = starts.get(block + 1).copied().unwrap_or(instructions.len());
        let mut flow = Flow::Next;
        for (offset, operation) in &instructions[start..end] {
            while let Some((_, next_line)) = line_entries.next_if(|&&(start, _)| start <= *offset) {
                line = i32::from(*next_line);
            }
            if line != mapped_line {
                lines.push((code.len(), line));
                mapped_line = line;
            }
            for handler in &active {
                check_exception_edge(&frame, handler.frame, operation, link).with_context(
                    || format!("exception edge from offset {offset} to {}", handler.target),
                )?;
            }
            flow = emit(
                (*offset, operation),
                &mut frame,
                &mut locals,
                (owner, current, signature, link),
                &allocations,
                &mut code,
            )
            .with_context(|| format!("bytecode offset {offset}"))?;
        }
        if matches!(flow, Flow::Return) {
            if protected {
                catch_block(&active, &labels, &mut locals, pc.unwrap(), depth, &mut code);
            }
            continue;
        }
        ensure!(pc.is_some(), "method falls through end of Code");
        let pc = pc.unwrap();
        let fallthrough = if matches!(flow, Flow::Jump(_) | Flow::Switch(_)) {
            None
        } else {
            Some(
                *leaders
                    .get(block + 1)
                    .context("method falls through end of Code")?,
            )
        };
        let branch = |target| {
            frame
                .check_assignable(
                    frames.get(&target).unwrap_or(&initial),
                    |actual, expected| link.assignable(actual, expected),
                )
                .with_context(|| format!("branch to bytecode offset {target}"))?;
            Ok::<_, anyhow::Error>(labels[&target] as i32)
        };
        let selector = matches!(flow, Flow::Conditional(_) | Flow::Switch(_)).then(|| {
            let selector = locals.index(Location::Condition, Value::Int);
            code.push(W::LocalSet(selector));
            selector
        });
        for (depth, &ty) in frame.stack.iter().enumerate().rev() {
            code.push(W::LocalSet(locals.index(Location::Operand(depth), ty)));
        }
        let next = fallthrough.map(|offset| labels[&offset] as i32);
        match flow {
            Flow::Next => code.push(W::I32Const(next.unwrap())),
            Flow::Jump(target) => code.push(W::I32Const(branch(target)?)),
            Flow::Conditional(target) => code.extend([
                W::I32Const(branch(target)?),
                W::I32Const(next.unwrap()),
                W::LocalGet(selector.unwrap()),
                W::Select,
            ]),
            Flow::Switch(switch) => lower_switch(switch, selector.unwrap(), branch, &mut code)?,
            Flow::Return => unreachable!("return handled before dispatch"),
        }
        code.extend([
            W::LocalSet(pc),
            W::Br(depth + if protected { 2 } else { 0 }),
        ]);
        if fallthrough.is_some() {
            next_frame = Some(frame);
        }
        if protected {
            catch_block(&active, &labels, &mut locals, pc, depth, &mut code);
        }
    }
    if pc.is_some() {
        code.extend([W::End, W::Unreachable, W::End]);
    }
    code.extend([W::Unreachable, W::End]);
    let mut body = Body::new(locals.extra, code);
    body.loop_entries = loop_entries;
    body.trace = Some(TraceFrame {
        class: class.name.replace('/', "."),
        method: current.name.clone(),
        file: class.source_file.clone(),
        entry: trace_entry,
        hidden_at_capture: matches!(current.name.as_str(), "<init>" | "fillInStackTrace")
            && link
                .classes
                .ancestors(owner)
                .any(|class| link.classes.builtin(class) == Some(Builtin::Throwable)),
        lines,
    });
    Ok(body)
}

struct Handler<'a> {
    start: usize,
    end: usize,
    target: usize,
    class: Option<u32>,
    frame: &'a Frame,
}

fn check_exception_edge<R: Read + Seek>(
    frame: &Frame,
    target: &Frame,
    operation: &Op,
    link: &mut Linker<R>,
) -> Result<()> {
    if let Op::Call {
        kind: CallKind::Special,
        method,
        ..
    } = operation
        && method.name == CONSTRUCTOR
    {
        let arguments = link.signature(&method.descriptor)?.params.len();
        let receiver = frame
            .stack
            .len()
            .checked_sub(arguments + 1)
            .map(|index| frame.stack[index])
            .context("constructor receiver missing")?;
        if let Value::Uninitialized { allocation, .. } = receiver {
            ensure!(
                allocation.is_some(),
                "exception handler around this or super constructor invocation requires constructor failure support"
            );
            ensure!(
                !target.locals.contains(&Some(receiver)),
                "exception handler retains an uninitialized constructor receiver"
            );
        }
    }
    frame.check_locals(target, |actual, expected| link.assignable(actual, expected))
}

fn catch_block(
    handlers: &[&Handler<'_>],
    labels: &BTreeMap<usize, u32>,
    locals: &mut Locals,
    pc: u32,
    depth: u32,
    code: &mut Instructions,
) {
    exceptions::close_catch(code);
    let exception = locals.index(Location::CaughtException, Value::Ref(OBJECT));
    let operand = locals.index(Location::Operand(0), Value::Ref(OBJECT));
    code.push(W::LocalSet(exception));
    for handler in handlers {
        if let Some(class) = handler.class {
            code.extend([
                W::LocalGet(exception),
                W::RefTestNonNull(HeapType::Concrete(class)),
                W::If(BlockType::Empty),
            ]);
        }
        code.extend([
            W::LocalGet(exception),
            W::LocalSet(operand),
            W::I32Const(labels[&handler.target] as i32),
            W::LocalSet(pc),
            W::Br(depth + u32::from(handler.class.is_some())),
        ]);
        if handler.class.is_some() {
            code.push(W::End);
        } else {
            return;
        }
    }
    code.extend([W::LocalGet(exception), W::Throw(TAG)]);
}

#[derive(Clone, Copy)]
enum Flow<'a> {
    Next,
    Jump(usize),
    Conditional(usize),
    Switch(&'a Switch),
    Return,
}

fn unresolved_receiver<R: Read + Seek>(link: &mut Linker<R>, name: &str) -> Result<u32> {
    match link.classes.load(name) {
        Err(error) if error.is::<LinkageFailure>() => Ok(OBJECT),
        result => result,
    }
}

fn linkage_throw<R: Read + Seek>(
    link: &mut Linker<R>,
    error: anyhow::Error,
    arguments: usize,
    result: Option<Value>,
    code: &mut Instructions,
) -> Result<()> {
    let Some(failure) = error.downcast_ref::<LinkageFailure>() else {
        return Err(error);
    };
    // Retain the instruction's JVM stack effect for verification of its
    // nominal successor. The block always throws when the instruction runs.
    code.extend(std::iter::repeat_n(W::Drop, arguments));
    code.push(W::Block(result.map_or(BlockType::Empty, |value| {
        BlockType::Result(value.wasm())
    })));
    let class = link.exception(failure.class);
    if let Some(message) = &failure.message {
        let detail = concat::word(message, link);
        code.extend(exceptions::new_throwable(
            class,
            W::RefNull(NULL_REF),
            W::Call(detail),
            false,
        ));
        code.push(W::Throw(TAG));
    } else {
        code.extend(exceptions::throw_new(class));
    }
    code.push(W::End);
    Ok(())
}

fn emit<'a, R: Read + Seek>(
    (offset, operation): (usize, &'a Op),
    frame: &mut Frame,
    locals: &mut Locals,
    (owner, current, signature, link): (u32, &MethodRef, &Signature, &mut Linker<R>),
    allocations: &BTreeMap<usize, u32>,
    code: &mut Instructions,
) -> Result<Flow<'a>> {
    use Value::Int;
    match operation {
        Op::Nop => {}
        Op::Null => {
            frame.push(Value::Null)?;
            code.push(W::RefNull(NULL_REF));
        }
        Op::New(name) => {
            let class = allocations[&offset];
            let value = Value::Uninitialized {
                class,
                allocation: Some(offset),
            };
            ensure!(
                !frame.stack.contains(&value),
                "allocation site reused with an uninitialized operand"
            );
            for local in &mut frame.locals {
                if *local == Some(value) {
                    *local = None;
                }
            }
            frame.push(value)?;
            match link.allocate(owner, name) {
                Ok(class) => {
                    code.extend([W::Call(link.initialize(class)), W::StructNewDefault(class)])
                }
                Err(error) => linkage_throw(link, error, 0, Some(value), code)?,
            }
        }
        Op::NewArray(descriptor) => {
            let class = link.classes.load(descriptor)?;
            frame.pop(Int)?;
            let result = Value::Ref(class);
            frame.push(result)?;
            if let Err(error) = link.check_class_access(owner, class) {
                linkage_throw(link, error, 1, Some(result), code)?;
                return Ok(Flow::Next);
            }
            let length = locals.index(Location::Temporary(0), Int);
            code.push(W::LocalSet(length));
            arrays::check_negative(
                length,
                link.exception(Builtin::NegativeArraySizeException),
                code,
            );
            code.extend([W::LocalGet(length), W::ArrayNewDefault(class)]);
        }
        Op::MultiArray { class, dimensions } => {
            let rank = class.bytes().take_while(|&byte| byte == b'[').count();
            ensure!(
                *dimensions > 0 && usize::from(*dimensions) <= rank,
                "multianewarray dimensions exceed the array rank"
            );
            let array = link.classes.load(class)?;
            for _ in 0..*dimensions {
                frame.pop(Int)?;
            }
            let result = Value::Ref(array);
            frame.push(result)?;
            match link.check_class_access(owner, array) {
                Ok(()) => code.push(W::Call(link.array_helper(ArrayHelper::Multi {
                    array,
                    dimensions: *dimensions,
                }))),
                Err(error) => {
                    linkage_throw(link, error, usize::from(*dimensions), Some(result), code)?
                }
            }
        }
        Op::ArrayLength => {
            let array = frame.pop_top()?;
            ensure!(
                array == Value::Null
                    || matches!(array, Value::Ref(class) if link.classes.component(class).is_some()),
                "arraylength requires an array reference"
            );
            frame.push(Int)?;
            let temporary = locals.index(Location::Temporary(0), Value::Ref(OBJECT));
            exceptions::check_nonnull(
                code,
                temporary,
                link.exception(Builtin::NullPointerException),
            );
            code.extend([W::RefCastNonNull(ARRAY_HEAP), W::ArrayLen]);
        }
        Op::ArrayAccess { element, write } => {
            array_access(*element, *write, frame, locals, link, code)?
        }
        Op::Constant(number) => {
            let (kind, instruction) = Value::literal(*number);
            frame.push(kind)?;
            code.push(instruction);
        }
        Op::String(units) => {
            let (kind, function) = link.string_literal(units);
            frame.push(kind)?;
            frame.literals.insert(frame.stack.len() - 1, function);
            code.push(W::Call(function));
        }
        Op::ClassLiteral(name) => match link.cast_target(owner, name) {
            Ok(class) => {
                let (kind, function) = link.class_mirror(class);
                frame.push(kind)?;
                frame.literals.insert(frame.stack.len() - 1, function);
                code.push(W::Call(function));
            }
            Err(error) => {
                let kind = Value::Ref(link.classes.load_builtin(Builtin::Class));
                frame.push(kind)?;
                linkage_throw(link, error, 0, Some(kind), code)?;
            }
        },
        Op::Load(kind, slot) => {
            let found = frame.local(*slot)?;
            ensure!(
                found == *kind || kind.is_reference() && found.is_reference(),
                "local {slot} is not initialized as {kind:?}"
            );
            frame.push(found)?;
            code.push(W::LocalGet(locals.index(Location::Java(*slot), found)));
        }
        Op::Store(kind, slot) => {
            let found = frame.pop_top()?;
            ensure!(
                found == *kind || kind.is_reference() && found.is_reference(),
                "operand stack expected {kind:?}, found {found:?}"
            );
            frame.store(usize::from(*slot), found)?;
            code.push(W::LocalSet(locals.index(Location::Java(*slot), found)));
        }
        Op::Increment(slot, increment) => {
            ensure!(frame.local(*slot)? == Int, "iinc requires an int local");
            let local = locals.index(Location::Java(*slot), Int);
            code.extend([
                W::LocalGet(local),
                W::I32Const(*increment),
                W::I32Add,
                W::LocalSet(local),
            ]);
        }
        Op::Drop(width) => code.extend(frame.take_slots(*width)?.iter().map(|_| W::Drop)),
        Op::Duplicate { width, beneath } => rearrange(frame, locals, *width, *beneath, true, code)?,
        Op::Swap => rearrange(frame, locals, 1, 1, false, code)?,
        Op::Monitor(operation) => {
            frame.pop_assignable(Value::Ref(OBJECT), |got, want| link.assignable(got, want))?;
            code.push(W::Call(link.monitor(*operation)));
        }
        Op::Throw => {
            let throwable = link.catch_type(None)?;
            frame.pop_assignable(Value::Ref(throwable), |got, want| {
                link.assignable(got, want)
            })?;
            let temporary = locals.index(Location::Temporary(0), Value::Ref(throwable));
            exceptions::check_nonnull(
                code,
                temporary,
                link.exception(Builtin::NullPointerException),
            );
            code.push(W::Throw(TAG));
            return Ok(Flow::Return);
        }
        Op::Divide { value, remainder } => {
            frame.pop(*value)?;
            frame.pop(*value)?;
            frame.push(*value)?;
            divide(
                *value,
                *remainder,
                locals,
                link.exception(Builtin::ArithmeticException),
                concat::word("/ by zero", link),
                code,
            );
        }
        Op::Numeric {
            left,
            right,
            output,
            instructions,
        } => {
            if let Some(kind) = right {
                frame.pop(*kind)?;
            }
            frame.pop(*left)?;
            frame.push(*output)?;
            code.extend(instructions.iter().cloned());
        }
        Op::Compare(kind, unordered) => {
            frame.pop(*kind)?;
            frame.pop(*kind)?;
            frame.push(Int)?;
            compare(*kind, *unordered, locals, code);
        }
        Op::InvokeDynamic(index) => {
            let (call, function) = link.dynamic_call(owner, *index)?;
            for &param in call.params.iter().rev() {
                frame.pop_assignable(param, |got, want| link.assignable(got, want))?;
            }
            if let Some(result) = call.result {
                frame.push(result)?;
            }
            code.push(W::Call(function));
        }
        Op::Call {
            kind,
            method,
            interface,
        } => {
            let call = link.signature(&method.descriptor)?;
            let first_argument = frame.literal_from_top(call.params.len());
            let receiver_literal = frame.literal_from_top(call.params.len() + 1);
            if let CallKind::Interface(count) = kind {
                ensure!(
                    usize::from(*count)
                        == 1 + call.params.iter().map(|param| param.slots()).sum::<usize>(),
                    "invokeinterface count does not match its descriptor"
                );
            }
            for &param in call.params.iter().rev() {
                frame.pop_assignable(param, |got, want| link.assignable(got, want))?;
            }
            let target = match kind {
                CallKind::Static => link.call(owner, method, *interface).map(Some),
                CallKind::Special if method.name == CONSTRUCTOR => {
                    let receiver = frame.pop_top()?;
                    let Value::Uninitialized { class, allocation } = receiver else {
                        bail!("constructor requires an uninitialized receiver");
                    };
                    let selected = link.classes.load(&method.class)?;
                    if allocation.is_some() {
                        ensure!(
                            selected == class,
                            "constructor must initialize the allocated class"
                        );
                    } else {
                        ensure!(
                            current.name == CONSTRUCTOR
                                && (selected == owner
                                    || link.classes.parent(owner) == Some(selected)),
                            "constructor must call its own or its direct superclass constructor"
                        );
                    }
                    ensure!(call.result.is_none(), "constructor must return void");
                    let target = link.construct(owner, method, selected, class);
                    frame.initialize(receiver, class);
                    target
                }
                _ => {
                    let target = if matches!(kind, CallKind::Special) {
                        link.special_call(owner, method, *interface)
                    } else {
                        link.virtual_call_with_literals(
                            owner,
                            method,
                            *interface,
                            receiver_literal,
                            first_argument,
                        )
                    };
                    let (function, receiver) = match target {
                        Ok((function, receiver)) => (Ok(Some(function)), receiver),
                        Err(error) if error.is::<LinkageFailure>() => {
                            let receiver = match kind {
                                CallKind::Interface(_) => OBJECT,
                                CallKind::Special => owner,
                                _ => unresolved_receiver(link, &method.class)?,
                            };
                            (Err(error), receiver)
                        }
                        Err(error) => return Err(error),
                    };
                    frame.pop_assignable(Value::Ref(receiver), |got, want| {
                        link.assignable(got, want)
                    })?;
                    function
                }
            };
            if let Some(kind) = call.result {
                frame.push(kind)?;
            }
            match target {
                Ok(Some(function)) => code.push(W::Call(function)),
                Ok(None) => code.push(W::Drop), // java.lang.Object constructor
                Err(error) => linkage_throw(
                    link,
                    error,
                    call.params.len() + usize::from(!matches!(kind, CallKind::Static)),
                    call.result,
                    code,
                )?,
            }
        }
        Op::Field {
            field,
            write,
            is_static,
        } => {
            if let Some((kind, mirror)) = link.primitive_type_field(field, *is_static, *write)? {
                frame.push(kind)?;
                code.push(W::Call(mirror));
                return Ok(Flow::Next);
            }
            let (slot, failure) = match link.field(owner, current, field, *is_static, *write) {
                Ok(slot) => (Some(slot), None),
                Err(error) if error.is::<LinkageFailure>() => (None, Some(error)),
                Err(error) => return Err(error),
            };
            let kind = if let Some(slot) = &slot {
                slot.kind
            } else {
                field_type(&field.descriptor, |class| link.classes.load(class))?
            };
            if *write {
                frame.pop_assignable(kind, |got, want| link.assignable(got, want))?;
            }
            if !is_static {
                let receiver = frame.pop_top()?;
                let (declaring, expected) = if let Some(slot) = &slot {
                    (slot.owner, slot.receiver)
                } else {
                    let symbolic = unresolved_receiver(link, &field.class)?;
                    (symbolic, symbolic)
                };
                let early_write = *write
                    && declaring == owner
                    && expected == owner
                    && current.name == CONSTRUCTOR
                    && receiver
                        == (Value::Uninitialized {
                            class: owner,
                            allocation: None,
                        });
                ensure!(
                    early_write || link.assignable(receiver, Value::Ref(expected)),
                    "incompatible instance field receiver"
                );
            }
            let result = (!write).then_some(kind);
            if let Some(result) = result {
                frame.push(result)?;
            }
            if let Some(error) = failure {
                linkage_throw(
                    link,
                    error,
                    usize::from(!is_static) + usize::from(*write),
                    result,
                    code,
                )?;
                return Ok(Flow::Next);
            }
            let slot = slot.unwrap();
            if *is_static {
                code.push(W::Call(link.initialize(slot.owner)));
                if *write {
                    code.extend(narrow(&field.descriptor));
                    code.push(W::GlobalSet(slot.index));
                } else {
                    code.push(W::GlobalGet(slot.index));
                }
            } else {
                let heap = HeapType::Concrete(slot.owner);
                let receiver = locals.index(Location::Temporary(1), Value::Ref(slot.owner));
                let null_pointer = link.exception(Builtin::NullPointerException);
                if *write {
                    let temporary = locals.index(Location::Temporary(0), slot.kind);
                    code.extend(narrow(&field.descriptor));
                    code.push(W::LocalSet(temporary));
                    exceptions::check_nonnull(code, receiver, null_pointer);
                    code.extend([
                        W::RefCastNonNull(heap),
                        W::LocalGet(temporary),
                        W::StructSet {
                            struct_type_index: slot.owner,
                            field_index: slot.index,
                        },
                    ]);
                } else {
                    exceptions::check_nonnull(code, receiver, null_pointer);
                    code.extend([
                        W::RefCastNonNull(heap),
                        W::StructGet {
                            struct_type_index: slot.owner,
                            field_index: slot.index,
                        },
                    ]);
                }
            }
        }
        Op::Cast { class, test } => {
            let class = link.classes.load(class)?;
            frame.pop_assignable(Value::Ref(OBJECT), |got, want| link.assignable(got, want))?;
            let result = if *test { Int } else { Value::Ref(class) };
            frame.push(result)?;
            if let Err(error) = link.check_class_access(owner, class) {
                code.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(result.wasm())),
                    if *test {
                        W::I32Const(0)
                    } else {
                        W::RefNull(NULL_REF)
                    },
                    W::Else,
                ]);
                linkage_throw(link, error, 0, Some(result), code)?;
                code.push(W::End);
                return Ok(Flow::Next);
            }
            if *test {
                link.type_test(class, code);
            } else {
                let temporary = locals.index(Location::Temporary(0), Value::Ref(class));
                link.checked_cast(class, temporary, code);
            }
        }
        Op::Jump(target) => return Ok(Flow::Jump(*target)),
        Op::Branch { target, comparison } => {
            match comparison {
                Comparison::Int { instruction, unary } => {
                    frame.pop(Int)?;
                    if *unary {
                        code.push(W::I32Const(0));
                    } else {
                        frame.pop(Int)?;
                    }
                    code.push(instruction.clone());
                }
                Comparison::Reference { equal, unary } => {
                    frame.pop_assignable(Value::Ref(OBJECT), |got, want| {
                        link.assignable(got, want)
                    })?;
                    if *unary {
                        code.push(W::RefIsNull);
                    } else {
                        frame.pop_assignable(Value::Ref(OBJECT), |got, want| {
                            link.assignable(got, want)
                        })?;
                        code.push(W::RefEq);
                    }
                    if !equal {
                        code.push(W::I32Eqz);
                    }
                }
            }
            return Ok(Flow::Conditional(*target));
        }
        Op::Switch(switch) => {
            frame.pop(Int)?;
            return Ok(Flow::Switch(switch));
        }
        Op::Return(kind) => {
            ensure!(
                !frame.uninitialized_this,
                "constructor returns before its superclass is initialized"
            );
            match (*kind, signature.result) {
                (None, None) => {}
                (Some(opcode), Some(wanted))
                    if opcode == wanted || opcode.is_reference() && wanted.is_reference() =>
                {
                    frame.pop_assignable(wanted, |got, want| link.assignable(got, want))?;
                }
                _ => bail!("return opcode does not match method descriptor"),
            }
            code.push(W::Return);
            return Ok(Flow::Return);
        }
    }
    Ok(Flow::Next)
}

fn lower_switch(
    switch: &Switch,
    selector: u32,
    branch: impl Fn(usize) -> Result<i32>,
    code: &mut Instructions,
) -> Result<()> {
    let default = branch(switch.default)?;
    match &switch.cases {
        SwitchCases::Table { low, targets } => {
            let targets = targets
                .iter()
                .copied()
                .map(branch)
                .collect::<Result<Vec<_>>>()?;
            let mut labels = targets.clone();
            labels.push(default);
            labels.sort_unstable();
            labels.dedup();
            let depth = |label: &i32| labels.binary_search(label).unwrap() as u32;
            code.push(W::Block(BlockType::Result(ValType::I32)));
            code.extend((0..labels.len()).map(|_| W::Block(BlockType::Empty)));
            code.extend([
                W::LocalGet(selector),
                W::I32Const(*low),
                W::I32Sub,
                W::BrTable(
                    Cow::Owned(targets.iter().map(depth).collect()),
                    depth(&default),
                ),
            ]);
            for (index, &label) in labels.iter().enumerate() {
                code.extend([
                    W::End,
                    W::I32Const(label),
                    W::Br((labels.len() - index - 1) as u32),
                ]);
            }
            code.push(W::End);
        }
        SwitchCases::Lookup(pairs) => {
            let pairs = pairs
                .iter()
                .map(|&(key, target)| Ok((key, branch(target)?)))
                .collect::<Result<Vec<_>>>()?;
            lookup_switch(&pairs, selector, default, code);
        }
    }
    Ok(())
}

fn lookup_switch(pairs: &[(i32, i32)], selector: u32, default: i32, code: &mut Instructions) {
    let (before, after) = pairs.split_at(pairs.len() / 2);
    let Some((&(key, label), after)) = after.split_first() else {
        code.push(W::I32Const(default));
        return;
    };
    code.extend([
        W::LocalGet(selector),
        W::I32Const(key),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(label),
        W::Else,
    ]);
    if before.is_empty() || after.is_empty() {
        lookup_switch(
            if before.is_empty() { after } else { before },
            selector,
            default,
            code,
        );
    } else {
        code.extend([
            W::LocalGet(selector),
            W::I32Const(key),
            W::I32LtS,
            W::If(BlockType::Result(ValType::I32)),
        ]);
        lookup_switch(before, selector, default, code);
        code.push(W::Else);
        lookup_switch(after, selector, default, code);
        code.push(W::End);
    }
    code.push(W::End);
}

fn array_access<R: Read + Seek>(
    element: Element,
    write: bool,
    frame: &mut Frame,
    locals: &mut Locals,
    link: &mut Linker<R>,
    code: &mut Instructions,
) -> Result<()> {
    use Value::{Int, Null, Ref};
    if write {
        let operand = element.null_component().kind();
        frame.pop_assignable(operand, |actual, expected| {
            link.assignable(actual, expected)
        })?;
    }
    frame.pop(Int)?;
    let receiver = frame.pop_top()?;
    let (class, component) = match receiver {
        Ref(class) => (
            class,
            link.classes
                .component(class)
                .context("array access requires an array reference")?,
        ),
        Null => {
            let component = element.null_component();
            let descriptor = match component {
                Component::Primitive(code) => format!("[{}", char::from(code)),
                Component::Reference(_) => "[Ljava/lang/Object;".into(),
            };
            (link.classes.load(&descriptor)?, component)
        }
        _ => bail!("array access requires an initialized array reference"),
    };
    element.verify(component)?;
    let kind = component.kind();
    let reference = matches!(component, Component::Reference(_));
    let heap = if reference {
        link.classes
            .reference_array()
            .expect("reference array storage exists")
    } else {
        class
    };
    let (array, index, value) = (
        locals.index(Location::Temporary(0), Ref(OBJECT)),
        locals.index(Location::Temporary(1), Int),
        locals.index(Location::Temporary(2), kind),
    );
    if write {
        code.push(W::LocalSet(value));
    }
    code.push(W::LocalSet(index));
    exceptions::check_nonnull(code, array, link.exception(Builtin::NullPointerException));
    code.push(W::Drop);
    arrays::check_index(
        array,
        index,
        link.exception(Builtin::ArrayIndexOutOfBoundsException),
        code,
    );
    if write && reference {
        code.extend([
            W::LocalGet(array),
            W::LocalGet(value),
            W::Call(link.array_helper(ArrayHelper::Store)),
        ]);
    }
    code.extend([
        W::LocalGet(array),
        W::RefCastNonNull(HeapType::Concrete(heap)),
        W::LocalGet(index),
    ]);
    if write {
        code.push(W::LocalGet(value));
        if component == Component::Primitive(b'Z') {
            code.extend(narrow("Z"));
        }
        code.push(W::ArraySet(heap));
    } else {
        frame.push(if receiver == Null && reference {
            Null
        } else {
            kind
        })?;
        code.push(component.get(heap));
    }
    Ok(())
}

fn divide(
    kind: Value,
    remainder: bool,
    locals: &mut Locals,
    exception: u32,
    message: u32,
    code: &mut Instructions,
) {
    let left = locals.index(Location::Temporary(0), kind);
    let right = locals.index(Location::Temporary(1), kind);
    let (zero, minus_one, eqz, eq, sub, div, rem) = if kind == Value::Long {
        (
            W::I64Const(0),
            W::I64Const(-1),
            W::I64Eqz,
            W::I64Eq,
            W::I64Sub,
            W::I64DivS,
            W::I64RemS,
        )
    } else {
        (
            W::I32Const(0),
            W::I32Const(-1),
            W::I32Eqz,
            W::I32Eq,
            W::I32Sub,
            W::I32DivS,
            W::I32RemS,
        )
    };
    code.extend([
        W::LocalSet(right),
        W::LocalSet(left),
        W::LocalGet(right),
        eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::new_throwable(
        exception,
        W::RefNull(NULL_REF),
        W::Call(message),
        false,
    ));
    code.push(W::Throw(TAG));
    code.push(W::End);
    if remainder {
        code.extend([W::LocalGet(left), W::LocalGet(right), rem]);
    } else {
        // JVM negation already has the wrapping semantics for MIN_VALUE / -1.
        code.extend([
            W::LocalGet(right),
            minus_one,
            eq,
            W::If(BlockType::Result(kind.wasm())),
            zero,
            W::LocalGet(left),
            sub,
            W::Else,
            W::LocalGet(left),
            W::LocalGet(right),
            div,
            W::End,
        ]);
    }
}

fn rearrange(
    frame: &mut Frame,
    locals: &mut Locals,
    width: usize,
    beneath: usize,
    duplicate: bool,
    code: &mut Instructions,
) -> Result<()> {
    let top = frame.take_slots(width)?;
    let bottom = frame.take_slots(beneath)?;
    let upper = top
        .into_iter()
        .enumerate()
        .map(|(index, kind)| (index + bottom.len(), kind));
    let lower = bottom.iter().copied().enumerate();
    for (temporary, kind) in lower.clone().chain(upper.clone()).rev() {
        code.push(W::LocalSet(
            locals.index(Location::Temporary(temporary), kind),
        ));
    }
    let repeat = duplicate.then_some(upper.clone()).into_iter().flatten();
    for (temporary, kind) in upper.chain(lower).chain(repeat) {
        frame.push(kind)?;
        code.push(W::LocalGet(
            locals.index(Location::Temporary(temporary), kind),
        ));
    }
    Ok(())
}

fn compare(kind: Value, unordered: i32, locals: &mut Locals, code: &mut Instructions) {
    let (less, greater, equal) = match kind {
        Value::Long => (W::I64LtS, W::I64GtS, W::I64Eq),
        Value::Float => (W::F32Lt, W::F32Gt, W::F32Eq),
        Value::Double => (W::F64Lt, W::F64Gt, W::F64Eq),
        Value::Int => unreachable!("decoder uses direct branches for int comparisons"),
        _ => unreachable!("numeric comparison cannot consume a reference"),
    };
    let left = locals.index(Location::Temporary(0), kind);
    let right = locals.index(Location::Temporary(1), kind);
    let operands = [W::LocalGet(left), W::LocalGet(right)];
    code.extend([W::LocalSet(right), W::LocalSet(left)]);
    code.extend(operands.clone());
    code.extend([
        less,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(-1),
        W::Else,
    ]);
    code.extend(operands.clone());
    code.extend([
        greater,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
    ]);
    if unordered == 0 {
        code.push(W::I32Const(0));
    } else {
        code.extend([W::I32Const(0), W::I32Const(unordered)]);
        code.extend(operands);
        code.extend([equal, W::Select]);
    }
    code.extend([W::End, W::End]);
}

#[derive(Clone)]
struct Frame {
    locals: Vec<Option<Value>>,
    stack: Vec<Value>,
    // Only track operands produced by literal loads in this control-flow path.
    literals: BTreeMap<usize, u32>,
    slots: usize,
    max_locals: usize,
    max_stack: usize,
    uninitialized_this: bool,
}

impl Frame {
    fn new(
        locals: impl IntoIterator<Item = Option<Value>>,
        stack: Vec<Value>,
        method: &Code,
    ) -> Result<Self> {
        let mut slots = Vec::new();
        for local in locals {
            slots.push(local);
            if local.is_some_and(|kind| kind.slots() == 2) {
                slots.push(None);
            }
        }
        let max_locals = usize::from(method.max_locals);
        let max_stack = usize::from(method.max_stack);
        let used = stack.iter().map(|kind| kind.slots()).sum();
        let uninitialized_this = slots.iter().flatten().chain(stack.iter()).any(|value| {
            matches!(
                value,
                Value::Uninitialized {
                    allocation: None,
                    ..
                }
            )
        });
        ensure!(slots.len() <= max_locals, "frame locals exceed max_locals");
        ensure!(used <= max_stack, "frame operand stack exceeds max_stack");
        Ok(Self {
            locals: slots,
            stack,
            literals: BTreeMap::new(),
            slots: used,
            max_locals,
            max_stack,
            uninitialized_this,
        })
    }

    fn check_assignable(
        &self,
        expected: &Self,
        assignable: impl Fn(Value, Value) -> bool,
    ) -> Result<()> {
        ensure!(
            self.stack.len() == expected.stack.len()
                && self
                    .stack
                    .iter()
                    .zip(&expected.stack)
                    .all(|(&actual, &expected)| assignable(actual, expected)),
            "inconsistent operand stack at control-flow merge"
        );
        self.check_locals(expected, assignable)
    }

    fn check_locals(
        &self,
        expected: &Self,
        assignable: impl Fn(Value, Value) -> bool,
    ) -> Result<()> {
        ensure!(
            self.uninitialized_this == expected.uninitialized_this,
            "inconsistent constructor initialization state at control-flow merge"
        );
        for (slot, kind) in expected.locals.iter().enumerate() {
            if let Some(kind) = kind {
                ensure!(
                    assignable(self.local(slot as u16)?, *kind),
                    "inconsistent type for local {slot} at control-flow merge"
                );
            }
        }
        Ok(())
    }

    fn local(&self, slot: u16) -> Result<Value> {
        self.locals
            .get(usize::from(slot))
            .copied()
            .flatten()
            .with_context(|| format!("local {slot} is not initialized"))
    }

    fn initialize(&mut self, previous: Value, class: u32) {
        for value in self
            .locals
            .iter_mut()
            .flatten()
            .chain(self.stack.iter_mut())
        {
            if *value == previous {
                *value = Value::Ref(class);
            }
        }
        if matches!(
            previous,
            Value::Uninitialized {
                allocation: None,
                ..
            }
        ) {
            self.uninitialized_this = false;
        }
    }

    fn store(&mut self, slot: usize, kind: Value) -> Result<()> {
        let end = slot + kind.slots();
        ensure!(end <= self.max_locals, "local {slot} exceeds max_locals");
        if self.locals.len() < end {
            self.locals.resize(end, None);
        }
        if slot > 0 && self.locals[slot - 1].is_some_and(|kind| kind.slots() == 2) {
            self.locals[slot - 1] = None;
        }
        self.locals[slot] = Some(kind);
        if kind.slots() == 2 {
            self.locals[slot + 1] = None;
        }
        Ok(())
    }

    fn push(&mut self, kind: Value) -> Result<()> {
        self.slots += kind.slots();
        ensure!(
            self.slots <= self.max_stack,
            "operand stack exceeds max_stack"
        );
        self.stack.push(kind);
        Ok(())
    }

    fn pop(&mut self, expected: Value) -> Result<()> {
        self.pop_assignable(expected, |actual, expected| actual == expected)
    }

    fn pop_assignable(
        &mut self,
        expected: Value,
        assignable: impl Fn(Value, Value) -> bool,
    ) -> Result<()> {
        let kind = self.pop_top()?;
        ensure!(
            assignable(kind, expected),
            "operand stack expected {expected:?}, found {kind:?}"
        );
        Ok(())
    }

    fn pop_top(&mut self) -> Result<Value> {
        let kind = self.stack.pop().context("operand stack underflow")?;
        self.literals.remove(&self.stack.len());
        self.slots -= kind.slots();
        Ok(kind)
    }

    fn literal_from_top(&self, depth: usize) -> Option<u32> {
        self.stack
            .len()
            .checked_sub(depth)
            .and_then(|index| self.literals.get(&index).copied())
    }

    fn take_slots(&mut self, mut width: usize) -> Result<Vec<Value>> {
        let mut values = Vec::with_capacity(width);
        while width > 0 {
            let value = self.pop_top()?;
            width = width
                .checked_sub(value.slots())
                .context("stack operation splits a category-2 operand")?;
            values.push(value);
        }
        values.reverse();
        Ok(values)
    }
}

fn read_stack_maps(
    method: &Code,
    signature: &Signature,
    reference: &mut impl FnMut(u8, &mut Reader<'_>) -> Result<Value>,
) -> Result<BTreeMap<usize, Frame>> {
    let mut frames = BTreeMap::new();
    let Some(bytes) = &method.stack_map else {
        return Ok(frames);
    };
    let mut input = Reader::new(bytes);
    let mut next_offset = 0;
    let mut locals: Vec<_> = signature.params.iter().copied().map(Some).collect();
    for _ in 0..input.u16()? {
        let tag = input.u8()?;
        let (delta, stack) = match tag {
            0..=63 => (usize::from(tag), Vec::new()),
            64..=127 => (
                usize::from(tag - 64),
                vec![stack_type(&mut input, reference)?],
            ),
            247 => (
                usize::from(input.u16()?),
                vec![stack_type(&mut input, reference)?],
            ),
            248..=250 => {
                let delta = usize::from(input.u16()?);
                let dropped = usize::from(251 - tag);
                ensure!(
                    locals.len() >= dropped,
                    "invalid chopped StackMapTable locals"
                );
                locals.truncate(locals.len() - dropped);
                (delta, Vec::new())
            }
            251 => (usize::from(input.u16()?), Vec::new()),
            252..=254 => {
                let delta = usize::from(input.u16()?);
                for _ in 0..tag - 251 {
                    locals.push(verification_type(&mut input, reference)?);
                }
                (delta, Vec::new())
            }
            255 => {
                let delta = usize::from(input.u16()?);
                locals = (0..input.u16()?)
                    .map(|_| verification_type(&mut input, reference))
                    .collect::<Result<_>>()?;
                (
                    delta,
                    (0..input.u16()?)
                        .map(|_| stack_type(&mut input, reference))
                        .collect::<Result<_>>()?,
                )
            }
            _ => bail!("invalid StackMapTable frame tag {tag}"),
        };
        let offset = next_offset + delta;
        ensure!(
            offset < method.bytes.len(),
            "StackMapTable frame outside Code"
        );
        frames.insert(offset, Frame::new(locals.iter().copied(), stack, method)?);
        next_offset = offset + 1;
    }
    input.finish()?;
    Ok(frames)
}

fn verification_type(
    input: &mut Reader<'_>,
    reference: &mut impl FnMut(u8, &mut Reader<'_>) -> Result<Value>,
) -> Result<Option<Value>> {
    Ok(match input.u8()? {
        0 => None,
        1 => Some(Value::Int),
        2 => Some(Value::Float),
        3 => Some(Value::Double),
        4 => Some(Value::Long),
        tag => Some(reference(tag, input)?),
    })
}

fn stack_type(
    input: &mut Reader<'_>,
    reference: &mut impl FnMut(u8, &mut Reader<'_>) -> Result<Value>,
) -> Result<Value> {
    verification_type(input, reference)?.context("unusable operand in StackMapTable frame")
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
enum Location {
    Java(u16),
    Operand(usize),
    Temporary(usize),
    ProgramCounter,
    Condition,
    CaughtException,
}

struct Locals {
    indices: HashMap<(Location, Value), u32>,
    extra: Vec<ValType>,
    params: u32,
}

impl Locals {
    fn new(signature: &Signature) -> Self {
        let mut slot = 0;
        let mut indices = HashMap::new();
        for (index, &kind) in signature.params.iter().enumerate() {
            indices.insert((Location::Java(slot), physical_local(kind)), index as u32);
            slot += kind.slots() as u16;
        }
        Self {
            indices,
            extra: Vec::new(),
            params: signature.params.len() as u32,
        }
    }

    fn index(&mut self, location: Location, kind: Value) -> u32 {
        *self
            .indices
            .entry((location, physical_local(kind)))
            .or_insert_with(|| {
                let index = self.params + self.extra.len() as u32;
                self.extra.push(kind.wasm());
                index
            })
    }
}

fn physical_local(kind: Value) -> Value {
    if kind.is_reference() {
        Value::Ref(OBJECT)
    } else {
        kind
    }
}
