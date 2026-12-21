//! Select exception handlers once per deployment. Keep other providers
//! fail-closed: a provider may enforce access controls before invocation.
use super::*;
use crate::java::{
    classfile::signatures::{self, Argument, Type},
    compiler::emit::rest::{Mapper, VALIDATION_ERROR, VIOLATION, mapper_holder},
};
use std::{cmp::Reverse, sync::Arc};

const MAPPER: &str = "jakarta/ws/rs/ext/ExceptionMapper";
const WEB: &str = "jakarta/ws/rs/WebApplicationException";

// Only the erased exception class is needed. Propagate each type variable
// by position so a superclass may reorder parameters or rename them.
fn parent_arguments(
    signature: Option<&signatures::ClassSignature>,
    parent: &str,
    actual: &[Option<String>],
) -> Vec<Option<String>> {
    let Some(sig) = signature else { return vec![] };
    let args = sig
        .parents
        .iter()
        .find_map(|ty| match ty {
            Type::Class {
                name, arguments, ..
            } if name == parent => Some(arguments.as_slice()),
            _ => None,
        })
        .unwrap_or_default();
    args.iter()
        .map(|arg| match arg {
            Argument::Exact(Type::Class { name, .. }) => Some(name.clone()),
            Argument::Exact(Type::Variable(var)) => sig
                .parameters
                .iter()
                .position(|p| &p.name == var)
                .and_then(|i| actual.get(i)?.clone()),
            _ => None,
        })
        .collect()
}

fn exception(
    class: &ClassFile,
    load: &mut impl FnMut(&str) -> Result<Option<ClassFile>>,
) -> Result<String> {
    ensure!(
        class.access & (PUBLIC | ABSTRACT) == PUBLIC
            && class
                .methods
                .iter()
                .any(|m| m.name == "<init>" && m.descriptor == "()V" && m.access & PUBLIC != 0),
        "REST exception mapper requires a public no-arg constructor: {}",
        class.name
    );
    let ancestors = constraints::ancestors(class, |name| {
        if name.starts_with("jakarta/ws/rs/") || name.starts_with("java/") {
            Ok(None)
        } else {
            load(name)
        }
    })?;
    let classes: BTreeMap<_, _> = ancestors.iter().map(|c| (c.name.as_str(), c)).collect();
    let mut pending = vec![(class, Vec::<Option<String>>::new())];
    let mut seen = BTreeMap::new();
    let mut mapped = None;
    while let Some((current, actual)) = pending.pop() {
        if let Some(previous) = seen.insert(&current.name, actual.clone()) {
            ensure!(
                previous == actual,
                "conflicting provider type arguments on {}",
                current.name
            );
            continue;
        }
        let signature = current.signature.as_deref().and_then(signatures::class);
        // Walk the actual class hierarchy even when a Signature attribute is
        // absent. An inherited request filter must not be skipped.
        for parent in current.super_class.iter().chain(&current.interfaces) {
            if matches!(
                parent.as_str(),
                "java/lang/Object" | "java/io/Serializable" | "java/lang/Cloneable"
            ) {
                continue;
            }
            let args = parent_arguments(signature.as_ref(), parent, &actual);
            if parent == MAPPER {
                let [Some(error)] = args.as_slice() else {
                    bail!("unresolved REST exception mapper type: {}", class.name);
                };
                ensure!(
                    mapped.as_ref().is_none_or(|old| old == error),
                    "conflicting REST exception mapper types: {}",
                    class.name
                );
                mapped = Some(error.clone());
            } else if let Some(base) = classes.get(parent.as_str()) {
                pending.push((*base, args));
            } else {
                bail!(
                    "REST providers require runtime integration: {}",
                    class.name.replace('/', ".")
                );
            }
        }
    }
    mapped.with_context(|| {
        format!(
            "REST providers require runtime integration: {}",
            class.name.replace('/', ".")
        )
    })
}

pub(super) fn discover(
    providers: Vec<ClassFile>,
    release: u16,
    generated: &mut BTreeMap<String, Vec<u8>>,
    mut load: impl FnMut(&str) -> Result<Option<ClassFile>>,
) -> Result<Arc<[Mapper]>> {
    let mut chosen = BTreeMap::<String, (i32, String)>::new();
    for class in providers {
        let error = exception(&class, &mut load)?;
        let priority = match class
            .runtime_annotations(|d| d == "Ljakarta/annotation/Priority;")?
            .first()
        {
            None => 5000,
            Some(a) => match a.elements.get("value") {
                Some(AnnotationValue::Integer(priority)) => *priority,
                _ => bail!("invalid @Priority on {}", class.name),
            },
        };
        let candidate = (priority, class.name);
        if chosen.get(&error).is_none_or(|old| candidate < *old) {
            chosen.insert(error, candidate);
        }
    }
    let mut handlers = vec![];
    if !chosen.contains_key(WEB) {
        handlers.push(Mapper {
            error: WEB.into(),
            holder: None,
            validation_error: false,
        });
    }
    // An application ValidationException mapper replaces the default for
    // both violation and non-violation failures. A narrower mapper replaces
    // only its own type. Keep these ahead of RuntimeException and Throwable.
    if !chosen.contains_key(VALIDATION_ERROR) {
        for error in [VIOLATION, VALIDATION_ERROR] {
            if !chosen.contains_key(error) {
                handlers.push(Mapper {
                    error: error.into(),
                    holder: None,
                    validation_error: true,
                });
            }
        }
    }
    for (index, (error, (_, provider))) in chosen.into_iter().enumerate() {
        let holder = format!("javawc/rest/ExceptionMapper{index}");
        generated.insert(holder.clone(), mapper_holder(&holder, &provider, release)?);
        handlers.push(Mapper {
            error,
            holder: Some(holder),
            validation_error: false,
        });
    }
    // The JVM selects the first matching typed catch. Put subclasses first,
    // including the default WebApplicationException handler.
    if handlers.len() > 1 {
        let mut depths = BTreeMap::new();
        for handler in &mut handlers {
            let mut name = handler.error.clone();
            let mut seen = BTreeSet::new();
            while name != "java/lang/Throwable" {
                ensure!(
                    name != "java/lang/Object" && seen.insert(name.clone()),
                    "invalid REST exception mapper type {}",
                    handler.error
                );
                name = match crate::wasm::bytecode::runtime_parent(&name) {
                    Some(parent) => parent.to_owned(),
                    None => load(&name)?
                        .and_then(|class| class.super_class)
                        .with_context(|| format!("unknown REST exception type {name}"))?,
                };
            }
            handler.validation_error = seen.contains(VALIDATION_ERROR);
            depths.insert(handler.error.clone(), seen.len());
        }
        handlers.sort_by_key(|mapper| Reverse(depths[&mapper.error]));
    }
    Ok(handlers.into())
}
