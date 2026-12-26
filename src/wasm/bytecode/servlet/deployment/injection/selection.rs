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
    Ok(stereotype_info(annotations, linker)?.annotations)
}

pub(super) struct Stereotypes {
    pub(super) annotations: Vec<RuntimeAnnotation>,
    pub(super) names: Vec<String>,
    pub(super) bean_defining: bool,
}

pub(super) fn stereotype_info<R: Read + Seek>(
    annotations: &[RuntimeAnnotation],
    linker: &mut Linker<R>,
) -> Result<Stereotypes> {
    let mut bean_defining = false;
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
        let mut meta = linker.classes.classpath_annotations(name)?;
        // The initial archive scan sees only declared stereotypes. Newly
        // registered ones affect classes already scanned or added explicitly.
        if meta.iter().any(|a| {
            matches!(
                a.descriptor.as_str(),
                STEREOTYPE | "Ljakarta/enterprise/context/NormalScope;"
            )
        }) && annotations.iter().any(|a| a.descriptor == descriptor)
        {
            bean_defining = true;
        }
        meta.extend_from_slice(linker.bean_discovery.meta(name));
        if meta.iter().any(|a| a.descriptor == STEREOTYPE) {
            names.push(name.to_owned());
            pending.extend(meta.iter().map(|a| a.descriptor.clone()));
            result.extend(meta);
        }
    }
    Ok(Stereotypes {
        annotations: result,
        names,
        bean_defining,
    })
}

