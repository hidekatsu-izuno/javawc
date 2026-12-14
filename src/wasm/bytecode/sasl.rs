//! JAAS callbacks and SASL client mechanism selection.
mod api;
mod callbacks;
mod client;
use super::{
    Body, collections, concat, crypto,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
};
use crate::java::classfile::{ABSTRACT, FINAL, INTERFACE, MethodRef, PUBLIC, STATIC};
use Class::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const NIL: W<'static> = W::RefNull(NULL_REF);
const INT: ValType = ValType::I32;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    CallbackHandler,
    UnsupportedCallbackException,
    NameCallback,
    LanguageCallback,
    ChoiceCallback,
    TextInputCallback,
    PasswordCallback,
    ConfirmationCallback,
    TextOutputCallback,
    Callback,
    SaslClient,
    RealmCallback,
    AuthenticationException,
    SaslServerFactory,
    SaslException,
    SaslClientFactory,
    SaslServer,
    RealmChoiceCallback,
    Sasl,
    AuthorizeCallback,
    ClientImpl,
    FactoryImpl,
    ServerImpl,
    ServerFactoryImpl,
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        CallbackHandler,
        UnsupportedCallbackException,
        NameCallback,
        LanguageCallback,
        ChoiceCallback,
        TextInputCallback,
        PasswordCallback,
        ConfirmationCallback,
        TextOutputCallback,
        Callback,
        SaslClient,
        RealmCallback,
        AuthenticationException,
        SaslServerFactory,
        SaslException,
        SaslClientFactory,
        SaslServer,
        RealmChoiceCallback,
        Sasl,
        AuthorizeCallback,
        ClientImpl,
        FactoryImpl,
        ServerImpl,
        ServerFactoryImpl,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            CallbackHandler => "javax/security/auth/callback/CallbackHandler",
            UnsupportedCallbackException => {
                "javax/security/auth/callback/UnsupportedCallbackException"
            }
            NameCallback => "javax/security/auth/callback/NameCallback",
            LanguageCallback => "javax/security/auth/callback/LanguageCallback",
            ChoiceCallback => "javax/security/auth/callback/ChoiceCallback",
            TextInputCallback => "javax/security/auth/callback/TextInputCallback",
            PasswordCallback => "javax/security/auth/callback/PasswordCallback",
            ConfirmationCallback => "javax/security/auth/callback/ConfirmationCallback",
            TextOutputCallback => "javax/security/auth/callback/TextOutputCallback",
            Callback => "javax/security/auth/callback/Callback",
            SaslClient => "javax/security/sasl/SaslClient",
            RealmCallback => "javax/security/sasl/RealmCallback",
            AuthenticationException => "javax/security/sasl/AuthenticationException",
            SaslServerFactory => "javax/security/sasl/SaslServerFactory",
            SaslException => "javax/security/sasl/SaslException",
            SaslClientFactory => "javax/security/sasl/SaslClientFactory",
            SaslServer => "javax/security/sasl/SaslServer",
            RealmChoiceCallback => "javax/security/sasl/RealmChoiceCallback",
            Sasl => "javax/security/sasl/Sasl",
            AuthorizeCallback => "javax/security/sasl/AuthorizeCallback",
            ClientImpl => "javawc/internal/SaslClient",
            FactoryImpl => "javawc/internal/SaslClientFactory",
            ServerImpl => "javawc/internal/SaslServer",
            ServerFactoryImpl => "javawc/internal/SaslServerFactory",
        }
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Callback | CallbackHandler | SaslClient | SaslServer | SaslClientFactory
            | SaslServerFactory => PUBLIC | INTERFACE | ABSTRACT,
            ClientImpl | FactoryImpl | ServerImpl | ServerFactoryImpl => FINAL,
            _ => PUBLIC,
        }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            RealmCallback => Builtin::Sasl(TextInputCallback),
            RealmChoiceCallback => Builtin::Sasl(ChoiceCallback),
            UnsupportedCallbackException => Builtin::Exception,
            SaslException => Builtin::IOException,
            AuthenticationException => Builtin::Sasl(SaslException),
            _ => Builtin::Object,
        }
    }
    pub(super) fn interfaces(self) -> &'static [Builtin] {
        match self {
            AuthorizeCallback | ChoiceCallback | ConfirmationCallback | LanguageCallback
            | NameCallback | PasswordCallback | TextInputCallback | TextOutputCallback => {
                &[Builtin::Sasl(Callback), Builtin::Serializable]
            }
            ServerImpl => &[Builtin::Sasl(SaslServer)],
            ServerFactoryImpl => &[Builtin::Sasl(SaslServerFactory)],
            ClientImpl => &[Builtin::Sasl(SaslClient)],
            FactoryImpl => &[Builtin::Sasl(SaslClientFactory)],
            _ => &[],
        }
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            NameCallback | TextInputCallback => &[PAYLOAD; 3],
            LanguageCallback | UnsupportedCallbackException => &[PAYLOAD],
            PasswordCallback => &[PAYLOAD, INT, PAYLOAD],
            ChoiceCallback => &[PAYLOAD, PAYLOAD, INT, INT, PAYLOAD],
            ConfirmationCallback => &[PAYLOAD, INT, INT, PAYLOAD, INT, INT],
            AuthorizeCallback => &[PAYLOAD, PAYLOAD, INT, PAYLOAD],
            TextOutputCallback => &[INT, PAYLOAD],
            ServerImpl | ClientImpl => &[PAYLOAD, PAYLOAD, PAYLOAD, INT, INT],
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
        api::entries(owner).iter().copied()
    }
    pub(super) fn find(owner: Class, name: &str, desc: &str) -> Option<Self> {
        let (name, desc) = Self::signatures(owner).find(|&(n, d)| (n, d) == (name, desc))?;
        Some(Self { owner, name, desc })
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if self.owner == Sasl {
                STATIC
            } else if self.owner.access() & INTERFACE != 0 {
                ABSTRACT
            } else {
                0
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
                Sasl | ClientImpl | FactoryImpl | ServerImpl | ServerFactoryImpl => {
                    client::emit(self, class, l, c)?
                }
                _ => callbacks::emit(self, class, l, c)?,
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
    l.builtin_instance(Builtin::Sasl(kind))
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

pub(crate) fn method_exceptions(owner: &str, name: &str) -> Option<&'static [&'static str]> {
    match (owner, name) {
        ("javax/security/auth/callback/CallbackHandler", "handle") => Some(&[
            "java/io/IOException",
            "javax/security/auth/callback/UnsupportedCallbackException",
        ]),
        (
            s,
            "createSaslClient" | "createSaslServer" | "wrap" | "unwrap" | "dispose"
            | "evaluateChallenge" | "evaluateResponse",
        ) if s.starts_with("javax/security/sasl/") => Some(&["javax/security/sasl/SaslException"]),
        _ => None,
    }
}

fn fail_if<R: Read + Seek>(
    error: Builtin,
    msg: Option<&str>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.push(W::If(BlockType::Empty));
    if let Some(text) = msg {
        exceptions::throw_new_with_message(l.exception(error), literal(text, l), c)
    } else {
        throw(error, l, c)
    }
    c.push(W::End);
}
