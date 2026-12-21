//! Content hashes of known String constants. Never compare by hash for identity.
use super::*;

fn hash(units: &[u16]) -> i32 {
    units.iter().fold(0i32, |value, &unit| {
        value.wrapping_mul(31).wrapping_add(i32::from(unit))
    })
}

impl<R: Read + Seek> Linker<R> {
    pub(in crate::wasm::bytecode) fn literal_hash(
        &mut self,
        hint: Hint,
        slow: u32,
        code: &mut Vec<W<'static>>,
    ) -> bool {
        match hint {
            Hint::StringLiteral(id) => {
                let Task::Literal(units) = &self.queue[id as usize] else {
                    return false;
                };
                if let Some(W::Call(call)) = code.last_mut()
                    && *call == id
                {
                    // A direct ldc has no other observer on the operand
                    // stack. Keep its position for line and loop metadata.
                    *call = self.request(Task::LiteralHash(id));
                } else {
                    // The producer may have side effects or other readers.
                    code.extend([W::Drop, W::I32Const(hash(units))]);
                }
                true
            }
            Hint::StringSet(set) => {
                let ids = &self.hint_sets[set as usize];
                // Only pay for a short chain of reference tests when it
                // replaces a longer scan. No unselected literal is loaded.
                if ids.len() > 8 || !ids.iter().all(|&id| {
                    matches!(&self.queue[id as usize], Task::Literal(units) if units.len() >= 32)
                }) {
                    return false;
                }
                code.push(W::Call(self.request(Task::LiteralHashSet(set, slow))));
                true
            }
            _ => false,
        }
    }

    pub(super) fn literal_hash_set(
        &self,
        set: u32,
        slow: u32,
        definitions: &[Definition],
    ) -> Definition {
        let mut code = Vec::new();
        for &id in &self.hint_sets[set as usize] {
            // A hint refers only to tasks already queued before this one.
            let Definition::StringLiteral { global, slot, .. } = definitions[id as usize] else {
                continue;
            };
            let Task::Literal(units) = &self.queue[id as usize] else {
                continue;
            };
            code.extend([W::LocalGet(0), W::GlobalGet(global)]);
            if let Some((storage, arm)) = slot {
                // Testing a candidate must not initialize its pool or string.
                code.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(super::super::exceptions::PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                    W::GlobalGet(global),
                    super::super::documents::cast(storage),
                    W::I32Const(i32::from(arm)),
                    W::ArrayGet(storage),
                    W::End,
                ]);
            }
            code.extend([
                W::RefEq,
                W::If(BlockType::Empty),
                W::I32Const(hash(units)),
                W::Return,
                W::End,
            ]);
        }
        code.extend([W::LocalGet(0), W::Call(slow), W::End]);
        Definition::Method(
            Signature {
                params: vec![Value::Ref(OBJECT)],
                result: Some(Value::Int),
            },
            Body::new([], code),
        )
    }
}

pub(super) fn direct(literal: u32, units: &[u16], intern: bool) -> (Signature, Body) {
    let mut code = Vec::new();
    if intern {
        // A later new String(...).intern() can observe whether ldc ran.
        code.extend([W::Call(literal), W::Drop]);
    }
    code.extend([W::I32Const(hash(units)), W::End]);
    (
        Signature {
            params: vec![],
            result: Some(Value::Int),
        },
        Body::new([], code),
    )
}
