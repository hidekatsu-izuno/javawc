//! Link injection points once per deployment. Generated factories use the
//! application's actual WasmGC classes, constructors and field layout.
use super::*;
use crate::java::classfile::signatures::{self, Argument, Type};
use crate::java::classfile::{
    ABSTRACT, AnnotationValue, FINAL, INTERFACE, PRIVATE, RuntimeAnnotation, STATIC,
};
use anyhow::{Context, bail};
use wasm_encoder::HeapType;

fn injected(annotations: &[RuntimeAnnotation]) -> bool {
    annotations
        .iter()
        .any(|a| a.descriptor == "Ljakarta/inject/Inject;")
}

mod generics;
mod qualifiers;
use qualifiers::Qualifiers;

#[derive(Clone, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) struct Bean {
    pub(in crate::wasm::bytecode) class: u32,
    arguments: std::rc::Rc<[Argument]>,
}

#[derive(Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) struct Request {
    ty: u32,
    qualifiers: Qualifiers,
    arguments: Vec<Argument>,
}

pub(super) fn members<R: Read + Seek>(
    class: u32,
    actual: &[Argument],
    linker: &mut Linker<R>,
) -> Result<Vec<Vec<W<'static>>>> {
    let mut hierarchy = Vec::new();
    let mut current = Some(class);
    while let Some(owner) = current {
        current = linker.classes.parent(owner);
        if let Some(file) = linker.classes.file(owner) {
            hierarchy.push((owner, file));
        }
    }
    let mut operations = Vec::new();
    for (index, (owner, file)) in hierarchy.iter().enumerate().rev() {
        let owner = *owner;
        let name = linker.classes.name(owner).to_owned();
        let bindings = generics::Bindings::for_owner(class, actual, owner, linker)?;
        for field in &file.fields {
            let annotations =
                file.runtime_member_annotations(&field.name, &field.descriptor, true)?;
            if !injected(&annotations) {
                continue;
            }
            ensure!(
                field.access & (FINAL | STATIC) == 0,
                "invalid injectable field {name}.{}",
                field.name
            );
            let target = MethodRef {
                class: name.clone(),
                name: field.name.clone(),
                descriptor: field.descriptor.clone(),
            };
            let slot = linker.constant_field(owner, &target, false)?;
            let dependency = field
                .descriptor
                .strip_prefix('L')
                .and_then(|s| s.strip_suffix(';'))
                .context("injection requires an object field")?;
            let ty = linker.classes.load(dependency)?;
            let mut generic = field.signature.as_deref().and_then(signatures::field);
            if let Some(t) = &mut generic {
                bindings.apply(t)?;
            }
            let value = injection_value(
                ty,
                generic.as_ref(),
                Qualifiers::read(&annotations, linker)?,
                linker,
            )
            .with_context(|| format!("injecting {name}.{}", field.name))?;
            operations.push(vec![
                W::RefCastNonNull(HeapType::Concrete(slot.owner)),
                value,
                W::StructSet {
                    struct_type_index: slot.owner,
                    field_index: slot.index,
                },
            ]);
        }
        for method in &file.methods {
            if method.name == CONSTRUCTOR
                || !injected(&file.runtime_member_annotations(
                    &method.name,
                    &method.descriptor,
                    false,
                )?)
            {
                continue;
            }
            ensure!(
                method.access & (STATIC | ABSTRACT) == 0,
                "invalid injection method {name}.{}",
                method.name
            );
            if method.access & PRIVATE == 0
                && hierarchy[..index].iter().any(|(_, child)| {
                    child.methods.iter().any(|m| {
                        m.name == method.name
                            && m.descriptor == method.descriptor
                            && m.access & (PRIVATE | STATIC) == 0
                    })
                })
            {
                continue;
            }
            let target = MethodRef {
                class: name.clone(),
                name: method.name.clone(),
                descriptor: method.descriptor.clone(),
            };
            let mut code = Vec::new();
            let result = arguments(
                &target,
                method.signature.as_deref(),
                &bindings,
                linker,
                &mut code,
            )?;
            let call = if method.access & PRIVATE != 0 {
                linker.special_call(owner, &target, false)?
            } else {
                linker.virtual_call(owner, &target, false)?
            };
            code.push(W::Call(call.0));
            if result {
                code.push(W::Drop);
            }
            operations.push(code);
        }
    }
    Ok(operations)
}

