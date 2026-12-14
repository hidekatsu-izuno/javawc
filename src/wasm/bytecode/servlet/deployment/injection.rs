//! Link injection points once per deployment. Generated factories use the
//! application's actual WasmGC classes, constructors and field layout.
use super::*;
use crate::java::classfile::signatures::{self, Argument, Type};
use crate::java::classfile::{
    ABSTRACT, AnnotationValue, FINAL, INTERFACE, PRIVATE, RuntimeAnnotation, STATIC, TRANSIENT,
};
use crate::wasm::bytecode::{
    boxing::{self, Primitive},
    read_value,
};
use anyhow::{Context, bail};
use wasm_encoder::HeapType;

fn injected(annotations: &[RuntimeAnnotation]) -> bool {
    annotations
        .iter()
        .any(|a| a.descriptor == "Ljakarta/inject/Inject;")
}

mod decorator;
mod disposer;
pub(in crate::wasm::bytecode) mod event;
pub(in crate::wasm::bytecode) use disposer::dispose;
mod discovery;
pub(in crate::wasm::bytecode) use discovery::Discovery;
mod dependents;
pub(in crate::wasm::bytecode) use dependents::Dependents;
mod generics;
mod metadata;
mod points;
pub(in crate::wasm::bytecode) use points::Points;
mod producer;
mod storage;
use storage::Storage;
mod qualifiers;
mod selection;
use qualifiers::Qualifiers;

