//! Pass a proven array/index pair through a static accessor call. Verification
//! and linkage have already run. Keep the checked method for other callers.
use super::*;
use crate::java::classfile::{NATIVE, Number, STATIC, SYNCHRONIZED};

pub(super) struct Index {
    array: u16,
    pub(super) index: u16,
}

impl Index {
    pub(super) fn recognize(
        ops: &[(usize, Op)],
        starts: &[usize],
        block: usize,
        loops: &non_null::Loops,
    ) -> Option<Self> {
        let pre = block.checked_sub(2)?;
        let header = block - 1;
        let start = starts[block];
        let end = *starts.get(block + 1)?;
        // The header can only be entered from the initialization and the
        // increment. No switch, jump or handler can skip either check.
        if loops.predecessors[header] != [pre, block] || loops.predecessors[block] != [header] {
            return None;
        }
        let [
            ..,
            (_, Op::Constant(Number::Int(0))),
            (_, Op::Store(Value::Int, counter)),
        ] = &ops[starts[pre]..starts[header]]
        else {
            return None;
        };
        let [
            (head, Op::Load(Value::Int, index)),
            (_, Op::Load(Value::Ref(_), array)),
            (_, Op::ArrayLength),
            (
                _,
                Op::Branch {
                    target,
                    comparison:
                        Comparison::Int {
                            instruction: W::I32GeS,
                            unary: false,
                        },
                },
            ),
        ] = &ops[starts[header]..start]
        else {
            return None;
        };
        let [body @ .., (_, Op::Increment(step, 1)), (_, Op::Jump(back))] = &ops[start..end] else {
            return None;
        };
        if head != back || *target != ops[end].0 || index != step || index != counter {
            return None;
        }
        // The largest index reaching the increment is Integer.MAX_VALUE - 1.
        // Reject overlapping category-2 stores as well as explicit updates.
        for (_, op) in body {
            match op {
                Op::Store(kind, slot)
                    if [array, index]
                        .iter()
                        .any(|&&s| s >= *slot && usize::from(s - *slot) < kind.slots()) =>
                {
                    return None;
                }
                Op::Increment(slot, _) if slot == index || slot == array => return None,
                _ => {}
            }
        }
        Some(Self {
            array: *array,
            index: *index,
        })
    }

    pub(super) fn matches(&self, prefix: &[(usize, Op)]) -> bool {
        matches!(prefix, [.., (_,Op::Load(Value::Ref(_),a)), (_,Op::Load(Value::Int,i))]
            if *a==self.array && *i==self.index)
    }
}

pub(super) fn stable_parameters(ops: &[(usize, Op)], proof: ArrayProof) -> bool {
    let last = if proof == ArrayProof::Assignable {
        2
    } else {
        1
    };
    !ops.iter().any(|(_, op)| match op {
        Op::Store(_, slot) | Op::Increment(slot, _) => *slot <= last,
        Op::Jsr { .. } | Op::Ret(_) => true,
        _ => false,
    })
}

pub(super) fn uses_arguments(ops: &[(usize, Op)], proof: ArrayProof) -> bool {
    match proof {
        ArrayProof::InBounds => matches!(
            ops,
            [
                ..,
                (_, Op::Load(Value::Ref(_), 0)),
                (_, Op::Load(Value::Int, 1)),
                (_, Op::ArrayAccess { write: false, .. }),
            ]
        ),
        ArrayProof::Assignable => matches!(
            ops,
            [
                ..,
                (_, Op::Load(Value::Ref(_), 0)),
                (_, Op::Load(Value::Int, 1)),
                (_, Op::Load(Value::Ref(_), 2)),
                (
                    _,
                    Op::ArrayAccess {
                        element: Element::Reference,
                        write: true
                    }
                ),
            ]
        ),
    }
}

fn candidate<R: Read + Seek>(
    method: &MethodRef,
    link: &Linker<R>,
    proof: ArrayProof,
) -> Option<(u32, bool, Vec<(usize, Op)>)> {
    if crate::wasm::split::enabled() {
        return None;
    }
    let class = link.classes.loaded(&method.class)?;
    if link.classes.defined_identity(class).is_some() {
        return None;
    }
    let file = link.classes.file(class)?;
    let helper = file
        .methods
        .iter()
        .find(|m| m.name == method.name && m.descriptor == method.descriptor)?;
    if helper.access & (STATIC | NATIVE | SYNCHRONIZED) != STATIC {
        return None;
    }
    let body = helper.code.as_ref()?;
    if body.bytes.len() > 96 {
        return None;
    }
    let ops = decode::instructions(&file, &body.bytes).ok()?;
    let width = if proof == ArrayProof::Assignable {
        4
    } else {
        3
    };
    if !stable_parameters(&ops, proof) || !ops.windows(width).any(|w| uses_arguments(w, proof)) {
        return None;
    }
    Some((class, body.handlers.is_empty(), ops))
}

fn primitive_accessor(method: &MethodRef) -> bool {
    matches!(method.descriptor.as_bytes(),
        [b'(', b'[', ty, b'I', b')', result]
            if ty == result || *result == b'I' && matches!(ty, b'B' | b'C' | b'S' | b'Z'))
}

