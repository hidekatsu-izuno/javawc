//! A counted loop can evaluate an invariant getfield at its original first
//! use. A Wasm if avoids adding another Java dispatch block on every pass.
use super::*;
use crate::java::classfile::{FINAL, NATIVE, STATIC, SYNCHRONIZED, VOLATILE};

pub(super) struct Invariant {
    pub position: usize,
    receiver: u16,
    index: u16,
    class: String,
    name: String,
    descriptor: String,
}

fn arithmetic(op: &Op) -> bool {
    matches!(
        op,
        Op::Load(..) | Op::Numeric { .. } | Op::Compare(..) | Op::Constant(_) | Op::Nop
    )
}

fn pure_helper(class: &ClassFile, method: &MethodRef) -> bool {
    if method.class != class.name {
        return false;
    }
    let Some(body) = class
        .methods
        .iter()
        .find(|m| {
            m.name == method.name
                && m.descriptor == method.descriptor
                && m.access & (STATIC | NATIVE | SYNCHRONIZED) == STATIC
        })
        .and_then(|m| m.code.as_ref())
    else {
        return false;
    };
    body.handlers.is_empty()
        && body.bytes.len() <= 64
        && decode::instructions(class, &body.bytes).is_ok_and(|ops| {
            matches!(ops.as_slice(), [expr @ .., (_, Op::Return(Some(_)))]
                if expr.iter().all(|(_,op)| arithmetic(op)))
        })
}

impl Invariant {
    pub(super) fn recognize(class: &ClassFile, ops: &[(usize, Op)], index: u16) -> Option<Self> {
        let [body @ .., (_, Op::Increment(_, 1)), (_, Op::Jump(_))] = ops else {
            return None;
        };
        let position = body
            .iter()
            .position(|(_, op)| matches!(op, Op::Field { .. }))?;
        let Op::Load(Value::Ref(_), receiver) = body.get(position.checked_sub(1)?)?.1 else {
            return None;
        };
        let Op::Field {
            field,
            write: false,
            is_static: false,
            ..
        } = &body[position].1
        else {
            return None;
        };
        if !matches!(
            field.descriptor.as_str(),
            "I" | "J" | "F" | "D" | "B" | "C" | "S" | "Z"
        ) {
            return None;
        }
        for (i, (_, op)) in body.iter().enumerate() {
            if i == position || arithmetic(op) {
                continue;
            }
            match op {
                Op::ArrayAccess { write: false, .. } => {}
                Op::Store(kind, slot)
                    if receiver < *slot || usize::from(receiver - *slot) >= kind.slots() => {}
                Op::Call {
                    kind: CallKind::Static,
                    interface: false,
                    method,
                    ..
                } if pure_helper(class, method) => {}
                _ => return None,
            }
        }
        Some(Self {
            position,
            receiver,
            index,
            class: field.class.clone(),
            name: field.name.clone(),
            descriptor: field.descriptor.clone(),
        })
    }

    pub(super) fn emit<R: Read + Seek>(
        &self,
        before: usize,
        locals: &mut Locals,
        link: &Linker<R>,
        code: &mut Instructions,
    ) {
        let [
            ..,
            W::RefCastNonNull(HeapType::Concrete(owner)),
            W::StructGet {
                struct_type_index, ..
            },
        ] = &code[before..]
        else {
            return;
        };
        if owner != struct_type_index
            || link.classes.name(*owner) != self.class
            || link.classes.defined_identity(*owner).is_some()
        {
            return;
        }
        let Some(file) = link.classes.file(*owner) else {
            return;
        };
        if !file.fields.iter().any(|f| {
            f.name == self.name
                && f.descriptor == self.descriptor
                && f.access & (FINAL | STATIC | VOLATILE) == FINAL
        }) {
            return;
        }
        let Some(last) = before.checked_sub(1) else {
            return;
        };
        let receiver = locals.index(Location::Java(self.receiver), Value::Ref(OBJECT));
        if !matches!(code[last],W::LocalGet(slot) if slot==receiver) {
            return;
        }
        let kind = match self.descriptor.as_str() {
            "J" => Value::Long,
            "D" => Value::Double,
            "F" => Value::Float,
            _ => Value::Int,
        };
        let counter = locals.index(Location::Java(self.index), Value::Int);
        let cache = locals.index(Location::LoopField, kind);
        // On each entry, i is zero on the first iteration only. A null
        // receiver therefore fails at the same bytecode, after any earlier
        // operations. A zero-trip loop never touches either receiver or cache.
        code[last] = W::LocalGet(counter);
        code.splice(
            before..before,
            [W::I32Eqz, W::If(BlockType::Empty), W::LocalGet(receiver)],
        );
        code.extend([W::LocalSet(cache), W::End, W::LocalGet(cache)]);
    }
}
