//! Link enabled CDI decorators around the selected bean. Each factory receives
//! its own delegate binding, even when several beans share a decorator class.
use super::*;
mod resolution;
pub(in crate::wasm::bytecode) use resolution::resolve;

pub(super) const DECORATOR: &str = "Ljakarta/decorator/Decorator;";
const DELEGATE: &str = "Ljakarta/decorator/Delegate;";

pub(super) fn is_delegate(annotations: &[RuntimeAnnotation]) -> bool {
    annotations.iter().any(|a| a.descriptor == DELEGATE)
}

fn delegate<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
) -> Result<(Request, Vec<RuntimeAnnotation>)> {
    let name = linker.classes.name(class).to_owned();
    let mut sites = Vec::new();
    let mut parent = Some(class);
    while let Some(owner) = parent {
        parent = linker.classes.parent(owner);
        let Some(file) = linker.classes.file(owner) else {
            break;
        };
        for field in &file.fields {
            let annotations = linker.bean_discovery.member_annotations(
                class,
                &file,
                &field.name,
                &field.descriptor,
            )?;
            if is_delegate(&annotations) {
                ensure!(
                    injected(&annotations) && field.access & (STATIC | FINAL) == 0,
                    "invalid @Delegate field in {name}"
                );
                let ty = InjectionType::read(&mut field.descriptor.as_str(), linker)?;
                sites.push((
                    ty,
                    annotations,
                    field.signature.as_deref().and_then(signatures::field),
                ));
            }
        }
        for method in &file.methods {
            if owner != class && method.name == CONSTRUCTOR {
                continue;
            }
            let params = linker.bean_discovery.parameter_annotations(
                class,
                &file,
                &method.name,
                &method.descriptor,
            )?;
            if !params.iter().any(|a| is_delegate(a)) {
                continue;
            }
            ensure!(
                injected(&linker.bean_discovery.member_annotations(
                    class,
                    &file,
                    &method.name,
                    &method.descriptor
                )?) && method.access & (STATIC | ABSTRACT) == 0,
                "invalid @Delegate parameter in {name}"
            );
            let mut descriptors = method
                .descriptor
                .strip_prefix('(')
                .context("invalid decorator method")?;
            let generic = method.signature.as_deref().and_then(signatures::method);
            for (index, annotations) in params.into_iter().enumerate() {
                let ty = InjectionType::read(&mut descriptors, linker)?;
                if is_delegate(&annotations) {
                    sites.push((
                        ty,
                        annotations,
                        generic.as_ref().and_then(|m| m.formals.get(index)).cloned(),
                    ));
                }
            }
        }
    }
    ensure!(
        sites.len() == 1,
        "decorator {name} must declare exactly one @Delegate injection point"
    );
    let (ty, annotations, generic) = sites.pop().unwrap();
    ensure!(
        ty.unbox.is_none()
            && linker.classes.access(ty.class) & INTERFACE != 0
            && linker.classes.is_assignable(class, ty.class),
        "incompatible @Delegate type on {name}"
    );
    let arguments = match generic {
        Some(Type::Class { arguments, .. }) => arguments,
        None => vec![],
        _ => bail!("unresolved @Delegate type on {name}"),
    };
    Ok((
        Request {
            archive: selection::archive(class, linker),
            ty: ty.class,
            qualifiers: Qualifiers::read(&annotations, linker)?,
            arguments,
        },
        annotations,
    ))
}

pub(super) fn wrap<R: Read + Seek>(
    mut bean: Bean,
    request: &Request,
    linker: &mut Linker<R>,
) -> Result<Bean> {
    if linker.bean_discovery.decorators.is_empty()
        || linker.classes.access(request.ty) & INTERFACE == 0
    {
        return Ok(bean);
    }
    let owner = if let Some(target) = &bean.producer {
        linker.classes.load(&target.class)?
    } else {
        bean.class
    };
    let unit = linker.classes.archive_unit(owner);
    let mut ordered = Vec::new();
    for class in enabled(unit, Some(request.ty), linker)? {
        let (site, _) = delegate(class, linker)?;
        if !linker.classes.is_assignable(site.ty, request.ty) {
            continue;
        }
        // Match the delegate's own qualifiers and type against this bean, not
        // against any other candidate that also satisfies the injection point.
        if let Some(index) = bean.synthetic {
            if !linker.bean_discovery.synthetic[index]
                .clone()
                .matches(&site, linker)?
            {
                continue;
            }
        } else if let Some(target) = &bean.producer {
            if producer::candidate(target, &site, linker)?.is_none() {
                continue;
            }
        } else {
            if !linker.classes.is_assignable(bean.class, site.ty)
                || !site.qualifiers.matches(bean.class, linker)?
                || selection::rank(bean.class, site.ty, linker)?.is_none()
            {
                continue;
            }
            if !site.arguments.is_empty()
                && !generics::matches_arguments(
                    &generics::arguments(bean.class, &bean.arguments, site.ty, linker)?,
                    &site.arguments,
                    linker,
                )?
            {
                continue;
            }
        }
        ensure!(
            linker.classes.access(class) & ABSTRACT == 0,
            "abstract decorator {} requires a generated subclass",
            linker.classes.name(class)
        );
        ordered.push(class);
    }
    // Lower priorities run first. Wrap innermost first so the first enabled
    // decorator is the object returned to the injection point.
    for class in ordered.into_iter().rev() {
        bean = Bean {
            class,
            arguments: Default::default(),
            producer: None,
            synthetic: None,
            origin: None,
            delegate: Some(Box::new(bean)),
        };
    }
    Ok(bean)
}

fn enabled<R: Read + Seek>(
    unit: Option<usize>,
    required: Option<u32>,
    linker: &mut Linker<R>,
) -> Result<Vec<u32>> {
    let mut ordered = Vec::new();
    for name in linker.bean_discovery.decorators.clone() {
        let class = linker.classes.load(&name)?;
        if linker
            .bean_discovery
            .excluded(class, linker.classes.archive_unit(class))
            || required.is_some_and(|ty| !linker.classes.is_assignable(class, ty))
        {
            continue;
        }
        let file = linker
            .classes
            .file(class)
            .context("missing decorator metadata")?;
        let annotations = linker.bean_discovery.annotations(class, &file, |_| true)?;
        if !Qualifiers::included(class, &annotations, linker)? {
            continue;
        }
        let order = if let Some(priority) = selection::priority(&annotations)? {
            (0, i64::from(priority))
        } else if let Some(index) = unit
            .and_then(|u| linker.bean_discovery.xml_decorators.get(&u))
            .and_then(|list| list.iter().position(|n| *n == name))
        {
            (1, index as i64)
        } else {
            continue;
        };
        ensure!(
            bean_scope(class, linker)? == BeanScope::Dependent,
            "decorator {name} must be @Dependent"
        );
        ordered.push((order, name, class));
    }
    ordered.sort_unstable();
    Ok(ordered.into_iter().map(|(_, _, class)| class).collect())
}
