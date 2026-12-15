//! ProcessProducer changes are scoped to one extension observer. A configurator
//! snapshots the previous producer's injection points and delegates callbacks
//! that the observer leaves unchanged.
pub(in crate::wasm::bytecode) mod point;
use super::*;
use spi::{Class as S, call};
type Code = Vec<W<'static>>;
const NIL: W<'static> = W::RefNull(super::super::link::NULL_REF);
// ProcessProducer event fields
// Both lifecycle event types and every Bean view of this declaration
// share the same mutable reference to the active producer or target.
const BINDING: u32 = 3;
pub(in crate::wasm::bytecode) const BEAN_BINDING: u32 = 15;
pub(in crate::wasm::bytecode) fn read(binding: u32) -> [W<'static>; 2] {
    [
        cast(binding),
        W::StructGet {
            struct_type_index: binding,
            field_index: 0,
        },
    ]
}
pub(super) fn current<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) {
    field(id, BINDING, 0, c);
    c.extend(read(l.builtin_instance(B(FactoryBinding))));
}
pub(super) fn replace<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) {
    check_argument(l, c);
    let binding = l.builtin_instance(B(FactoryBinding));
    field(id, BINDING, 0, c);
    c.extend([cast(binding), W::LocalGet(1), put(binding, 0)]);
}

const CONFIG: u32 = 4;
const REPLACED: u32 = 5;
// Both the mutable configurator and its completed producer have this layout.
const PREVIOUS: u32 = 0;
const POINTS: u32 = 1;
const PRODUCE: u32 = 2;
const DISPOSE: u32 = 3;

fn put(id: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: id,
        field_index: index,
    }
}

fn check_argument<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) {
    c.extend([W::LocalGet(1), W::RefIsNull, W::If(E)]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(W::End);
}

pub(super) fn event<R: Read + Seek>(
    name: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    if name == "setProducer" {
        field(id, CONFIG, 0, c);
        c.extend([W::RefIsNull, W::I32Eqz, W::If(E)]);
        throw(Builtin::IllegalStateException, l, c);
        c.push(W::End);
        replace(id, l, c);
        c.extend([W::LocalGet(0), cast(id), W::I32Const(1), put(id, REPLACED)]);
    } else {
        field(id, REPLACED, 0, c);
        c.push(W::If(E));
        throw(Builtin::IllegalStateException, l, c);
        c.push(W::End);
        field(id, CONFIG, 0, c);
        c.extend([W::RefIsNull, W::If(E), W::LocalGet(0), cast(id)]);
        current(id, l, c);
        current(id, l, c);
        c.extend([
            call(S::Producer, "getInjectionPoints", l)?,
            NIL,
            NIL,
            W::StructNew(l.builtin_instance(B(ProducerConfig))),
            put(id, CONFIG),
            W::End,
        ]);
        field(id, CONFIG, 0, c);
    }
    Ok(())
}

// Publish a separate snapshot so a retained configurator cannot alter a
// producer after the observer has returned.
pub(in crate::wasm::bytecode) fn complete<R: Read + Seek>(
    id: u32,
    event: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) {
    let config = l.builtin_instance(B(ProducerConfig));
    let get = |ty, index| W::StructGet {
        struct_type_index: ty,
        field_index: index,
    };
    let receiver = || [W::GlobalGet(event), cast(id)];
    c.extend(receiver());
    c.extend([get(id, CONFIG), W::RefIsNull, W::I32Eqz, W::If(E)]);
    c.extend(receiver());
    let binding = l.builtin_instance(B(FactoryBinding));
    c.extend([get(id, BINDING), cast(binding)]);
    for index in [PREVIOUS, POINTS, PRODUCE, DISPOSE] {
        c.extend(receiver());
        c.extend([get(id, CONFIG), cast(config), get(config, index)]);
    }
    c.extend([
        W::StructNew(l.builtin_instance(B(ConfiguredProducer))),
        put(binding, 0),
    ]);
    c.extend(receiver());
    c.extend([NIL, put(id, CONFIG), W::End]);
    c.extend(receiver());
    c.extend([W::I32Const(0), put(id, REPLACED)]);
}

pub(super) fn emit<R: Read + Seek>(
    name: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    match name {
        "produceWith" | "disposeWith" => {
            check_argument(l, c);
            let slot = if name == "produceWith" {
                PRODUCE
            } else {
                DISPOSE
            };
            c.extend([
                W::LocalGet(0),
                cast(id),
                W::LocalGet(1),
                put(id, slot),
                W::LocalGet(0),
            ]);
        }
        "getInjectionPoints" => field(id, POINTS, 0, c),
        "produce" | "dispose" => {
            let (slot, interface, method, descriptor, result) = if name == "produce" {
                (
                    PRODUCE,
                    "java/util/function/Function",
                    "apply",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                    BlockType::Result(PAYLOAD),
                )
            } else {
                (
                    DISPOSE,
                    "java/util/function/Consumer",
                    "accept",
                    "(Ljava/lang/Object;)V",
                    E,
                )
            };
            field(id, slot, 0, c);
            c.extend([W::RefIsNull, W::If(result)]);
            field(id, PREVIOUS, 0, c);
            c.extend([W::LocalGet(1), call(S::Producer, name, l)?, W::Else]);
            field(id, slot, 0, c);
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::by_name(interface).unwrap(),
                    method,
                    descriptor,
                    l,
                )?),
                W::End,
            ]);
        }
        _ => unreachable!(),
    }
    Ok(())
}
