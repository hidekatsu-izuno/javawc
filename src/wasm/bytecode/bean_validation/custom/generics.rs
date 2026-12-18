//! Resolve the two ConstraintValidator type arguments through application
//! superclasses and interfaces. Only raw descriptors are needed for dispatch.
use super::*;
use signatures::{Argument, Type};

const VALIDATOR: &str = "jakarta/validation/ConstraintValidator";

pub(in crate::wasm::bytecode::bean_validation) struct ValidatorType {
    pub annotation: Option<String>,
    pub value: Option<String>,
}

fn descriptor(ty: &Type, scope: &BTreeMap<String, Option<String>>) -> Option<String> {
    match ty {
        Type::Variable(name) => scope.get(name)?.clone(),
        // Hibernate Validator does not select a GenericArrayType for a
        // concrete array class. A literal String[] argument is a Class.
        Type::Array(element) => {
            let mut base = element.as_ref();
            while let Type::Array(inner) = base {
                base = inner;
            }
            if matches!(base, Type::Variable(_)) {
                return None;
            }
            Some(container::descriptor(ty))
        }
        _ => Some(container::descriptor(ty)),
    }
}

pub(in crate::wasm::bytecode::bean_validation) fn resolve<R: Read + Seek>(
    name: &str,
    l: &mut Linker<R>,
) -> Option<ValidatorType> {
    let mut pending = vec![(name.to_owned(), Vec::<Option<String>>::new())];
    let mut seen = std::collections::BTreeSet::new();
    while let Some((current, args)) = pending.pop() {
        if current == VALIDATOR {
            let mut args = args.into_iter();
            return Some(ValidatorType {
                annotation: args.next().flatten(),
                value: args.next().flatten(),
            });
        }
        if current == "java/lang/Object" || !seen.insert(current.clone()) {
            continue;
        }
        let Some(file) = l.classes.bean_file(&current) else {
            continue;
        };
        if let Some(signature) = file.signature.as_deref().and_then(signatures::class) {
            let scope = signature
                .parameters
                .into_iter()
                .map(|p| p.name)
                .zip(args)
                .collect();
            for parent in signature.parents {
                let Type::Class {
                    name, arguments, ..
                } = parent
                else {
                    continue;
                };
                let args = arguments
                    .iter()
                    .map(|arg| match arg {
                        Argument::Exact(t) => descriptor(t, &scope),
                        _ => None,
                    })
                    .collect();
                pending.push((name, args));
            }
        } else {
            pending.extend(
                file.interfaces
                    .iter()
                    .chain(&file.super_class)
                    .map(|parent| (parent.clone(), vec![])),
            );
        }
    }
    None
}
