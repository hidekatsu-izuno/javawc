//! Proofs for omitting redundant null checks on normal control-flow edges.

use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Origin {
    Local(u16),
    NonNull,
    InstanceOf(u16),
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
                *origin, Origin::Local(slot) | Origin::InstanceOf(slot) if slot == written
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

    // Branch outcome on which the tested local is known not to be null.
    pub(super) fn guard(&self, height: usize, comparison: &Comparison) -> Option<(bool, u16)> {
        match (self.stack.get(&height)?, comparison) {
            (Origin::Local(slot), Comparison::Reference { unary: true, equal }) => {
                Some((!*equal, *slot))
            }
            (
                Origin::InstanceOf(slot),
                Comparison::Int {
                    unary: true,
                    instruction,
                },
            ) => match instruction {
                W::I32Eq => Some((false, *slot)),
                W::I32Ne => Some((true, *slot)),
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
