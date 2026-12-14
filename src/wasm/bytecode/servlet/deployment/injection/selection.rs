//! Resolve CDI bean types and enabled alternatives after generic substitution.
use super::*;
use std::collections::HashSet;

const ALTERNATIVE: &str = "Ljakarta/enterprise/inject/Alternative;";
const PRIORITY: &str = "Ljakarta/annotation/Priority;";
const STEREOTYPE: &str = "Ljakarta/enterprise/inject/Stereotype;";
const TYPED: &str = "Ljakarta/enterprise/inject/Typed;";

pub(super) fn stereotypes<R: Read + Seek>(
    annotations: &[RuntimeAnnotation],
    linker: &mut Linker<R>,
) -> Result<Vec<RuntimeAnnotation>> {
    Ok(stereotype_info(annotations, linker)?.0)
}

pub(super) fn stereotype_info<R: Read + Seek>(
    annotations: &[RuntimeAnnotation],
    linker: &mut Linker<R>,
) -> Result<(Vec<RuntimeAnnotation>, Vec<String>)> {
    let mut names = Vec::new();
    let mut seen = HashSet::new();
    let mut pending: Vec<_> = annotations.iter().map(|a| a.descriptor.clone()).collect();
    let mut result = Vec::new();
    while let Some(descriptor) = pending.pop() {
        if !seen.insert(descriptor.clone()) {
            continue;
        }
        let Some(name) = descriptor
            .strip_prefix('L')
            .and_then(|s| s.strip_suffix(';'))
        else {
            continue;
        };
        let meta = match Builtin::by_name(name) {
            Some(Builtin::Annotation(kind)) => {
                crate::wasm::bytecode::annotation::presence::platform_annotations(
                    kind,
                    linker.classes.target_release(),
                )
                .unwrap_or_default()
            }
            _ => linker.classes.classpath_annotations(name)?,
        };
        if meta.iter().any(|a| a.descriptor == STEREOTYPE) {
            names.push(name.to_owned());
            pending.extend(meta.iter().map(|a| a.descriptor.clone()));
            result.extend(meta);
        }
    }
    Ok((result, names))
}

pub(super) fn default_scope<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
) -> Result<BeanScope> {
    let Some(file) = linker.classes.file(class) else {
        return Ok(BeanScope::Dependent);
    };
    let mut scope = None;
    for annotation in stereotypes(&file.runtime_annotations(|_| true)?, linker)? {
        if let Some(value) = BeanScope::from_descriptor(&annotation.descriptor) {
            ensure!(
                scope.is_none_or(|s| s == value),
                "conflicting stereotype scopes on {}",
                linker.classes.name(class)
            );
            scope = Some(value);
        }
    }
    Ok(scope.unwrap_or(BeanScope::Dependent))
}

