//! Link injection points once per deployment. Generated factories use the
//! application's actual WasmGC classes, constructors and field layout.
use super::*;
use crate::java::classfile::signatures::{self, Argument, Type};
use crate::java::classfile::{
    ABSTRACT, AnnotationValue, FINAL, INTERFACE, PRIVATE, RuntimeAnnotation, STATIC, TRANSIENT,
};
use anyhow::{Context, bail};
use wasm_encoder::HeapType;

fn injected(annotations: &[RuntimeAnnotation]) -> bool {
    annotations
        .iter()
        .any(|a| a.descriptor == "Ljakarta/inject/Inject;")
}

mod dependents;
pub(in crate::wasm::bytecode) use dependents::Dependents;
mod generics;
mod qualifiers;
mod selection;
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
    let passivating = linker.bean_path.last().is_some_and(|b| b.class == class)
        && bean_scope(class, linker)? == BeanScope::Session;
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
                passivating && field.access & TRANSIENT == 0,
                linker,
            )
            .with_context(|| format!("injecting {name}.{}", field.name))?;
            let mut code = vec![
                W::RefCastNonNull(HeapType::Concrete(slot.owner)),
                W::LocalGet(0),
            ];
            code.extend(value);
            code.push(W::StructSet {
                struct_type_index: slot.owner,
                field_index: slot.index,
            });
            operations.push(code);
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
            let call = if method.access & PRIVATE != 0 {
                linker.special_call(owner, &target, false)?
            } else {
                linker.virtual_call(owner, &target, false)?
            };
            operations.push(injection_call(
                &target,
                method.signature.as_deref(),
                &bindings,
                call.0,
                passivating,
                linker,
            )?);
        }
    }
    Ok(operations)
}

fn injection_call<R: Read + Seek>(
    method: &MethodRef,
    generic: Option<&str>,
    bindings: &generics::Bindings,
    call: u32,
    passivating: bool,
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    let mut code = Vec::new();
    let mut temporary = false;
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
        let annotations = annotations
            .get(index)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let transient = annotations
            .iter()
            .any(|a| a.descriptor == "Ljakarta/enterprise/inject/TransientReference;");
        temporary |= transient;
        let qualifier = Qualifiers::read(annotations, linker)?;
        let generic = generics.as_ref().and_then(|sig| sig.formals.get(index));
        code.push(W::LocalGet(if transient { 4 } else { 0 }));
        code.extend(
            injection_value(ty, generic, qualifier, passivating && !transient, linker)
                .with_context(|| {
                    format!(
                        "injecting {}.{} parameter {}",
                        method.class, method.name, index
                    )
                })?,
        );
    }
    code.push(W::Call(call));
    if signature.result.is_some() {
        code.push(W::Drop);
    }
    if !temporary {
        return Ok(code);
    }

    // The transient dependencies belong to this invocation, even when a
    // constructor or initializer throws. Keep the other arguments with the
    // original owner. remember_failure reserves locals 1 and 2.
    let release = linker.dependents()?.release;
    let mut wrapper = vec![
        W::LocalGet(1),
        W::LocalSet(3),
        W::RefNull(NULL_REF),
        W::LocalSet(1),
        linker.new_object(OBJECT),
        W::LocalSet(4),
    ];
    remember_failure(
        std::iter::once(W::LocalGet(0)).chain(bind_owner(&code, 3)),
        &mut wrapper,
    );
    remember_failure([W::LocalGet(4), W::Call(release)], &mut wrapper);
    throw_failure(&mut wrapper);
    wrapper.push(W::End);
    let invoke = linker.transient_injection(Body::new([PAYLOAD; 3], wrapper));
    Ok(vec![W::LocalGet(0), W::Call(invoke)])
}

