//! Keep reflection slots in declaration order. Build a secondary index only
//! when resolving a signature, never for interfaces inspected only for types.
use std::{cell::OnceCell, rc::Rc};

use super::MethodRef;

pub(in crate::wasm::bytecode) struct Declarations {
    pub(in crate::wasm::bytecode) methods: Vec<(u16, MethodRef)>,
    by_signature: OnceCell<Rc<[usize]>>,
}

impl Declarations {
    pub(in crate::wasm::bytecode) fn new(methods: Vec<(u16, MethodRef)>) -> Self {
        Self {
            methods,
            by_signature: OnceCell::new(),
        }
    }

    // The iterator owns the index, so callers may recursively use the linker
    // without borrowing its cache. Preserve ties in their original order.
    pub(in crate::wasm::bytecode) fn positions(
        &self,
        signature: Option<(&str, &str)>,
    ) -> impl Iterator<Item = usize> + use<> {
        let (positions, sorted) = if let Some(target) = signature {
            let key = |i: usize| {
                let method = &self.methods[i].1;
                (method.name.as_str(), method.descriptor.as_str())
            };
            let index = self.by_signature.get_or_init(|| {
                let mut ids: Vec<_> = (0..self.methods.len()).collect();
                ids.sort_unstable_by_key(|&i| (key(i), i));
                ids.into()
            });
            let start = index.partition_point(|&i| key(i) < target);
            let count = index[start..].partition_point(|&i| key(i) == target);
            #[cfg(test)]
            assert!(
                index[start..start + count]
                    .iter()
                    .copied()
                    .eq((0..self.methods.len()).filter(|&i| key(i) == target)),
                "proxy signature index changed declaration order for {target:?}"
            );
            (start..start + count, Some(Rc::clone(index)))
        } else {
            (0..self.methods.len(), None)
        };
        positions.map(move |i| sorted.as_ref().map_or(i, |index| index[i]))
    }
}