pub(in crate::wasm::bytecode) fn needs_array_entry<R: Read + Seek>(
    method: &MethodRef,
    proof: ArrayProof,
    link: &Linker<R>,
) -> bool {
    // Pure primitive accessors can be expanded directly at the call site.
    // Keep a real Java frame for other bodies, including exception handlers.
    candidate(method, link, proof).is_some_and(|(_, no_handlers, ops)| {
        !no_handlers || ops.len() != 4 || !primitive_accessor(method)
    })
}

pub(super) fn inline<R: Read + Seek>(
    method: &MethodRef,
    target: u32,
    link: &mut Linker<R>,
    locals: &mut Locals,
    code: &mut Instructions,
) -> Option<()> {
    if !primitive_accessor(method) || !link.direct_method(target, method) {
        return None;
    }
    let (class, no_handlers, ops) = candidate(method, link, ArrayProof::InBounds)?;
    if !no_handlers {
        return None;
    }
    let [
        (_, Op::Load(Value::Ref(_), 0)),
        (_, Op::Load(Value::Int, 1)),
        (
            _,
            Op::ArrayAccess {
                element,
                write: false,
            },
        ),
        (_, Op::Return(Some(value))),
    ] = ops.as_slice()
    else {
        return None;
    };
    let heap = link.classes.loaded(&method.descriptor[1..3])?;
    let component = link.classes.component(heap)?;
    element.verify(component).ok()?;
    if component.kind() != *value {
        return None;
    }
    let index = locals.index(Location::Temporary(1), Value::Int);
    code.pop(); // Replace the exact linked call, leaving its evaluated arguments.
    code.extend([
        W::Call(link.initialize(class)),
        W::LocalSet(index),
        W::RefCastNonNull(HeapType::Concrete(heap)),
        W::LocalGet(index),
        component.get(heap),
    ]);
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_entry_requires_the_original_pair_in_the_same_block() {
        let mut ops = [
            (0, Op::Load(Value::Ref(OBJECT), 0)),
            (1, Op::Load(Value::Int, 1)),
            (
                2,
                Op::ArrayAccess {
                    element: arrays::Element::Primitive(b'I'),
                    write: false,
                },
            ),
        ];
        assert!(
            stable_parameters(&ops, ArrayProof::InBounds)
                && uses_arguments(&ops, ArrayProof::InBounds)
        );
        assert!(!uses_arguments(&ops[1..], ArrayProof::InBounds));
        ops[1].1 = Op::Load(Value::Int, 2);
        assert!(!uses_arguments(&ops, ArrayProof::InBounds));
        for change in [
            Op::Store(Value::Ref(OBJECT), 0),
            Op::Store(Value::Int, 1),
            Op::Increment(1, 1),
        ] {
            ops[1].1 = change;
            assert!(!stable_parameters(&ops, ArrayProof::InBounds));
        }
    }

    #[test]
    fn store_requires_all_three_original_arguments() {
        let mut ops = [
            (0, Op::Load(Value::Ref(OBJECT), 0)),
            (1, Op::Load(Value::Int, 1)),
            (2, Op::Load(Value::Ref(OBJECT), 2)),
            (
                3,
                Op::ArrayAccess {
                    element: Element::Reference,
                    write: true,
                },
            ),
        ];
        let proof = ArrayProof::Assignable;
        assert!(stable_parameters(&ops, proof) && uses_arguments(&ops, proof));
        assert!(!uses_arguments(&ops[1..], proof));
        ops[2].1 = Op::Load(Value::Ref(OBJECT), 3);
        assert!(!uses_arguments(&ops, proof));
        ops[2].1 = Op::Store(Value::Ref(OBJECT), 2);
        assert!(!stable_parameters(&ops, proof));
    }

    #[test]
    fn index_requires_a_single_entry_and_unchanged_slots() {
        let mut ops = [
            (0, Op::Constant(Number::Int(0))),
            (1, Op::Store(Value::Int, 2)),
            (2, Op::Load(Value::Int, 2)),
            (3, Op::Load(Value::Ref(OBJECT), 0)),
            (4, Op::ArrayLength),
            (
                5,
                Op::Branch {
                    target: 9,
                    comparison: Comparison::Int {
                        unary: false,
                        instruction: W::I32GeS,
                    },
                },
            ),
            (6, Op::Nop),
            (7, Op::Increment(2, 1)),
            (8, Op::Jump(2)),
            (9, Op::Return(None)),
        ];
        let starts = [0, 2, 6, 9];
        let labels = BTreeMap::from([(0, 0), (2, 1), (6, 2), (9, 3)]);
        let mut loops = non_null::Loops::new(&ops, &starts, &labels);
        let index = Index::recognize(&ops, &starts, 2, &loops).unwrap();
        assert!(index.matches(&[
            (0, Op::Load(Value::Ref(OBJECT), 0)),
            (1, Op::Load(Value::Int, 2))
        ]));
        assert!(!index.matches(&[
            (0, Op::Load(Value::Ref(OBJECT), 1)),
            (1, Op::Load(Value::Int, 2))
        ]));
        loops.predecessors[2].push(3);
        assert!(Index::recognize(&ops, &starts, 2, &loops).is_none());
        loops.predecessors[2].pop();
        for op in [
            Op::Increment(2, 1),
            Op::Store(Value::Long, 1),
            Op::Store(Value::Ref(OBJECT), 0),
        ] {
            ops[6].1 = op;
            assert!(Index::recognize(&ops, &starts, 2, &loops).is_none());
        }
    }
}
