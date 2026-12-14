//! Kerberos principals, credentials and permissions held by guest Java objects.
mod api;
mod credentials;
mod permissions;
mod ticket;
mod values;
use super::{
    Body,
    boxing::Primitive,
    collections, concat, crypto,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
    security_domain::Class as Domain,
    standard, streams,
};
use crate::{
    java::classfile::{FINAL, PUBLIC},
    wasm::archive_runtime::Import,
};
use Class::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

const NIL: W<'static> = W::RefNull(NULL_REF);
const I: ValType = ValType::I32;
const R: ValType = PAYLOAD;
const ARRAYS: Builtin = Builtin::Streams(streams::Class::Arrays);
const DESTROYABLE: Builtin = Builtin::Crypto(crypto::Class::Destroyable);
const INVALID: Builtin = Builtin::IllegalArgumentException;
const TEXT: &str = "()Ljava/lang/String;";
const A: &str = "[Ljava/net/InetAddress;";
const P: Builtin = Builtin::Kerberos(KerberosPrincipal);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    KerberosPrincipal,
    KerberosKey,
    EncryptionKey,
    KerberosCredMessage,
    KerberosTicket,
    KeyTab,
    ServicePermission,
    DelegationPermission,
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        KerberosPrincipal,
        KerberosKey,
        EncryptionKey,
        KerberosCredMessage,
        KerberosTicket,
        KeyTab,
        ServicePermission,
        DelegationPermission,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            KerberosPrincipal => "javax/security/auth/kerberos/KerberosPrincipal",
            KerberosKey => "javax/security/auth/kerberos/KerberosKey",
            EncryptionKey => "javax/security/auth/kerberos/EncryptionKey",
            KerberosCredMessage => "javax/security/auth/kerberos/KerberosCredMessage",
            KerberosTicket => "javax/security/auth/kerberos/KerberosTicket",
            KeyTab => "javax/security/auth/kerberos/KeyTab",
            ServicePermission => "javax/security/auth/kerberos/ServicePermission",
            DelegationPermission => "javax/security/auth/kerberos/DelegationPermission",
        }
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, KerberosKey | KerberosTicket) {
                0
            } else {
                FINAL
            }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            ServicePermission => Builtin::SecurityDomain(Domain::Permission),
            DelegationPermission => Builtin::SecurityDomain(Domain::BasicPermission),
            _ => Builtin::Object,
        }
    }
    pub(super) fn interfaces(self) -> &'static [Builtin] {
        match self {
            KerberosPrincipal => &[
                Builtin::Crypto(crypto::Class::Principal),
                Builtin::Serializable,
            ],
            KerberosKey | EncryptionKey => &[Builtin::Crypto(crypto::Class::SecretKey)],
            KerberosCredMessage => &[DESTROYABLE],
            KerberosTicket => &[
                DESTROYABLE,
                Builtin::Auth(super::auth::Class::Refreshable),
                Builtin::Serializable,
            ],
            ServicePermission | DelegationPermission => &[Builtin::Serializable],
            KeyTab => &[],
        }
    }
    pub(super) fn since(self) -> u16 {
        match self {
            EncryptionKey | KerberosCredMessage => 9,
            _ => 8,
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            KerberosPrincipal => &[R, R, I],
            KerberosKey => &[R, I, I, R, I],
            EncryptionKey => &[R, I, I],
            KerberosCredMessage => &[R, I, R, R],
            KerberosTicket => &[R, I, R, R, R, I, R, R, R, R, R, R],
            KeyTab => &[R, R, I],
            ServicePermission => &[R, I],
            DelegationPermission => &[R, R],
        }
    }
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
        let &(name, desc, flags) = api::entries(owner)
            .iter()
            .find(|&&(a, b, _)| (n, d) == (a, b))?;
        Some(Self {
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
    pub(super) fn emit<Rd: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<Rd>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let locals = if matches!(self.name, "equals" | "hashCode")
            || (self.name == "implies" && self.owner == DelegationPermission)
        {
            values::compare(self, class, l, c)?
        } else if matches!(
            self.owner,
            KerberosKey | EncryptionKey | KerberosCredMessage | KerberosTicket
        ) && matches!(
            self.name,
            "isDestroyed" | "destroy" | "getEncoded" | "toString"
        ) {
            credentials::common(self, class, l, c)?
        } else {
            match self.owner {
                KerberosPrincipal | KeyTab => values::emit(self, class, l, c)?,
                KerberosKey | KerberosCredMessage | EncryptionKey => {
                    credentials::emit(self, class, l, c)?
                }
                KerberosTicket => ticket::emit(self, class, l, c)?,
                ServicePermission | DelegationPermission => permissions::emit(self, class, l, c)?,
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn lit<Rd: Read + Seek>(s: &str, l: &mut Linker<Rd>) -> W<'static> {
    W::Call(concat::word(s, l))
}
fn start(class: u32, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(0), cast(class)])
}
fn store(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}
fn set(class: u32, index: u32, v: W<'static>, c: &mut Vec<W<'static>>) {
    start(class, c);
    c.extend([v, store(class, index)])
}
fn reject<Rd: Read + Seek>(error: Builtin, l: &mut Linker<Rd>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    throw(error, l, c);
    c.push(W::End)
}
fn valid<Rd: Read + Seek>(class: u32, l: &mut Linker<Rd>, c: &mut Vec<W<'static>>) {
    field(class, 1, 0, c);
    reject(Builtin::IllegalStateException, l, c)
}
fn normalize<Rd: Read + Seek>(
    op: i32,
    src: Option<u32>,
    arg: W<'static>,
    l: &mut Linker<Rd>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = l.classes.load("[C")?;
    c.extend([W::Block(BlockType::Result(R)), W::I32Const(op)]);
    if let Some(src) = src {
        c.extend(standard::text(src, l.runtime_string(), chars))
    } else {
        c.extend([W::I32Const(0), W::ArrayNewDefault(chars)])
    }
    c.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        arg,
        W::Call(l.import(Import::KerberosText)),
        W::BrOnNonNull(0),
    ]);
    throw(INVALID, l, c);
    c.extend([W::End, cast(chars), W::StructNew(l.runtime_string())]);
    Ok(())
}
fn int_string<Rd: Read + Seek>(class: u32, l: &mut Linker<Rd>) -> Result<W<'static>> {
    Ok(W::Call(static_call(
        class,
        Builtin::Wrapper(Primitive::Int),
        "toString",
        "(I)Ljava/lang/String;",
        l,
    )?))
}
