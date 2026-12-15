//! Recover a payload's own type arguments from the supertype used at injection.
use super::*;
use std::collections::HashMap;

pub(super) fn arguments<R: Read + Seek>(
    runtime: u32,
    declared: u32,
    actual: &[Argument],
    l: &Linker<R>,
) -> Result<Option<Vec<Argument>>> {
    let signature = l
        .classes
        .file(runtime)
        .and_then(|f| f.signature.as_deref().and_then(signatures::class))
        .or_else(|| {
            let name = l.classes.builtin(runtime)?.name();
            crate::wasm::platform_class_signature(name, l.classes.target_release())
                .and_then(signatures::class)
        });
    let Some(sig) = signature.filter(|sig| !sig.parameters.is_empty()) else {
        return Ok(Some(vec![]));
    };
    if actual.is_empty() {
        return Ok(None);
    }
    // Project the runtime variables through each intervening class/interface
    // first. A parent may reorder, repeat or wrap its child's arguments.
    let symbolic: Vec<_> = sig
        .parameters
        .iter()
        .map(|p| Argument::Exact(Type::Variable(p.name.clone())))
        .collect();
    let projected = generics::arguments(runtime, &symbolic, declared, l)?;
    Ok(resolve(&sig.parameters, &projected, actual))
}

fn resolve(
    parameters: &[signatures::TypeParameter],
    projected: &[Argument],
    actual: &[Argument],
) -> Option<Vec<Argument>> {
    let mut bindings = HashMap::new();
    if !unify_arguments(projected, actual, &mut bindings) {
        return None;
    }
    parameters
        .iter()
        .map(|p| {
            let ty = *bindings.get(p.name.as_str())?;
            Some(Argument::Exact(ty.clone()))
        })
        .collect()
}

fn unify_arguments<'p, 'a>(
    pattern: &'p [Argument],
    actual: &'a [Argument],
    bindings: &mut HashMap<&'p str, &'a Type>,
) -> bool {
    use Argument::*;
    pattern.len() == actual.len()
        && pattern.iter().zip(actual).all(|pair| match pair {
            (Exact(p), Exact(a)) | (Extends(p), Extends(a)) | (Super(p), Super(a)) => {
                unify(p, a, bindings)
            }
            (Any, Any) => true,
            _ => false,
        })
}

fn unify<'p, 'a>(
    pattern: &'p Type,
    actual: &'a Type,
    bindings: &mut HashMap<&'p str, &'a Type>,
) -> bool {
    match (pattern, actual) {
        (_, Type::Variable(_)) => false,
        (Type::Variable(name), ty) => *bindings.entry(name).or_insert(ty) == ty,
        (Type::Array(p), Type::Array(a)) => unify(p, a, bindings),
        (
            Type::Class {
                name,
                owner,
                arguments,
            },
            Type::Class {
                name: n,
                owner: o,
                arguments: args,
            },
        ) => {
            name == n
                && match (owner, o) {
                    (Some(p), Some(a)) => unify(p, a, bindings),
                    (None, None) => true,
                    _ => false,
                }
                && unify_arguments(arguments, args, bindings)
        }
        _ => pattern == actual,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(signature: &str) -> Vec<Argument> {
        let Type::Class { arguments, .. } = signatures::field(signature).unwrap() else {
            unreachable!()
        };
        arguments
    }

    #[test]
    fn reorders_nested_array_arguments() {
        let sig = signatures::class("<X:Ljava/lang/Object;Y:Ljava/lang/Object;>Ljava/lang/Object;")
            .unwrap();
        let actual = args("LBase<Ljava/lang/String;LList<[Ljava/lang/Integer;>;>;");
        let projected = args("LBase<TY;LList<[TX;>;>;");
        assert_eq!(
            resolve(&sig.parameters, &projected, &actual),
            Some(args("LChild<Ljava/lang/Integer;Ljava/lang/String;>;"))
        );
    }

    #[test]
    fn requires_complete_consistent_bindings() {
        let sig = signatures::class("<X:Ljava/lang/Object;Y:Ljava/lang/Object;>Ljava/lang/Object;")
            .unwrap();
        let repeated = args("LBase<TX;TX;>;");
        let mixed = args("LBase<Ljava/lang/Integer;Ljava/lang/String;>;");
        let same = args("LBase<Ljava/lang/String;Ljava/lang/String;>;");
        assert!(resolve(&sig.parameters[..1], &repeated, &mixed).is_none());
        assert!(resolve(&sig.parameters, &repeated, &same).is_none());
        assert_eq!(
            resolve(&sig.parameters[..1], &repeated, &same),
            Some(args("LChild<Ljava/lang/String;>;"))
        );
    }
}
