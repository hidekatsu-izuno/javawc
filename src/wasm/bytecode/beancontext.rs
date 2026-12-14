//! Headless JavaBeans contexts, child affiliation and service registration.
mod api;
mod child;
mod membership;
mod persistence;
mod services;
use super::{
    Body,
    collections::{self, Class as Coll},
    concat,
    documents::{cast, field, nonnull, throw},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
};
use crate::java::classfile::{
    ABSTRACT, FINAL, INTERFACE, MethodRef, PROTECTED, PUBLIC, STATIC, SYNCHRONIZED, TRANSIENT,
};
use Class::*;
use anyhow::Result;
pub(super) use api::{Class, method_exceptions};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const NIL: W<'static> = W::RefNull(NULL_REF);
const INT: ValType = ValType::I32;
const MAP: Builtin = Builtin::Collections(Coll::Map);
const LIST: Builtin = Builtin::Collections(Coll::ArrayList);
const COLLECTION: Builtin = Builtin::Collections(Coll::Collection);
const ITER: Builtin = Builtin::Collections(Coll::Iterator);
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const HAS: &str = "(Ljava/lang/Object;)Z";
const ITERATOR: &str = "()Ljava/util/Iterator;";
const PEER: u32 = 0;
const CONTEXT: u32 = 3;
const CHILDREN: u32 = 5;
const MEMBERS: u32 = 6;
const LOCALE: u32 = 7;
const GUI: u32 = 8;
const DESIGN: u32 = 9;
const PROVIDERS: u32 = 10;
const LISTENERS: u32 = 13;
const REQUESTS: u32 = 14;
fn contract(name: &str) -> Builtin {
    Builtin::by_name(name).expect("BeanContext dependency")
}
fn bean(kind: Class) -> Builtin {
    Builtin::BeanContext(kind)
}
impl Class {
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            Event => contract("java/util/EventObject"),
            MembershipEvent | ServiceAvailableEvent | ServiceRevokedEvent => bean(Event),
            BCSSChild => bean(BCSChild),
            ServicesSupport => bean(Support),
            Support => bean(ChildSupport),
            TooManyListenersException => Builtin::Exception,
            _ => Builtin::Object,
        }
    }
    pub(super) fn instance_fields(self) -> &'static [(u16, &'static str, &'static str)] {
        api::fields(self)
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            BCSIterator => &[PAYLOAD],
            ChildSupport => &[PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT],
            Support => &[PAYLOAD, PAYLOAD, PAYLOAD, INT, INT],
            ServicesSupport => &[PAYLOAD, INT, PAYLOAD, PAYLOAD, PAYLOAD],
            BCSSProxyServiceProvider | VetoableChangeSupport | BCSChild => &[PAYLOAD, PAYLOAD],
            ServiceRevokedEvent => &[PAYLOAD, INT],
            Event | MembershipEvent | ServiceAvailableEvent | BCSSServiceProvider => &[PAYLOAD],
            _ => &[],
        }
    }
}
#[derive(Clone, Copy)]
pub(super) struct Method(Class, &'static str, &'static str, u16);
impl Method {
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        api::entries(owner).iter().map(|&(n, d, _)| (n, d))
    }
    pub(super) fn find(owner: Class, name: &str, desc: &str) -> Option<Self> {
        let &(n, d, a) = api::entries(owner)
            .iter()
            .find(|&&(n, d, _)| n == name && desc == d)?;
        Some(Self(owner, n, d, a))
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        self.3
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let locals = match self.0 {
            ChildSupport | VetoableChangeSupport => child::emit(self, class, l, c)?,
            Support | ServicesSupport
                if matches!(
                    self.1,
                    "bcsPreSerializationHook"
                        | "bcsPreDeserializationHook"
                        | "writeChildren"
                        | "readChildren"
                        | "serialize"
                        | "deserialize"
                ) =>
            {
                persistence::emit(self, class, l, c)?
            }
            Support => membership::emit(self, class, l, c)?,
            BCSSProxyServiceProvider | ServicesSupport => services::emit(self, class, l, c)?,
            Event | MembershipEvent | ServiceAvailableEvent | ServiceRevokedEvent => {
                event(self, class, l, c)?;
                vec![]
            }
            BCSIterator => {
                match self.1 {
                    "<init>" => set(class, 0, W::LocalGet(1), c),
                    // Removing a child must go through the context's membership hooks.
                    "remove" => {}
                    _ => {
                        field(class, 0, 0, c);
                        c.push(call(ITER, self.1, self.2, l)?);
                    }
                }
                vec![]
            }
            BCSSServiceProvider => {
                field(class, 0, 0, c);
                vec![]
            }
            TooManyListenersException => {
                if self.2 != "()V" {
                    set(class, 2, W::LocalGet(1), c)
                }
                vec![]
            }
            _ => {
                c.push(W::Unreachable);
                vec![]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn event<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let Method(k, n, d, _) = m;
    match n {
        "<init>" => {
            c.extend([W::LocalGet(1), W::RefIsNull]);
            reject(Builtin::IllegalArgumentException, l, c);
            set(class, 0, W::LocalGet(1), c);
            if k != Event {
                if k == MembershipEvent {
                    c.extend([W::LocalGet(2), W::RefIsNull]);
                    reject(Builtin::IllegalArgumentException, l, c);
                }
                c.extend([W::LocalGet(0), cast(class), W::LocalGet(2)]);
                if d.contains('[') {
                    c.push(W::Call(static_call(
                        class,
                        contract("java/util/Arrays"),
                        "asList",
                        "([Ljava/lang/Object;)Ljava/util/List;",
                        l,
                    )?))
                }
                c.push(store(class, 2));
            }
            if k == ServiceRevokedEvent {
                set(class, 3, W::LocalGet(3), c)
            }
        }
        "getSourceAsBeanContextServices" | "getBeanContext" => field(class, 0, 0, c),
        "getPropagatedFrom" => field(class, 1, 0, c),
        "setPropagatedFrom" => set(class, 1, W::LocalGet(1), c),
        "isPropagated" => {
            field(class, 1, 0, c);
            c.extend([W::RefIsNull, W::I32Eqz])
        }
        "getServiceClass" => field(class, 2, 0, c),
        "isServiceClass" => {
            field(class, 2, 0, c);
            c.extend([W::LocalGet(1), W::RefEq])
        }
        "isCurrentServiceInvalidNow" => field(class, 3, 0, c),
        "getCurrentServiceSelectors" => {
            field(class, 0, 0, c);
            field(class, 2, 0, c);
            c.push(call(
                bean(Services),
                n,
                "(Ljava/lang/Class;)Ljava/util/Iterator;",
                l,
            )?)
        }
        _ => {
            field(class, 2, 0, c);
            if n == "contains" {
                c.push(W::LocalGet(1))
            }
            c.push(call(COLLECTION, n, d, l)?)
        }
    }
    Ok(())
}
fn call<R: Read + Seek>(owner: Builtin, n: &str, d: &str, l: &mut Linker<R>) -> Result<W<'static>> {
    let target = MethodRef {
        class: owner.name().into(),
        name: n.into(),
        descriptor: d.into(),
    };
    let caller = l.classes.load_builtin(owner);
    Ok(W::Call(
        l.virtual_call(caller, &target, owner.is_interface())?.0,
    ))
}
fn ty<R: Read + Seek>(k: Class, l: &mut Linker<R>) -> u32 {
    l.builtin_instance(bean(k))
}
fn reject<R: Read + Seek>(error: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    throw(error, l, c);
    c.push(W::End)
}
fn init_slot<R: Read + Seek>(
    class: u32,
    slot: u32,
    kind: Builtin,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (t, init) = collections::constructor(class, kind, "()V", l)?;
    c.extend([W::StructNewDefault(t), W::LocalTee(tmp), W::Call(init)]);
    set(class, slot, W::LocalGet(tmp), c);
    Ok(())
}
fn literal<R: Read + Seek>(s: &str, l: &mut Linker<R>) -> W<'static> {
    W::Call(concat::word(s, l))
}
fn store(class: u32, slot: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: slot,
    }
}
fn set(class: u32, slot: u32, val: W<'static>, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(0), cast(class), val, store(class, slot)])
}
fn for_listener<R: Read + Seek>(
    list: u32,
    it: u32,
    owner: Builtin,
    n: &str,
    d: &str,
    event: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(list),
        call(LIST, "iterator", ITERATOR, l)?,
        W::LocalSet(it),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(it),
        call(ITER, "hasNext", "()Z", l)?,
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(it),
        call(ITER, "next", "()Ljava/lang/Object;", l)?,
        W::LocalGet(event),
        call(owner, n, d, l)?,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}
fn listeners<R: Read + Seek>(
    class: u32,
    slot: u32,
    n: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, l, c);
    if n.starts_with("add") {
        field(class, slot, 0, c);
        c.extend([
            W::LocalGet(1),
            call(LIST, "contains", HAS, l)?,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ])
    }
    field(class, slot, 0, c);
    c.extend([
        W::LocalGet(1),
        call(
            LIST,
            if n.starts_with("add") {
                "add"
            } else {
                "remove"
            },
            HAS,
            l,
        )?,
        W::Drop,
    ]);
    Ok(())
}
