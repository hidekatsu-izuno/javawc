//! Resolve JVM Signature attributes along the actual superclass/interface path.
//! Each substitution uses only the immediately enclosing declaration's variables.
use super::*;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Bindings(HashMap<String, Argument>);

impl Bindings {
    pub(super) fn for_owner<R: Read + Seek>(
        class: u32,
        actual: &[Argument],
        owner: u32,
        linker: &Linker<R>,
    ) -> Result<Self> {
        if class == owner && actual.is_empty() {
            return Ok(Self::default());
        }
        let Some(file) = linker.classes.file(owner) else {
            return Ok(Self::default());
        };
        let Some(signature) = file.signature.as_deref().and_then(signatures::class) else {
            return Ok(Self::default());
        };
        if signature.parameters.is_empty() {
            return Ok(Self::default());
        }
        Ok(Self::new(
            signature.parameters,
            arguments(class, actual, owner, linker)?,
        ))
    }

    fn new(parameters: Vec<signatures::TypeParameter>, arguments: Vec<Argument>) -> Self {
        Self(
            parameters
                .into_iter()
                .zip(arguments)
                .map(|(parameter, argument)| (parameter.name, argument))
                .collect(),
        )
    }

    pub(super) fn apply(&self, ty: &mut Type) -> Result<()> {
        if self.0.is_empty() {
            return Ok(());
        }
        self.substitute(ty, 0, &mut 0)
    }

    // Bound expansion of repeated variables in deeply nested class hierarchies.
    fn substitute(&self, ty: &mut Type, depth: usize, count: &mut usize) -> Result<()> {
        *count += 1;
        ensure!(
            depth < 256 && *count <= 65535,
            "excessive generic injection signature"
        );
        match ty {
            Type::Variable(name) => {
                if let Some(Argument::Exact(value)) = self.0.get(name) {
                    // A variable in the replacement belongs to a different scope.
                    let mut replacement = value.clone();
                    Self::default().substitute(&mut replacement, depth, count)?;
                    *ty = replacement;
                }
            }
            Type::Array(element) => self.substitute(element, depth + 1, count)?,
            Type::Class {
                owner, arguments, ..
            } => {
                if let Some(parent) = owner {
                    self.substitute(parent, depth + 1, count)?;
                }
                for argument in arguments {
                    // A type argument can carry a wildcard through a supertype
                    // declaration, e.g. AnnotatedCallable<?> -> AnnotatedMember<?>.
                    if let Argument::Exact(Type::Variable(name)) = argument
                        && let Some(value) = self.0.get(name)
                        && !matches!(value, Argument::Exact(_))
                    {
                        *argument = value.clone();
                        if let Argument::Extends(bound) | Argument::Super(bound) = argument {
                            Self::default().substitute(bound, depth + 1, count)?;
                        }
                        continue;
                    }
                    if let Argument::Exact(t) | Argument::Extends(t) | Argument::Super(t) = argument
                    {
                        self.substitute(t, depth + 1, count)?;
                    }
                }
            }
            Type::Primitive(_) => {}
        }
        Ok(())
    }
}

/// Project a concrete class onto a requested supertype, carrying the actual
/// arguments through intermediate declarations such as Batch<E> : Codec<List<E>>.
pub(super) fn arguments<R: Read + Seek>(
    class: u32,
    actual: &[Argument],
    target: u32,
    linker: &Linker<R>,
) -> Result<Vec<Argument>> {
    let mut stack = vec![(class, actual.to_vec())];
    let mut visited = HashSet::new();
    while let Some((current, actual)) = stack.pop() {
        if current == target {
            return Ok(actual);
        }
        if !visited.insert(current) {
            continue;
        }
        let signature = linker
            .classes
            .file(current)
            .and_then(|f| f.signature.as_deref().and_then(signatures::class))
            .or_else(|| {
                let name = linker.classes.builtin(current)?.name();
                crate::wasm::platform_class_signature(name, linker.classes.target_release())
                    .and_then(signatures::class)
            });
        let (bindings, parents) = match signature {
            // The supertypes of a raw generic declaration are erased.
            Some(s) if actual.is_empty() && !s.parameters.is_empty() => {
                (Bindings::default(), Vec::new())
            }
            Some(s) => (Bindings::new(s.parameters, actual), s.parents),
            None => (Bindings::default(), Vec::new()),
        };
        for parent in linker
            .classes
            .parent(current)
            .into_iter()
            .chain(linker.classes.interfaces(current).iter().copied())
        {
            if !linker.classes.is_assignable(parent, target) {
                continue;
            }
            let mut args = vec![];
            if let Some(signature) = parents
                .iter()
                .find(|p| matches!(p,Type::Class{name,..} if name==linker.classes.name(parent)))
            {
                let mut projected = signature.clone();
                bindings.apply(&mut projected)?;
                if let Type::Class { arguments, .. } = projected {
                    args = arguments;
                }
            }
            stack.push((parent, args));
        }
    }
    Ok(Vec::new())
}

