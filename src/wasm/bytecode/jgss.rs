//! JGSS value types and mechanism discovery. Authentication requires a credential provider.
mod api;
mod manager;
mod oid;
mod values;

use super::{
    Body, concat, crypto,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
    streams,
};
use crate::java::classfile::{ABSTRACT, FINAL, INTERFACE, PUBLIC, STATIC};
use crate::wasm::archive_runtime::Import;
use Class::*;
use anyhow::Result;
pub(super) use oid::{NAME_CONSTANTS, emit_constant};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};
const ARRAYS: Builtin = Builtin::Streams(streams::Class::Arrays);
const NIL: W<'static> = W::RefNull(NULL_REF);
const INT: ValType = ValType::I32;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    Oid,
    Binding,
    Error,
    Prop,
    Name,
    NameImpl,
    Manager,
    ManagerImpl,
    Credential,
    Context,
    ContextImpl,
}

impl Class {
    pub(super) const ALL: &[Self] = &[
        Oid,
        Binding,
        Error,
        Prop,
        Name,
        NameImpl,
        Manager,
        ManagerImpl,
        Credential,
        Context,
        ContextImpl,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            Oid => "org/ietf/jgss/Oid",
            Binding => "org/ietf/jgss/ChannelBinding",
            Error => "org/ietf/jgss/GSSException",
            Prop => "org/ietf/jgss/MessageProp",
            Name => "org/ietf/jgss/GSSName",
            NameImpl => "javawc/internal/GssName",
            Manager => "org/ietf/jgss/GSSManager",
            ManagerImpl => "javawc/internal/GssManager",
            Credential => "org/ietf/jgss/GSSCredential",
            Context => "org/ietf/jgss/GSSContext",
            ContextImpl => "javawc/internal/GssContext",
        }
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Name | Context | Credential => PUBLIC | INTERFACE | ABSTRACT,
            Manager => PUBLIC | ABSTRACT,
            ManagerImpl | ContextImpl | NameImpl => FINAL,
            _ => PUBLIC,
        }
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn interfaces(self) -> &'static [Builtin] {
        match self {
            NameImpl => &[Builtin::Jgss(Name)],
            ContextImpl => &[Builtin::Jgss(Context)],
            Credential => &[Builtin::Cloneable],
            _ => &[],
        }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            Error => Builtin::Exception,
            ManagerImpl => Builtin::Jgss(Manager),
            _ => Builtin::Object,
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            Oid => &[PAYLOAD; 2],
            NameImpl | Binding => &[PAYLOAD; 3],
            Prop => &[INT, INT, INT, INT, INT, INT, INT, PAYLOAD],
            Error => &[INT, INT, PAYLOAD, PAYLOAD],
            ContextImpl => manager::FIELDS,
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Method {
    owner: Class,
    name: &'static str,
    desc: &'static str,
}
impl Method {
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        api::entries(owner)
            .iter()
            .copied()
            .filter(move |(name, _)| owner != ManagerImpl || *name != "getInstance")
    }
    pub(super) fn find(owner: Class, name: &str, desc: &str) -> Option<Self> {
        let (name, desc) = Self::signatures(owner).find(|&(n, d)| (n, d) == (name, desc))?;
        Some(Self { owner, name, desc })
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match (self.owner, self.name) {
                (Manager, "getInstance") => STATIC,
                (Manager, "<init>") => 0,
                (Manager | Name | Context | Credential, _) => ABSTRACT,
                _ => 0,
            }
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let locals = if self.access() & ABSTRACT != 0 {
            c.push(W::Unreachable);
            vec![]
        } else {
            match self.owner {
                Oid => oid::emit(self, class, l, c)?,
                NameImpl | Manager | ManagerImpl | ContextImpl => manager::emit(self, class, l, c)?,
                _ => values::emit(self, class, l, c)?,
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn literal<R: Read + Seek>(s: &str, l: &mut Linker<R>) -> W<'static> {
    W::Call(concat::word(s, l))
}
fn ty<R: Read + Seek>(kind: Class, l: &mut Linker<R>) -> u32 {
    l.builtin_instance(Builtin::Jgss(kind))
}
fn set(class: u32, index: u32, local: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(local),
        store(class, index),
    ]);
}
fn store(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}
fn failure<R: Read + Seek>(
    major: i32,
    detail: Option<&str>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([
        NIL,
        NIL,
        NIL,
        W::I32Const(0),
        NIL,
        W::I32Const(major),
        W::I32Const(0),
        NIL,
        detail.map(|s| literal(s, l)).unwrap_or(NIL),
        W::StructNew(ty(Error, l)),
        W::Throw(exceptions::TAG),
    ]);
}

pub(crate) fn method_exceptions(
    class: &str,
    name: &str,
    descriptor: &str,
) -> &'static [&'static str] {
    let checked = match class {
        "Oid" => matches!(name, "<init>" | "getDER"),
        "GSSName" => {
            matches!(name, "canonicalize" | "export" | "getStringNameType")
                || (name == "equals" && descriptor == "(Lorg/ietf/jgss/GSSName;)Z")
        }
        "GSSManager" => matches!(
            name,
            "getNamesForMech"
                | "createName"
                | "createCredential"
                | "createContext"
                | "addProviderAtFront"
                | "addProviderAtEnd"
        ),
        "GSSCredential" => matches!(
            name,
            "dispose"
                | "getName"
                | "getRemainingLifetime"
                | "getRemainingInitLifetime"
                | "getRemainingAcceptLifetime"
                | "getUsage"
                | "getMechs"
                | "add"
        ),
        "GSSContext" => {
            name.starts_with("request")
                || matches!(
                    name,
                    "initSecContext"
                        | "acceptSecContext"
                        | "dispose"
                        | "getWrapSizeLimit"
                        | "wrap"
                        | "unwrap"
                        | "getMIC"
                        | "verifyMIC"
                        | "export"
                        | "setChannelBinding"
                        | "isTransferable"
                        | "getSrcName"
                        | "getTargName"
                        | "getMech"
                        | "getDelegCred"
                        | "isInitiator"
                )
        }
        _ => false,
    };
    if checked {
        &["org/ietf/jgss/GSSException"]
    } else {
        &[]
    }
}
