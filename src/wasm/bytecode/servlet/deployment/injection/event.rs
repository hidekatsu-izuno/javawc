//! Link local CDI observers to their declaring bean factories. Every emitter
//! stores one boolean per generic check and one per required qualifier. This
//! keeps the common fire() path independent of Java reflection.
use super::*;
use crate::wasm::bytecode::{
    cdievent::Class as EventClass,
    documents::{cast, field, nonnull, virtual_call},
};
pub(super) const SYNC: &str = "Ljakarta/enterprise/event/Observes;";
pub(super) const ASYNC: &str = "Ljakarta/enterprise/event/ObservesAsync;";
const EMITTER: Builtin = Builtin::CdiEvent(EventClass::Emitter);
const NIL: W<'static> = W::RefNull(NULL_REF);
const E: BlockType = BlockType::Empty;
type Code = Vec<W<'static>>;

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

pub(super) struct Observer {
    target: MethodRef,
    owner: u32,
    access: u16,
    signature: Option<String>,
    asynchronous: bool,
    conditional: bool,
    priority: i32,
    annotations: Vec<RuntimeAnnotation>,
    request: Request,
}

// A shared plan keeps the qualifier offsets stable across all injection
// sites and both synchronous and asynchronous dispatch.
fn observers<R: Read + Seek>(l: &mut Linker<R>) -> Result<std::rc::Rc<[Observer]>> {
    if let Some(plan) = &l.bean_discovery.observer_plan {
        return Ok(plan.clone());
    }
    selection::discover(l)?;
    let mut result = Vec::new();
    for target in l.bean_discovery.observers.clone() {
        let owner = l.classes.load(&target.class)?;
        if l.bean_discovery.excluded(l.classes.archive_unit(owner))
            || selection::rank(owner, OBJECT, l)?.is_none()
        {
            continue;
        }
        let Some(file) = l.classes.file(owner) else {
            continue;
        };
        if file.access & (ABSTRACT | INTERFACE) != 0
            || !Qualifiers::included(owner, &file.runtime_annotations(|_| true)?, l)?
        {
            continue;
        }
        let (access, signature) = producer::metadata(owner, &target, l)?;
        let attrs = file.runtime_member_annotations(&target.name, &target.descriptor, false)?;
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
        let annotations = file
            .runtime_parameter_annotations(&target.name, &target.descriptor)?
            .unwrap_or_default();
        let mut parameters = &target.descriptor[1..];
        let sig = signature.as_deref().and_then(signatures::method);
        let mut found = None;
        for (i, ann) in annotations.iter().enumerate() {
            let ty = InjectionType::read(&mut parameters, l)?;
            for a in ann.iter().filter(|a| observes(a)) {
                ensure!(
                    found.is_none(),
                    "multiple observed parameters in {}.{}",
                    target.class,
                    target.name
                );
                let arguments = match sig.as_ref().and_then(|s| s.formals.get(i)) {
                    Some(Type::Class { arguments, .. }) => arguments.clone(),
                    _ => vec![],
                };
                found = Some(Observer {
                    target: target.clone(),
                    owner,
                    access,
                    signature: signature.clone(),
                    asynchronous: a.descriptor == ASYNC,
                    conditional: matches!(a.elements.get("notifyObserver"),Some(AnnotationValue::Enum{name,..}) if name=="IF_EXISTS"),
                    priority: selection::priority(ann)?.unwrap_or(2500),
                    annotations: ann.clone(),
                    request: Request {
                        ty: ty.class,
                        qualifiers: Qualifiers::read(ann, l)?,
                        arguments,
                    },
                });
            }
        }
        result.push(found.context("missing observed parameter")?);
    }
    result.sort_by_key(|obs| obs.priority);
    let plan: std::rc::Rc<[Observer]> = result.into();
    l.bean_discovery.observer_plan = Some(plan.clone());
    Ok(plan)
}

