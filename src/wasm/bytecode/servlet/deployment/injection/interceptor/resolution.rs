//! Programmatic CDI interceptor resolution shares discovery, metadata and
//! factories with linked interception chains. Only the caller's bindings vary.
use super::*;
use crate::wasm::bytecode::{
    cdi::{self, Class as C},
    documents::{cast, field, nonnull, throw, virtual_call},
};
use crate::wasm::bytecode::Code;
const E: BlockType = BlockType::Empty;
const BIT: u32 = 3;
const RESULTS: u32 = 4;
const COUNT: u32 = 5;
const INDEX: u32 = 6;
const ACTUAL: u32 = 7;
const EXPECTED: u32 = 8;

fn bit<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    nonnull(1, l, c);
    c.extend([
        W::I32Const(1),
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::Enum, "ordinal", "()I", l)?),
        W::I32Shl,
    ]);
    Ok(())
}

fn start(c: &mut Code) {
    c.extend([W::I32Const(0), W::LocalSet(INDEX), W::Block(E), W::Loop(E)]);
}
fn advance(c: &mut Code) {
    c.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

fn resolve<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    bit(l, c)?;
    c.push(W::LocalSet(BIT));
    nonnull(2, l, c);
    let annotations = l.classes.load("[Ljava/lang/annotation/Annotation;")?;
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let length = || [W::LocalGet(2), cast(annotations), W::ArrayLen];
    let item = || {
        [
            W::LocalGet(2),
            cast(annotations),
            W::LocalGet(INDEX),
            W::ArrayGet(annotations),
        ]
    };
    c.extend(length());
    c.extend([W::I32Eqz, W::If(E)]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(W::End);
    // Validate before filtering by kind, even with no enabled interceptors.
    // Repeated identical bindings are accepted by Weld.
    start(c);
    c.push(W::LocalGet(INDEX));
    c.extend(length());
    c.extend([W::I32GeU, W::BrIf(1)]);
    c.extend(item());
    let annotation = Builtin::Annotation(crate::wasm::bytecode::annotation::Class::Annotation);
    c.extend([
        W::Call(virtual_call(
            annotation,
            "annotationType",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(l.cdi_annotation_roles()),
        W::I32Const(kinds::mask("isInterceptorBinding").unwrap()),
        W::I32And,
        W::I32Eqz,
        W::If(E),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(W::End);
    advance(c);
    selection::discover(l)?;
    let entries = enabled(l, None)?;
    // Runtime annotations can imply additional bindings through their type.
    // Resolve the metadata graph once while linking and test only the types
    // whose transitive annotations satisfy a required binding.
    let mut composed = Vec::new();
    let types = l
        .bean_subtypes
        .as_ref()
        .and_then(|types| types.get("java/lang/annotation/Annotation"))
        .cloned()
        .unwrap_or_default();
    for name in types {
        let mut meta = l.classes.classpath_annotations(&name)?;
        meta.extend_from_slice(l.bean_discovery.meta(&name));
        if !meta.iter().any(|a| a.descriptor == BINDING) {
            continue;
        }
        let implied = bindings(&meta, l)?;
        if !implied.is_empty() {
            composed.push((name, implied));
        }
    }
    let layout = l.builtin_instance(Builtin::Cdi(C::InterceptorDescriptor));
    c.extend([
        W::I32Const(entries.len() as i32),
        W::ArrayNewDefault(array),
        W::LocalSet(RESULTS),
    ]);
    for entry in entries {
        if entry.bindings.is_empty() {
            continue;
        }
        c.extend([
            W::Block(E),
            W::LocalGet(BIT),
            W::I32Const(entry.mask as i32),
            W::I32And,
            W::I32Eqz,
            W::BrIf(0),
        ]);
        // Every required binding must have a matching annotation. Nonbinding
        // members are ignored for matching and retained in descriptor metadata.
        for binding in &entry.bindings {
            let ty = l
                .classes
                .load(&binding.descriptor[1..binding.descriptor.len() - 1])?;
            start(c);
            c.push(W::LocalGet(INDEX));
            c.extend(length());
            c.extend([W::I32GeU, W::BrIf(2)]);
            c.extend(item());
            c.push(W::LocalSet(ACTUAL));
            event::binding_match(ty, binding, ACTUAL, EXPECTED, l, c)?;
            for (name, implied) in &composed {
                if matches_bindings(std::slice::from_ref(binding), implied, l)? {
                    let source = l.classes.load(name)?;
                    c.push(W::LocalGet(ACTUAL));
                    l.type_test(source, c);
                    c.push(W::I32Or);
                }
            }
            c.push(W::BrIf(1));
            advance(c);
        }
        let global = l.global(Value::Ref(layout));
        c.extend([W::GlobalGet(global), W::RefIsNull, W::If(E)]);
        let bean = Bean {
            class: entry.class,
            arguments: Default::default(),
            producer: None,
            synthetic: None,
            origin: None,
            delegate: None,
        };
        bean_descriptor(
            &bean,
            None,
            selection::Rank::Ordinary,
            Some((&entry.bindings, entry.mask)),
            l,
            c,
        )?;
        c.extend([
            W::GlobalSet(global),
            W::End,
            W::LocalGet(RESULTS),
            cast(array),
            W::LocalGet(COUNT),
            W::GlobalGet(global),
            W::ArraySet(array),
            W::LocalGet(COUNT),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(COUNT),
            W::End,
        ]);
    }
    cdi::points::list_prefix(id, array, RESULTS, COUNT, ACTUAL, l, c)?;
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ])
}

pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
    name: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match name {
        "resolveInterceptors" => return resolve(id, l, c),
        "getInterceptorBindings" => field(id, 15, 0, c),
        "intercepts" => {
            field(id, 16, 0, c);
            c.extend([W::RefCastNonNull(HeapType::I31), W::I31GetU]);
            bit(l, c)?;
            c.extend([W::I32And, W::I32Eqz, W::I32Eqz]);
        }
        "intercept" => {
            nonnull(2, l, c);
            nonnull(3, l, c);
            let context = l.builtin_instance(Builtin::Cdi(C::SpiInvocation));
            c.extend([W::LocalGet(3), W::LocalGet(2)]);
            field(id, 2, 0, c);
            bit(l, c)?;
            c.extend([
                W::I32Const(0),
                W::StructNew(context),
                W::Call(virtual_call(
                    Builtin::Cdi(C::InvocationContext),
                    "proceed",
                    "()Ljava/lang/Object;",
                    l,
                )?),
            ]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

// A direct SPI call supplies the terminal InvocationContext. The wrapper is
// shared by the callbacks in this invocation, never by separate intercept calls.
pub(in crate::wasm::bytecode) fn invocation<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    if name == "proceed" {
        selection::discover(l)?;
        field(id, 4, 0, c);
        c.push(W::LocalSet(1));
        for entry in enabled(l, None)? {
            field(id, 2, 0, c);
            c.extend([W::Call(l.class_mirror(entry.class).1), W::RefEq, W::If(E)]);
            // A class can declare several kinds of interceptor methods. Count
            // only the callbacks for this invocation's interception type.
            let mut positions = std::collections::BTreeMap::new();
            for callback in entry.callbacks {
                let index = positions.entry(callback.bit).or_insert(0);
                let owner = l.classes.load(&callback.method.class)?;
                let call = l.special_call(owner, &callback.method, false)?.0;
                field(id, 3, 0, c);
                c.extend([
                    W::I32Const(callback.bit as i32),
                    W::I32Eq,
                    W::LocalGet(1),
                    W::I32Const(*index),
                    W::I32Eq,
                    W::I32And,
                    W::If(E),
                ]);
                *index += 1;
                let cursor = |advance: bool, c: &mut Code| {
                    c.extend([
                        W::LocalGet(0),
                        cast(id),
                        W::LocalGet(1),
                        W::I32Const(i32::from(advance)),
                        W::I32Add,
                        W::StructSet {
                            struct_type_index: id,
                            field_index: 4,
                        },
                    ]);
                };
                cursor(true, c);
                exceptions::open_catch(c);
                field(id, 1, 0, c);
                c.extend([W::LocalGet(0), W::Call(call)]);
                if callback.method.descriptor.ends_with(")V") {
                    c.push(W::RefNull(NULL_REF));
                }
                // The caller can retry proceed() after an exception or invoke
                // the remainder of the chain again after a successful call.
                cursor(false, c);
                c.push(W::Return);
                exceptions::close_catch(c);
                cursor(false, c);
                c.extend([W::Throw(TAG), W::End]);
            }
            c.push(W::End);
        }
    }
    field(id, 0, 0, c);
    if !descriptor.starts_with("()") {
        c.push(W::LocalGet(1));
    }
    c.push(W::Call(virtual_call(
        Builtin::Cdi(C::InvocationContext),
        name,
        descriptor,
        l,
    )?));
    Ok(if name == "proceed" {
        vec![ValType::I32]
    } else {
        vec![]
    })
}
