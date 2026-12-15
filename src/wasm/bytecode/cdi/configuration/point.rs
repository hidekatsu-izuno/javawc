//! Each ProcessInjectionPoint observer edits a private copy. Publish a Point
//! only when that observer returns so a following observer sees the change.
use super::*;
use crate::wasm::bytecode::{cdiliteral, instant::static_call};
use manager::{allocate, invoke};

const CURRENT: u32 = 2;
const BUILDER: u32 = 3;
const WAS_SET: u32 = 4;
const QUALIFIERS: u32 = 4;
const SET: &str = "java/util/Set";

pub(in crate::wasm::bytecode::cdi) fn event<R: Read + Seek>(
    name: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    if name == "setInjectionPoint" {
        field(id, BUILDER, 0, c);
        c.extend([W::RefIsNull, W::I32Eqz, W::If(E)]);
        throw(Builtin::IllegalStateException, l, c);
        c.push(W::End);
        check_argument(l, c);
        c.extend([
            W::LocalGet(0),
            cast(id),
            W::LocalGet(1),
            put(id, CURRENT),
            W::LocalGet(0),
            cast(id),
            W::I32Const(1),
            put(id, WAS_SET),
        ]);
        return Ok(vec![]);
    }
    field(id, WAS_SET, 0, c);
    c.push(W::If(E));
    throw(Builtin::IllegalStateException, l, c);
    c.push(W::End);
    field(id, BUILDER, 0, c);
    c.extend([W::RefIsNull, W::If(E)]);
    allocate(id, "java/util/HashSet", 1, l, c)?;
    c.push(W::LocalGet(1));
    field(id, CURRENT, 0, c);
    c.extend([
        call(S::InjectionPoint, "getQualifiers", l)?,
        invoke(SET, "addAll", "(Ljava/util/Collection;)Z", l)?,
        W::Drop,
        W::LocalGet(0),
        cast(id),
    ]);
    // Read through the SPI since a previous observer can supply a custom point.
    for query in [
        "getBean",
        "getType",
        "getMember",
        "getAnnotated",
        "getQualifiers",
        "isDelegate",
        "isTransient",
    ] {
        if query == "getQualifiers" {
            c.push(W::LocalGet(1));
        } else {
            field(id, CURRENT, 0, c);
            c.push(call(S::InjectionPoint, query, l)?);
        }
    }
    c.extend([
        W::StructNew(l.builtin_instance(B(PointConfig))),
        put(id, BUILDER),
        W::End,
    ]);
    field(id, BUILDER, 0, c);
    Ok(vec![PAYLOAD])
}

pub(in crate::wasm::bytecode::cdi) fn emit<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    match name {
        "type" | "delegate" | "transientField" => {
            let slot = match name {
                "type" => {
                    check_argument(l, c);
                    1
                }
                "delegate" => 5,
                _ => 6,
            };
            c.extend([W::LocalGet(0), cast(id), W::LocalGet(1), put(id, slot)]);
        }
        "qualifiers" | "addQualifier" | "addQualifiers" => {
            field(id, QUALIFIERS, 0, c);
            if name == "qualifiers" {
                c.push(invoke(SET, "clear", "()V", l)?);
                check_argument(l, c);
            } else {
                check_argument(l, c);
                cdiliteral::emit_constant(cdiliteral::Class::DefaultLiteral, "INSTANCE", l, c)?;
                c.extend([invoke(SET, "remove", "(Ljava/lang/Object;)Z", l)?, W::Drop]);
            }
            field(id, QUALIFIERS, 0, c);
            c.push(W::LocalGet(1));
            let add = if name == "addQualifier" {
                invoke(SET, "add", "(Ljava/lang/Object;)Z", l)?
            } else if descriptor.starts_with("([") {
                W::Call(static_call(
                    id,
                    Builtin::by_name("java/util/Collections").unwrap(),
                    "addAll",
                    "(Ljava/util/Collection;[Ljava/lang/Object;)Z",
                    l,
                )?)
            } else {
                invoke(SET, "addAll", "(Ljava/util/Collection;)Z", l)?
            };
            c.extend([add, W::Drop]);
        }
        _ => unreachable!(),
    }
    c.push(W::LocalGet(0));
    Ok(())
}

pub(in crate::wasm::bytecode) fn complete<R: Read + Seek>(
    id: u32,
    event: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let config = l.builtin_instance(B(PointConfig));
    let get = |ty, index| W::StructGet {
        struct_type_index: ty,
        field_index: index,
    };
    let receiver = || [W::GlobalGet(event), cast(id)];
    c.extend(receiver());
    c.extend([get(id, BUILDER), W::RefIsNull, W::I32Eqz, W::If(E)]);
    c.extend(receiver());
    for index in 0..7 {
        c.extend(receiver());
        c.extend([get(id, BUILDER), cast(config), get(config, index)]);
        if index == QUALIFIERS {
            c.push(invoke(SET, "toArray", "()[Ljava/lang/Object;", l)?);
        }
    }
    // The original point retains the link to the declaration's dispatch slot.
    c.extend([
        NIL,
        W::StructNew(l.builtin_instance(B(Point))),
        put(id, CURRENT),
    ]);
    c.extend(receiver());
    c.extend([NIL, put(id, BUILDER), W::End]);
    c.extend(receiver());
    c.extend([W::I32Const(0), put(id, WAS_SET)]);
    Ok(())
}