pub(super) fn priority(annotations: &[RuntimeAnnotation]) -> Result<Option<i32>> {
    let mut result = None;
    for annotation in annotations.iter().filter(|a| a.descriptor == PRIORITY) {
        let Some(AnnotationValue::Integer(value)) = annotation.elements.get("value") else {
            bail!("missing @Priority value");
        };
        ensure!(
            result.is_none_or(|v| v == *value),
            "conflicting stereotype priorities"
        );
        result = Some(*value);
    }
    Ok(result)
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
pub(super) enum Rank {
    Ordinary,
    Alternative(i32),
}

pub(super) fn rank<R: Read + Seek>(
    class: u32,
    ty: u32,
    linker: &mut Linker<R>,
) -> Result<Option<Rank>> {
    let Some(file) = linker.classes.file(class) else {
        return Ok(None);
    };
    let annotations = file.runtime_annotations(|_| true)?;
    let meta = stereotypes(&annotations, linker)?;
    if !linker
        .bean_discovery
        .accepts(class, &annotations, &meta, linker)?
    {
        return Ok(None);
    }
    member_rank(class, ty, &annotations, &meta, linker)
}

pub(super) fn member_rank<R: Read + Seek>(
    class: u32,
    ty: u32,
    annotations: &[RuntimeAnnotation],
    meta: &[RuntimeAnnotation],
    linker: &mut Linker<R>,
) -> Result<Option<Rank>> {
    if let Some(typed) = annotations.iter().find(|a| a.descriptor == TYPED) {
        let mut exposed = ty == OBJECT;
        if let Some(AnnotationValue::Array(types)) = typed.elements.get("value") {
            for value in types {
                let AnnotationValue::Class(descriptor) = value else {
                    bail!("invalid @Typed element")
                };
                let name = descriptor
                    .strip_prefix('L')
                    .and_then(|s| s.strip_suffix(';'))
                    .context("invalid @Typed type")?;
                let declared = linker.classes.load(name)?;
                ensure!(
                    linker.classes.is_assignable(class, declared),
                    "invalid @Typed type {name} on {}",
                    linker.classes.name(class)
                );
                exposed |= ty == declared;
            }
        }
        if !exposed {
            return Ok(None);
        }
    }
    if !annotations
        .iter()
        .chain(meta)
        .any(|a| a.descriptor == ALTERNATIVE)
    {
        return Ok(Some(Rank::Ordinary));
    }
    // A class-level priority overrides values contributed by stereotypes.
    let enabled = match priority(annotations)? {
        Some(value) => Some(value),
        None => priority(meta)?,
    };
    Ok(enabled.map(Rank::Alternative))
}

pub(super) fn select<R: Read + Seek>(
    request: &Request,
    linker: &mut Linker<R>,
) -> Result<(u32, Option<MethodRef>)> {
    let ty = request.ty;
    let name = linker.classes.name(ty).to_owned();
    let mut winners = candidates(request, linker)?.into_iter();
    let first = winners
        .next()
        .with_context(|| format!("unsatisfied injection for {name}"))?;
    ensure!(winners.next().is_none(), "ambiguous injection for {name}");
    Ok(first)
}

pub(super) fn discover<R: Read + Seek>(linker: &mut Linker<R>) -> Result<()> {
    if linker.bean_subtypes.is_none() {
        linker.bean_subtypes = Some(
            linker
                .classes
                .bean_subtypes(|file| linker.bean_discovery.observe(file)),
        );
        disposer::resolve(linker)?;
    }
    Ok(())
}

pub(super) fn candidates<R: Read + Seek>(
    request: &Request,
    linker: &mut Linker<R>,
) -> Result<Vec<(u32, Option<MethodRef>)>> {
    discover(linker)?;
    let ty = request.ty;
    let name = linker.classes.name(ty).to_owned();
    let subtypes = linker.bean_subtypes.as_ref().unwrap();
    let mut pending = vec![name.clone()];
    let mut seen = HashSet::new();
    let mut candidates = Vec::new();
    while let Some(next) = pending.pop() {
        if !seen.insert(next.clone()) {
            continue;
        }
        if let Some(children) = subtypes.get(&next) {
            pending.extend(children.iter().cloned());
        }
        candidates.push(next);
    }

    let mut eligible = Vec::new();
    for candidate in candidates {
        let Ok(class) = linker.classes.load(&candidate) else {
            continue;
        };
        if linker
            .bean_discovery
            .excluded(linker.classes.archive_unit(class))
            || linker.classes.access(class) & (INTERFACE | ABSTRACT) != 0
            || !linker.classes.is_assignable(class, ty)
        {
            continue;
        }
        if class != ty
            && !request.arguments.is_empty()
            && !generics::matches_arguments(
                &generics::arguments(class, &[], ty, linker)?,
                &request.arguments,
                linker,
            )?
        {
            continue;
        }
        if !request.qualifiers.matches(class, linker)? {
            continue;
        }
        let Some(rank) = rank(class, ty, linker)? else {
            continue;
        };
        eligible.push((rank, class, None));
    }
    for target in linker.bean_discovery.producers.clone() {
        if let Some((rank, class)) = producer::candidate(&target, request, linker)? {
            eligible.push((rank, class, Some(target)));
        }
    }
    let best = eligible.iter().map(|x| x.0).max();
    Ok(eligible
        .into_iter()
        .filter(|x| Some(x.0) == best)
        .map(|(_, class, producer)| (class, producer))
        .collect())
}
