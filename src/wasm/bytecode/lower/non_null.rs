//! Proofs for omitting redundant null checks on normal control-flow edges.

use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Origin {
    Local(u16),
    NonNull,
    Guard { slot: u16, when_true: bool },
}

#[derive(Clone, Default)]
pub(super) struct NullFacts {
    pub(super) locals: BTreeSet<u16>,
    // Keyed by stack height in values, including the operand itself.
    pub(super) stack: BTreeMap<usize, Origin>,
}

impl NullFacts {
    pub(super) fn invalidate(&mut self, written: u16) {
        self.locals.remove(&written);
        self.stack.retain(|_, origin| {
            !matches!(
                *origin, Origin::Local(slot) | Origin::Guard { slot, .. } if slot == written
            )
        });
    }

    pub(super) fn known(&self, height: usize) -> bool {
        match self.stack.get(&height) {
            Some(Origin::NonNull) => true,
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

    pub(super) fn propagate(
        &self,
        incoming: &mut BTreeMap<usize, Self>,
        target: usize,
        extra: Option<u16>,
    ) {
        let mut edge = self.clone();
        edge.locals.extend(extra);
        for origin in edge.stack.values_mut() {
            if let Origin::Local(slot) = origin
                && edge.locals.contains(slot)
            {
                *origin = Origin::NonNull;
            }
        }
        incoming
            .entry(target)
            .and_modify(|prior| {
                prior.locals.retain(|slot| edge.locals.contains(slot));
                prior
                    .stack
                    .retain(|height, origin| edge.stack.get(height) == Some(origin));
            })
            .or_insert(edge);
    }
}
