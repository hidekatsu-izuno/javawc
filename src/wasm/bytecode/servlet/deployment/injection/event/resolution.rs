//! BeanContainer observer lookup and individual notification share the deployment
//! plan with Event.fire. Descriptor identity is stable within a Wasm instance.
use super::*;
use crate::wasm::bytecode::documents::nonnull_with;
use cdi::spi::{self, Class as S};

fn descriptor<R: Read + Seek>(
    index: usize,
    obs: &Observer,
    id: u32,
    layout: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<u32> {
    let global = l.global(Value::Ref(layout));
    c.extend([
        W::GlobalGet(global),
        W::RefIsNull,
        W::If(E),
        W::I32Const(index as i32),
    ]);
    let (conditional, phase) = match &obs.target {
        Target::Method(m) => {
            c.push(W::Call(l.class_mirror(m.owner).1));
            event_descriptor(
                &Bean {
                    class: m.owner,
                    producer: None,
                    arguments: Default::default(),
                    synthetic: None,
                    origin: None,
                    delegate: None,
                },
                l,
                c,
            )?;
            let phase = match m.observation.elements.get("during") {
                Some(AnnotationValue::Enum { name, .. }) => name.as_str(),
                _ => "IN_PROGRESS",
            };
            (m.conditional, phase)
        }
        Target::Synthetic(s) => {
            c.extend([W::Call(l.class_mirror(s.callback).1), NIL]);
            (false, "IN_PROGRESS")
        }
    };
    let ty = obs.request.ty;
    if obs.request.arguments.is_empty() {
        c.push(W::Call(l.class_mirror(ty).1));
    } else {
        let signature = Type::Class {
            name: l.classes.name(ty).to_owned(),
            owner: None,
            arguments: obs.request.arguments.clone(),
        };
        let mut queries = std::mem::take(&mut l.generic_queries);
        let result = queries.bean_type(&signature, ty, l);
        l.generic_queries = queries;
        c.extend(result?);
    }
    let mut annotations = obs.qualifiers.clone();
    if obs.explicit_any {
        annotations.push(synthetic::marker("jakarta.enterprise.inject.Any"));
    }
    if annotations.is_empty() {
        c.push(W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/Object;")?,
            array_size: 0,
        });
    } else {
        emit_annotations(&annotations, l, c)?;
    }
    cdi::points::set(id, l, c)?;
    for (kind, name) in [
        (
            EventClass::Reception,
            if conditional { "IF_EXISTS" } else { "ALWAYS" },
        ),
        (EventClass::TransactionPhase, phase),
    ] {
        let builtin = Builtin::CdiEvent(kind);
        let class = l.classes.load_builtin(builtin);
        c.extend([
            W::Call(l.initialize(class)),
            W::GlobalGet(l.object_constant(builtin, name).index),
        ]);
    }
    c.extend([
        W::I32Const(obs.priority),
        W::I32Const(obs.asynchronous as i32),
        W::StructNew(layout),
        W::GlobalSet(global),
        W::End,
    ]);
    Ok(global)
}

pub(in crate::wasm::bytecode) fn resolve<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    const TYPE: u32 = 3;
    const QUALIFIERS: u32 = 4;
    const RESULTS: u32 = 5;
    const COUNT: u32 = 6;
    const CURRENT: u32 = 7;
    let plan = observers(l)?;
    let layout = l.builtin_instance(Builtin::Cdi(cdi::Class::ResolvedObserver));
    let array = l.classes.load("[Ljava/lang/Object;")?;
    nonnull_with(1, Builtin::IllegalArgumentException, l, c);
    nonnull(2, l, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::LocalSet(TYPE),
        W::LocalGet(2),
    ]);
    cdi::points::set(id, l, c)?;
    c.extend([
        W::LocalSet(QUALIFIERS),
        W::I32Const(plan.len() as i32),
        W::ArrayNewDefault(array),
        W::LocalSet(RESULTS),
    ]);
    if plan.is_empty() {
        // Matching also validates the supplied annotations. An empty deployment
        // must reject non-qualifiers just like one with matching observers.
        c.extend([
            W::LocalGet(0),
            W::LocalGet(TYPE),
            W::LocalGet(QUALIFIERS),
            W::LocalGet(TYPE),
            W::LocalGet(QUALIFIERS),
            spi::call(S::BeanContainer, "isMatchingEvent", l)?,
            W::Drop,
        ]);
    }
    for (index, obs) in plan.iter().enumerate() {
        let global = descriptor(index, obs, id, layout, l, c)?;
        c.extend([
            W::GlobalGet(global),
            W::LocalSet(CURRENT),
            W::LocalGet(0),
            W::LocalGet(TYPE),
            W::LocalGet(QUALIFIERS),
        ]);
        field(layout, 3, CURRENT, c);
        field(layout, 4, CURRENT, c);
        c.extend([
            spi::call(S::BeanContainer, "isMatchingEvent", l)?,
            W::If(E),
            W::LocalGet(RESULTS),
            cast(array),
            W::LocalGet(COUNT),
            W::LocalGet(CURRENT),
            W::ArraySet(array),
            W::LocalGet(COUNT),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(COUNT),
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(COUNT),
        W::ArrayNewDefault(array),
        W::LocalTee(CURRENT),
        cast(array),
        W::I32Const(0),
        W::LocalGet(RESULTS),
        cast(array),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(CURRENT),
    ]);
    cdi::points::set(id, l, c)?;
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

pub(in crate::wasm::bytecode) fn method<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let slot = match name {
        "getBeanClass" => 1,
        "getDeclaringBean" => 2,
        "getObservedType" => 3,
        "getObservedQualifiers" => 4,
        "getReception" => 5,
        "getTransactionPhase" => 6,
        "getPriority" => 7,
        "isAsync" => 8,
        "notify" => {
            // The default ObserverMethod.notify(EventContext) forwards only
            // getEvent(). A synthetic callback consumes the metadata too.
            let context = descriptor.starts_with("(Ljakarta/");
            if context {
                nonnull(1, l, c);
                c.extend([W::LocalGet(1), spi::call(S::EventContext, "getEvent", l)?]);
            } else {
                c.push(W::LocalGet(1));
            }
            c.push(W::LocalSet(PAYLOAD_LOCAL));
            for (index, obs) in observers(l)?.iter().enumerate() {
                field(id, 0, 0, c);
                c.extend([W::I32Const(index as i32), W::I32Eq, W::If(E)]);
                if context && matches!(obs.target, Target::Synthetic(_)) {
                    c.extend([
                        W::LocalGet(1),
                        spi::call(S::EventContext, "getMetadata", l)?,
                        W::LocalSet(METADATA),
                    ]);
                }
                invoke(obs, true, l, c)?;
                c.extend([W::Return, W::End]);
            }
            let mut locals = vec![PAYLOAD; (INDEX - 2) as usize];
            locals.extend([ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD]);
            return Ok(locals);
        }
        _ => unreachable!(),
    };
    field(id, slot, 0, c);
    Ok(vec![])
}
