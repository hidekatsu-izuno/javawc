//! Link local CDI observers to their declaring bean factories. Every emitter
//! stores one boolean per generic check and one per required qualifier. This
//! keeps the common fire() path independent of Java reflection.
mod infer;
mod literals;
pub(in crate::wasm::bytecode) use literals::EventLiterals;
mod metadata;
mod portable;
pub(in crate::wasm::bytecode) use portable::prepare as prepare_extensions;
pub(super) use portable::{PortableObservers, observes_factory, observes_points};
pub(in crate::wasm::bytecode) mod resolution;
mod types;
use super::*;
use crate::wasm::bytecode::{cdi, link::SyntheticParam};
use crate::wasm::bytecode::{
    cdievent::Class as EventClass,
    documents::{cast, field, nonnull, virtual_call},
};
use std::rc::Rc;
pub(in crate::wasm::bytecode) use types::EventTypes;
pub(super) const SYNC: &str = "Ljakarta/enterprise/event/Observes;";
pub(super) const ASYNC: &str = "Ljakarta/enterprise/event/ObservesAsync;";
const EMITTER: Builtin = Builtin::CdiEvent(EventClass::Emitter);
const E: BlockType = BlockType::Empty;
use crate::wasm::bytecode::{Code, NIL};

pub(super) fn observes(a: &RuntimeAnnotation) -> bool {
    matches!(a.descriptor.as_str(), SYNC | ASYNC)
}

pub(super) fn presence(storage: &Storage) -> Option<Code> {
    let mut c = match storage {
        Storage::Dependent => return None,
        Storage::Global { index, .. } => vec![W::GlobalGet(*index)],
        Storage::Context {
            slot,
            access,
            session,
            thread,
            ..
        } => {
            let mut c = thread.clone();
            if let Some((get, _)) = session {
                c.push(W::Call(*get))
            }
            c.extend([W::I32Const(*slot), NIL, W::Call(*access)]);
            c
        }
    };
    c.extend([W::RefIsNull, W::I32Eqz]);
    Some(c)
}

pub(in crate::wasm::bytecode) struct SyntheticObserver {
    pub event: u32,
    pub callback: u32,
    pub qualifiers: Vec<String>,
    pub priority: i32,
    pub asynchronous: bool,
    pub params: Vec<(String, SyntheticParam)>,
}

pub(in crate::wasm::bytecode) fn install<R: Read + Seek>(
    l: &mut Linker<R>,
    observer: SyntheticObserver,
) -> Result<()> {
    let contract = l
        .classes
        .load("jakarta/enterprise/inject/build/compatible/spi/SyntheticObserver")?;
    ensure!(
        l.classes.is_assignable(observer.callback, contract),
        "invalid CDI synthetic observer {}",
        l.classes.name(observer.callback)
    );
    l.bean_discovery.synthetic_observers.push(Rc::new(observer));
    // Registration may already have enumerated the ordinary observers.
    l.bean_discovery.observer_plan = None;
    Ok(())
}

struct MethodObserver {
    target: MethodRef,
    // Read metadata and link the call at its declaration. The receiver's
    // concrete bean supplies scope, conditional presence and type bindings.
    declaration: u32,
    owner: u32,
    rank: selection::Rank,
    position: usize,
    metadata_positions: Vec<usize>,
    access: u16,
    signature: Option<String>,
    conditional: bool,
    observation: RuntimeAnnotation,
}

impl Observer {
    fn needs_metadata(&self) -> bool {
        match &self.target {
            Target::Method(method) => !method.metadata_positions.is_empty(),
            Target::Synthetic(_) => true,
        }
    }
}

enum Target {
    Method(MethodObserver),
    Synthetic(Rc<SyntheticObserver>),
}

pub(super) struct Observer {
    target: Target,
    asynchronous: bool,
    priority: i32,
    explicit_any: bool,
    qualifiers: Vec<RuntimeAnnotation>,
    request: Request,
}

