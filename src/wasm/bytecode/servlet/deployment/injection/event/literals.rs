//! Resolve the captured type of each reachable TypeLiteral subclass while
//! the deployment's generic signatures are available to the linker.
use super::*;
use std::collections::BTreeSet;

#[derive(Default)]
pub(in crate::wasm::bytecode) struct EventLiterals {
    examined: BTreeSet<u32>,
    code: Code,
    invalid: Code,
}

impl EventLiterals {
    pub(in crate::wasm::bytecode) fn expand<R: Read + Seek>(
        &mut self,
        allocated: &[u32],
        l: &mut Linker<R>,
    ) -> Result<()> {
        if self.invalid.is_empty() {
            self.invalid.extend(exceptions::throw_new(
                l.exception(Builtin::IllegalArgumentException),
            ));
        }
        let literal = l.classes.load("jakarta/enterprise/util/TypeLiteral")?;
        for &class in allocated {
            if !self.examined.insert(class) {
                continue;
            }
            let Some(arguments) = generics::literal(class, literal, l)? else {
                continue;
            };
            self.code.extend([
                W::LocalGet(1),
                W::Call(l.class_mirror(class).1),
                W::RefEq,
                W::If(E),
            ]);
            emitter(&arguments, None, l, &mut self.code)?;
            self.code.extend([W::Return, W::End]);
        }
        Ok(())
    }

    pub(in crate::wasm::bytecode) fn body(&mut self) -> (Signature, Body) {
        let mut c = std::mem::take(&mut self.code);
        c.append(&mut self.invalid);
        c.push(W::End);
        (
            Signature {
                params: vec![Value::Ref(OBJECT); 3],
                result: Some(Value::Ref(OBJECT)),
            },
            Body::new([], c),
        )
    }
}