#[derive(Clone, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) struct Bean {
    pub(in crate::wasm::bytecode) class: u32,
    arguments: std::rc::Rc<[Argument]>,
    producer: Option<MethodRef>,
    delegate: Option<Box<Bean>>,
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
    let passivating = if let Some(bean) = linker
        .bean_path
        .last()
        .filter(|b| b.class == class)
        .cloned()
    {
        bean.scope(linker)?.passivating_dependency()
    } else {
        None
    };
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
            let mut descriptor = field.descriptor.as_str();
            let ty = InjectionType::read(&mut descriptor, linker)?;
            ensure!(descriptor.is_empty(), "invalid injectable field descriptor");
            let mut generic = field.signature.as_deref().and_then(signatures::field);
            if let Some(t) = &mut generic {
                bindings.apply(t)?;
            }
            let value = injection_value(
                ty,
                generic.as_ref(),
                &annotations,
                passivating.filter(|_| field.access & TRANSIENT == 0),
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
    passivating: Option<&'static str>,
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    let (mut code, temporary, result) =
        injection_arguments(method, generic, bindings, passivating, linker)?;
    code.push(W::Call(call));
    if result {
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

fn injection_arguments<R: Read + Seek>(
    method: &MethodRef,
    generic: Option<&str>,
    bindings: &generics::Bindings,
    passivating: Option<&'static str>,
    linker: &mut Linker<R>,
) -> Result<(Vec<W<'static>>, bool, bool)> {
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
    let (mut parameters, result) = method
        .descriptor
        .strip_prefix('(')
        .and_then(|d| d.split_once(')'))
        .context("invalid injection method descriptor")?;
    let owner = linker.classes.load(&method.class)?;
    let file = linker
        .classes
        .file(owner)
        .context("missing injection metadata")?;
    let annotations = file
        .runtime_parameter_annotations(&method.name, &method.descriptor)?
        .unwrap_or_default();
    let mut index = 0;
    while !parameters.is_empty() {
        let ty = InjectionType::read(&mut parameters, linker)?;
        let annotations = annotations
            .get(index)
            .map(Vec::as_slice)
            .unwrap_or_default();
        if annotations
            .iter()
            .any(|a| a.descriptor == disposer::DISPOSES || event::observes(a))
        {
            // Disposer and observer wrappers keep their payload in local 3.
            code.push(W::LocalGet(3));
            if let Some(primitive) = ty.unbox {
                code.push(W::Call(linker.unbox_injection(primitive)));
            }
            index += 1;
            continue;
        }
        let transient = annotations
            .iter()
            .any(|a| a.descriptor == "Ljakarta/enterprise/inject/TransientReference;");
        temporary |= transient;
        let generic = generics.as_ref().and_then(|sig| sig.formals.get(index));
        code.push(W::LocalGet(if transient { 4 } else { 0 }));
        code.extend(
            injection_value(
                ty,
                generic,
                annotations,
                passivating.filter(|_| !transient),
                linker,
            )
            .with_context(|| {
                format!(
                    "injecting {}.{} parameter {}",
                    method.class, method.name, index
                )
            })?,
        );
        index += 1;
    }
    Ok((code, temporary, result != "V"))
}

// Keep the descriptor tag: boolean, byte, char, short and int all lower
// to Wasm i32 but each resolves against a different wrapper class.
struct InjectionType {
    class: u32,
    unbox: Option<Primitive>,
}

impl InjectionType {
    fn read<R: Read + Seek>(descriptor: &mut &str, linker: &mut Linker<R>) -> Result<Self> {
        let tag = descriptor
            .as_bytes()
            .first()
            .copied()
            .context("missing injection type")?;
        match read_value(descriptor, &mut |name| linker.classes.load(name))? {
            Value::Ref(class) => Ok(Self { class, unbox: None }),
            _ => {
                let primitive = Primitive::of(tag).context("invalid primitive injection")?;
                let class = linker.classes.load_builtin(Builtin::Wrapper(primitive));
                Ok(Self {
                    class,
                    unbox: Some(primitive),
                })
            }
        }
    }
}

/// A null dependent product supplies the Java default at primitive sites.
/// Reference sites, including Provider.get(), keep the original null.
pub(in crate::wasm::bytecode) fn unbox(primitive: Primitive, class: u32) -> (Signature, Body) {
    let result = primitive.value().expect("non-void injection");
    let zero = match result {
        Value::Long => W::I64Const(0),
        Value::Float => W::F32Const(0.0f32.into()),
        Value::Double => W::F64Const(0.0f64.into()),
        _ => W::I32Const(0),
    };
    let mut code = vec![
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Result(result.wasm())),
        zero,
        W::Else,
    ];
    code.extend(boxing::load_value(class, 0));
    code.extend([W::End, W::End]);
    (
        Signature {
            params: vec![Value::Ref(class)],
            result: Some(result),
        },
        Body::new([], code),
    )
}

fn injection_value<R: Read + Seek>(
    site: InjectionType,
    generic: Option<&Type>,
    annotations: &[RuntimeAnnotation],
    passivating: Option<&'static str>,
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    if decorator::is_delegate(annotations) {
        let delegate = linker
            .bean_path
            .last()
            .and_then(|b| b.delegate.as_deref())
            .cloned()
            .context("@Delegate outside a decorator")?;
        ensure!(
            linker.classes.is_assignable(delegate.class, site.class),
            "incompatible decorator delegate"
        );
        return Ok(vec![
            W::RefNull(NULL_REF),
            W::Call(build(delegate, linker)?),
        ]);
    }
    let qualifier = Qualifiers::read(annotations, linker)?;
    let ty = site.class;
    let (ty, arguments) = match generic {
        Some(Type::Primitive(_)) if site.unbox.is_some() => (ty, &[][..]),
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
    if qualifier
        .event_types()
        .all(|name| name == "jakarta/enterprise/inject/Default")
    {
        use crate::wasm::bytecode::cdi::Class as CdiClass;
        let builtin = match linker.classes.name(ty) {
            "jakarta/enterprise/context/control/RequestContextController" => {
                Some(CdiClass::Controller)
            }
            "jakarta/enterprise/context/Conversation" => Some(CdiClass::ConversationProxy),
            _ => None,
        };
        if let Some(proxy) = builtin {
            // Both proxies obtain the active context from the host on each call.
            let class = linker.builtin_instance(Builtin::Cdi(proxy));
            return Ok(vec![W::Drop, W::StructNewDefault(class)]);
        }
    }
    if linker.classes.name(ty) == "jakarta/enterprise/event/Event" {
        return event::inject(arguments, &qualifier, linker);
    }
    if linker.classes.name(ty) == "jakarta/enterprise/inject/Instance" {
        return instance(arguments, qualifier, linker);
    }
    if linker.classes.name(ty) != "jakarta/inject/Provider" {
        let class = resolve(ty, arguments, qualifier, linker)?;
        if let Some(kind) = passivating
            && matches!(
                class.scope(linker)?,
                BeanScope::Dependent | BeanScope::Singleton
            )
        {
            require_serializable(class.class, kind, linker)?;
        }
        let mut code = vec![W::RefNull(NULL_REF), W::Call(build(class, linker)?)];
        if let Some(primitive) = site.unbox {
            code.push(W::Call(linker.unbox_injection(primitive)));
        }
        return Ok(code);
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
    let class = crate::wasm::bytecode::lambda::bean_provider(ty, bean.class, function, false, linker);
    let queue = linker.classes.load("[Ljava/lang/Object;")?;
    Ok(vec![
        W::I32Const(2),
        W::ArrayNewDefault(queue),
        W::StructNew(class),
    ])
}

// Each candidate has its own lazy provider and dependent destruction queue.
// Keep the class mirror alongside it so select(Class, ...) never instantiates a bean.
fn instance<R: Read + Seek>(
    args: &[Argument],
    qualifiers: Qualifiers,
    l: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    use crate::wasm::bytecode::{cdi::Class as C, lambda};
    let [
        Argument::Exact(Type::Class {
            name, arguments, ..
        }),
    ] = args
    else {
        bail!("Instance injection requires a concrete type argument")
    };
    let ty = l.classes.load(name)?;
    let key = Request {
        ty,
        qualifiers,
        arguments: arguments.clone(),
    };
    let candidates = selection::candidates(&key, l)?;
    let provider = l.classes.load("java/util/function/Function")?;
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let view = l.builtin_instance(Builtin::Cdi(C::View));
    let mut code = vec![W::Drop];
    let count = candidates.len();
    for (class, producer) in candidates {
        let arguments = if class == ty && producer.is_none() {
            arguments.clone()
        } else {
            vec![]
        };
        let index = l.points.register(class, producer.clone(), arguments.clone());
        let mut attributes = Vec::new();
        let predicate = qualifiers::predicate(class, producer.as_ref(), array, &mut attributes, l)?;
        let declaring_class = match &producer {
            Some(member) => l.classes.load(&member.class)?,
            None => class,
        };
        let bean = decorator::wrap(
            Bean {
                class,
                producer,
                arguments: arguments.into(),
                delegate: None,
            },
            &key,
            l,
        )?;
        let function = l.provider_target(bean.clone());
        let closure = lambda::bean_provider(provider, bean.class, function, true, l);
        let scope_name = match bean.scope(l)? {
            BeanScope::Dependent => "jakarta/enterprise/context/Dependent",
            BeanScope::Request => "jakarta/enterprise/context/RequestScoped",
            BeanScope::Session => "jakarta/enterprise/context/SessionScoped",
            BeanScope::Conversation => "jakarta/enterprise/context/ConversationScoped",
            BeanScope::Application => "jakarta/enterprise/context/ApplicationScoped",
            BeanScope::Singleton => "jakarta/inject/Singleton",
        };
        let scope = l.classes.load(scope_name)?;
        code.extend([
            W::LocalGet(0),
            W::StructNew(closure),
            W::I32Const(2),
            W::ArrayNewDefault(array),
            W::Call(l.class_mirror(declaring_class).1),
            W::Call(l.class_mirror(scope).1),
        ]);
        code.extend(attributes);
        code.extend([
            W::I32Const(index),
            W::RefNull(NULL_REF),
            W::StructNew(l.builtin_instance(Builtin::Cdi(C::BeanDescriptor))),
            W::Call(l.class_mirror(class).1),
            W::StructNew(predicate),
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 3,
            },
        ]);
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: count as u32,
        },
        W::I32Const(count as i32),
        W::StructNew(view),
    ]);
    Ok(code)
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
    let (class, producer) = selection::select(&key, linker)?;
    let actual = if producer.is_none() && class == ty {
        arguments
    } else {
        &[]
    };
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
        producer,
        arguments: actual.into(),
        delegate: None,
    };
    let bean = decorator::wrap(bean, &key, linker)?;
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
    let result = if let Some(member) = bean.producer.clone() {
        producer::factory(bean, &member, linker)
            .with_context(|| format!("linking producer {}.{}", member.class, member.name))
    } else {
        factory(bean, linker)
    };
    linker.bean_path.pop();
    result
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BeanScope {
    Dependent,
    Singleton,
    Application,
    Session,
    Conversation,
    Request,
}