fn array_type<R: Read + Seek>(mut element: &Type, l: &mut Linker<R>) -> Result<Option<u32>> {
    let mut descriptor = String::from("[");
    while let Type::Array(inner) = element {
        descriptor.push('[');
        element = inner;
    }
    match element {
        Type::Class { name, .. } => descriptor.push_str(&format!("L{name};")),
        Type::Primitive(tag) => descriptor.push(*tag),
        _ => return Ok(None),
    }
    Ok(Some(l.classes.load(&descriptor)?))
}

fn method_observer<R: Read + Seek>(
    owner: u32,
    declaration: u32,
    target: &MethodRef,
    l: &mut Linker<R>,
) -> Result<Option<Observer>> {
    if l.bean_discovery
        .excluded(owner, l.classes.archive_unit(owner))
    {
        return Ok(None);
    }
    let Some(rank) = selection::rank(owner, OBJECT, l)? else {
        return Ok(None);
    };
    let Some(file) = l.classes.file(owner) else {
        return Ok(None);
    };
    if file.access & (ABSTRACT | INTERFACE) != 0
        || !Qualifiers::included(
            owner,
            &l.bean_discovery.annotations(owner, &file, |_| true)?,
            l,
        )?
    {
        return Ok(None);
    }
    let Some(file) = l.classes.file(declaration) else {
        return Ok(None);
    };
    let (access, signature) = producer::metadata(declaration, target, l)?;
    if access & crate::java::classfile::SYNTHETIC != 0
        || overridden(
            owner,
            declaration,
            &target.name,
            &target.descriptor,
            access,
            l,
        )
    {
        return Ok(None);
    }
    let attrs =
        l.bean_discovery
            .member_annotations(owner, &file, &target.name, &target.descriptor)?;
    ensure!(
        target.name != CONSTRUCTOR
            && access & ABSTRACT == 0
            && !injected(&attrs)
            && !attrs
                .iter()
                .any(|a| a.descriptor == "Ljakarta/enterprise/inject/Produces;"),
        "invalid observer {}.{}",
        target.class,
        target.name
    );
    let annotations =
        l.bean_discovery
            .parameter_annotations(owner, &file, &target.name, &target.descriptor)?;
    let mut parameters = &target.descriptor[1..];
    let mut sig = signature.as_deref().and_then(signatures::method);
    if let Some(method) = &mut sig {
        let bindings = generics::Bindings::for_owner(owner, &[], declaration, l)?;
        for ty in &mut method.formals {
            bindings.apply(ty)?;
        }
    }
    let mut found = None;
    let mut metadata_positions = Vec::new();
    for (i, ann) in annotations.iter().enumerate() {
        let ty = InjectionType::read(&mut parameters, l)?;
        if l.classes.name(ty.class) == "jakarta/enterprise/inject/spi/EventMetadata"
            && !ann.iter().any(observes)
            && Qualifiers::read(ann, l)?
                .event_types()
                .all(|q| q == "jakarta/enterprise/inject/Default")
        {
            metadata_positions.push(i);
        }
        for a in ann.iter().filter(|a| observes(a)) {
            ensure!(
                found.is_none(),
                "multiple observed parameters in {}.{}",
                target.class,
                target.name
            );
            let (event, arguments) = match sig.as_ref().and_then(|s| s.formals.get(i)) {
                Some(Type::Class {
                    name, arguments, ..
                }) => (l.classes.load(name)?, arguments.clone()),
                Some(Type::Array(element)) => (array_type(element, l)?.unwrap_or(ty.class), vec![]),
                _ => (ty.class, vec![]),
            };
            let qualifiers = Qualifiers::read(ann, l)?;
            found = Some(Observer {
                target: Target::Method(MethodObserver {
                    target: target.clone(),
                    declaration,
                    owner,
                    rank,
                    position: i,
                    metadata_positions: Vec::new(),
                    access,
                    signature: signature.clone(),
                    conditional: matches!(a.elements.get("notifyObserver"),Some(AnnotationValue::Enum{name,..}) if name=="IF_EXISTS"),
                    observation: a.clone(),
                }),
                asynchronous: a.descriptor == ASYNC,
                priority: selection::priority(ann)?.unwrap_or(2500),
                explicit_any: ann
                    .iter()
                    .any(|a| a.descriptor == "Ljakarta/enterprise/inject/Any;"),
                qualifiers: qualifiers.observer_annotations(ann, l)?,
                request: Request {
                    archive: -1,
                    ty: event,
                    qualifiers,
                    arguments,
                },
            });
        }
    }
    let mut observer = found.context("missing observed parameter")?;
    if let Target::Method(method) = &mut observer.target {
        method.metadata_positions = metadata_positions;
    }
    Ok(Some(observer))
}