pub(super) fn default_scope<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
) -> Result<BeanScope> {
    let Some(file) = linker.classes.file(class) else {
        return Ok(BeanScope::Dependent);
    };
    let mut scope = None;
    for annotation in stereotypes(
        &linker.bean_discovery.annotations(class, &file, |_| true)?,
        linker,
    )? {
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
    Xml,
}

impl Rank {
    // An XML-only alternative has no priority. Multiple alternatives
    // cannot be disambiguated by priority if any one lacks a priority.
    pub(super) fn ties(self, other: Self) -> bool {
        self == other || (self == Self::Xml && other != Self::Ordinary)
    }
}

pub(super) fn archive<R: Read + Seek>(class: u32, l: &Linker<R>) -> i32 {
    l.classes
        .archive_unit(class)
        .map(|unit| (unit + 1) as i32)
        .filter(|key| {
            l.bean_discovery.xml_alternatives.contains_key(key)
                || l.bean_discovery
                    .xml_decorators
                    .contains_key(&((*key - 1) as usize))
        })
        .unwrap_or(0)
}

pub(super) fn xml_enabled<R: Read + Seek>(
    archive: i32,
    owner: u32,
    stereotypes: &[String],
    l: &Linker<R>,
) -> bool {
    l.bean_discovery
        .xml_alternatives
        .iter()
        .any(|(&unit, entries)| {
            (archive == -1 || archive == unit)
                && (entries.classes.contains(l.classes.name(owner))
                    || stereotypes
                        .iter()
                        .any(|name| entries.stereotypes.contains(name)))
        })
}

pub(super) fn rank<R: Read + Seek>(
    class: u32,
    ty: u32,
    linker: &mut Linker<R>,
) -> Result<Option<Rank>> {
    rank_for(class, ty, -1, linker)
}

fn rank_for<R: Read + Seek>(
    class: u32,
    ty: u32,
    archive: i32,
    linker: &mut Linker<R>,
) -> Result<Option<Rank>> {
    let Some(file) = linker.classes.file(class) else {
        return Ok(None);
    };
    let annotations = linker.bean_discovery.annotations(class, &file, |_| true)?;
    let meta = stereotype_info(&annotations, linker)?;
    if !linker
        .bean_discovery
        .accepts(class, &annotations, meta.bean_defining, linker)?
    {
        return Ok(None);
    }
    member_rank(
        InjectionType { class, unbox: None },
        ty,
        &annotations,
        &meta.annotations,
        xml_enabled(archive, class, &meta.names, linker),
        linker,
    )
}

// CDI 4.1 sections 2.2.2 and 3.2.1. Primitive and array products
// have no bean supertypes other than Object. Use the boxed ID for matching
// primitive injection points, but keep the primitive mirror in Bean.getTypes.
pub(super) fn typed_class<R: Read + Seek>(
    class: u32,
    primitive: Option<Primitive>,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    if descriptor == "Ljava/lang/Object;" {
        return Ok(OBJECT);
    }
    if let Some(kind) = primitive {
        ensure!(
            descriptor == kind.descriptor(),
            "invalid @Typed type {descriptor} for {kind:?}"
        );
        return Ok(class);
    }
    let actual = linker.classes.name(class);
    if actual.starts_with('[') {
        ensure!(
            descriptor == actual,
            "invalid @Typed type {descriptor} on {actual}"
        );
        return Ok(class);
    }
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
    Ok(declared)
}

pub(super) fn member_rank<R: Read + Seek>(
    product: InjectionType,
    ty: u32,
    annotations: &[RuntimeAnnotation],
    meta: &[RuntimeAnnotation],
    xml: bool,
    linker: &mut Linker<R>,
) -> Result<Option<Rank>> {
    if let Some(typed) = annotations.iter().find(|a| a.descriptor == TYPED) {
        let mut exposed = ty == OBJECT;
        if let Some(AnnotationValue::Array(types)) = typed.elements.get("value") {
            for value in types {
                let AnnotationValue::Class(descriptor) = value else {
                    bail!("invalid @Typed element")
                };
                let declared = typed_class(product.class, product.unbox, descriptor, linker)?;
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
    Ok(enabled
        .map(Rank::Alternative)
        .or_else(|| xml.then_some(Rank::Xml)))
}

pub(super) type Candidate = (u32, Option<MethodRef>, Option<usize>);

// Only an empty or tied candidate set can be repaired by a portable
// injection point observer. Discovery and metadata errors are always fatal.
pub(super) fn select<R: Read + Seek>(
    request: &Request,
    deferred: bool,
    linker: &mut Linker<R>,
) -> Result<Option<Candidate>> {
    let mut matches = ranked(request, linker)?.into_iter();
    let problem = match matches.next() {
        None => "unsatisfied",
        Some((rank, first)) => {
            if matches.next().is_none_or(|(next, _)| !rank.ties(next)) {
                return Ok(Some(first));
            }
            "ambiguous"
        }
    };
    ensure!(
        deferred,
        "{problem} injection for {}",
        linker.classes.name(request.ty)
    );
    Ok(None)
}

pub(super) fn discover<R: Read + Seek>(linker: &mut Linker<R>) -> Result<()> {
    if linker.bean_subtypes.is_none() {
        let owners: std::collections::HashMap<_, _> = linker
            .bean_discovery
            .enhanced_owners()
            .map(|id| (linker.classes.name(id).to_owned(), id))
            .collect();
        linker.bean_subtypes = Some(linker.classes.bean_subtypes(|file| {
            linker
                .bean_discovery
                .observe(file, owners.get(&file.name).copied());
        }));
        disposer::resolve(linker)?;
    }
    Ok(())
}

// Direct injection needs the highest rank. Instance.select can narrow a
// lookup later, so keep all eligible candidates in descending rank order.
pub(super) fn ranked<R: Read + Seek>(
    request: &Request,
    linker: &mut Linker<R>,
) -> Result<Vec<(Rank, Candidate)>> {
    let mut eligible = eligible(request, linker)?
        .into_iter()
        .map(|(rank, class, member)| (rank, (class, member, None)))
        .collect::<Vec<_>>();
    for (index, component) in linker
        .bean_discovery
        .synthetic
        .clone()
        .into_iter()
        .enumerate()
    {
        if component.matches(request, linker)? {
            eligible.push((component.rank, (component.class, None, Some(index))));
        }
    }
    validation::add_defaults(request, &mut eligible, linker)?;
    eligible.sort_by_key(|(rank, _)| std::cmp::Reverse(*rank));
    Ok(eligible)
}

// Build-compatible extensions observe all enabled beans before ambiguous
// dependency resolution eliminates lower-priority candidates.
pub(super) fn eligible<R: Read + Seek>(
    request: &Request,
    linker: &mut Linker<R>,
) -> Result<Vec<(Rank, u32, Option<MethodRef>)>> {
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
            .excluded(class, linker.classes.archive_unit(class))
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
        let Some(rank) = rank_for(class, ty, request.archive, linker)? else {
            continue;
        };
        eligible.push((rank, class, None));
    }
    for target in linker.bean_discovery.producers.clone() {
        if let Some((rank, class)) = producer::candidate(&target, request, linker)? {
            eligible.push((rank, class, Some(target)));
        }
    }
    Ok(eligible)
}
