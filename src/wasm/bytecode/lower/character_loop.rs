//! Keep the runtime table out of deployments with only occasional queries.
//! A count is a profitability estimate, never a reason to skip Java checks.
use super::super::{boxing::Primitive, language::Method};
use super::{
    sequences::{Edit, Insn},
    *,
};
use crate::java::{classfile::Number, identifier::CharacterProperty};
use std::ops::Range;

pub(super) struct Query {
    index: usize,
    method: MethodRef,
    kind: CharacterProperty,
}

pub(super) fn analyze(ops: &[Insn]) -> Vec<Query> {
    use Op::*;
    let mut result = Vec::new();
    for (i, (_, op)) in ops.iter().enumerate() {
        let Call {
            kind: CallKind::Static,
            method,
            interface: false,
            ..
        } = op
        else {
            continue;
        };
        if method.class != "java/lang/Character" {
            continue;
        }
        let Some(Method::CharacterQuery(kind)) = Method::find(
            Builtin::Wrapper(Primitive::Char),
            &method.name,
            &method.descriptor,
        ) else {
            continue;
        };
        // Keep the existing ASCII digit shortcut and two-argument radix logic.
        if matches!(
            kind,
            CharacterProperty::IsDigit | CharacterProperty::DigitValue
        ) {
            continue;
        }
        let Some(head) = ops[..i].iter().rposition(|(_, op)| op.ends_block()) else {
            continue;
        };
        let [
            (_, Constant(Number::Int(start))),
            (_, Store(Value::Int, counter)),
            (top, Load(Value::Int, test)),
            (_, Constant(Number::Int(end))),
            (
                _,
                Branch {
                    target,
                    comparison:
                        Comparison::Int {
                            unary: false,
                            instruction: W::I32GeS,
                        },
                },
            ),
        ] = &ops[head.saturating_sub(4)..=head]
        else {
            continue;
        };
        if counter != test || end.saturating_sub(*start) < 65536 {
            continue;
        }
        let Ok(exit) = ops.binary_search_by_key(target, |&(offset, _)| offset) else {
            continue;
        };
        if exit < i + 3
            || !matches!(&ops[exit-2..exit], [(_,Increment(slot,1)),(_,Jump(back))] if slot==counter && back==top)
        {
            continue;
        }
        if ops[head + 1..exit - 2].iter().any(|(_, op)| {
            op.ends_block() || matches!(op, Store(_,n) | Increment(n,_) if n==counter)
        }) {
            continue;
        }
        result.push(Query {
            index: i,
            method: method.clone(),
            kind,
        });
    }
    result
}

impl Query {
    pub(super) fn emit<R: Read + Seek>(
        &self,
        spans: &[Range<usize>],
        code: &Instructions,
        link: &mut Linker<R>,
        edits: &mut Vec<Edit>,
    ) {
        let span = &spans[self.index];
        let [.., W::Call(id)] = &code[span.clone()] else {
            return;
        };
        if !link.direct_method(*id, &self.method) {
            return;
        }
        // The static initialization and operand evaluation precede this call.
        edits.push(Edit(
            span.end - 1..span.end,
            vec![
                W::I32Const(self.kind as i32),
                W::Call(link.import(Import::CharacterLoop)),
            ],
        ));
    }
}
