//! Resolve the exception edges of small Java blocks after the linker knows
//! which initializers are empty. Unknown calls retain normal dispatch.
use super::*;

pub(super) struct Guarded {
    pub code: Vec<W<'static>>,
    positions: Vec<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Effect {
    Unknown,
    Never,
    After(u32),
    Throws(u32, Option<u32>),
    Test(u32),
}

// The sole call before the Java trace entry is the static initializer.
// Its success dominates every protected block, including handler entries.
fn prefix(code: &[W<'_>], entry: usize, safe: &[Effect]) -> Effect {
    if entry == 1
        && let Some(W::Call(init)) = code.first()
        && safe.get(*init as usize) == Some(&Effect::After(*init))
    {
        return Effect::After(*init);
    }
    Effect::Never
}

fn harmless(op: &W<'_>, safe: &[Effect], prefix: Effect) -> bool {
    use W::*;
    match op {
        Call(index) => safe
            .get(*index as usize)
            .is_some_and(|&effect| effect == Effect::Never || effect == prefix),
        LocalGet(_) | LocalSet(_) | LocalTee(_) | I32Const(_) | I64Const(_) | F32Const(_)
        | F64Const(_) | RefNull(_) | RefIsNull | RefEq | Select | Drop | I32Add | I32Sub
        | I32Mul | I32And | I32Or | I32Xor | I32Shl | I32ShrS | I32ShrU | I64Add | I64Sub
        | I64Mul | I64And | I64Or | I64Xor | I64Shl | I64ShrS | I64ShrU | F32Add | F32Sub
        | F32Mul | F32Div | F32Neg | F64Add | F64Sub | F64Mul | F64Div | F64Neg | I32Eqz
        | I32Eq | I32Ne | I32LtS | I32GtS | I32LeS | I32GeS | I64Eqz | I64Eq | I64Ne | I64LtS
        | I64GtS | I64LeS | I64GeS | I64ExtendI32S | I32WrapI64 | I32Extend8S | I32Extend16S
        | Nop | Return | End | Unreachable => true,
        _ => false,
    }
}

// A single exact exception class is sufficient to select the first matching
// handler. Reject mixed classes, indirect throws and unproved prerequisites.
fn effect(code: &[W<'_>], safe: &[Effect], required: Effect) -> Option<Effect> {
    let init = match required {
        Effect::After(id) => Some(id),
        _ => None,
    };
    let mut thrown = None;
    for (i, op) in code.iter().enumerate() {
        if harmless(op, safe, required) {
            continue;
        }
        let class = match op {
            W::If(_) | W::Else | W::I32DivS | W::I64DivS | W::I32RemS | W::I64RemS => continue,
            W::StructNew(_) | W::StructNewDefault(_)
                if matches!(code.get(i + 1), Some(W::Throw(exceptions::TAG))) =>
            {
                continue;
            }
            W::Throw(exceptions::TAG) => match code.get(i.checked_sub(1)?)? {
                W::StructNew(class) | W::StructNewDefault(class) => *class,
                _ => return None,
            },
            W::Call(id) => match *safe.get(*id as usize)? {
                Effect::Throws(class, pre) if pre.is_none() || pre == init => class,
                _ => return None,
            },
            _ => return None,
        };
        if thrown.replace(class).is_some_and(|old| old != class) {
            return None;
        }
    }
    Some(thrown.map_or(required, |class| Effect::Throws(class, init)))
}

// Match the complete typed arm emitted by lower::catch_block. Keep the
// original payload and handler target. Removing the if loses one label.
fn select_handler(
    dispatch: &mut [W<'static>],
    class: u32,
    safe: &[Effect],
    matches: &impl Fn(u32, u32) -> bool,
) -> bool {
    let [W::End, W::Unreachable, W::End, arms @ ..] = dispatch else {
        return false;
    };
    // local_slots fuses the initial local.set/local.get into a tee.
    // Once selected, feed the block result straight to the operand slot.
    let Some(&W::LocalTee(exception)) = arms.first() else {
        return false;
    };
    for i in (0..arms.len()).step_by(9) {
        let [
            source,
            test_op,
            W::If(BlockType::Empty),
            W::LocalGet(payload),
            W::LocalSet(_),
            W::I32Const(_),
            W::LocalSet(_),
            W::Br(depth),
            W::End,
            ..,
        ] = &mut arms[i..]
        else {
            return false;
        };
        if !matches!(source, W::LocalGet(id) | W::LocalTee(id) if *id == exception)
            || *payload != exception
            || *depth == 0
        {
            return false;
        }
        let expected = match test_op {
            W::RefTestNonNull(HeapType::Concrete(expected)) => *expected,
            W::Call(id) => match safe.get(*id as usize) {
                Some(Effect::Test(expected)) => *expected,
                _ => return false,
            },
            _ => return false,
        };
        if matches(class, expected) {
            *depth -= 1;
            arms[..i + 4].fill(W::Nop);
            arms[i + 8..].fill(W::Nop);
            return true;
        }
    }
    false
}

impl Body {
    pub(in crate::wasm::bytecode) fn defer_catches(&mut self, positions: Vec<usize>) {
        if positions.is_empty() || crate::wasm::split::enabled() {
            return;
        }
        let Instructions::Decoded(code) = &mut self.code else {
            return;
        };
        // Bound temporary storage retained instead of packing during linking.
        if code.len() > 512 {
            return;
        }
        let code = std::mem::take(code);
        self.code = Instructions::Guarded(Box::new(Guarded { code, positions }));
    }

    pub(in crate::wasm::bytecode) fn has_catches(&self) -> bool {
        matches!(self.code, Instructions::Guarded(_))
    }

    pub(in crate::wasm::bytecode) fn exception_effect(&self, safe: &[Effect]) -> Option<Effect> {
        // A scheduler tick can be added to a loop header during final emission.
        if !self.loop_entries.is_empty() {
            return None;
        }
        let code = self.decoded()?;
        let required = prefix(code, self.trace.as_ref()?.entry, safe);
        effect(code, safe, required)
    }

    pub(in crate::wasm::bytecode) fn resolve_catches(
        &mut self,
        safe: &[Effect],
        matches: impl Fn(u32, u32) -> bool,
    ) {
        let Instructions::Guarded(pending) = &mut self.code else {
            return;
        };
        let mut code = std::mem::take(&mut pending.code);
        let required = prefix(
            &code,
            self.trace.as_ref().expect("lowered Java method").entry,
            safe,
        );
        let mut changed = false;
        for region in pending.positions.chunks_exact(3) {
            let [open, close, end] = [region[0], region[1], region[2]];
            if !matches!(code[open..close], [W::Block(_), W::TryTable(..), ..])
                || self.loop_entries.iter().any(|pc| (open..end).contains(pc))
                || !prune(&mut code[open..end], close - open, safe, required, &matches)
            {
                continue;
            }
            changed = true;
        }
        if changed {
            let trace = self.trace.as_mut().expect("lowered Java method");
            super::super::lower::remove_nops(
                &mut code,
                &mut trace.entry,
                &mut self.loop_entries,
                &mut trace.lines,
                &mut [],
            );
        }
        self.code = Instructions::Decoded(code);
        self.compact();
    }
}

// Only the normal exit may branch out of the two wrappers. Preserve all
// ordinary Java blocks, including any copies of finally on normal exits.
fn prune(
    code: &mut [W<'static>],
    close: usize,
    safe: &[Effect],
    required: Effect,
    matches: &impl Fn(u32, u32) -> bool,
) -> bool {
    if close < 3 || !matches!(code[close - 1], W::Return | W::Br(2..)) {
        return false;
    }
    match effect(&code[2..close - 1], safe, required) {
        Some(Effect::Throws(class, _)) => {
            return select_handler(&mut code[close..], class, safe, matches);
        }
        Some(Effect::Never | Effect::After(_)) => {}
        _ => return false,
    }
    match &mut code[close - 1] {
        W::Br(depth) if *depth >= 2 => *depth -= 2,
        W::Return => {}
        _ => return false,
    }
    code[..2].fill(W::Nop);
    code[close..].fill(W::Nop);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use Effect::*;

    #[test]
    fn only_remove_dispatch_when_every_call_is_proven() {
        let mut code = vec![];
        exceptions::open_catch(&mut code);
        code.extend([W::Call(1), W::Call(2), W::Br(6)]);
        let close = code.len();
        exceptions::close_catch(&mut code);
        code.push(W::Throw(exceptions::TAG));
        assert!(!prune(
            &mut code,
            close,
            &[Unknown, Never, Unknown],
            Never,
            &|a, b| a == b
        ));
        assert!(matches!(code[4], W::Br(6)));
        assert!(prune(
            &mut code,
            close,
            &[Unknown, Never, Never],
            Never,
            &|a, b| a == b
        ));
        assert!(matches!(
            code[..5],
            [W::Nop, W::Nop, W::Call(1), W::Call(2), W::Br(4)]
        ));
        assert!(code[close..].iter().all(|op| matches!(op, W::Nop)));
    }

    #[test]
    fn registration_requires_the_same_completed_prefix() {
        let safe = [After(0), After(1), After(0)];
        let call = W::Call(2);
        assert!(!harmless(&call, &safe, prefix(&[W::Call(0)], 0, &safe)));
        assert!(!harmless(&call, &safe, prefix(&[W::Call(1)], 1, &safe)));
        assert!(harmless(&call, &safe, prefix(&[W::Call(0)], 1, &safe)));
    }

    #[test]
    fn keep_explicit_throw_and_unsupported_control_flow() {
        for op in [W::Throw(exceptions::TAG), W::Call(0), W::BrIf(3)] {
            let mut code = vec![];
            exceptions::open_catch(&mut code);
            code.extend([op, W::Return]);
            assert!(!prune(&mut code, 4, &[], Never, &|a, b| a == b));
            assert!(matches!(code[1], W::TryTable(..)));
        }
    }

    #[test]
    fn exact_class_requires_all_throw_sites_and_calls_to_agree() {
        let ops = [
            W::StructNewDefault(3),
            W::Throw(exceptions::TAG),
            W::Call(0),
        ];
        let safe = [Throws(3, Some(1))];
        assert_eq!(effect(&ops, &safe, After(1)), Some(safe[0]));
        assert_eq!(effect(&ops, &safe, After(2)), None);
        assert_eq!(effect(&ops, &[Throws(4, None)], Never), None);
        assert_eq!(effect(&ops, &[Unknown], Never), None);
    }

    #[test]
    fn select_first_matching_arm_and_preserve_branch_target() {
        let mut code = vec![];
        exceptions::open_catch(&mut code);
        code.extend([W::Call(0), W::Return]);
        exceptions::close_catch(&mut code);
        for class in [7, 3, 1] {
            code.extend([
                if class == 7 {
                    W::LocalTee(4)
                } else {
                    W::LocalGet(4)
                },
                if class == 3 {
                    W::Call(1)
                } else {
                    W::RefTestNonNull(HeapType::Concrete(class))
                },
                W::If(BlockType::Empty),
                W::LocalGet(4),
                W::LocalSet(5),
                W::I32Const(class as i32),
                W::LocalSet(6),
                W::Br(5),
                W::End,
            ]);
        }
        code.extend([W::LocalGet(4), W::Throw(exceptions::TAG)]);
        let safe = [Throws(5, None), Test(3)];
        assert!(!prune(&mut code, 4, &safe, Never, &|a, b| a == b));
        assert!(prune(&mut code, 4, &safe, Never, &|a, b| a >= b));
        code.retain(|op| !matches!(op, W::Nop));
        assert!(matches!(
            code[7..],
            [W::LocalSet(5), W::I32Const(3), W::LocalSet(6), W::Br(4)]
        ));
    }
}