pub(super) fn inject<R: Read + Seek>(
    arguments: &[Argument],
    qualifiers: &Qualifiers,
    l: &mut Linker<R>,
) -> Result<Code> {
    let (ty, arguments) = match arguments {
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
                _ => bail!("unresolved event array type"),
            }
            (l.classes.load(&descriptor)?, &[][..])
        }
        _ => bail!("Event injection requires a concrete payload type"),
    };
    let mut c = vec![W::Drop];
    for obs in observers(l)?.iter() {
        let required = &obs.request;
        let accepts = if required.arguments.is_empty() {
            true
        } else {
            let projected = generics::arguments(ty, arguments, required.ty, l)?;
            generics::matches_arguments(&projected, &required.arguments, l)?
        };
        c.push(W::I32Const(accepts as i32));
        c.extend(
            required
                .qualifiers
                .event_matches(qualifiers)
                .map(|b| W::I32Const(b as i32)),
        );
    }
    let entries = u32::try_from(c.len() - 1)?;
    c.extend([
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[I")?,
            array_size: entries,
        },
        NIL,
        NIL,
        W::Call(l.class_mirror(ty).1),
        W::StructNew(l.builtin_instance(EMITTER)),
    ]);
    Ok(c)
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

// A select() creates a child emitter. Search additional qualifiers on the
// selection chain only when the injection point didn't already match.
fn selected<R: Read + Seek>(
    name: &str,
    obs: &Observer,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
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
    let expected = obs
        .annotations
        .iter()
        .find(|a| {
            a.descriptor
                .strip_prefix('L')
                .and_then(|s| s.strip_suffix(';'))
                == Some(name)
        })
        .context("missing observer qualifier")?;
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
    locals.extend([ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD]);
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
    let flags = l.classes.load("[I")?;
    let mut offset = 0;
    let flag = |index, c: &mut Code| {
        field(emitter, 0, SOURCE, c);
        c.extend([cast(flags), W::I32Const(index), W::ArrayGet(flags)]);
    };
    for obs in observers(l)?.iter() {
        let start = offset;
        offset += 1 + obs.request.qualifiers.event_types().count() as i32;
        if obs.asynchronous != asynchronous {
            continue;
        }
        c.push(W::Block(E));
        flag(start, c);
        c.extend([W::I32Eqz, W::BrIf(0), W::LocalGet(PAYLOAD_LOCAL)]);
        l.type_test(obs.request.ty, c);
        c.extend([W::I32Eqz, W::BrIf(0)]);
        for (i, name) in obs.request.qualifiers.event_types().enumerate() {
            flag(start + 1 + i as i32, c);
            c.extend([W::I32Eqz, W::If(E)]);
            selected(name, obs, l, c)?;
            c.extend([W::I32Eqz, W::BrIf(1), W::End]);
        }
        invoke(obs, l, c)?;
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

fn invoke<R: Read + Seek>(obs: &Observer, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let mut body = vec![];
    let owner = obs.owner;
    let target = &obs.target;
    let call = if obs.access & STATIC != 0 {
        body.push(W::Call(l.initialize(owner)));
        l.call(owner, target, false)?
    } else {
        let bean = Bean {
            class: owner,
            arguments: Default::default(),
            producer: None,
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
            l.special_call(owner, target, false)?.0
        } else {
            l.virtual_call(owner, target, false)?.0
        }
    };
    let (args, _, returns) = injection_arguments(
        target,
        obs.signature.as_deref(),
        &generics::Bindings::default(),
        None,
        l,
    )?;
    body.extend(bind_owner(&args, LIFETIME));
    body.push(W::Call(call));
    if returns {
        body.push(W::Drop)
    }
    c.extend([l.new_object(OBJECT), W::LocalSet(LIFETIME)]);
    let release = [W::LocalGet(LIFETIME), W::Call(l.dependents()?.release)];
    let mut caught = vec![W::LocalSet(FAILURE)];
    preserve_failure(release.clone(), &mut caught);
    if obs.asynchronous {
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
}
impl Lifecycle {
    pub(in crate::wasm::bytecode::servlet::deployment) fn link<R: Read + Seek>(
        l: &mut Linker<R>,
    ) -> Result<Self> {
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
            code.extend(inject(&[arg], &default, l)?);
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
        Ok(Self {
            start: emit(EventClass::Startup)?,
            stop: emit(EventClass::Shutdown)?,
        })
    }
}
