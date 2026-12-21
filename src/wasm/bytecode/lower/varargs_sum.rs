//! Eliminate a fresh int varargs array consumed only by a proven summation.
//! Keep the normal method for reflection and callers passing existing arrays.
use super::{
    sequences::{Edit, Insn},
    *,
};
use crate::java::classfile::{Number, PRIVATE, STATIC, SYNCHRONIZED, VARARGS};
use std::ops::Range;

pub(super) struct Sum {
    start: usize,
    call: usize,
    method: MethodRef,
}

fn sums_elements(class: &ClassFile, method: &MethodRef) -> bool {
    let Some(helper) = class
        .methods
        .iter()
        .find(|m| m.name == method.name && m.descriptor == method.descriptor)
    else {
        return false;
    };
    let required = PRIVATE | STATIC | VARARGS;
    if helper.access & (required | SYNCHRONIZED) != required {
        return false;
    }
    let Some(body) = &helper.code else {
        return false;
    };
    if !body.handlers.is_empty() || body.bytes.len() > 64 {
        return false;
    }
    let Ok(ops) = decode::instructions(class, &body.bytes) else {
        return false;
    };
    use Op::*;
    use Value::{Int, Ref};
    // int sum = 0; for (int x : xs) sum += x; return sum;
    let [
        (_, Constant(Number::Int(0))),
        (_, Store(Int, 1)),
        (_, Load(Ref(_), 0)),
        (_, Store(Ref(_), 2)),
        (_, Load(Ref(_), 2)),
        (_, ArrayLength),
        (_, Store(Int, 3)),
        (_, Constant(Number::Int(0))),
        (_, Store(Int, 4)),
        (head, Load(Int, 4)),
        (_, Load(Int, 3)),
        (
            _,
            Branch {
                target,
                comparison:
                    Comparison::Int {
                        instruction: W::I32GeS,
                        unary: false,
                    },
            },
        ),
        (_, Load(Ref(_), 2)),
        (_, Load(Int, 4)),
        (
            _,
            ArrayAccess {
                element: Element::Primitive(b'I'),
                write: false,
            },
        ),
        (_, Store(Int, 5)),
        (_, Load(Int, 1)),
        (_, Load(Int, 5)),
        (_, Numeric { instructions, .. }),
        (_, Store(Int, 1)),
        (_, Increment(4, 1)),
        (_, Jump(back)),
        (exit, Load(Int, 1)),
        (_, Return(Some(Int))),
    ] = ops.as_slice()
    else {
        return false;
    };
    head == back && target == exit && matches!(instructions.as_slice(), [W::I32Add])
}

fn argument(i: usize, group: &[Insn]) -> bool {
    let [
        (
            _,
            Op::Duplicate {
                width: 1,
                beneath: 0,
            },
        ),
        (_, Op::Constant(Number::Int(index))),
        (_, Op::Constant(Number::Int(_)) | Op::Load(Value::Int, _)),
        (
            _,
            Op::ArrayAccess {
                element: Element::Primitive(b'I'),
                write: true,
            },
        ),
    ] = group
    else {
        return false;
    };
    *index == i as i32
}

pub(super) fn analyze<R: Read + Seek>(
    ops: &[Insn],
    starts: &[usize],
    owner: u32,
    class: &ClassFile,
    link: &Linker<R>,
) -> Vec<Sum> {
    let mut result = Vec::new();
    for (start, pair) in ops.windows(2).enumerate() {
        let [
            (_, Op::Constant(Number::Int(n @ 0..=32))),
            (_, Op::NewArray(desc)),
        ] = pair
        else {
            continue;
        };
        let call = start + 2 + *n as usize * 4;
        if desc != "[I"
            || call >= ops.len()
            || starts.partition_point(|&i| i <= start) != starts.partition_point(|&i| i <= call)
        {
            continue;
        }
        let Op::Call {
            kind: CallKind::Static,
            method,
            interface: false,
            ..
        } = &ops[call].1
        else {
            continue;
        };
        if method.descriptor != "([I)I"
            || method.class != link.classes.name(owner)
            || link.verifies_references_at_runtime(owner)
            || link.classes.has_launcher_agent()
            || !sums_elements(class, method)
        {
            continue;
        }
        if ops[start + 2..call]
            .chunks_exact(4)
            .enumerate()
            .all(|(i, group)| argument(i, group))
        {
            result.push(Sum {
                start,
                call,
                method: method.clone(),
            });
        }
    }
    result
}

impl Sum {
    pub(super) fn emit<R: Read + Seek>(
        self,
        spans: &[Range<usize>],
        code: &Instructions,
        link: &Linker<R>,
        edits: &mut Vec<Edit>,
    ) -> Option<(usize, usize)> {
        let region = &spans[self.start..=self.call];
        if region.iter().any(Range::is_empty) || region.windows(2).any(|p| p[0].end != p[1].start) {
            return None;
        }
        let [W::Call(id)] = &code[spans[self.call].clone()] else {
            return None;
        };
        if !link.direct_method(*id, &self.method)
            || !matches!(&code[spans[self.start].clone()], [W::I32Const(_)])
            || !matches!(
                &code[spans[self.start + 1].clone()],
                [W::ArrayNewDefault(_)]
            )
        {
            return None;
        }
        let mut sum = Vec::new();
        for i in (self.start + 4..self.call).step_by(4) {
            let [arg @ (W::I32Const(_) | W::LocalGet(_))] = &code[spans[i].clone()] else {
                return None;
            };
            sum.push(arg.clone());
            if sum.len() > 1 {
                sum.push(W::I32Add);
            }
        }
        if sum.is_empty() {
            sum.push(W::I32Const(0));
        }
        edits.push(Edit(spans[self.start].start..spans[self.call].end, sum));
        Some((self.start + 1, self.call))
    }
}
