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

pub(super) fn delegate<R: Read + Seek>(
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

// A client proxy represents the managed bean, even when the object
// implementing the outermost method belongs to a decorator class.
pub(super) fn client_type(bean: &Bean, scope: BeanScope) -> u32 {
    let mut base = bean;
    while let Some(next) = base.delegate.as_deref() {
        base = next;
    }
    if !matches!(scope, BeanScope::Dependent | BeanScope::Singleton) {
        base.class
    } else {
        bean.class
    }
}

pub(super) fn reference_type<R: Read + Seek>(bean: &Bean, l: &mut Linker<R>) -> Result<u32> {
    if bean.delegate.is_none() {
        return Ok(bean.class);
    }
    Ok(client_type(bean, bean.scope(l)?))
}

pub(super) fn wrap<R: Read + Seek>(mut bean: Bean, linker: &mut Linker<R>) -> Result<Bean> {
    // CDI Full, Decorators: returning an object from a producer does not
    // decorate it. Synthetic creators also supply their own finished object.
    // In particular an interface lookup must not change that object's identity.
    if linker.bean_discovery.decorators.is_empty()
        || bean.producer.is_some()
        || bean.synthetic.is_some()
    {
        return Ok(bean);
    }
    let direct = matches!(
        bean.scope(linker)?,
        BeanScope::Dependent | BeanScope::Singleton
    );
    let unit = linker.classes.archive_unit(bean.class);
    let mut ordered = Vec::new();
    for class in enabled(unit, linker)? {
        let (site, _) = delegate(class, linker)?;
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
        if direct || linker.classes.access(class) & ABSTRACT != 0 {
            linker.prepare_decorator(class, site.ty)?;
        }
        ordered.push((class, site.ty));
    }
    if ordered.is_empty() {
        return Ok(bean);
    }
    check_decorated_class(bean.class, linker)?;
    if direct {
        linker.prepare_direct_bean(&bean, &ordered);
        return Ok(bean);
    }
    // Lower priorities run first. Wrap innermost first so the first enabled
    // decorator is the object returned to the injection point.
    for (class, _) in ordered.into_iter().rev() {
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

fn check_decorated_class<R: Read + Seek>(class: u32, linker: &Linker<R>) -> Result<()> {
    use crate::java::classfile::{PROTECTED, PUBLIC};
    use crate::wasm::bytecode::classes::package;

    let name = linker.classes.name(class);
    ensure!(
        linker.classes.access(class) & FINAL == 0,
        "cannot decorate final bean {name}"
    );
    for owner in linker.classes.ancestors(class) {
        let Some(file) = linker.classes.file(owner) else {
            break;
        };
        if let Some(method) = file.methods.iter().find(|m| {
            m.access & (FINAL | STATIC | PRIVATE) == FINAL
                && (m.access & (PUBLIC | PROTECTED) != 0 || package(&file.name) == package(name))
        }) {
            bail!(
                "cannot decorate {name} with final method {}.{}",
                file.name,
                method.name
            );
        }
    }
    Ok(())
}

fn enabled<R: Read + Seek>(unit: Option<usize>, linker: &mut Linker<R>) -> Result<Vec<u32>> {
    let mut ordered = Vec::new();
    for name in linker.bean_discovery.decorators.clone() {
        let class = linker.classes.load(&name)?;
        if linker
            .bean_discovery
            .excluded(class, linker.classes.archive_unit(class))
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
