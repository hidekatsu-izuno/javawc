//! Follow the observed event through local variables and statically bound
//! helpers. Only the startup callback runs application code. This pass supplies
//! the scope information needed earlier, when linking injection sites.
use super::*;
use crate::java::classfile::{ClassFile, FINAL, Method, Number, PRIVATE};
use crate::wasm::bytecode::decode::{self, CallKind, Comparison, Op};
use std::collections::HashMap;

#[derive(Clone, Default)]
enum Argument {
    #[default]
    Unknown,
    Event,
    Class(String),
    Int(i32),
}

type Scopes = HashMap<String, (bool, bool)>;
type Locals = HashMap<u16, Argument>;

pub(super) fn link(
    file: &ClassFile,
    method: &Method,
    index: usize,
    scopes: &mut Scopes,
) -> Result<()> {
    // Only the observed event and BeanManager references are legal parameters.
    let slot = index + usize::from(method.access & STATIC == 0);
    let locals = Locals::from([(slot as u16, Argument::Event)]);
    // Bound the work even for recursive helpers and repeated calls.
    visit(file, method, locals, scopes, 0, &mut 256)
}

fn visit(
    file: &ClassFile,
    method: &Method,
    mut locals: Locals,
    scopes: &mut Scopes,
    depth: usize,
    remaining: &mut usize,
) -> Result<()> {
    let Some(body) = &method.code else {
        return Ok(());
    };
    if depth >= 16 || *remaining == 0 {
        return Ok(());
    }
    *remaining -= 1;
    let ops = decode::instructions(file, &body.bytes)?;
    // Keep a known suffix only. An unmodelled instruction discards stack
    // facts, but does not invalidate independent local variables.
    let mut stack = Vec::<Argument>::new();
    let mut next = 0;
    for (pc, op) in &ops {
        if *pc < next {
            continue;
        }
        if body.handlers.iter().any(|h| h.start <= *pc && *pc < h.end) {
            break;
        }
        match op {
            Op::Nop | Op::Cast { test: false, .. } => {}
            Op::ClassLiteral { name, .. } => stack.push(Argument::Class(name.clone())),
            Op::Constant(Number::Int(n)) => stack.push(Argument::Int(*n)),
            Op::Load(_, slot) => stack.push(locals.get(slot).cloned().unwrap_or_default()),
            Op::Store(_, slot) => {
                locals.insert(*slot, stack.pop().unwrap_or_default());
            }
            Op::Increment(slot, _) => {
                locals.remove(slot);
            }
            Op::Jump(target) if target > pc => next = *target,
            Op::Branch {
                target,
                comparison: Comparison::Int { instruction, unary },
            } => {
                let right = if *unary {
                    0
                } else if let Some(Argument::Int(n)) = stack.pop() {
                    n
                } else {
                    break;
                };
                let Some(Argument::Int(left)) = stack.pop() else {
                    break;
                };
                let taken = match instruction {
                    W::I32Eq => left == right,
                    W::I32Ne => left != right,
                    W::I32LtS => left < right,
                    W::I32LeS => left <= right,
                    W::I32GtS => left > right,
                    W::I32GeS => left >= right,
                    _ => break,
                };
                if taken {
                    if target <= pc {
                        break;
                    }
                    next = *target;
                }
            }
            Op::Call {
                method: target,
                kind,
                ..
            } => {
                let Some(sig) = signatures::method(&target.descriptor) else {
                    break;
                };
                let static_call = matches!(kind, CallKind::Static);
                let n = sig.formals.len() + usize::from(!static_call);
                let args = stack.split_off(stack.len().saturating_sub(n));
                if args.len() == n
                    && target.class == S::BeforeBeanDiscovery.name()
                    && target.name == "addScope"
                    && target.descriptor == "(Ljava/lang/Class;ZZ)V"
                    && let [
                        Argument::Event,
                        Argument::Class(name),
                        Argument::Int(normal),
                        Argument::Int(passivating),
                    ] = &args[..]
                {
                    let flags = (*normal != 0, *passivating != 0);
                    if flags != (false, true) {
                        let previous = scopes.insert(format!("L{name};"), flags);
                        ensure!(
                            previous.is_none_or(|old| old == flags),
                            "conflicting scope registration for {name}"
                        );
                    }
                } else if target.class == file.name
                    && args.iter().any(|a| matches!(a, Argument::Event))
                    && let Some(helper) = file
                        .methods
                        .iter()
                        .find(|m| m.name == target.name && m.descriptor == target.descriptor)
                    && (static_call
                        || matches!(kind, CallKind::Special)
                        || helper.access & (PRIVATE | FINAL) != 0
                        || file.access & FINAL != 0)
                {
                    let mut slot = u16::from(!static_call);
                    let mut bindings = Locals::new();
                    // An unknown receiver or leading argument may precede the
                    // known suffix. Align known arguments from the right.
                    for (i, ty) in sig.formals.iter().enumerate() {
                        let distance = sig.formals.len() - i;
                        if let Some(pos) = args.len().checked_sub(distance) {
                            bindings.insert(slot, args[pos].clone());
                        }
                        slot += if matches!(ty, Type::Primitive('J' | 'D')) {
                            2
                        } else {
                            1
                        };
                    }
                    visit(file, helper, bindings, scopes, depth + 1, remaining)?;
                }
                if sig.result != Type::Primitive('V') {
                    stack.push(Argument::Unknown);
                }
            }
            _ if op.ends_block() => break,
            _ => stack.clear(),
        }
    }
    Ok(())
}
