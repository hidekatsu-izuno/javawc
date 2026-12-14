//! Headless accessibility metadata, context events and identity-based state sets.
mod api;
mod bundle;
mod sets;
use super::{
    Body, concat, crypto,
    documents::{cast, field, nonnull, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
};
use crate::java::classfile::MethodRef;
use Class::*;
use anyhow::{Context, Result};
pub(super) use api::{Class, object_constants};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const NIL: W<'static> = W::RefNull(NULL_REF);
const INT: ValType = ValType::I32;
const TEXT: &str = "()Ljava/lang/String;";
const CHANGE: &str = "(Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;)V";
const A: Builtin = Builtin::Accessibility(AccessibleContext);
const REL: Builtin = Builtin::Accessibility(AccessibleRelation);
const BUNDLE: Builtin = Builtin::Accessibility(AccessibleBundle);
const TARGETS: &str = "[Ljava/lang/Object;";
fn contract(name: &str) -> Builtin {
    Builtin::by_name(name).expect("accessibility dependency")
}
impl Class {
    pub(super) fn since(self) -> u16 {
        if self == AccessibilityProvider { 9 } else { 8 }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            AccessibleState | AccessibleRole | AccessibleRelation => BUNDLE,
            AccessibleResourceBundle => contract("java/util/ListResourceBundle"),
            _ => Builtin::Object,
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            AccessibleAttributeSequence | AccessibleTextSequence => &[INT, INT, PAYLOAD],
            AccessibleBundle | AccessibleRelation | AccessibleRelationSet | AccessibleStateSet => {
                &[PAYLOAD]
            }
            AccessibleContext => &[PAYLOAD; 5],
            _ => &[],
        }
    }
}
pub(super) fn method_exceptions(owner: &str, name: &str, _d: &str) -> &'static [&'static str] {
    match (owner, name) {
        ("javax/accessibility/AccessibleContext", "getLocale") => {
            &["java/awt/IllegalComponentStateException"]
        }
        _ => &[],
    }
}
pub(super) fn emit_constant<R: Read + Seek>(
    kind: Class,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let key = api::KEYS
        .iter()
        .find(|row| row.0 == name)
        .context("accessible bundle key")?
        .1;
    c.extend([
        W::Call(concat::word(key, l)),
        W::StructNew(l.builtin_instance(Builtin::Accessibility(kind))),
    ]);
    Ok(())
}
#[derive(Clone, Copy)]
pub(super) struct Method {
    owner: Class,
    name: &'static str,
    desc: &'static str,
    flags: u16,
}
impl Method {
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        api::entries(owner).iter().map(|&(n, d, _)| (n, d))
    }
    pub(super) fn find(owner: Class, n: &str, d: &str) -> Option<Self> {
        api::entries(owner)
            .iter()
            .find(|&&(a, b, _)| (a, b) == (n, d))
            .map(|&(name, desc, flags)| Self {
                owner,
                name,
                desc,
                flags,
            })
    }
    pub(super) fn since(self) -> u16 {
        self.owner.since()
    }
    pub(super) fn access(self) -> u16 {
        self.flags
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let locals = if self.flags & 1024 != 0 {
            c.push(W::Unreachable);
            vec![]
        } else {
            match self.owner {
                AccessibleRelation | AccessibleRelationSet | AccessibleStateSet => {
                    sets::emit(self, class, l, c)?
                }
                AccessibleBundle | AccessibleRole | AccessibleState | AccessibleResourceBundle => {
                    bundle::emit(self, class, l, c)?
                }
                AccessibleContext => context(self, class, l, c)?,
                AccessibleAttributeSequence | AccessibleTextSequence => {
                    for i in 0..3 {
                        set(class, i, i + 1, c)
                    }
                    vec![]
                }
                _ => vec![],
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn context<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let support = contract("java/beans/PropertyChangeSupport");
    match m.name {
        "<init>" => {
            for (index, kind, desc) in [
                (3, support, "(Ljava/lang/Object;)V"),
                (4, Builtin::Accessibility(AccessibleRelationSet), "()V"),
            ] {
                let (ty, ctor) = init(kind, desc, l)?;
                c.extend([W::StructNewDefault(ty), W::LocalTee(1)]);
                if index == 3 {
                    c.push(W::LocalGet(0))
                }
                c.push(W::Call(ctor));
                set(class, index, 1, c)
            }
            return Ok(vec![PAYLOAD]);
        }
        "getAccessibleParent" => field(class, 0, 0, c),
        "setAccessibleParent" => set(class, 0, 1, c),
        "getAccessibleName" => field(class, 1, 0, c),
        "getAccessibleDescription" => field(class, 2, 0, c),
        "getAccessibleRelationSet" => field(class, 4, 0, c),
        "setAccessibleName" | "setAccessibleDescription" => {
            let (index, name) = if m.name == "setAccessibleName" {
                (1, "AccessibleName")
            } else {
                (2, "AccessibleDescription")
            };
            field(class, index, 0, c);
            c.push(W::LocalSet(2));
            set(class, index, 1, c);
            c.extend([
                W::LocalGet(0),
                W::Call(concat::word(name, l)),
                W::LocalGet(2),
                W::LocalGet(1),
                call(A, "firePropertyChange", CHANGE, l)?,
            ]);
            return Ok(vec![PAYLOAD]);
        }
        "addPropertyChangeListener" | "removePropertyChangeListener" | "firePropertyChange" => {
            field(class, 3, 0, c);
            c.push(W::LocalGet(1));
            if m.name == "firePropertyChange" {
                c.extend([W::LocalGet(2), W::LocalGet(3)])
            }
            c.push(call(support, m.name, m.desc, l)?)
        }
        _ => c.push(NIL),
    }
    Ok(vec![])
}
fn store(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}
fn set(class: u32, index: u32, local: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(local),
        store(class, index),
    ])
}
fn init<R: Read + Seek>(kind: Builtin, desc: &str, l: &mut Linker<R>) -> Result<(u32, u32)> {
    let class = l.builtin_instance(kind);
    let method = MethodRef {
        class: kind.name().into(),
        name: "<init>".into(),
        descriptor: desc.into(),
    };
    Ok((
        class,
        l.construct(class, &method, class, class)?
            .context("accessibility constructor")?,
    ))
}
fn call<R: Read + Seek>(
    kind: Builtin,
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(kind, name, desc, l)?))
}
