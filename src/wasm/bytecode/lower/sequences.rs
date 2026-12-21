//! Collect edits against verified Java operations, then remap source and loop
//! positions once. Guarded or unreachable operations have no recorded span.
use super::*;
use std::ops::Range;

pub(super) type Insn = (usize, Op);
pub(super) struct Edit(pub Range<usize>, pub Instructions);

pub(super) struct Plan {
    arrays: value_array::Arrays,
    steps: Vec<iterator_step::Step>,
    queries: Vec<character_loop::Query>,
    hashes: Vec<string_hash::Group>,
    sums: Vec<varargs_sum::Sum>,
    spans: Vec<Range<usize>>,
}

impl Plan {
    pub(super) fn analyze<R: Read + Seek>(
        ops: &[Insn],
        starts: &[usize],
        signature: &Signature,
        owner: u32,
        class: &ClassFile,
        link: &Linker<R>,
    ) -> Option<Self> {
        if ops.len() > 2048 {
            return None;
        }
        let arrays = value_array::Arrays::analyze(ops, starts, signature, link);
        let steps = if link.classes.shared_builtin_state() {
            iterator_step::analyze(ops)
        } else {
            Vec::new()
        };
        let queries = if link.classes.shared_builtin_state() {
            character_loop::analyze(ops)
        } else {
            Vec::new()
        };
        let hashes = string_hash::analyze(ops, starts);
        let sums = varargs_sum::analyze(ops, starts, owner, class, link);
        if arrays.is_empty()
            && steps.is_empty()
            && queries.is_empty()
            && hashes.is_empty()
            && sums.is_empty()
        {
            return None;
        }
        Some(Self {
            arrays,
            steps,
            queries,
            hashes,
            sums,
            spans: vec![0..0; ops.len()],
        })
    }

    pub(super) fn record(&mut self, i: usize, span: Range<usize>) {
        self.spans[i] = span;
    }

    pub(super) fn apply<R: Read + Seek>(
        self,
        link: &mut Linker<R>,
        locals: &mut Locals,
        code: &mut Instructions,
        lines: &mut [(usize, i32)],
        loops: &mut [usize],
        mut report: impl FnMut(usize, &'static str, Option<usize>),
    ) -> Result<()> {
        let mut edits = Vec::new();
        let applied = self
            .arrays
            .emit(&self.spans, code, link, locals, &mut edits)?;
        for step in self.steps {
            step.emit(&self.spans, code, link, locals, &mut edits);
        }
        for query in self.queries {
            query.emit(&self.spans, code, link, &mut edits);
        }
        for group in self.hashes {
            group.emit(&self.spans, code, link, locals, &mut edits);
        }
        let eliminated: Vec<_> = self
            .sums
            .into_iter()
            .filter_map(|sum| sum.emit(&self.spans, code, link, &mut edits))
            .collect();
        if edits.is_empty() {
            return Ok(());
        }
        edits.sort_unstable_by_key(|e| e.0.start);
        // Source locations and scheduler ticks refer to the original op starts.
        let mut positions = vec![0; code.len() + 1];
        let mut new = Vec::with_capacity(code.len());
        let mut cursor = 0;
        for Edit(span, replacement) in edits {
            if span.start < cursor {
                return Ok(());
            }
            positions[cursor..span.start]
                .iter_mut()
                .enumerate()
                .for_each(|(i, p)| *p = new.len() + i);
            new.extend_from_slice(&code[cursor..span.start]);
            positions[span.clone()].fill(new.len());
            new.extend(replacement);
            cursor = span.end;
        }
        for (i, p) in positions[cursor..].iter_mut().enumerate() {
            *p = new.len() + i;
        }
        new.extend_from_slice(&code[cursor..]);
        for pos in lines.iter_mut().map(|(pos, _)| pos).chain(loops) {
            *pos = positions[*pos];
        }
        *code = new;
        for (index, reason) in applied {
            report(index, reason, None);
        }
        for (index, last) in eliminated {
            report(index, "varargs_sum", Some(last));
        }
        Ok(())
    }
}
