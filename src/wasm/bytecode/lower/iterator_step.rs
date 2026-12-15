//! Fuse the fallthrough edge of javac's enhanced for over ArrayList.
//! The iterator may escape, or the factory may be overridden. Keep both
//! original calls for runtime misses and leave checkcast in the caller.
use super::{
    sequences::{Edit, Insn},
    *,
};
use std::ops::Range;

pub(super) struct Step(usize);

pub(super) fn analyze(ops: &[Insn]) -> Vec<Step> {
    let mut steps = Vec::new();
    let mut targets = None;
    for (i, window) in ops.windows(7).enumerate() {
        let [
            (
                _,
                Op::Call {
                    kind: CallKind::Virtual,
                    method: factory,
                    ..
                },
            ),
            (_, Op::Store(Value::Ref(_), slot)),
            (_, Op::Load(Value::Ref(_), a)),
            (
                _,
                Op::Call {
                    kind: CallKind::Interface(1),
                    method: test,
                    interface: true,
                    ..
                },
            ),
            (
                _,
                Op::Branch {
                    comparison:
                        Comparison::Int {
                            instruction: W::I32Eq,
                            unary: true,
                        },
                    ..
                },
            ),
            (_, Op::Load(Value::Ref(_), b)),
            (
                _,
                Op::Call {
                    kind: CallKind::Interface(1),
                    method: next,
                    interface: true,
                    ..
                },
            ),
        ] = window
        else {
            continue;
        };
        if a != slot
            || b != slot
            || factory.class != "java/util/ArrayList"
            || factory.name != "iterator"
            || factory.descriptor != "()Ljava/util/Iterator;"
            || test.class != "java/util/Iterator"
            || test.name != "hasNext"
            || test.descriptor != "()Z"
            || next.class != test.class
            || next.name != "next"
            || next.descriptor != "()Ljava/lang/Object;"
        {
            continue;
        }
        let targets = targets.get_or_insert_with(|| {
            ops.iter()
                .flat_map(|(_, op)| op.targets())
                .collect::<BTreeSet<_>>()
        });
        if window[3..]
            .iter()
            .all(|(offset, _)| !targets.contains(offset))
        {
            steps.push(Step(i + 2));
        }
    }
    steps
}

impl Step {
    pub(super) fn emit<R: Read + Seek>(
        &self,
        spans: &[Range<usize>],
        code: &Instructions,
        link: &mut Linker<R>,
        locals: &mut Locals,
        edits: &mut Vec<Edit>,
    ) {
        let i = self.0;
        let pair = |at: usize| {
            let load = &spans[at];
            let call = &spans[at + 1];
            if load.end != call.start || call.is_empty() {
                return None;
            }
            let [W::LocalGet(slot)] = &code[load.clone()] else {
                return None;
            };
            let [.., W::Call(f)] = &code[call.clone()] else {
                return None;
            };
            link.checks_virtual_receiver(*f)
                .then_some((*slot, load.start..call.end))
        };
        let (Some((slot, test)), Some((other, next))) = (pair(i), pair(i + 3)) else {
            return;
        };
        if slot != other || test.end > next.start {
            return;
        }
        #[cfg(test)]
        if !super::super::measure_aot::STEP.enabled() {
            return;
        }
        let flag = locals.index(Location::IteratorStep, Value::Int);
        let value = locals.index(Location::IteratorStep, Value::Ref(OBJECT));
        let mut check = vec![
            W::LocalGet(slot),
            W::RefNull(NULL_REF),
            W::Call(link.single_threaded_scan()),
            W::TypedSelect(exceptions::PAYLOAD),
            W::Call(link.import(Import::ArrayListStep)),
            W::LocalSet(flag),
            W::LocalSet(value),
            W::LocalGet(flag),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Result(ValType::I32)),
        ];
        check.extend_from_slice(&code[test.clone()]);
        check.extend([W::Else, W::LocalGet(flag), W::End]);
        edits.push(Edit(test, check));
        let mut take = vec![
            W::LocalGet(flag),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Result(exceptions::PAYLOAD)),
        ];
        take.extend_from_slice(&code[next.clone()]);
        take.extend([
            W::Else,
            W::LocalGet(value),
            W::RefNull(NULL_REF),
            W::LocalSet(value),
            W::End,
        ]);
        edits.push(Edit(next, take));
    }
}