fn arguments<R: Read + Seek>(
    method: &MethodRef,
    generic: Option<&str>,
    bindings: &generics::Bindings,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<bool> {
    let mut generics = generic.and_then(signatures::method);
    if let Some(sig) = &mut generics {
        ensure!(
            sig.parameters.is_empty(),
            "generic injection methods are unsupported"
        );
        for ty in &mut sig.formals {
            bindings.apply(ty)?;
        }
    }
    let signature = Signature::parse(&method.descriptor, |name| linker.classes.load(name))?;
    let owner = linker.classes.load(&method.class)?;
    let file = linker
        .classes
        .file(owner)
        .context("missing injection metadata")?;
    let annotations = file
        .runtime_parameter_annotations(&method.name, &method.descriptor)?
        .unwrap_or_default();
    for (index, param) in signature.params.into_iter().enumerate() {
        let Value::Ref(ty) = param else {
            bail!(
                "non-object injection parameter in {}.{}",
                method.class,
                method.name
            )
        };
        let qualifier = Qualifiers::read(
            annotations
                .get(index)
                .map(Vec::as_slice)
                .unwrap_or_default(),
            linker,
        )?;
        let generic = generics.as_ref().and_then(|sig| sig.formals.get(index));
        code.push(injection_value(ty, generic, qualifier, linker)?);
    }
    Ok(signature.result.is_some())
}

fn injection_value<R: Read + Seek>(
    ty: u32,
    generic: Option<&Type>,
    qualifier: Qualifiers,
    linker: &mut Linker<R>,
) -> Result<W<'static>> {
    let (ty, arguments) = match generic {
        Some(Type::Class {
            name, arguments, ..
        }) => {
            let actual = linker.classes.load(name)?;
            ensure!(
                linker.classes.is_assignable(actual, ty),
                "incompatible generic injection type {name}"
            );
            (actual, arguments.as_slice())
        }
        None => (ty, &[][..]),
        _ => bail!("unresolved injection type {generic:?}"),
    };
    if linker.classes.name(ty) != "jakarta/inject/Provider" {
        let class = resolve(ty, arguments, qualifier, linker)?;
        return Ok(W::Call(build(class, linker)?));
    }
    ensure!(
        !arguments.is_empty(),
        "Provider injection requires a generic signature"
    );
    let [
        Argument::Exact(Type::Class {
            name, arguments, ..
        }),
    ] = arguments
    else {
        bail!("Provider injection requires a concrete class or interface type argument");
    };
    let target = linker.classes.load(name)?;
    let bean = resolve(target, arguments, qualifier, linker)?;
    let function = linker.provider_target(bean.clone());
    let class = crate::wasm::bytecode::lambda::bean_provider(ty, bean.class, function, linker);
    Ok(W::StructNew(class))
}