/// Compare the arguments of the same raw type. Only a wildcard at this
/// position permits variance. For example, List<Integer> is not List<Number>.
pub(super) fn matches_arguments<R: Read + Seek>(
    actual: &[Argument],
    required: &[Argument],
    linker: &mut Linker<R>,
) -> Result<bool> {
    if actual.len() != required.len() {
        return Ok(false);
    }
    for (provided, requested) in actual.iter().zip(required) {
        let matches = match (provided, requested) {
            (_, Argument::Any) => true,
            (Argument::Exact(value) | Argument::Extends(value), Argument::Extends(bound)) => {
                subtype(value, bound, linker)?
            }
            (Argument::Exact(value) | Argument::Super(value), Argument::Super(bound)) => {
                subtype(bound, value, linker)?
            }
            (Argument::Any | Argument::Super(_), Argument::Extends(bound)) => {
                matches!(bound, Type::Class {name, ..} if name == "java/lang/Object")
            }
            _ => provided == requested,
        };
        if !matches {
            return Ok(false);
        }
    }
    Ok(true)
}

fn subtype<R: Read + Seek>(value: &Type, bound: &Type, linker: &mut Linker<R>) -> Result<bool> {
    if value == bound {
        return Ok(true);
    }
    match (value, bound) {
        (Type::Array(element), Type::Array(other)) => subtype(element, other, linker),
        (Type::Array(_), Type::Class { name, .. }) => Ok(matches!(
            name.as_str(),
            "java/lang/Object" | "java/lang/Cloneable" | "java/io/Serializable"
        )),
        (
            Type::Class {
                name,
                arguments: actual,
                owner,
            },
            Type::Class {
                name: target,
                arguments: required,
                owner: target_owner,
            },
        ) => {
            let class = linker.classes.load(name)?;
            let parent = linker.classes.load(target)?;
            if !linker.classes.is_assignable(class, parent)
                || (class == parent && owner != target_owner)
            {
                return Ok(false);
            }
            if required.is_empty() {
                return Ok(true);
            }
            let projected = arguments(class, actual, parent, linker)?;
            matches_arguments(&projected, required, linker)
        }
        _ => Ok(false),
    }
}

pub(super) fn concrete(ty: &Type) -> bool {
    match ty {
        Type::Variable(_) => false,
        Type::Primitive(_) => true,
        Type::Array(element) => concrete(element),
        Type::Class {
            owner, arguments, ..
        } => {
            owner.as_deref().is_none_or(concrete)
                && arguments.iter().all(|arg| match arg {
                    Argument::Any => true,
                    Argument::Exact(t) | Argument::Extends(t) | Argument::Super(t) => concrete(t),
                })
        }
    }
}

// Resolve TypeLiteral<T> through intermediate classes without erasing T.
pub(super) fn literal<R: Read + Seek>(
    class: u32,
    base: u32,
    l: &Linker<R>,
) -> Result<Option<Vec<Argument>>> {
    if !l.classes.is_assignable(class, base) {
        return Ok(None);
    }
    let args = arguments(class, &[], base, l)?;
    if matches!(args.as_slice(), [Argument::Exact(ty)] if concrete(ty)) {
        Ok(Some(args))
    } else {
        Ok(None)
    }
}

pub(super) fn payload<'a, R: Read + Seek>(
    args: &'a [Argument],
    l: &mut Linker<R>,
) -> Result<(u32, &'a [Argument])> {
    Ok(match args {
        [
            Argument::Exact(Type::Class {
                name, arguments, ..
            }),
        ] => (l.classes.load(name)?, arguments.as_slice()),
        [Argument::Exact(Type::Array(item))] => {
            let mut descriptor = String::from("[");
            let mut element = item.as_ref();
            while let Type::Array(nested) = element {
                descriptor.push('[');
                element = nested;
            }
            match element {
                Type::Primitive(ch) => descriptor.push(*ch),
                Type::Class { name, .. } => {
                    descriptor.push('L');
                    descriptor.push_str(name);
                    descriptor.push(';')
                }
                _ => bail!("unresolved CDI array type"),
            }
            (l.classes.load(&descriptor)?, &[][..])
        }
        _ => bail!("expected a concrete CDI type"),
    })
}
