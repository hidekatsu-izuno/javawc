//! Proofs for omitting redundant null and divisor checks on normal control-flow edges.

use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Origin {
    Local(u16),
    NonNull,
    NonNullLocal(u16),
    Guard { slot: u16, when_true: bool },
}

#[derive(Clone, Default)]
pub(super) struct FlowFacts {
    pub(super) locals: BTreeSet<u16>,
    divisors: BTreeMap<u16, Excluded>,
    // Keyed by stack height in values, including the operand itself.
    pub(super) stack: BTreeMap<usize, Origin>,
}

// These are the only two divisor values that can cause a signed Wasm
// operation to trap. Keep the proofs independent across short-circuit tests.
#[derive(Clone, Copy, Default)]
pub(super) struct Excluded {
    zero: bool,
    minus_one: bool,
}

impl FlowFacts {
    pub(super) fn invalidate(&mut self, written: u16) {
        self.locals.remove(&written);
        self.divisors.remove(&written);
        self.stack.retain(|_, origin| {
            if *origin == Origin::NonNullLocal(written) {
                *origin = Origin::NonNull;
                return true;
            }
            !matches!(
                *origin, Origin::Local(slot) | Origin::Guard { slot, .. } if slot == written
            )
        });
    }

    pub(super) fn known(&self, height: usize) -> bool {
        match self.stack.get(&height) {
            Some(Origin::NonNull | Origin::NonNullLocal(_)) => true,
            Some(Origin::Local(slot)) => self.locals.contains(slot),
            _ => false,
        }
    }