fn injection_value<R: Read + Seek>(
    ty: u32,
    generic: Option<&Type>,
    qualifier: Qualifiers,
    passivating: bool,
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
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
        if passivating
            && matches!(
                bean_scope(class.class, linker)?,
                BeanScope::Dependent | BeanScope::Singleton
            )
        {
            require_serializable(class.class, "session dependency", linker)?;
        }
        return Ok(vec![W::RefNull(NULL_REF), W::Call(build(class, linker)?)]);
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
    let queue = linker.classes.load("[Ljava/lang/Object;")?;
    Ok(vec![
        W::I32Const(2),
        W::ArrayNewDefault(queue),
        W::StructNew(class),
    ])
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
    let class = selection::select(&key, linker)?;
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum BeanScope {
    Dependent,
    Singleton,
    Application,
    Session,
    Request,
}

impl BeanScope {
    fn from_descriptor(descriptor: &str) -> Option<Self> {
        Some(match descriptor {
            "Ljakarta/inject/Singleton;" => Self::Singleton,
            "Ljakarta/enterprise/context/Dependent;" => Self::Dependent,
            "Ljakarta/enterprise/context/ApplicationScoped;" => Self::Application,
            "Ljakarta/enterprise/context/SessionScoped;" => Self::Session,
            "Ljakarta/enterprise/context/RequestScoped;" => Self::Request,
            _ => return None,
        })
    }
}

// The nearest explicit scope replaces all superclass scopes. Of the
// supported scopes, only jakarta.inject.Singleton lacks @Inherited.
fn bean_scope<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<BeanScope> {
    let mut current = Some(class);
    while let Some(owner) = current {
        let Some(file) = linker.classes.file(owner) else {
            break;
        };
        let annotations = file.runtime_annotations(|d| BeanScope::from_descriptor(d).is_some())?;
        ensure!(
            annotations.len() <= 1,
            "conflicting injection scopes on {}",
            linker.classes.name(owner)
        );
        if let Some(scope) = annotations
            .first()
            .and_then(|a| BeanScope::from_descriptor(&a.descriptor))
        {
            return Ok(if scope == BeanScope::Singleton && owner != class {
                BeanScope::Dependent
            } else {
                scope
            });
        }
        current = linker.classes.parent(owner);
    }
    selection::default_scope(class, linker)
}

fn require_serializable<R: Read + Seek>(
    class: u32,
    kind: &str,
    linker: &mut Linker<R>,
) -> Result<()> {
    let serializable = linker.classes.load_builtin(Builtin::Serializable);
    ensure!(
        linker.classes.is_assignable(class, serializable),
        "{kind} {} must implement java.io.Serializable",
        linker.classes.name(class)
    );
    Ok(())
}

fn factory<R: Read + Seek>(bean: Bean, linker: &mut Linker<R>) -> Result<u32> {
    let class = bean.class;
    let name = linker.classes.name(class).to_owned();
    let file = linker
        .classes
        .file(class)
        .with_context(|| format!("missing injectable class {name}"))?;
    let scope = bean_scope(class, linker)?;
    let session = scope == BeanScope::Session;
    if session {
        require_serializable(class, "session bean", linker)?;
    }
    let contextual = session || scope == BeanScope::Request;
    let application = scope == BeanScope::Application;
    let singleton = application || scope == BeanScope::Singleton;
    let proxy = if contextual || application {
        ensure!(file.access & FINAL == 0, "final normal-scoped bean {name}");
        ensure!(
            !file
                .methods
                .iter()
                .any(|m| m.access & (FINAL | STATIC | PRIVATE) == FINAL),
            "final method on normal-scoped bean {name}"
        );
        Some(linker.client_proxy(&bean))
    } else {
        None
    };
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
        W::LocalTee(2),
    ]);
    let params = injection_call(
        &target,
        constructor.signature.as_deref(),
        &generics::Bindings::for_owner(class, &bean.arguments, class, linker)?,
        init,
        session,
        linker,
    )?;
    let lifecycle =
        lifecycle::Callbacks::link(class, &bean.arguments, &LifecycleMethods::default(), linker)?;
    let slot = if contextual {
        let slot = i32::try_from(linker.contextual_callbacks.len())?;
        let mut lookup = vec![
            W::Call(linker.import(Import::ServletRequestActive)),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ];
        lookup.extend(exceptions::throw_new(
            linker.exception(Builtin::ContextNotActiveException),
        ));
        lookup.push(W::End);
        let access = if session {
            lookup.extend([W::Call(linker.bean_session()), W::LocalTee(4)]);
            linker.import(Import::ServletSessionBean)
        } else {
            linker.import(Import::ServletRequestBean)
        };
        lookup.extend([
            W::I32Const(slot),
            W::RefNull(NULL_REF),
            W::Call(access),
            W::LocalTee(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::Return,
            W::End,
        ]);
        code.splice(..0, lookup);
        Some((slot, access))
    } else {
        None
    };
    let callbacks = lifecycle.destruction_methods();
    // A dependent without a destruction method can forward its owner's
    // lifetime directly, avoiding retention of short-lived provider results.
    let owner = if singleton || contextual || !callbacks.is_empty() {
        2
    } else {
        0
    };
    code.extend(bind_owner(&params, owner));
    code.extend(lifecycle.post_construct_for(2, owner));
    if let Some(g) = global {
        code.extend([W::LocalGet(2), W::GlobalSet(g)]);
        linker.servlet_singletons.push((g, callbacks));
    } else if let Some((slot, access)) = slot {
        if session {
            code.push(W::LocalGet(4));
        }
        code.extend([W::I32Const(slot), W::LocalGet(2), W::Call(access), W::Drop]);
        linker.contextual_callbacks.push(callbacks);
    } else if !callbacks.is_empty() {
        linker.dependents()?.register(class, callbacks, &mut code);
    }
    code.extend([W::LocalGet(2), W::End]);
    let locals = [PAYLOAD; 2]
        .into_iter()
        .chain(session.then_some(ValType::I64));
    let actual = linker.register_bean_factory(bean, Body::new(locals, code));
    if let Some((class, get_proxy)) = proxy {
        linker.client_factories.insert(class, actual);
        Ok(get_proxy)
    } else {
        Ok(actual)
    }
}

/// Injection snippets refer to the lifetime owner as local zero.
pub(super) fn bind_owner(ops: &[W<'static>], owner: u32) -> impl Iterator<Item = W<'static>> {
    ops.iter().map(move |op| match op {
        W::LocalGet(0) => W::LocalGet(owner),
        _ => op.clone(),
    })
}

pub(in crate::wasm::bytecode) fn release_request(
    callbacks: &[Vec<u32>],
    dependents: Option<&Dependents>,
) -> (Signature, Body) {
    let mut code = Vec::new();
    for (slot, methods) in callbacks.iter().enumerate() {
        if methods.is_empty() {
            continue;
        }
        code.extend([
            W::LocalGet(1),
            W::I32Const(slot as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        for &method in methods {
            code.extend([W::LocalGet(0), W::Call(method)]);
        }
        code.push(W::End);
    }
    if !callbacks.is_empty()
        && let Some(dependents) = dependents
    {
        code.extend([W::LocalGet(0), W::Call(dependents.release)]);
    }
    code.push(W::End);
    (
        Signature {
            params: vec![Value::Ref(OBJECT), Value::Int],
            result: None,
        },
        Body::new([], code),
    )
}