fn resolve<R: Read + Seek>(
    ty: u32,
    arguments: &[Argument],
    qualifier: Qualifiers,
    linker: &mut Linker<R>,
) -> Result<Bean> {
    let key = Request {
        ty,
        qualifiers: qualifier,
        arguments: arguments.to_vec(),
    };
    if let Some(bean) = linker.bean_bindings.get(&key) {
        return Ok(bean.clone());
    }
    let concrete = linker.classes.access(ty) & (INTERFACE | ABSTRACT) == 0;
    let class = if !concrete || !key.qualifiers.is_empty() {
        let mut found = None;
        for name in linker.classes.classpath_class_names() {
            let Ok(candidate) = linker.classes.load(&name) else {
                continue;
            };
            if linker.classes.access(candidate) & (ABSTRACT | INTERFACE) == 0
                && linker.classes.is_assignable(candidate, ty)
            {
                if candidate != ty
                    && !arguments.is_empty()
                    && !generics::matches_arguments(
                        &generics::arguments(candidate, &[], ty, linker)?,
                        arguments,
                        linker,
                    )?
                {
                    continue;
                }
                if !key.qualifiers.matches(candidate, linker)? {
                    continue;
                }
                ensure!(
                    found.is_none() || found == Some(candidate),
                    "ambiguous injection for {}",
                    linker.classes.name(ty)
                );
                found = Some(candidate);
            }
        }
        found.with_context(|| format!("unsatisfied injection for {}", linker.classes.name(ty)))?
    } else {
        ensure!(
            key.qualifiers.matches(ty, linker)?,
            "unsatisfied injection for {}",
            linker.classes.name(ty)
        );
        ty
    };
    let actual = if class == ty { arguments } else { &[] };
    if !actual.is_empty() {
        let parameters = linker
            .classes
            .file(class)
            .and_then(|f| f.signature.as_deref().and_then(signatures::class))
            .map_or(0, |s| s.parameters.len());
        ensure!(
            parameters == actual.len() && actual.iter().all(|a| matches!(a, Argument::Exact(_))),
            "invalid type arguments for {}",
            linker.classes.name(class)
        );
    }
    let bean = Bean {
        class,
        arguments: actual.into(),
    };
    linker.bean_bindings.insert(key, bean.clone());
    Ok(bean)
}

pub(in crate::wasm::bytecode) fn build<R: Read + Seek>(
    bean: Bean,
    linker: &mut Linker<R>,
) -> Result<u32> {
    if let Some(factory) = linker.bean_factory(&bean) {
        return Ok(factory);
    }
    ensure!(
        !linker.bean_path.contains(&bean),
        "circular injection for {}",
        linker.classes.name(bean.class)
    );
    linker.bean_path.push(bean.clone());
    let result = factory(bean, linker);
    linker.bean_path.pop();
    result
}

fn factory<R: Read + Seek>(bean: Bean, linker: &mut Linker<R>) -> Result<u32> {
    let class = bean.class;
    let name = linker.classes.name(class).to_owned();
    let file = linker
        .classes
        .file(class)
        .with_context(|| format!("missing injectable class {name}"))?;
    let singleton = !file
        .runtime_annotations(|d| d == "Ljakarta/inject/Singleton;")?
        .is_empty();
    let mut selected = None;
    let mut default = None;
    for m in file.methods.iter().filter(|m| m.name == CONSTRUCTOR) {
        if injected(&file.runtime_member_annotations(&m.name, &m.descriptor, false)?) {
            ensure!(
                selected.is_none(),
                "multiple injectable constructors on {name}"
            );
            selected = Some(m);
        }
        if m.descriptor == "()V" {
            default = Some(m);
        }
    }
    let constructor = selected
        .or(default)
        .with_context(|| format!("missing injectable constructor for {name}"))?;
    linker.allocate(class, &name)?;
    let target = MethodRef {
        class: name,
        name: CONSTRUCTOR.into(),
        descriptor: constructor.descriptor.clone(),
    };
    let init = linker
        .construct(class, &target, class, class)?
        .context("missing constructor body")?;
    let mut code = Vec::new();
    let global = singleton.then(|| linker.global(Value::Ref(class)));
    if let Some(g) = global {
        code.extend([
            W::GlobalGet(g),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::GlobalGet(g),
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::Call(linker.initialize(class)),
        linker.new_object(class),
        W::LocalTee(0),
    ]);
    arguments(
        &target,
        constructor.signature.as_deref(),
        &generics::Bindings::for_owner(class, &bean.arguments, class, linker)?,
        linker,
        &mut code,
    )?;
    code.push(W::Call(init));
    let lifecycle =
        lifecycle::Callbacks::link(class, &bean.arguments, &LifecycleMethods::default(), linker)?;
    code.extend(lifecycle.post_construct(0));
    if let Some(g) = global {
        code.extend([W::LocalGet(0), W::GlobalSet(g)]);
        linker
            .servlet_singletons
            .push((g, lifecycle.destruction_methods()));
    }
    code.extend([W::LocalGet(0), W::End]);
    Ok(linker.register_bean_factory(bean, Body::new([PAYLOAD], code)))
}
