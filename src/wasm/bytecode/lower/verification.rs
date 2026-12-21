//! Verify stack map frames and operand types independently of Wasm code generation.

use std::collections::HashMap;

use crate::java::classfile::{Method, STATIC};

use super::*;

pub(in crate::wasm) fn verify_class(
    class: &ClassFile,
    check_reference: impl FnMut(&str, &str) -> Result<bool>,
) -> Result<()> {
    verify_with_loads(class, None, check_reference)
}

pub(in crate::wasm::bytecode) fn verify_with_loads(
    class: &ClassFile,
    loads: Option<&mut Vec<String>>,
    check_reference: impl FnMut(&str, &str) -> Result<bool>,
) -> Result<()> {
    verify_methods(class, loads, check_reference, 0, Err)
}

/// ClassFile.verify inspects a detached model without loading the class.
/// Check known superclasses, leaving unresolved dependencies to the loader.
pub(in crate::wasm) fn verification_errors(class: &ClassFile) -> Vec<String> {
    let mut errors = Vec::new();
    let check = |actual: &str, expected: &str| {
        let Some(target) = Builtin::by_name(expected) else { return Ok(true) };
        if target.is_interface() {
            return Ok(true);
        }
        if actual.starts_with('[') {
            return Ok(false);
        }
        let actual = if actual == class.name {
            class.super_class.as_deref().unwrap_or(actual)
        } else {
            actual
        };
        let Some(source) = Builtin::by_name(actual) else { return Ok(true) };
        Ok(std::iter::successors(Some(source), |ty| ty.parent()).any(|ty| ty == target))
    };
    // OpenJDK's Class-File API skips bridges. Class loading still verifies them.
    use crate::java::classfile::{ABSTRACT, BRIDGE, NATIVE};
    let result = verify_methods(class, None, check, ABSTRACT | BRIDGE | NATIVE, |error| {
        errors.push(format!("{error:#}"));
        Ok(())
    });
    if let Err(error) = result {
        errors.push(format!("{error:#}"));
    }
    errors
}

fn verify_methods(
    class: &ClassFile,
    loads: Option<&mut Vec<String>>,
    mut check_reference: impl FnMut(&str, &str) -> Result<bool>,
    skip_flags: u16,
    mut report: impl FnMut(anyhow::Error) -> Result<()>,
) -> Result<()> {
    // Older classfiles can use return-address values and infer their frames.
    // Their lowering path already performs its own frame inference.
    if class.version.major < 51 {
        return Ok(());
    }
    let mut types = Types {
        loads,
        check_reference: &mut check_reference,
        references: Vec::new(),
        ids: HashMap::new(),
        comparisons: HashMap::new(),
    };
    for method in &class.methods {
        if method.access & skip_flags != 0 {
            continue;
        }
        if let Some(code) = &method.code {
            if let Err(error) = verify_method(class, method, code, &mut types)
                .with_context(|| format!("{}.{}{}", class.name, method.name, method.descriptor))
            {
                report(error)?;
            }
        }
    }
    Ok(())
}