// A shared plan keeps the qualifier offsets stable across all injection
// sites and both synchronous and asynchronous dispatch.
fn observers<R: Read + Seek>(l: &mut Linker<R>) -> Result<std::rc::Rc<[Observer]>> {
    if let Some(plan) = &l.bean_discovery.observer_plan {
        return Ok(plan.clone());
    }
    selection::discover(l)?;
    let mut result = Vec::new();
    // Walk only subtrees that declare an observer. Intermediate classes
    // need not be beans, and an unannotated override still hides the method.
    let mut receivers = std::collections::HashMap::new();
    for (target, enhanced) in l.bean_discovery.observers.clone() {
        let declaration = l.classes.load(&target.class)?;
        if l.classes.access(declaration) & INTERFACE != 0 {
            continue;
        }
        if let Some(owners) = enhanced {
            for owner in owners {
                if let Some(observer) = method_observer(owner, declaration, &target, l)? {
                    result.push(observer);
                }
            }
            continue;
        }
        let owners = receivers.entry(declaration).or_insert_with(|| {
            let mut owners = vec![];
            let mut pending = vec![target.class.clone()];
            let mut seen = std::collections::HashSet::new();
            while let Some(name) = pending.pop() {
                if !seen.insert(name.clone()) {
                    continue;
                }
                if let Some(children) = l.bean_subtypes.as_ref().and_then(|map| map.get(&name)) {
                    pending.extend(children.iter().cloned());
                }
                if let Ok(id) = l.classes.load(&name)
                    && l.classes.access(id) & (ABSTRACT | INTERFACE) == 0
                {
                    owners.push(id);
                }
            }
            owners
        });
        for &owner in owners.iter() {
            if let Some(observer) = method_observer(owner, declaration, &target, l)? {
                result.push(observer);
            }
        }
    }
    for observer in l.bean_discovery.synthetic_observers.clone() {
        let annotations: Vec<_> = observer
            .qualifiers
            .iter()
            .map(|q| synthetic::marker(q))
            .collect();
        let qualifiers = Qualifiers::read(&annotations, l)?;
        result.push(Observer {
            asynchronous: observer.asynchronous,
            priority: observer.priority,
            explicit_any: annotations
                .iter()
                .any(|a| a.descriptor == "Ljakarta/enterprise/inject/Any;"),
            qualifiers: qualifiers.observer_annotations(&annotations, l)?,
            request: Request {
                archive: -1,
                ty: observer.event,
                qualifiers,
                arguments: vec![],
            },
            target: Target::Synthetic(observer),
        });
    }
    result.sort_by_key(|obs| obs.priority);
    let plan: std::rc::Rc<[Observer]> = result.into();
    l.bean_discovery.observer_plan = Some(plan.clone());
    Ok(plan)
}

pub(in crate::wasm::bytecode) struct RegistrationObserver {
    pub method: (String, String, u16),
    pub parameters: Vec<String>,
    pub position: usize,
    pub event: String,
    pub access: u16,
    pub parameterized: bool,
    pub asynchronous: bool,
    pub conditional: bool,
    pub priority: i32,
    pub transaction: String,
}

