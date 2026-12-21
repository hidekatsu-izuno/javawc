//! Reuse a successful String.hashCode on a stable local in one basic block.
//! No field is added to String and nothing is evaluated at loop entry.
use super::{
    sequences::{Edit, Insn},
    *,
};
use std::ops::Range;

pub(super) struct Group {
    method: MethodRef,
    first: usize,
    later: Vec<usize>,
}

pub(super) fn analyze(ops: &[Insn], starts: &[usize]) -> Vec<Group> {
    let mut result = Vec::new();
    for (block, &start) in starts.iter().enumerate() {
        let end = starts.get(block + 1).copied().unwrap_or(ops.len());
        let mut last = None;
        let mut group = None;
        for i in start..end {
            match &ops[i].1 {
                Op::Call {
                    kind: CallKind::Virtual,
                    interface: false,
                    method,
                    ..
                } if method.class == "java/lang/String"
                    && method.name == "hashCode"
                    && method.descriptor == "()I"
                    && i > start =>
                {
                    let Op::Load(Value::Ref(_), slot) = ops[i - 1].1 else {
                        continue;
                    };
                    if let Some((receiver, first)) = last
                        && receiver == slot
                    {
                        let g = group.get_or_insert_with(|| Group {
                            method: method.clone(),
                            first,
                            later: Vec::new(),
                        });
                        g.later.push(i);
                        continue;
                    }
                    result.extend(group.take());
                    last = Some((slot, i));
                }
                Op::Store(..) | Op::Increment(..) | Op::Call { .. } | Op::InvokeDynamic(_) => {
                    result.extend(group.take());
                    last = None;
                }
                _ => {}
            }
        }
        result.extend(group);
    }
    result
}

impl Group {
    pub(super) fn emit<R: Read + Seek>(
        self,
        spans: &[Range<usize>],
        code: &Instructions,
        link: &mut Linker<R>,
        locals: &mut Locals,
        edits: &mut Vec<Edit>,
    ) {
        let first = &spans[self.first];
        let [.., W::Call(target)] = &code[first.clone()] else {
            return;
        };
        let [W::LocalGet(source)] = &code[spans[self.first - 1].clone()] else {
            return;
        };
        let string = link.classes.load_builtin(Builtin::String);
        if !link.direct_method(*target, &self.method)
            && !link.exact_virtual_method(*target, string, &self.method)
        {
            return;
        }
        let mut cache = None;
        for i in self.later {
            let load = &spans[i - 1];
            let call = &spans[i];
            if load.end != call.start || load.start < first.end {
                continue;
            }
            // Only replace bare calls. Leave any additional guards, checks or
            // literal specializations in their original positions.
            if !matches!(&code[load.start..call.end],
                [W::LocalGet(x), W::Call(f)] if x == source && f == target)
            {
                continue;
            }
            let slot = *cache.get_or_insert_with(|| {
                let slot = locals.index(Location::StringHash, Value::Int);
                edits.push(Edit(
                    first.end - 1..first.end,
                    vec![W::Call(*target), W::LocalTee(slot)],
                ));
                slot
            });
            edits.push(Edit(load.start..call.end, vec![W::LocalGet(slot)]));
        }
    }
}