impl Bean {
    // A decorator belongs to the contextual instance of its underlying bean.
    // Keep wrapper state and destruction callbacks in the same context.
    fn scope<R: Read + Seek>(&self, linker: &mut Linker<R>) -> Result<BeanScope> {
        let mut base = self;
        while let Some(delegate) = &base.delegate {
            base = delegate;
        }
        match &base.producer {
            Some(member) => producer::scope(member, linker),
            None => bean_scope(base.class, linker),
        }
    }
}

impl BeanScope {
    fn passivating_dependency(self) -> Option<&'static str> {
        match self {
            Self::Session => Some("session dependency"),
            Self::Conversation => Some("conversation dependency"),
            _ => None,
        }
    }

    fn from_descriptor(descriptor: &str) -> Option<Self> {
        Some(match descriptor {
            "Ljakarta/inject/Singleton;" => Self::Singleton,
            "Ljakarta/enterprise/context/Dependent;" => Self::Dependent,
            "Ljakarta/enterprise/context/ApplicationScoped;" => Self::Application,
            "Ljakarta/enterprise/context/SessionScoped;" => Self::Session,
            "Ljakarta/enterprise/context/ConversationScoped;" => Self::Conversation,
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

fn client_proxy<R: Read + Seek>(
    bean: &Bean,
    scope: BeanScope,
    linker: &mut Linker<R>,
) -> Result<Option<(u32, u32, u32)>> {
    if matches!(scope, BeanScope::Dependent | BeanScope::Singleton) {
        return Ok(None);
    }
    let name = linker.classes.name(bean.class);
    ensure!(
        linker.classes.access(bean.class) & FINAL == 0 && !name.starts_with('['),
        "final normal-scoped bean {name}"
    );
    if let Some(file) = linker.classes.file(bean.class) {
        ensure!(
            !file
                .methods
                .iter()
                .any(|m| m.access & (FINAL | STATIC | PRIVATE) == FINAL),
            "final method on normal-scoped bean {name}"
        );
    }
    Ok(Some(linker.client_proxy(bean)))
}

fn factory<R: Read + Seek>(bean: Bean, linker: &mut Linker<R>) -> Result<u32> {
    let class = bean.class;
    let name = linker.classes.name(class).to_owned();
    let file = linker
        .classes
        .file(class)
        .with_context(|| format!("missing injectable class {name}"))?;
    let scope = bean.scope(linker)?;
    let session = scope == BeanScope::Session;
    match scope {
        BeanScope::Session => require_serializable(class, "session bean", linker)?,
        BeanScope::Conversation => require_serializable(class, "conversation bean", linker)?,
        _ => {}
    }
    let proxy = client_proxy(&bean, scope, linker)?;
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
    let params = injection_call(
        &target,
        constructor.signature.as_deref(),
        &generics::Bindings::for_owner(class, &bean.arguments, class, linker)?,
        init,
        scope.passivating_dependency(),
        linker,
    )?;
    let lifecycle =
        lifecycle::Callbacks::link(class, &bean.arguments, &LifecycleMethods::default(), linker)?;
    let callbacks = lifecycle.destruction_methods();
    let storage = Storage::new(scope, class, 2, 4, linker)?;
    if let Some(test) = event::presence(&storage) {
        linker.bean_discovery.observer_presence.insert(class, test);
    }
    storage.lookup(&mut code, &[]);
    // Never attach a partially initialized bean's dependencies to the
    // caller. A failed Provider.get() must leave earlier results intact.
    let owns_dependencies = constructor.descriptor != "()V" || lifecycle.has_pre_destroy();
    code.extend([
        W::Call(linker.initialize(class)),
        linker.new_object(class),
        W::LocalSet(2),
    ]);
    let init = std::iter::once(W::LocalGet(2))
        .chain(bind_owner(&params, 2))
        .chain(lifecycle.post_construct(2));
    if owns_dependencies {
        let mut rollback = vec![W::LocalSet(3)];
        preserve_failure(
            [W::LocalGet(2), W::Call(linker.dependents()?.release)],
            &mut rollback,
        );
        rollback.extend([W::LocalGet(3), W::Throw(TAG)]);
        run_and_catch(init, rollback, &mut code);
    } else {
        code.extend(init);
    }
    if scope == BeanScope::Dependent && owns_dependencies {
        linker.dependents()?.register(class, callbacks, &mut code);
    } else {
        storage.publish(
            callbacks,
            proxy.map(|(_, _, global)| global),
            linker,
            &mut code,
        )?;
    }
    code.extend([W::LocalGet(2), W::End]);
    let locals = [PAYLOAD; 2]
        .into_iter()
        .chain(session.then_some(ValType::I64));
    let actual = linker.register_bean_factory(bean, Body::new(locals, code));
    if let Some((class, get_proxy, _)) = proxy {
        linker.client_factories.insert(class, (actual, false));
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
            remember_failure_at([W::LocalGet(0), W::Call(method)], 2, 3, &mut code);
        }
        code.push(W::End);
    }
    if !callbacks.is_empty()
        && let Some(dependents) = dependents
    {
        remember_failure_at(
            [W::LocalGet(0), W::Call(dependents.release)],
            2,
            3,
            &mut code,
        );
    }
    code.extend([
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Throw(TAG),
        W::End,
        W::End,
    ]);
    (
        Signature {
            params: vec![Value::Ref(OBJECT), Value::Int],
            result: None,
        },
        Body::new([PAYLOAD; 2], code),
    )
}