    // Only the normal return edge gets these facts. Keep the call itself,
    // including evaluation of the message and any lazy supplier invocation.
    pub(super) fn objects_call(&mut self, method: &MethodRef, height: usize) -> Option<Origin> {
        match (method.name.as_str(), method.descriptor.as_str()) {
            ("requireNonNull", signature) => {
                let argument = match signature {
                    "(Ljava/lang/Object;)Ljava/lang/Object;" => height,
                    "(Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/Object;"
                    | "(Ljava/lang/Object;Ljava/util/function/Supplier;)Ljava/lang/Object;" => {
                        height.checked_sub(1)?
                    }
                    _ => return None,
                };
                if let Some(Origin::Local(slot)) = self.stack.get(&argument) {
                    self.locals.insert(*slot);
                }
                Some(Origin::NonNull)
            }
            // The fallback can be used, so neither input is proven non-null.
            ("requireNonNullElse", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;")
            | (
                "requireNonNullElseGet",
                "(Ljava/lang/Object;Ljava/util/function/Supplier;)Ljava/lang/Object;",
            ) => Some(Origin::NonNull),
            ("nonNull" | "isNull", "(Ljava/lang/Object;)Z") => {
                let Origin::Local(slot) = self.stack.get(&height)? else {
                    return None;
                };
                Some(Origin::Guard {
                    slot: *slot,
                    when_true: method.name == "nonNull",
                })
            }
            _ => None,
        }
    }

    // Branch outcome on which the tested local is known not to be null.
    pub(super) fn guard(&self, height: usize, comparison: &Comparison) -> Option<(bool, u16)> {
        // Equality with a proven non-null operand establishes the same fact
        // for the other operand. Inequality proves nothing about it.
        if let Comparison::Reference {
            unary: false,
            equal,
        } = comparison
        {
            let left = height.checked_sub(1)?;
            for (candidate, other) in [(left, height), (height, left)] {
                if let Some(Origin::Local(slot)) = self.stack.get(&candidate)
                    && self.known(other)
                {
                    return Some((*equal, *slot));
                }
            }
            return None;
        }
        match (self.stack.get(&height)?, comparison) {
            (Origin::Local(slot), Comparison::Reference { unary: true, equal }) => {
                Some((!*equal, *slot))
            }
            (
                Origin::Guard { slot, when_true },
                Comparison::Int {
                    unary: true,
                    instruction,
                },
            ) => match instruction {
                W::I32Eq => Some((!*when_true, *slot)),
                W::I32Ne => Some((*when_true, *slot)),
                _ => None,
            },
            _ => None,
        }
    }

    pub(super) fn divisor_guard(block: &[(usize, Op)], taken: bool) -> Option<(u16, Excluded)> {
        use crate::java::classfile::Number;
        let ((_, Op::Branch { comparison, .. }), prefix) = block.split_last()? else {
            return None;
        };
        let Comparison::Int { unary, instruction } = comparison else {
            return None;
        };
        let (slot, bound, reversed) = match (*unary, prefix) {
            (true, [.., (_, Op::Load(Value::Int, slot))]) => (slot, 0, false),
            (
                false,
                [
                    ..,
                    (_, Op::Load(Value::Int, slot)),
                    (_, Op::Constant(Number::Int(n))),
                ],
            ) => (slot, i64::from(*n), false),
            (
                false,
                [
                    ..,
                    (_, Op::Constant(Number::Int(n))),
                    (_, Op::Load(Value::Int, slot)),
                ],
            ) => (slot, i64::from(*n), true),
            (
                true,
                [
                    ..,
                    (_, Op::Load(Value::Long, slot)),
                    (_, Op::Constant(Number::Long(n))),
                    (_, Op::Compare(Value::Long, 0)),
                ],
            ) => (slot, *n, false),
            (
                true,
                [
                    ..,
                    (_, Op::Constant(Number::Long(n))),
                    (_, Op::Load(Value::Long, slot)),
                    (_, Op::Compare(Value::Long, 0)),
                ],
            ) => (slot, *n, true),
            _ => return None,
        };
        // Test each exceptional value directly instead of shifting an
        // inclusive bound, which could overflow at MIN_VALUE or MAX_VALUE.
        let excludes = |candidate| {
            let (a, b) = if reversed {
                (bound, candidate)
            } else {
                (candidate, bound)
            };
            let branch = match instruction {
                W::I32Eq => a == b,
                W::I32Ne => a != b,
                W::I32LtS => a < b,
                W::I32LeS => a <= b,
                W::I32GtS => a > b,
                W::I32GeS => a >= b,
                _ => return false,
            };
            branch != taken
        };
        let proof = Excluded {
            zero: excludes(0),
            minus_one: excludes(-1),
        };
        (proof.zero || proof.minus_one).then_some((*slot, proof))
    }

    pub(super) fn safe_divisor(
        &self,
        last: Option<&W<'_>>,
        locals: &Locals,
        kind: Value,
        remainder: bool,
    ) -> bool {
        let Some(W::LocalGet(index)) = last else {
            return false;
        };
        // Before local compaction every Java slot has a distinct index.
        // rem_s accepts MIN % -1, whereas div_s would trap.
        self.divisors.iter().any(|(&slot, proof)| {
            proof.zero
                && (proof.minus_one || remainder)
                && locals.indices.get(&(Location::Java(slot), kind)) == Some(index)
        })
    }

    /// Inline a resolved helper only if the caller has proved the exact
    /// divisor safe. Loading both arguments and initializing the declaring
    /// class still occur in their original order.
    pub(super) fn division_helper<R: Read + Seek>(
        &self,
        method: &MethodRef,
        target: u32,
        locals: &mut Locals,
        link: &mut Linker<R>,
        code: &mut Instructions,
    ) -> bool {
        use crate::java::classfile::{NATIVE, STATIC, SYNCHRONIZED};
        let kind = match method.descriptor.as_str() {
            "(II)I" => Value::Int,
            "(JJ)J" => Value::Long,
            _ => return false,
        };
        if !self.safe_divisor(code.last(), locals, kind, true)
            || !link.direct_method(target, method)
            || crate::wasm::split::enabled()
        {
            return false;
        }
        let Some(class) = link.classes.loaded(&method.class) else {
            return false;
        };
        if link.classes.defined_identity(class).is_some() {
            return false;
        }
        let Some(file) = link.classes.file(class) else {
            return false;
        };
        let Some(helper) = file
            .methods
            .iter()
            .find(|m| m.name == method.name && m.descriptor == method.descriptor)
        else {
            return false;
        };
        if helper.access & (STATIC | SYNCHRONIZED | NATIVE) != STATIC {
            return false;
        }
        let Some(body) = &helper.code else {
            return false;
        };
        if !body.handlers.is_empty() || body.bytes.len() > 24 {
            return false;
        }
        let Ok(ops) = decode::instructions(&file, &body.bytes) else {
            return false;
        };
        let Some(&W::LocalGet(divisor)) = code.last() else {
            return false;
        };
        let Some(expression) = DivisionExpr::parse(&ops, kind) else {
            return false;
        };
        if expression.quotient && !self.safe_divisor(code.last(), locals, kind, false) {
            return false;
        }
        code.push(W::Call(link.initialize(class)));
        expression.emit(kind, divisor, locals, code);
        true
    }

    pub(super) fn propagate(
        &self,
        incoming: &mut BTreeMap<usize, Self>,
        target: usize,
        extra: Option<u16>,
        divisor: Option<(u16, Excluded)>,
    ) {
        let mut edge = self.clone();
        edge.locals.extend(extra);
        if let Some((slot, proof)) = divisor {
            let prior = edge.divisors.entry(slot).or_default();
            prior.zero |= proof.zero;
            prior.minus_one |= proof.minus_one;
        }
        for origin in edge.stack.values_mut() {
            match origin {
                Origin::Local(slot) if edge.locals.contains(slot) => *origin = Origin::NonNull,
                Origin::NonNullLocal(_) => *origin = Origin::NonNull,
                _ => {}
            }
        }
        incoming
            .entry(target)
            .and_modify(|prior| {
                prior.divisors.retain(|slot, proof| {
                    if let Some(other) = edge.divisors.get(slot) {
                        proof.zero &= other.zero;
                        proof.minus_one &= other.minus_one;
                        proof.zero || proof.minus_one
                    } else {
                        false
                    }
                });
                prior.locals.retain(|slot| edge.locals.contains(slot));
                prior
                    .stack
                    .retain(|height, origin| edge.stack.get(height) == Some(origin));
            })
            .or_insert(edge);
    }
}

// A bounded, side-effect-free arithmetic expression over the two arguments.
// A divide must consume exactly the arguments in declaration order. In
// particular x / (n - 1) and n / x cannot use a proof about n.
struct DivisionExpr {
    terms: Vec<Term>,
    quotient: bool,
    remainder: bool,
}

enum Term {
    Argument(bool),
    Division(bool),
    Literal(W<'static>),
    Binary(W<'static>),
}

impl DivisionExpr {
    fn parse(ops: &[(usize, Op)], kind: Value) -> Option<Self> {
        use crate::java::classfile::Number;
        let ((_, Op::Return(Some(result))), body) = ops.split_last()? else {
            return None;
        };
        if *result != kind || body.len() > 12 {
            return None;
        }
        let mut terms = Vec::with_capacity(body.len());
        let (mut quotient, mut remainder) = (false, false);
        let mut depth = 0usize;
        for (_, op) in body {
            let term = match op {
                Op::Load(value, slot)
                    if *value == kind && (*slot == 0 || *slot as usize == kind.slots()) =>
                {
                    Term::Argument(*slot != 0)
                }
                Op::Constant(Number::Int(n)) if kind == Value::Int => {
                    Term::Literal(W::I32Const(*n))
                }
                Op::Constant(Number::Long(n)) if kind == Value::Long => {
                    Term::Literal(W::I64Const(*n))
                }
                Op::Divide {
                    value,
                    remainder: rem,
                } if *value == kind => {
                    if !matches!(
                        terms.as_slice(),
                        [.., Term::Argument(false), Term::Argument(true)]
                    ) {
                        return None;
                    }
                    terms.truncate(terms.len() - 2);
                    depth -= 2;
                    quotient |= !rem;
                    remainder |= rem;
                    Term::Division(*rem)
                }
                Op::Numeric {
                    left,
                    right: Some(right),
                    output,
                    instructions,
                } if *left == kind
                    && *right == kind
                    && *output == kind
                    && instructions.len() == 1
                    && depth >= 2 =>
                {
                    depth -= 2;
                    Term::Binary(instructions[0].clone())
                }
                _ => return None,
            };
            terms.push(term);
            depth += 1;
        }
        (depth == 1 && (quotient || remainder)).then_some(Self {
            terms,
            quotient,
            remainder,
        })
    }

    fn emit(self, kind: Value, divisor: u32, locals: &mut Locals, code: &mut Instructions) {
        let wide = kind == Value::Long;
        let division = match (wide, self.quotient) {
            (true, true) => W::I64DivS,
            (true, false) => W::I64RemS,
            (false, true) => W::I32DivS,
            (false, false) => W::I32RemS,
        };
        if self.terms.len() == 1 {
            code.push(division);
            return;
        }
        let x = locals.index(Location::Temporary(0), kind);
        let primary = locals.index(Location::Temporary(1), kind);
        // The second operand is a proven Java local. Preserve the first
        // operand without evaluating its expression again.
        code.extend([
            W::Drop,
            W::LocalTee(x),
            W::LocalGet(divisor),
            division,
            W::LocalSet(primary),
        ]);
        let rem = if self.quotient && self.remainder {
            // Java integer division truncates toward zero. The guarded
            // quotient is exact, so x - (x / n) * n has Java's remainder sign.
            let r = locals.index(Location::Temporary(2), kind);
            code.extend([
                W::LocalGet(x),
                W::LocalGet(primary),
                W::LocalGet(divisor),
                if wide { W::I64Mul } else { W::I32Mul },
                if wide { W::I64Sub } else { W::I32Sub },
                W::LocalSet(r),
            ]);
            r
        } else {
            primary
        };
        for term in self.terms {
            code.push(match term {
                Term::Argument(second) => W::LocalGet(if second { divisor } else { x }),
                Term::Division(remainder) => W::LocalGet(if remainder { rem } else { primary }),
                Term::Literal(op) | Term::Binary(op) => op,
            });
        }
    }
}

/// Walk predecessors of back edges up to the loop header. If an edge
/// bypasses the header, the forward facts need not hold on every iteration.
/// Only slots untouched on *all* paths back to the header can be retained.
pub(super) struct Loops {
    pub(super) predecessors: Vec<Vec<usize>>,
    budget: usize,
}

impl Loops {
    pub(super) fn new(
        ops: &[(usize, Op)],
        starts: &[usize],
        labels: &BTreeMap<usize, u32>,
    ) -> Self {
        let mut predecessors = vec![Vec::new(); starts.len()];
        for block in 0..starts.len() {
            let end = starts.get(block + 1).copied().unwrap_or(ops.len());
            let last = &ops[end - 1].1;
            if block + 1 < starts.len() && (!last.ends_block() || matches!(last, Op::Branch { .. }))
            {
                predecessors[block + 1].push(block);
            }
            for target in last.targets() {
                predecessors[labels[&target] as usize].push(block);
            }
        }
        Self {
            predecessors,
            budget: ops.len().saturating_mul(8),
        }
    }

    pub(super) fn enter(
        &mut self,
        header: usize,
        facts: &mut FlowFacts,
        local_hints: &mut BTreeMap<u16, Hint>,
        ops: &[(usize, Op)],
        starts: &[usize],
    ) {
        // A back edge may supply a different value at the same stack depth.
        facts.stack.clear();
        if facts.locals.is_empty() && facts.divisors.is_empty() && local_hints.is_empty() {
            return;
        }
        let mut pending = vec![header];
        let mut seen = BTreeSet::from([header]);
        while let Some(block) = pending.pop() {
            let end = starts.get(block + 1).copied().unwrap_or(ops.len());
            let body = &ops[starts[block]..end];
            let cost = body.len() + self.predecessors[block].len();
            if cost > self.budget {
                *facts = FlowFacts::default();
                local_hints.clear();
                return;
            }
            self.budget -= cost;
            for (_, op) in body {
                match op {
                    Op::Store(kind, slot) => {
                        facts.invalidate(*slot);
                        local_hints.remove(slot);
                        if kind.slots() == 2 {
                            let next = slot.saturating_add(1);
                            facts.invalidate(next);
                            local_hints.remove(&next);
                        }
                    }
                    Op::Increment(slot, _) => {
                        facts.invalidate(*slot);
                        local_hints.remove(slot);
                    }
                    _ => {}
                }
            }
            for &from in &self.predecessors[block] {
                if from < header {
                    if block != header {
                        *facts = FlowFacts::default();
                        local_hints.clear();
                        return;
                    }
                } else if seen.insert(from) {
                    pending.push(from);
                }
            }
        }
    }
}

// javac frequently emits "a.values.length + a.values[i]". The
// arraylength check has already saved the field value into a Wasm local.
// Reuse it only when both bytecode and emitted code prove that nothing
// wrote the receiver or the temporary between those two reads.
pub(super) fn reuse_array_field<R: Read + Seek>(
    block: &[(usize, Op)],
    before: usize,
    link: &Linker<R>,
    code: &mut Instructions,
) -> bool {
    use crate::java::classfile::{FINAL, STATIC, VOLATILE};
    let [
        ..,
        (_, Op::Load(Value::Ref(_), first)),
        (
            _,
            Op::Field {
                index: prior,
                write: false,
                is_static: false,
                ..
            },
        ),
        (_, Op::ArrayLength),
        (_, Op::Load(Value::Ref(_), second)),
        (
            _,
            Op::Field {
                index,
                field,
                write: false,
                is_static: false,
                ..
            },
        ),
    ] = block
    else {
        return false;
    };
    if first != second
        || index != prior
        || !field.descriptor.starts_with('[')
        || crate::wasm::split::enabled()
    {
        return false;
    }
    let [
        W::RefCastNonNull(HeapType::Concrete(owner)),
        W::StructGet {
            struct_type_index,
            field_index,
        },
    ] = &code[before..]
    else {
        return false;
    };
    if owner != struct_type_index
        || link.classes.name(*owner) != field.class
        || link.classes.defined_identity(*owner).is_some()
    {
        return false;
    }
    let [
        ..,
        W::LocalGet(saved),
        W::RefCastNonNull(ARRAY_HEAP),
        W::ArrayLen,
        W::LocalGet(_),
    ] = &code[..before]
    else {
        return false;
    };
    // Match the assignment of this exact local, not a value left by
    // another check or another control-flow path.
    let Some(pos) = code[..before - 4]
        .iter()
        .rposition(|op| matches!(op, W::LocalTee(id) | W::LocalSet(id) if id == saved))
    else {
        return false;
    };
    if !matches!(&code[..=pos], [.., W::StructGet { struct_type_index: ty, field_index: idx },
        W::LocalTee(_)] if ty == owner && idx == field_index)
    {
        return false;
    }
    let Some(file) = link.classes.file(*owner) else {
        return false;
    };
    if !file.fields.iter().any(|f| {
        f.name == field.name
            && f.descriptor == field.descriptor
            && f.access & (FINAL | STATIC | VOLATILE) == FINAL
    }) {
        return false;
    }
    code[before - 1] = W::LocalGet(*saved);
    code.truncate(before);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guarded() -> FlowFacts {
        let positive = Excluded {
            zero: true,
            minus_one: true,
        };
        FlowFacts {
            locals: BTreeSet::from([0, 1]),
            divisors: BTreeMap::from([(2, positive), (4, positive)]),
            stack: BTreeMap::from([(1, Origin::NonNull)]),
        }
    }

    #[test]
    fn compound_division_reuses_one_quotient() {
        for kind in [Value::Int, Value::Long] {
            let right = kind.slots() as u16;
            let wide = kind == Value::Long;
            let mut ops = [
                (0, Op::Load(kind, 0)),
                (1, Op::Load(kind, right)),
                (
                    2,
                    Op::Divide {
                        value: kind,
                        remainder: true,
                    },
                ),
                (3, Op::Load(kind, 0)),
                (4, Op::Load(kind, right)),
                (
                    5,
                    Op::Divide {
                        value: kind,
                        remainder: false,
                    },
                ),
                (
                    6,
                    Op::Numeric {
                        left: kind,
                        right: Some(kind),
                        output: kind,
                        instructions: vec![if wide { W::I64Sub } else { W::I32Sub }],
                    },
                ),
                (7, Op::Return(Some(kind))),
            ];
            let expr = DivisionExpr::parse(&ops, kind).unwrap();
            let mut locals = Locals::new(&Signature {
                params: vec![kind, kind],
                result: Some(kind),
            });
            let mut code = vec![];
            expr.emit(kind, 1, &mut locals, &mut code);
            assert_eq!(
                code.iter()
                    .filter(|op| matches!(op, W::I32DivS | W::I64DivS))
                    .count(),
                1
            );
            assert!(!code.iter().any(|op| matches!(op, W::I32RemS | W::I64RemS)));
            ops.swap(3, 4);
            assert!(DivisionExpr::parse(&ops, kind).is_none());
        }
    }

    #[test]
    fn division_needs_both_exclusions_on_every_path() {
        let not_zero = Excluded {
            zero: true,
            minus_one: false,
        };
        let not_minus_one = Excluded {
            zero: false,
            minus_one: true,
        };
        let mut edges = BTreeMap::new();
        let start = FlowFacts::default();
        start.propagate(&mut edges, 1, None, Some((0, not_zero)));
        let first = edges.remove(&1).unwrap();
        first.propagate(&mut edges, 2, None, Some((0, not_minus_one)));
        let both = edges[&2].divisors[&0];
        assert!(both.zero && both.minus_one);
        start.propagate(&mut edges, 2, None, Some((0, not_zero)));
        let joined = edges[&2].divisors[&0];
        assert!(joined.zero && !joined.minus_one);
        start.propagate(&mut edges, 2, None, Some((0, not_minus_one)));
        assert!(edges[&2].divisors.is_empty());
    }

    #[test]
    fn loop_bypass_loses_all_proofs() {
        // Branch 0 -> 2 bypasses the guard on the fallthrough to header 1.
        let ops = [
            (
                0,
                Op::Branch {
                    target: 2,
                    comparison: Comparison::Reference {
                        unary: true,
                        equal: true,
                    },
                },
            ),
            (1, Op::Nop),
            (2, Op::Jump(1)),
        ];
        let starts = [0, 1, 2];
        let labels = BTreeMap::from([(0, 0), (1, 1), (2, 2)]);
        let mut facts = guarded();
        let mut hints = BTreeMap::from([(0, Hint::ExactClass(7))]);
        Loops::new(&ops, &starts, &labels).enter(1, &mut facts, &mut hints, &ops, &starts);
        assert!(
            facts.locals.is_empty()
                && facts.divisors.is_empty()
                && facts.stack.is_empty()
                && hints.is_empty()
        );
    }

    #[test]
    fn back_edges_invalidate_wide_stores_and_increments() {
        let ops = [
            (0, Op::Nop),
            (1, Op::Store(Value::Long, 1)),
            (2, Op::Increment(4, -1)),
            (3, Op::Jump(1)),
        ];
        let starts = [0, 1, 2];
        let labels = BTreeMap::from([(0, 0), (1, 1), (2, 2)]);
        let mut loops = Loops::new(&ops, &starts, &labels);
        let mut facts = guarded();
        let mut hints = BTreeMap::from([
            (0, Hint::ExactClass(7)),
            (1, Hint::ExactClass(8)),
            (2, Hint::ExactClass(9)),
            (4, Hint::ExactClass(10)),
        ]);
        loops.enter(1, &mut facts, &mut hints, &ops, &starts);
        assert_eq!(facts.locals, BTreeSet::from([0]));
        assert!(hints == BTreeMap::from([(0, Hint::ExactClass(7))]));
        assert!(facts.divisors.is_empty() && facts.stack.is_empty());
        loops.budget = 1;
        let mut facts = guarded();
        let mut hints = BTreeMap::from([(0, Hint::ExactClass(7))]);
        loops.enter(1, &mut facts, &mut hints, &ops, &starts);
        assert!(
            facts.locals.is_empty()
                && facts.divisors.is_empty()
                && facts.stack.is_empty()
                && hints.is_empty()
        );
    }
}
