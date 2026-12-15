//! Recognize a private builder only after all eight instructions have gone
//! through normal bytecode verification and resolution.
use super::*;
use crate::wasm::bytecode::decode::{CallKind, Op};

const BUILDER: &str = "java/lang/StringBuilder";
const APPEND: &str = "(Ljava/lang/String;)Ljava/lang/StringBuilder;";

#[derive(Default)]
pub(in crate::wasm::bytecode) struct Join {
    starts: [usize; 8],
    next: usize,
}

impl Join {
    pub(in crate::wasm::bytecode) fn observe<R: Read + Seek>(
        &mut self,
        op: &Op,
        before: usize,
        code: &mut [W<'static>],
        link: &mut Linker<R>,
    ) {
        let emitted = &code[before..];
        if let Op::New { name, .. } = op {
            self.next = 0;
            if name == BUILDER
                && let [W::Call(_), W::StructNewDefault(class)] = emitted
                && link.classes.builtin(*class) == Some(Builtin::StringBuilder)
            {
                self.starts[0] = before;
                self.next = 1;
            }
            return;
        }
        let valid = match (self.next, op, emitted) {
            (
                1,
                Op::Duplicate {
                    width: 1,
                    beneath: 0,
                },
                _,
            ) => true,
            (
                2,
                Op::Call {
                    kind: CallKind::Special,
                    interface: false,
                    ..
                },
                [W::Call(f)],
            ) => matches!(&link.queue[*f as usize], Task::Method(m)
                    if m.class==BUILDER && m.name==CONSTRUCTOR && m.descriptor=="()V"),
            (3 | 5, Op::Load(Value::Ref(_), _), [W::LocalGet(_)])
            | (3 | 5, Op::Null, [W::RefNull(_)])
            | (3 | 5, Op::String(_), [W::Call(_)]) => true,
            (
                4 | 6 | 7,
                Op::Call {
                    kind: CallKind::Virtual,
                    interface: false,
                    ..
                },
                [.., W::Call(f)],
            ) => {
                let (name, descriptor) = if self.next == 7 {
                    ("toString", "()Ljava/lang/String;")
                } else {
                    ("append", APPEND)
                };
                matches!(&link.queue[*f as usize], Task::Virtual(call)
                    if link.classes.builtin(call.receiver)==Some(Builtin::StringBuilder)
                    && call.method.name==name && call.method.descriptor==descriptor)
            }
            _ => false,
        };
        if !valid {
            self.next = 0;
            return;
        }
        self.starts[self.next] = before;
        self.next += 1;
        if self.next == 8 {
            #[cfg(test)]
            if !super::super::measure_aot::JOIN.enabled() {
                self.next = 0;
                return;
            }
            // Keep class initialization and argument evaluation in place.
            // append returns this, so neither receiver check can fail.
            let [start, _, _, left, _, right, _, _] = self.starts;
            code[start + 1..left].fill(W::Nop);
            code[left + 1..right].fill(W::Nop);
            code[right + 1..].fill(W::Nop);
            *code.last_mut().unwrap() = W::Call(link.concatenate_strings(2));
            self.next = 0;
        }
    }
}