// Unlike dispatch, registration selects observers whose declared raw event
// type is a subtype of any extension filter, regardless of event qualifiers.
pub(in crate::wasm::bytecode) fn registration_observers<R: Read + Seek>(
    linker: &mut Linker<R>,
    types: &[String],
) -> Result<Vec<(RegistrationBean, RegistrationObserver)>> {
    let filters = types
        .iter()
        .map(|ty| linker.classes.load(ty))
        .collect::<Result<Vec<_>>>()?;
    let mut result = Vec::new();
    for obs in observers(linker)?.iter() {
        let event = obs.request.ty;
        if !filters
            .iter()
            .any(|&ty| linker.classes.is_assignable(event, ty))
        {
            continue;
        }
        let Target::Method(method) = &obs.target else {
            continue;
        };
        let target = &method.target;
        let file = linker
            .classes
            .file(method.declaration)
            .context("missing observer class")?;
        let arity = signatures::method(&target.descriptor)
            .context("invalid CDI observer method descriptor")?
            .formals
            .len();
        let metadata = file
            .method_parameters(&target.name, &target.descriptor, arity)
            .map_err(|error| {
                anyhow::anyhow!(
                    "{}.{}: {}",
                    target.class,
                    target.name,
                    String::from_utf16_lossy(&error)
                )
            })?;
        let parameters = (0..arity)
            .map(|index| {
                metadata
                    .as_ref()
                    .and_then(|entries| entries.get(index))
                    .and_then(|entry| entry.name.as_deref())
                    .map(String::from_utf16_lossy)
                    .unwrap_or_else(|| format!("arg{index}"))
            })
            .collect();
        let transaction = match method.observation.elements.get("during") {
            Some(AnnotationValue::Enum { name, .. }) => name.clone(),
            _ => "IN_PROGRESS".to_owned(),
        };
        let bean = registration::bean(linker, method.owner, method.rank, None)?;
        result.push((
            bean,
            RegistrationObserver {
                method: (
                    target.name.clone(),
                    target.descriptor.clone(),
                    method.access,
                ),
                parameters,
                position: method.position,
                event: linker.classes.name(event).replace('/', "."),
                access: linker.classes.access(event),
                parameterized: !obs.request.arguments.is_empty(),
                asynchronous: obs.asynchronous,
                conditional: method.conditional,
                priority: obs.priority,
                transaction,
            },
        ));
    }
    Ok(result)
}

pub(super) fn inject<R: Read + Seek>(
    arguments: &[Argument],
    qualifiers: &Qualifiers,
    annotations: &[RuntimeAnnotation],
    site: i32,
    l: &mut Linker<R>,
) -> Result<Code> {
    let mut c = vec![W::Drop];
    emitter(arguments, Some((qualifiers, annotations, site)), l, &mut c)?;
    Ok(c)
}

// A TypeLiteral selection supplies the parent, literal class and additional
// qualifiers in locals 0..2. Recompute only the type checks. Static qualifiers
// belong to the original injection point and selected ones stay on the chain.
pub(super) fn emitter<R: Read + Seek>(
    arguments: &[Argument],
    injection: Option<(&Qualifiers, &[RuntimeAnnotation], i32)>,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let payload = arguments.first();
    let (ty, arguments) = generics::payload(arguments, l)?;
    let layout = l.builtin_instance(EMITTER);
    let flags = l.classes.load("[I")?;
    if injection.is_none() {
        field(layout, 3, 0, c);
        c.extend([
            W::Call(l.class_mirror(ty).1),
            W::Call(virtual_call(
                Builtin::Class,
                "isAssignableFrom",
                "(Ljava/lang/Class;)Z",
                l,
            )?),
            W::I32Eqz,
            W::If(E),
        ]);
        c.extend(exceptions::throw_new(
            l.exception(Builtin::IllegalArgumentException),
        ));
        c.push(W::End);
    }
    let plan = observers(l)?;
    let mut entries = 0;
    let metadata = plan.iter().any(Observer::needs_metadata);
    let mut matches = Vec::with_capacity(plan.len());
    for obs in plan.iter() {
        let required = &obs.request;
        let accepts = if required.arguments.is_empty() {
            true
        } else {
            let projected = generics::arguments(ty, arguments, required.ty, l)?;
            generics::matches_arguments(&projected, &required.arguments, l)?
        };
        matches.push(accepts);
        c.push(W::I32Const(accepts as i32));
        entries += 1;
        if let Some((qualifiers, _, _)) = injection {
            c.extend(
                required
                    .qualifiers
                    .event_matches(qualifiers)
                    .map(|b| W::I32Const(b as i32)),
            );
            entries += obs.qualifiers.len() as u32;
        } else {
            for _ in &obs.qualifiers {
                field(layout, 0, 0, c);
                c.extend([cast(flags), W::I32Const(entries as i32), W::ArrayGet(flags)]);
                entries += 1;
            }
        }
    }
    c.push(W::ArrayNewFixed {
        array_type_index: flags,
        array_size: entries,
    });
    let raw = W::Call(l.class_mirror(ty).1);
    if let Some((qualifiers, annotations, site)) = injection {
        c.extend([NIL, NIL, raw]);
        if metadata {
            metadata::inject(qualifiers, annotations, l, c)?;
        } else {
            c.push(NIL);
        }
        c.push(W::I32Const(site));
    } else {
        c.extend([W::LocalGet(0), W::LocalGet(2), raw]);
        field(layout, 4, 0, c);
        field(layout, 5, 0, c);
    }
    if !arguments.is_empty()
        && metadata
        && let Some(Argument::Exact(signature)) = payload
    {
        let mut queries = std::mem::take(&mut l.generic_queries);
        let value = queries.bean_type(signature, ty, l);
        l.generic_queries = queries;
        c.extend(value?);
    } else {
        c.push(NIL);
    }
    let id = if (metadata && !arguments.is_empty())
        || plan.iter().any(|o| !o.request.arguments.is_empty())
    {
        l.event_types.register(ty, arguments, matches)
    } else {
        -1
    };
    c.extend([W::I32Const(id), W::StructNew(layout)]);
    Ok(())
}