fn verify_method(
    class: &ClassFile,
    method: &Method,
    code: &Code,
    types: &mut Types<'_>,
) -> Result<()> {
    let instructions = decode::instructions(class, &code.bytes)?;
    let instruction_at = |offset| {
        instructions
            .binary_search_by_key(&offset, |(pc, _)| *pc)
            .ok()
            .map(|index| &instructions[index].1)
    };
    let mut signature = types.signature(&method.descriptor)?;
    let owner = types.reference(&class.name)?;
    let uninitialized_this = (method.name == CONSTRUCTOR && class.super_class.is_some()).then_some(
        Value::Uninitialized {
            class: owner,
            allocation: None,
        },
    );
    if method.access & STATIC == 0 {
        signature
            .params
            .insert(0, uninitialized_this.unwrap_or(Value::Ref(owner)));
    }
    let initial = Frame::new(signature.params.iter().copied().map(Some), Vec::new(), code)?;
    let frames = read_stack_maps(code, &signature, &mut |tag, input| {
        Ok(match tag {
            5 => Value::Null,
            6 => uninitialized_this.context("uninitializedThis outside constructor")?,
            7 => Value::Ref(types.reference(&class.class_ref(input.u16()?)?)?),
            8 => {
                let site = usize::from(input.u16()?);
                ensure!(
                    matches!(instruction_at(site), Some(Op::New { .. })),
                    "invalid allocation site {site}"
                );
                uninitialized(site)
            }
            _ => bail!("invalid StackMapTable verification type {tag}"),
        })
    })?;
    for &offset in frames.keys() {
        ensure!(
            instruction_at(offset).is_some(),
            "frame offset {offset} is not an instruction"
        );
    }
    for handler in &code.handlers {
        ensure!(
            instruction_at(handler.start).is_some()
                && (handler.end == code.bytes.len() || instruction_at(handler.end).is_some()),
            "exception handler range does not start or end on an instruction boundary"
        );
        let target = frames
            .get(&handler.target)
            .context("exception handler has no StackMapTable frame")?;
        let [expected @ Value::Ref(_)] = target.stack.as_slice() else {
            bail!("handler frame requires one exception reference");
        };
        let caught = types.reference(handler.class.as_deref().unwrap_or("java/lang/Throwable"))?;
        ensure!(
            types.assignable(Value::Ref(caught), *expected)?,
            "incompatible handler frame exception type"
        );
    }

    let mut incoming = Some(initial.clone());
    for (offset, operation) in &instructions {
        incoming = (|| -> Result<Option<Frame>> {
            let mut frame = match (frames.get(offset), incoming.take()) {
                (Some(declared), incoming) => {
                    if let Some(frame) = incoming {
                        frame.check_assignable(declared, |actual, expected| {
                            types.assignable(actual, expected)
                        })?;
                    }
                    declared.clone()
                }
                (None, incoming) => incoming.context("missing StackMapTable frame")?,
            };
            verify_exception_edges(&frame, *offset, operation, &frames, code, types)?;
            verify_instruction(
                class,
                &signature,
                (*offset, operation),
                &mut frame,
                types,
                instruction_at,
            )?;
            for target in operation.targets() {
                let target = if target == 0 {
                    frames.get(&0).unwrap_or(&initial)
                } else {
                    frames.get(&target).with_context(|| {
                        format!("missing StackMapTable frame at branch target {target}")
                    })?
                };
                frame.check_assignable(target, |actual, expected| {
                    types.assignable(actual, expected)
                })?;
            }
            Ok((!matches!(
                operation,
                Op::Jump(_) | Op::Switch(_) | Op::Return(_) | Op::Throw
            ))
            .then_some(frame))
        })()
        .with_context(|| format!("bytecode offset {offset}"))?;
    }
    ensure!(incoming.is_none(), "method falls through end of Code");
    Ok(())
}

fn verify_exception_edges(
    frame: &Frame,
    offset: usize,
    operation: &Op,
    frames: &BTreeMap<usize, Frame>,
    code: &Code,
    types: &mut Types<'_>,
) -> Result<()> {
    let mut handlers = code
        .handlers
        .iter()
        .filter(|handler| (handler.start..handler.end).contains(&offset))
        .peekable();
    if handlers.peek().is_none() {
        return Ok(());
    }
    let mut failed = None;
    if let Op::Call {
        kind: CallKind::Special,
        method,
        ..
    } = operation
        && method.name == CONSTRUCTOR
    {
        let arguments = types.signature(&method.descriptor)?.params.len();
        let receiver = frame
            .stack
            .len()
            .checked_sub(arguments + 1)
            .map(|index| frame.stack[index]);
        if let Some(receiver @ Value::Uninitialized { .. }) = receiver {
            let mut failure = frame.clone();
            for slot in &mut failure.locals {
                if *slot == Some(receiver) {
                    *slot = None;
                }
            }
            failed = Some(failure);
        }
    }
    let source = failed.as_ref().unwrap_or(frame);
    for handler in handlers {
        source
            .check_locals(&frames[&handler.target], |actual, expected| {
                types.assignable(actual, expected)
            })
            .with_context(|| format!("exception edge to bytecode offset {}", handler.target))?;
    }
    Ok(())
}

