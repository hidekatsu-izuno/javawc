//! Intern standalone function types after the GC and continuation layouts.
//! TypeSection::len counts recursive groups, not their individual types.
//! The linker therefore passes the first free type index explicitly.
use super::{Signature, Value};
use std::collections::HashMap;
use wasm_encoder::{TypeSection, ValType};

pub(super) struct FunctionTypes {
    pub section: TypeSection,
    next: u32,
    // Separate result arities make the parameter/result split unambiguous.
    // ValType equality includes heap identity, sharedness and nullability.
    by_results: Vec<HashMap<Vec<ValType>, u32>>,
    scratch: Vec<ValType>,
}

impl FunctionTypes {
    pub fn new(section: TypeSection, first: u32) -> Self {
        Self {
            section,
            next: first,
            by_results: Vec::new(),
            scratch: Vec::new(),
        }
    }

    pub fn signature(&mut self, signature: &Signature) -> u32 {
        self.intern(
            signature.params.iter().copied().map(Value::wasm),
            signature.result.map(Value::wasm),
        )
    }

    pub fn intern(
        &mut self,
        params: impl IntoIterator<Item = ValType>,
        results: impl IntoIterator<Item = ValType>,
    ) -> u32 {
        self.scratch.clear();
        self.scratch.extend(params);
        let split = self.scratch.len();
        self.scratch.extend(results);
        let count = self.scratch.len() - split;
        if self.by_results.len() <= count {
            self.by_results.resize_with(count + 1, HashMap::new);
        }
        let signatures = &mut self.by_results[count];
        if let Some(&index) = signatures.get(self.scratch.as_slice()) {
            return index;
        }
        let index = self.next;
        self.next += 1;
        let (params, results) = self.scratch.split_at(split);
        self.section
            .ty()
            .function(params.iter().copied(), results.iter().copied());
        signatures.insert(self.scratch.clone(), index);
        index
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wasm_encoder::{HeapType, RefType};

    #[test]
    fn separate_parameter_result_boundary_and_heap_types() {
        let mut types = FunctionTypes::new(TypeSection::new(), 57);
        let reference = |index, nullable| ValType::Ref(RefType {
            heap_type: HeapType::Concrete(index),
            nullable,
        });
        let arg = reference(2, true);
        assert_eq!(types.intern([arg], []), 57);
        assert_eq!(types.intern([], [arg]), 58);
        assert_eq!(types.intern([reference(2, false)], []), 59);
        assert_eq!(types.intern([reference(3, true)], []), 60);
        assert_eq!(types.intern([arg], []), 57);
        assert_eq!(types.intern([], [arg]), 58);
        assert_eq!(types.section.len(), 4);
    }
}