const SOURCE: u32 = 2;
const PAYLOAD_LOCAL: u32 = 3;
const LIFETIME: u32 = 4;
const FAILURE: u32 = 5;
const PARENT: u32 = 6;
const EXTRAS: u32 = 7;
const INDEX: u32 = 8;
const FIRST: u32 = 9;
const ACTUAL: u32 = 10;
const EXPECTED: u32 = 11;
pub(super) const METADATA: u32 = 12;

// A select() creates a child emitter. Search additional qualifiers on the
// selection chain only when the injection point didn't already match.
fn selected<R: Read + Seek>(
    expected: &RuntimeAnnotation,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let name = expected
        .descriptor
        .strip_prefix('L')
        .and_then(|d| d.strip_suffix(';'))
        .context("invalid observer qualifier")?;
    let ty = l.classes.load(name)?;
    let array = l.classes.load("[Ljava/lang/annotation/Annotation;")?;
    let emitter = l.builtin_instance(EMITTER);
    c.extend([
        W::LocalGet(SOURCE),
        W::LocalSet(PARENT),
        W::Block(BlockType::Result(ValType::I32)),
        W::Loop(E),
    ]);
    field(emitter, 2, PARENT, c);
    c.extend([
        W::LocalTee(EXTRAS),
        W::RefIsNull,
        W::If(E),
        W::I32Const(0),
        W::Br(2),
        W::End,
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(INDEX),
        W::LocalGet(EXTRAS),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(EXTRAS),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(ACTUAL),
    ]);
    binding_match(ty, expected, ACTUAL, EXPECTED, l, c)?;
    c.extend([
        W::If(E),
        W::I32Const(1),
        W::Br(4),
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    field(emitter, 1, PARENT, c);
    c.extend([
        W::LocalSet(PARENT),
        W::Br(0),
        W::End,
        W::Unreachable,
        W::End,
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn dispatch<R: Read + Seek>(
    asynchronous: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let mut locals = vec![PAYLOAD; (INDEX - if asynchronous { 1 } else { 2 }) as usize];
    locals.extend([ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD]);
    let emitter = l.builtin_instance(EMITTER);
    if asynchronous {
        field(class, 0, 0, c);
        c.push(W::LocalSet(SOURCE));
        field(class, 1, 0, c);
        c.push(W::LocalSet(PAYLOAD_LOCAL));
    } else {
        nonnull(1, l, c);
        c.extend([
            W::LocalGet(0),
            W::LocalSet(SOURCE),
            W::LocalGet(1),
            W::LocalSet(PAYLOAD_LOCAL),
        ]);
    }
    field(emitter, 3, SOURCE, c);
    c.extend([
        W::LocalGet(PAYLOAD_LOCAL),
        W::Call(virtual_call(
            Builtin::Class,
            "isInstance",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::I32Eqz,
        W::If(E),
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.push(W::End);
    // Resolve a subclass once per fire, before testing observer flags.
    field(emitter, 7, SOURCE, c);
    c.extend([
        W::I32Const(-1),
        W::I32Ne,
        W::If(E),
        W::LocalGet(SOURCE),
        W::LocalGet(PAYLOAD_LOCAL),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
    ]);
    field(emitter, 7, SOURCE, c);
    c.extend([W::Call(l.event_type_lookup()), W::LocalSet(SOURCE), W::End]);
    let flags = l.classes.load("[I")?;
    let mut offset = 0;
    let flag = |index, c: &mut Code| {
        field(emitter, 0, SOURCE, c);
        c.extend([cast(flags), W::I32Const(index), W::ArrayGet(flags)]);
    };
    for obs in observers(l)?.iter() {
        let start = offset;
        offset += 1 + obs.qualifiers.len() as i32;
        if obs.asynchronous != asynchronous {
            continue;
        }
        c.push(W::Block(E));
        flag(start, c);
        c.extend([W::I32Eqz, W::BrIf(0), W::LocalGet(PAYLOAD_LOCAL)]);
        l.type_test(obs.request.ty, c);
        c.extend([W::I32Eqz, W::BrIf(0)]);
        for (i, expected) in obs.qualifiers.iter().enumerate() {
            flag(start + 1 + i as i32, c);
            c.extend([W::I32Eqz, W::If(E)]);
            selected(expected, l, c)?;
            c.extend([W::I32Eqz, W::BrIf(1), W::End]);
        }
        invoke(obs, false, l, c)?;
        c.push(W::End);
    }
    if asynchronous {
        c.extend([
            W::LocalGet(FIRST),
            W::RefIsNull,
            W::I32Eqz,
            W::If(E),
            W::LocalGet(FIRST),
            W::Throw(TAG),
            W::End,
            W::LocalGet(PAYLOAD_LOCAL),
        ]);
    }
    Ok(locals)
}

fn invoke<R: Read + Seek>(
    obs: &Observer,
    direct: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let mut body = vec![];
    // A nested fire has its own dispatch frame. All matching callbacks in
    // this frame share one immutable metadata object.
    if !direct && obs.needs_metadata() {
        body.extend([W::LocalGet(METADATA), W::RefIsNull, W::If(E)]);
        metadata::emit(l, &mut body)?;
        body.extend([W::LocalSet(METADATA), W::End]);
    }
    match &obs.target {
        Target::Synthetic(observer) => {
            // Qualifier matching has finished. Reuse its two temporary slots.
            synthetic::initialize(observer.callback, ACTUAL, l, &mut body)?;
            synthetic::parameters(&observer.params, EXPECTED, l, &mut body)?;
            body.extend([W::LocalGet(ACTUAL), W::LocalGet(PAYLOAD_LOCAL)]);
            body.push(W::LocalGet(METADATA));
            body.extend([
                W::StructNew(l.builtin_instance(Builtin::Cdi(cdi::Class::SyntheticEventContext))),
                W::LocalGet(EXPECTED),
                W::StructNew(l.builtin_instance(Builtin::Cdi(cdi::Class::Parameters))),
                W::Call(virtual_call(Builtin::CdiSpi(cdi::spi::Class::BceSyntheticObserver), "observe",
                "(Ljakarta/enterprise/inject/spi/EventContext;Ljakarta/enterprise/inject/build/compatible/spi/Parameters;)V", l)?),
            ]);
        }
        Target::Method(obs) => {
            let owner = obs.owner;
            let target = &obs.target;
            let call = if obs.access & STATIC != 0 {
                body.push(W::Call(l.initialize(obs.declaration)));
                l.call(obs.declaration, target, false)?
            } else {
                let bean = Bean {
                    class: owner,
                    arguments: Default::default(),
                    producer: None,
                    synthetic: None,
                    origin: None,
                    delegate: None,
                };
                let factory = build(bean.clone(), l)?;
                if obs.conditional {
                    let exists = l
                        .bean_discovery
                        .observer_presence
                        .get(&owner)
                        .context("conditional observer on dependent bean")?;
                    c.extend_from_slice(exists);
                    c.extend([W::I32Eqz, W::BrIf(0)]);
                }
                body.extend([
                    W::LocalGet(LIFETIME),
                    NIL,
                    W::Call(l.contextual_instance(&bean).unwrap_or(factory)),
                ]);
                if obs.access & PRIVATE != 0 {
                    l.special_call(obs.declaration, target, false)?.0
                } else {
                    l.virtual_call(obs.declaration, target, false)?.0
                }
            };
            let (args, _, returns) = injection_arguments(
                owner,
                target,
                obs.signature.as_deref(),
                ArgumentScope::Injection(&generics::Bindings::for_owner(owner, &[], obs.declaration, l)?),
                None,
                &obs.metadata_positions,
                l,
            )?;
            body.extend(bind_owner(&args, LIFETIME));
            body.push(W::Call(call));
            if returns {
                body.push(W::Drop)
            }
        }
    }
    c.extend([l.new_object(OBJECT), W::LocalSet(LIFETIME)]);
    let release = [W::LocalGet(LIFETIME), W::Call(l.dependents()?.release)];
    let mut caught = vec![W::LocalSet(FAILURE)];
    preserve_failure(release.clone(), &mut caught);
    if obs.asynchronous && !direct {
        caught.extend([
            W::LocalGet(FIRST),
            W::RefIsNull,
            W::If(E),
            W::LocalGet(FAILURE),
            W::LocalSet(FIRST),
            W::End,
            W::Br(1),
        ]);
    } else {
        for error in [Builtin::RuntimeException, Builtin::Error] {
            let ty = l.classes.load_builtin(error);
            caught.push(W::LocalGet(FAILURE));
            l.type_test(ty, &mut caught);
            caught.extend([W::If(E), W::LocalGet(FAILURE), W::Throw(TAG), W::End]);
        }
        caught.extend(exceptions::new_throwable(
            l.exception(Builtin::CdiEvent(EventClass::ObserverException)),
            W::LocalGet(FAILURE),
            NIL,
            true,
        ));
        caught.push(W::Throw(TAG));
    }
    run_and_catch(body, caught, c);
    c.extend(release);
    Ok(())
}

/// Runtime matching shared by Event.select and Instance.select. Both local
/// indices must refer to payload slots. The result is an i32 boolean.
pub(in crate::wasm::bytecode) fn binding_match<R: Read + Seek>(
    ty: u32,
    expected: &RuntimeAnnotation,
    actual: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.push(W::LocalGet(actual));
    l.type_test(ty, c);
    let members = qualifiers::binding_members(expected, l)?;
    if members.is_empty() {
        return Ok(());
    }
    c.push(W::If(BlockType::Result(ValType::I32)));
    let mut instances = std::mem::take(&mut l.annotation_instances);
    let emitted = instances.emit_instance(ty, expected, l, c);
    l.annotation_instances = instances;
    emitted?;
    c.extend([W::LocalSet(temp), W::I32Const(1)]);
    let name = l.classes.name(ty).to_owned();
    for member in members {
        binding_equal(ty, &name, &member, [temp, actual], l, c)?;
        c.push(W::I32And);
    }
    c.extend([W::Else, W::I32Const(0), W::End]);
    Ok(())
}

// Compare the binding members individually. Annotation.equals() would also
// compare members marked @Nonbinding, which CDI deliberately ignores.
fn binding_equal<R: Read + Seek>(
    ty: u32,
    name: &str,
    member: &str,
    [expected, actual]: [u32; 2],
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    use crate::wasm::bytecode::{instant::static_call, streams};
    let desc = if name == "jakarta/inject/Named" {
        "()Ljava/lang/String;".to_owned()
    } else {
        l.classes
            .file(ty)
            .and_then(|file| {
                file.methods
                    .iter()
                    .find(|m| m.name == member)
                    .map(|m| m.descriptor.clone())
            })
            .context("missing qualifier member")?
    };
    let get = l
        .virtual_call(
            ty,
            &MethodRef {
                class: name.to_owned(),
                name: member.to_owned(),
                descriptor: desc.clone(),
            },
            true,
        )?
        .0;
    c.extend([
        W::LocalGet(expected),
        W::Call(get),
        W::LocalGet(actual),
        W::Call(get),
    ]);
    let ret = desc
        .strip_prefix("()")
        .context("invalid qualifier member")?;
    match ret.as_bytes()[0] {
        b'[' => {
            let array = if ret.starts_with("[L") {
                "[Ljava/lang/Object;"
            } else {
                ret
            };
            c.push(W::Call(static_call(
                ty,
                Builtin::Streams(streams::Class::Arrays),
                "equals",
                &format!("({array}{array})Z"),
                l,
            )?));
        }
        b'L' => c.push(W::Call(static_call(
            ty,
            Builtin::Objects,
            "equals",
            "(Ljava/lang/Object;Ljava/lang/Object;)Z",
            l,
        )?)),
        b'J' => c.push(W::I64Eq),
        tag @ (b'F' | b'D') => {
            let primitive = Primitive::of(tag).unwrap();
            c.extend([
                W::Call(static_call(
                    ty,
                    Builtin::Wrapper(primitive),
                    "compare",
                    &format!("({ret}{ret})I"),
                    l,
                )?),
                W::I32Eqz,
            ])
        }
        _ => c.push(W::I32Eq),
    }
    Ok(())
}

/// WAR lifecycle events share the same unqualified emitter and contextual
/// instances as application calls. Skip the emitter when no observer accepts it.
pub(in crate::wasm::bytecode::servlet::deployment) struct Lifecycle {
    pub(in crate::wasm::bytecode::servlet::deployment) start: Code,
    pub(in crate::wasm::bytecode::servlet::deployment) stop: Code,
    pub(in crate::wasm::bytecode::servlet::deployment) shutdown: Code,
}
impl Lifecycle {
    pub(in crate::wasm::bytecode::servlet::deployment) fn link<R: Read + Seek>(
        l: &mut Linker<R>,
    ) -> Result<Self> {
        let mut start = Vec::new();
        for (class, global, constructor) in l.bean_discovery.extensions.clone() {
            start.extend([
                W::GlobalGet(global),
                W::RefIsNull,
                W::If(E),
                W::Call(l.initialize(class)),
                l.new_object(class),
                W::GlobalSet(global),
                W::GlobalGet(global),
                W::Call(constructor),
                W::End,
            ]);
        }
        let shutdown = portable::link(l, &mut start)?;
        if !start.is_empty() {
            // Wasmtime discards the pending guest exception during failed
            // startup cleanup. Report its Java cause chain before rethrowing.
            let mut failure = vec![W::LocalSet(CAUGHT_FAILURE)];
            preserve_failure(
                [
                    W::LocalGet(CAUGHT_FAILURE),
                    W::Call(virtual_call(
                        Builtin::Throwable,
                        "printStackTrace",
                        "()V",
                        l,
                    )?),
                ],
                &mut failure,
            );
            failure.extend([W::LocalGet(CAUGHT_FAILURE), W::Throw(TAG)]);
            run_and_catch(std::mem::take(&mut start), failure, &mut start);
        }
        let observers = observers(l)?;
        let mut emit = |event: EventClass| -> Result<Code> {
            if observers.is_empty() {
                return Ok(vec![]);
            }
            let ty = l.classes.load_builtin(Builtin::CdiEvent(event));
            let default = Qualifiers::read(&[], l)?;
            if !observers.iter().any(|o| {
                !o.asynchronous
                    && l.classes.is_assignable(ty, o.request.ty)
                    && o.request.qualifiers.event_matches(&default).all(|s| s)
            }) {
                return Ok(vec![]);
            }
            let arg = Argument::Exact(Type::Class {
                name: event.name().into(),
                arguments: vec![],
                owner: None,
            });
            let mut code = vec![NIL];
            code.extend(inject(&[arg], &default, &[], -1, l)?);
            let payload = l.builtin_instance(Builtin::CdiEvent(event));
            code.extend([
                W::StructNewDefault(payload),
                W::Call(virtual_call(
                    Builtin::CdiEvent(EventClass::Event),
                    "fire",
                    "(Ljava/lang/Object;)V",
                    l,
                )?),
            ]);
            Ok(code)
        };
        start.extend(emit(EventClass::Startup)?);
        Ok(Self {
            start,
            stop: emit(EventClass::Shutdown)?,
            shutdown,
        })
    }
}