fn verify_instruction<'a>(
    class: &ClassFile,
    signature: &Signature,
    (offset, operation): (usize, &Op),
    frame: &mut Frame,
    types: &mut Types<'_>,
    instruction_at: impl Fn(usize) -> Option<&'a Op>,
) -> Result<()> {
    use Value::{Int, Null, Ref, Uninitialized};
    const REFERENCE: Value = Ref(OBJECT);

    match operation {
        Op::Nop | Op::Jump(_) => {}
        Op::Jsr { .. } | Op::Ret(_) | Op::EnterSubroutine { .. } => {
            unreachable!("the stack map verifier cannot receive legacy subroutines")
        }
        Op::Null => frame.push(Null)?,
        Op::New { name, .. } => {
            ensure!(!name.starts_with('['), "new requires a class type");
            let value = uninitialized(offset);
            ensure!(
                !frame.stack.contains(&value),
                "allocation site reused with an uninitialized operand"
            );
            for slot in &mut frame.locals {
                if *slot == Some(value) {
                    *slot = None;
                }
            }
            frame.push(value)?;
        }
        Op::NewArray(descriptor) => {
            frame.pop(Int)?;
            frame.push(Ref(types.reference(descriptor)?))?;
        }
        Op::NewReferenceArray { component, .. } => {
            frame.pop(Int)?;
            frame.push(Ref(
                types.reference(&arrays::reference_descriptor(component))?
            ))?;
        }
        Op::MultiArray {
            class, dimensions, ..
        } => {
            let rank = class.bytes().take_while(|&byte| byte == b'[').count();
            ensure!(
                *dimensions > 0 && usize::from(*dimensions) <= rank,
                "multianewarray dimensions exceed array rank"
            );
            for _ in 0..*dimensions {
                frame.pop(Int)?;
            }
            frame.push(Ref(types.reference(class)?))?;
        }
        Op::ArrayLength => {
            let array = frame.pop_top()?;
            ensure!(
                array == Null || types.component(array).is_some(),
                "arraylength requires an array reference"
            );
            frame.push(Int)?;
        }
        Op::ArrayAccess { element, write } => {
            if *write {
                types.pop(frame, element.null_component().kind())?;
            }
            frame.pop(Int)?;
            let array = frame.pop_top()?;
            let component = if array == Null {
                element.null_component()
            } else {
                types
                    .component(array)
                    .context("array access requires an array reference")?
            };
            element.verify(component)?;
            if !write {
                let value = component.kind();
                frame.push(if array == Null && value.is_reference() {
                    Null
                } else {
                    value
                })?;
            }
        }
        Op::Constant(number) => frame.push(Value::literal(*number).0)?,
        Op::String(_) => frame.push(Ref(types.reference("java/lang/String")?))?,
        Op::MethodTypeLiteral(..) => {
            frame.push(Ref(types.reference("java/lang/invoke/MethodType")?))?
        }
        Op::MethodHandleLiteral(_) => {
            frame.push(Ref(types.reference("java/lang/invoke/MethodHandle")?))?
        }
        Op::ClassLiteral { name, .. } => {
            types.reference(name)?;
            frame.push(Ref(types.reference("java/lang/Class")?))?;
        }
        Op::DynamicConstant(index) => {
            let constant = class
                .dynamic_constant(*index)?
                .context("expected a dynamic constant")?;
            frame.push(types.field(&constant.descriptor)?)?;
        }
        Op::Load(kind, slot) => {
            let actual = frame.local(*slot)?;
            ensure!(
                actual == *kind || kind.is_reference() && actual.is_reference(),
                "local {slot} is not initialized as {kind:?}"
            );
            frame.push(actual)?;
        }
        Op::Store(kind, slot) => {
            let actual = frame.pop_top()?;
            ensure!(
                actual == *kind || kind.is_reference() && actual.is_reference(),
                "operand stack expected {kind:?}, found {actual:?}"
            );
            frame.store(*slot, actual, None)?;
        }
        Op::Increment(slot, _) => ensure!(frame.local(*slot)? == Int, "iinc requires an int local"),
        Op::Drop(width) => {
            frame.take_slots(*width)?;
        }
        Op::Duplicate { width, beneath } => {
            let top = frame.take_slots(*width)?;
            let displaced = frame.take_slots(*beneath)?;
            for value in top
                .iter()
                .copied()
                .chain(displaced)
                .chain(top.iter().copied())
            {
                frame.push(value)?;
            }
        }
        Op::Swap => {
            let first = frame.take_slots(1)?[0];
            let second = frame.take_slots(1)?[0];
            frame.push(first)?;
            frame.push(second)?;
        }
        Op::Monitor(_) => types.pop(frame, REFERENCE)?,
        Op::Throw => {
            let throwable = types.reference("java/lang/Throwable")?;
            types.pop(frame, Ref(throwable))?;
        }
        Op::Divide { value, .. } | Op::Compare(value, _) => {
            frame.pop(*value)?;
            frame.pop(*value)?;
            frame.push(if matches!(operation, Op::Compare(_, _)) {
                Int
            } else {
                *value
            })?;
        }
        Op::Numeric {
            left,
            right,
            output,
            ..
        } => {
            if let Some(kind) = right {
                frame.pop(*kind)?;
            }
            frame.pop(*left)?;
            frame.push(*output)?;
        }
        Op::InvokeDynamic(index) => {
            let call = types.signature(&class.dynamic_call(*index)?.descriptor)?;
            types.pop_arguments(frame, &call)?;
            if let Some(result) = call.result {
                frame.push(result)?;
            }
        }
        Op::Call { kind, method, .. } => {
            let call = types.signature(&method.descriptor)?;
            if let CallKind::Interface(count) = kind {
                ensure!(
                    usize::from(*count)
                        == 1 + call.params.iter().map(|param| param.slots()).sum::<usize>(),
                    "invokeinterface count does not match its descriptor"
                );
            }
            types.pop_arguments(frame, &call)?;
            if method.name == CONSTRUCTOR {
                let receiver = frame.pop_top()?;
                let Uninitialized { allocation, .. } = receiver else {
                    bail!("constructor requires an uninitialized receiver");
                };
                ensure!(call.result.is_none(), "constructor must return void");
                if let Some(site) = allocation {
                    ensure!(
                        matches!(instruction_at(site), Some(Op::New { name, .. }) if name == &method.class),
                        "constructor must initialize the allocated class"
                    );
                } else {
                    ensure!(
                        method.class == class.name
                            || class.super_class.as_deref() == Some(method.class.as_str()),
                        "constructor must call its own or its direct superclass constructor"
                    );
                }
                let initialized = if allocation.is_some() {
                    &method.class
                } else {
                    &class.name
                };
                frame.initialize(receiver, types.reference(initialized)?);
            } else if !matches!(kind, CallKind::Static) {
                let receiver = match kind {
                    CallKind::Special => &class.name,
                    CallKind::Interface(_) => {
                        // Comparing a different receiver type with an interface
                        // loads the target during verification. The instruction
                        // itself checks implementation at run time.
                        if types.loads.is_some()
                            && let Some(Ref(actual)) = frame.stack.last()
                            && *actual != types.reference(&method.class)?
                        {
                            types.loads.as_mut().unwrap().push(method.class.clone());
                        }
                        "java/lang/Object"
                    }
                    _ => &method.class,
                };
                let receiver = types.reference(receiver)?;
                types.pop(frame, Ref(receiver))?;
            }
            if let Some(result) = call.result {
                frame.push(result)?;
            }
        }
        Op::Field {
            field,
            write,
            is_static,
            ..
        } => {
            let kind = types.field(&field.descriptor)?;
            if *write {
                types.pop(frame, kind)?;
            }
            if !is_static {
                let receiver = frame.pop_top()?;
                let early_write = matches!(
                    receiver,
                    Uninitialized {
                        allocation: None,
                        ..
                    }
                ) && *write
                    && field.class == class.name
                    && class.fields.iter().any(|declared| {
                        declared.name == field.name && declared.descriptor == field.descriptor
                    });
                let expected = types.reference(&field.class)?;
                ensure!(
                    early_write || types.assignable(receiver, Ref(expected))?,
                    "incompatible instance field receiver"
                );
            }
            if !write {
                frame.push(kind)?;
            }
        }
        Op::Cast { class, test, .. } => {
            types.pop(frame, REFERENCE)?;
            let target = types.reference(class)?;
            frame.push(if *test { Int } else { Ref(target) })?;
        }
        Op::Branch { comparison, .. } => {
            let (kind, unary) = match comparison {
                Comparison::Int { unary, .. } => (Int, *unary),
                Comparison::Reference { unary, .. } => (REFERENCE, *unary),
            };
            types.pop(frame, kind)?;
            if !unary {
                types.pop(frame, kind)?;
            }
        }
        Op::Switch(_) => frame.pop(Int)?,
        Op::Return(kind) => {
            ensure!(
                !frame.uninitialized_this,
                "constructor returns before its superclass is initialized"
            );
            match (*kind, signature.result) {
                (None, None) => {}
                (Some(opcode), Some(expected))
                    if opcode == expected || opcode.is_reference() && expected.is_reference() =>
                {
                    types.pop(frame, expected)?
                }
                _ => bail!("return opcode does not match method descriptor"),
            }
        }
    }
    Ok(())
}

