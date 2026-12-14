//! Synthetic bridges emitted by javac for TypeDescriptor's covariant methods.
use super::*;

const FIELD: &str = "java/lang/invoke/TypeDescriptor$OfField";
const METHOD: &str = "java/lang/invoke/TypeDescriptor$OfMethod";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Bridge {
    owner: Builtin,
    name: &'static str,
    descriptor: &'static str,
}

fn interface(owner: Builtin) -> Option<Class> {
    match owner {
        Builtin::Class | Builtin::ClassFileApi(ClassDesc) => Some(OfField),
        Builtin::Language(language::Class::MethodType) | Builtin::ClassFileApi(MethodTypeDesc) => {
            Some(OfMethod)
        }
        _ => None,
    }
}

pub(in crate::wasm::bytecode) fn signatures(
    owner: Builtin,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    interface(owner)
        .into_iter()
        .flat_map(Method::operation_signatures)
        .filter(|(_, desc)| desc.contains(FIELD) || desc.contains(METHOD))
}

pub(in crate::wasm::bytecode) fn find(owner: Builtin, name: &str, desc: &str) -> Option<Bridge> {
    if !desc.contains("Ljava/lang/invoke/TypeDescriptor$") {
        return None;
    }
    signatures(owner)
        .find(|&pair| pair == (name, desc))
        .map(|(name, descriptor)| Bridge {
            owner,
            name,
            descriptor,
        })
}

impl Bridge {
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let (field, method) = match self.owner {
            Builtin::ClassFileApi(_) => (ClassDesc.builtin(), MethodTypeDesc.builtin()),
            _ => (
                Builtin::Class,
                Builtin::Language(language::Class::MethodType),
            ),
        };
        let target = self
            .descriptor
            .replace(FIELD, field.name())
            .replace(METHOD, method.name());
        let call = virtual_call(self.owner, self.name, &target, linker)?;
        code.push(W::LocalGet(0));
        let mut locals = Vec::new();
        match self.name {
            "parameterType" => code.push(W::LocalGet(1)),
            "dropParameterTypes" => code.extend([W::LocalGet(1), W::LocalGet(2)]),
            "changeReturnType" | "changeParameterType" | "insertParameterTypes" => {
                let arg = if self.name == "changeReturnType" {
                    1
                } else {
                    code.push(W::LocalGet(1));
                    2
                };
                // The erased varargs bridge casts the entire array, including
                // empty arrays whose runtime component type is too general.
                let expected = if self.name == "insertParameterTypes" {
                    linker.classes.load(&format!("[L{};", field.name()))?
                } else {
                    linker.classes.load_builtin(field)
                };
                code.push(W::LocalGet(arg));
                linker.bytecode_cast(expected, arg + 1, &mut code);
                locals.push(PAYLOAD);
            }
            _ => {}
        }
        code.extend([W::Call(call), W::End]);
        Ok(Body::new(locals, code))
    }
}
