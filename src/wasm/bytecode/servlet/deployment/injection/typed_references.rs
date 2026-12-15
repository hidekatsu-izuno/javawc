//! Link concrete nested injection signatures without requiring a TypeLiteral
//! subclass. Match the full reflective type, including the enclosing API, so
//! an Event and an Instance with the same payload have distinct factories.
use super::*;
use crate::wasm::bytecode::{cdi, documents::virtual_call};

#[derive(Default)]
pub(in crate::wasm::bytecode) struct TypedReferences {
    signatures: indexmap::IndexSet<Type>,
    linked: usize,
    code: Vec<W<'static>>,
    invalid: Vec<W<'static>>,
}

impl TypedReferences {
    pub(in crate::wasm::bytecode) fn register(&mut self, ty: &Type) {
        let Type::Class {
            name, arguments, ..
        } = ty
        else {
            return;
        };
        if matches!(
            name.as_str(),
            "jakarta/enterprise/inject/Instance"
                | "jakarta/inject/Provider"
                | "jakarta/enterprise/event/Event"
        ) && matches!(arguments.as_slice(), [Argument::Exact(Type::Class { arguments, .. })] if !arguments.is_empty())
            && generics::concrete(ty)
        {
            self.signatures.insert(ty.clone());
        }
    }

    pub(in crate::wasm::bytecode) fn expand<R: Read + Seek>(
        &mut self,
        l: &mut Linker<R>,
    ) -> Result<()> {
        if self.invalid.is_empty() {
            self.invalid.extend(exceptions::throw_new(
                l.exception(Builtin::IllegalArgumentException),
            ));
        }
        let c = &mut self.code;
        for signature in self.signatures.iter().skip(self.linked) {
            let Type::Class {
                name, arguments, ..
            } = signature
            else {
                unreachable!()
            };
            let raw = l.classes.load(name)?;
            let mut plan = std::mem::take(&mut l.generic_queries);
            let expected = plan.bean_type(signature, raw, l);
            l.generic_queries = plan;
            c.push(W::LocalGet(1));
            c.extend(expected?);
            c.extend([
                W::Call(virtual_call(
                    Builtin::Object,
                    "equals",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?),
                W::If(BlockType::Empty),
                W::LocalGet(0),
            ]);
            if name == "jakarta/enterprise/event/Event" {
                // The same emitter used by Event.select(TypeLiteral, ...) derives
                // observer matches and EventMetadata from the full payload.
                c.extend(manager_lookup(true, l)?);
                c.push(W::LocalSet(0));
                event::emitter(arguments, None, l, c)?;
            } else {
                // Rank all type-compatible candidates first. The actual point
                // supplies qualifier instances, including non-default values.
                c.extend(instance(arguments, Qualifiers::any(), &[], None, 0, l)?);
                c.extend([
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        Builtin::Cdi(cdi::Class::Instance),
                        "select",
                        "([Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/Instance;",
                        l,
                    )?),
                ]);
            }
            c.extend([W::Return, W::End]);
        }
        self.linked = self.signatures.len();
        Ok(())
    }

    pub(in crate::wasm::bytecode) fn body(&mut self) -> (Signature, Body) {
        let mut code = std::mem::take(&mut self.code);
        code.append(&mut self.invalid);
        code.push(W::End);
        (
            Signature {
                params: vec![Value::Ref(OBJECT); 3],
                result: Some(Value::Ref(OBJECT)),
            },
            Body::new([], code),
        )
    }
}