fn uninitialized(offset: usize) -> Value {
    Value::Uninitialized {
        class: OBJECT,
        allocation: Some(offset),
    }
}

struct Reference {
    name: String,
    component: Option<Component>,
}

struct Types<'a> {
    loads: Option<&'a mut Vec<String>>,
    check_reference: &'a mut dyn FnMut(&str, &str) -> Result<bool>,
    references: Vec<Reference>,
    ids: HashMap<String, u32>,
    comparisons: HashMap<(u32, u32), bool>,
}

impl Types<'_> {
    fn reference(&mut self, name: &str) -> Result<u32> {
        if name == "java/lang/Object" {
            return Ok(OBJECT);
        }
        if let Some(&id) = self.ids.get(name) {
            return Ok(id);
        }
        let component = if let Some(component) = name.strip_prefix('[') {
            ensure!(
                name.len() - name.trim_start_matches('[').len() <= 255,
                "array descriptor exceeds 255 dimensions"
            );
            Some(match component.as_bytes() {
                [code] => {
                    Value::from_descriptor(*code)?;
                    Component::Primitive(*code)
                }
                [b'L', leaf @ .., b';'] if !leaf.is_empty() => {
                    Component::Reference(self.reference(&component[1..component.len() - 1])?)
                }
                [b'[', ..] => Component::Reference(self.reference(component)?),
                _ => bail!("invalid array descriptor {name}"),
            })
        } else {
            None
        };
        self.references.push(Reference {
            name: name.into(),
            component,
        });
        let id = self.references.len() as u32;
        self.ids.insert(name.into(), id);
        Ok(id)
    }

    fn component(&self, value: Value) -> Option<Component> {
        match value {
            Value::Ref(id) if id != OBJECT => self.references[id as usize - 1].component,
            _ => None,
        }
    }

    fn name(references: &[Reference], id: u32) -> &str {
        if id == OBJECT {
            "java/lang/Object"
        } else {
            &references[id as usize - 1].name
        }
    }

    fn signature(&mut self, descriptor: &str) -> Result<Signature> {
        Signature::parse(descriptor, |name| self.reference(name))
    }

    fn field(&mut self, descriptor: &str) -> Result<Value> {
        field_type(descriptor, |name| self.reference(name))
    }

    fn pop(&mut self, frame: &mut Frame, expected: Value) -> Result<()> {
        frame.pop_assignable(expected, |actual, expected| {
            self.assignable(actual, expected)
        })
    }

    fn pop_arguments(&mut self, frame: &mut Frame, signature: &Signature) -> Result<()> {
        for &parameter in signature.params.iter().rev() {
            self.pop(frame, parameter)?;
        }
        Ok(())
    }

    fn assignable(&mut self, actual: Value, expected: Value) -> Result<bool> {
        if actual == expected {
            return Ok(true);
        }
        Ok(match (actual, expected) {
            (Value::Null, Value::Ref(_)) | (Value::Ref(_), Value::Ref(OBJECT)) => true,
            (Value::Ref(from), Value::Ref(to)) => {
                match (self.component(actual), self.component(expected)) {
                    (Some(Component::Reference(actual)), Some(Component::Reference(expected))) => {
                        return self.assignable(Value::Ref(actual), Value::Ref(expected));
                    }
                    (Some(actual), Some(expected)) => actual == expected,
                    (None, Some(_)) => false,
                    (_, None) => {
                        if let Some(&known) = self.comparisons.get(&(from, to)) {
                            return Ok(known);
                        }
                        let actual_name = Self::name(&self.references, from);
                        let expected_name = Self::name(&self.references, to);
                        if let Some(loads) = &mut self.loads {
                            loads.push(expected_name.to_owned());
                        }
                        let fits = (self.check_reference)(actual_name, expected_name)?;
                        ensure!(fits, "{actual_name} is not assignable to {expected_name}");
                        self.comparisons.insert((from, to), fits);
                        fits
                    }
                }
            }
            _ => false,
        })
    }
}
