//! JAAS authentication stacks loaded from application-supplied configurations.
mod configuration;
mod context;

use super::{
    Body, Value, collections, concat, crypto,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
    security_domain,
};
use crate::java::classfile::{ABSTRACT, FINAL, INTERFACE, PROTECTED, PUBLIC, STATIC};
use Class::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const NIL: W<'static> = W::RefNull(NULL_REF);
const INT: ValType = ValType::I32;
const LOGIN_ERROR: Builtin = Builtin::Login(LoginException);
const CFG: Builtin = Builtin::Login(Configuration);
const ENTRIES: &str = "(Ljava/lang/String;)[Ljavax/security/auth/login/AppConfigurationEntry;";
const CONFIG: &str = "()Ljavax/security/auth/login/Configuration;";
pub(super) const FLAGS: &[&str] = &["REQUIRED", "REQUISITE", "SUFFICIENT", "OPTIONAL"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    Configuration,
    ConfigImpl,
    ConfigSpi,
    Parameters,
    Entry,
    Flag,
    Module,
    Context,
    LoginException,
    AccountException,
    AccountExpired,
    AccountLocked,
    AccountNotFound,
    CredentialException,
    CredentialExpired,
    CredentialNotFound,
    FailedLogin,
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        Configuration,
        ConfigImpl,
        ConfigSpi,
        Parameters,
        Entry,
        Flag,
        Module,
        Context,
        LoginException,
        AccountException,
        AccountExpired,
        AccountLocked,
        AccountNotFound,
        CredentialException,
        CredentialExpired,
        CredentialNotFound,
        FailedLogin,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            Configuration => "javax/security/auth/login/Configuration",
            ConfigImpl => "javawc/internal/LoginConfiguration",
            ConfigSpi => "javax/security/auth/login/ConfigurationSpi",
            Parameters => "javax/security/auth/login/Configuration$Parameters",
            Entry => "javax/security/auth/login/AppConfigurationEntry",
            Flag => "javax/security/auth/login/AppConfigurationEntry$LoginModuleControlFlag",
            Module => "javax/security/auth/spi/LoginModule",
            Context => "javax/security/auth/login/LoginContext",
            LoginException => "javax/security/auth/login/LoginException",
            AccountException => "javax/security/auth/login/AccountException",
            AccountExpired => "javax/security/auth/login/AccountExpiredException",
            AccountLocked => "javax/security/auth/login/AccountLockedException",
            AccountNotFound => "javax/security/auth/login/AccountNotFoundException",
            CredentialException => "javax/security/auth/login/CredentialException",
            CredentialExpired => "javax/security/auth/login/CredentialExpiredException",
            CredentialNotFound => "javax/security/auth/login/CredentialNotFoundException",
            FailedLogin => "javax/security/auth/login/FailedLoginException",
        }
    }
    pub(super) fn is_exception(self) -> bool {
        matches!(
            self,
            LoginException
                | AccountException
                | AccountExpired
                | AccountLocked
                | AccountNotFound
                | CredentialException
                | CredentialExpired
                | CredentialNotFound
                | FailedLogin
        )
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Configuration | ConfigSpi => PUBLIC | ABSTRACT,
            Parameters | Module => PUBLIC | ABSTRACT | INTERFACE,
            ConfigImpl => FINAL,
            _ => PUBLIC,
        }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            LoginException => Builtin::Crypto(crypto::Class::SecurityException),
            AccountException | CredentialException | FailedLogin => LOGIN_ERROR,
            AccountExpired | AccountLocked | AccountNotFound => Builtin::Login(AccountException),
            CredentialExpired | CredentialNotFound => Builtin::Login(CredentialException),
            ConfigImpl => CFG,
            _ => Builtin::Object,
        }
    }
    pub(super) fn interfaces(self) -> &'static [Builtin] {
        &[]
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            Flag => &[INT, PAYLOAD],
            Entry => &[PAYLOAD; 3],
            ConfigImpl => &[PAYLOAD; 4],
            Context => context::FIELDS,
            _ => &[],
        }
    }
}

pub(super) fn emit_constant<R: Read + Seek>(
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let index = FLAGS
        .iter()
        .position(|&key| key == name)
        .expect("login module control flag");
    let text = format!("LoginModuleControlFlag: {}", name.to_ascii_lowercase());
    c.extend([
        W::I32Const(index as i32),
        literal(&text, l),
        W::StructNew(ty(Flag, l)),
    ]);
}

#[derive(Clone, Copy)]
pub(super) struct Method {
    owner: Class,
    name: &'static str,
    desc: &'static str,
}
impl Method {
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        let rows: &'static [(&str, &str)] = match owner {
            Configuration | ConfigImpl => &[
                ("<init>", "()V"),
                (
                    "getConfiguration",
                    "()Ljavax/security/auth/login/Configuration;",
                ),
                (
                    "setConfiguration",
                    "(Ljavax/security/auth/login/Configuration;)V",
                ),
                (
                    "getInstance",
                    "(Ljava/lang/String;Ljavax/security/auth/login/Configuration$Parameters;)Ljavax/security/auth/login/Configuration;",
                ),
                (
                    "getInstance",
                    "(Ljava/lang/String;Ljavax/security/auth/login/Configuration$Parameters;Ljava/lang/String;)Ljavax/security/auth/login/Configuration;",
                ),
                (
                    "getInstance",
                    "(Ljava/lang/String;Ljavax/security/auth/login/Configuration$Parameters;Ljava/security/Provider;)Ljavax/security/auth/login/Configuration;",
                ),
                ("getProvider", "()Ljava/security/Provider;"),
                ("getType", "()Ljava/lang/String;"),
                (
                    "getParameters",
                    "()Ljavax/security/auth/login/Configuration$Parameters;",
                ),
                (
                    "getAppConfigurationEntry",
                    "(Ljava/lang/String;)[Ljavax/security/auth/login/AppConfigurationEntry;",
                ),
                ("refresh", "()V"),
            ],
            ConfigSpi => &[
                ("<init>", "()V"),
                (
                    "engineGetAppConfigurationEntry",
                    "(Ljava/lang/String;)[Ljavax/security/auth/login/AppConfigurationEntry;",
                ),
                ("engineRefresh", "()V"),
            ],
            Entry => &[
                (
                    "<init>",
                    "(Ljava/lang/String;Ljavax/security/auth/login/AppConfigurationEntry$LoginModuleControlFlag;Ljava/util/Map;)V",
                ),
                ("getLoginModuleName", "()Ljava/lang/String;"),
                (
                    "getControlFlag",
                    "()Ljavax/security/auth/login/AppConfigurationEntry$LoginModuleControlFlag;",
                ),
                ("getOptions", "()Ljava/util/Map;"),
            ],
            Flag => &[("toString", "()Ljava/lang/String;")],
            Context => &[
                ("<init>", "(Ljava/lang/String;)V"),
                (
                    "<init>",
                    "(Ljava/lang/String;Ljavax/security/auth/Subject;)V",
                ),
                (
                    "<init>",
                    "(Ljava/lang/String;Ljavax/security/auth/callback/CallbackHandler;)V",
                ),
                (
                    "<init>",
                    "(Ljava/lang/String;Ljavax/security/auth/Subject;Ljavax/security/auth/callback/CallbackHandler;)V",
                ),
                (
                    "<init>",
                    "(Ljava/lang/String;Ljavax/security/auth/Subject;Ljavax/security/auth/callback/CallbackHandler;Ljavax/security/auth/login/Configuration;)V",
                ),
                ("login", "()V"),
                ("logout", "()V"),
                ("getSubject", "()Ljavax/security/auth/Subject;"),
            ],
            Module => &[
                (
                    "initialize",
                    "(Ljavax/security/auth/Subject;Ljavax/security/auth/callback/CallbackHandler;Ljava/util/Map;Ljava/util/Map;)V",
                ),
                ("login", "()Z"),
                ("commit", "()Z"),
                ("abort", "()Z"),
                ("logout", "()Z"),
            ],
            _ => &[],
        };
        rows.iter().copied().filter(move |(n, _)| {
            owner != ConfigImpl
                || matches!(
                    *n,
                    "getProvider"
                        | "getType"
                        | "getParameters"
                        | "getAppConfigurationEntry"
                        | "refresh"
                )
        })
    }
    pub(super) fn find(owner: Class, name: &str, desc: &str) -> Option<Self> {
        let (name, desc) = Self::signatures(owner).find(|&(n, d)| (name, desc) == (n, d))?;
        Some(Self { owner, name, desc })
    }
    pub(super) fn access(self) -> u16 {
        match (self.owner, self.name) {
            (Module, _) | (Configuration, "getAppConfigurationEntry") => PUBLIC | ABSTRACT,
            (Configuration, "<init>") | (ConfigSpi, "engineRefresh") => PROTECTED,
            (ConfigSpi, "engineGetAppConfigurationEntry") => PROTECTED | ABSTRACT,
            (Configuration, "getInstance" | "getConfiguration" | "setConfiguration") => {
                PUBLIC | STATIC
            }
            _ => PUBLIC,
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
        let locals = match self.owner {
            _ if self.access() & ABSTRACT != 0 => {
                c.push(W::Unreachable);
                vec![]
            }
            Entry => {
                match self.name {
                    "<init>" => {
                        for local in 1..=3 {
                            c.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
                            throw(Builtin::IllegalArgumentException, l, c);
                            c.push(W::End);
                        }
                        c.extend([
                            W::LocalGet(1),
                            literal("", l),
                            W::Call(l.string_equals()),
                            W::If(BlockType::Empty),
                        ]);
                        throw(Builtin::IllegalArgumentException, l, c);
                        c.push(W::End);
                        let wrap = static_call(
                            class,
                            Builtin::Collections(collections::Class::Collections),
                            "unmodifiableMap",
                            "(Ljava/util/Map;)Ljava/util/Map;",
                            l,
                        )?;
                        set(class, 0, 1, c);
                        set(class, 1, 2, c);
                        c.extend([
                            W::LocalGet(0),
                            cast(class),
                            W::LocalGet(3),
                            W::Call(wrap),
                            store(class, 2),
                        ]);
                    }
                    "getLoginModuleName" => field(class, 0, 0, c),
                    "getControlFlag" => field(class, 1, 0, c),
                    "getOptions" => field(class, 2, 0, c),
                    _ => unreachable!(),
                };
                vec![]
            }
            Flag => {
                field(class, 1, 0, c);
                vec![]
            }
            Configuration | ConfigImpl | ConfigSpi => configuration::emit(self, class, l, c)?,
            Context => context::emit(self, class, l, c)?,
            _ => unreachable!(),
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn literal<R: Read + Seek>(s: &str, l: &mut Linker<R>) -> W<'static> {
    W::Call(concat::word(s, l))
}
fn ty<R: Read + Seek>(kind: Class, l: &mut Linker<R>) -> u32 {
    l.builtin_instance(Builtin::Login(kind))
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

pub(super) fn method_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> &'static [&'static str] {
    match (owner, name) {
        ("javax/security/auth/login/LoginContext", "<init>" | "login" | "logout")
        | ("javax/security/auth/spi/LoginModule", "login" | "commit" | "logout" | "abort") => {
            &["javax/security/auth/login/LoginException"]
        }
        ("javax/security/auth/login/Configuration", "getInstance")
            if descriptor.contains("Parameters;Ljava/lang/String;") =>
        {
            &[
                "java/security/NoSuchProviderException",
                "java/security/NoSuchAlgorithmException",
            ]
        }
        ("javax/security/auth/login/Configuration", "getInstance") => {
            &["java/security/NoSuchAlgorithmException"]
        }
        _ => &[],
    }
}
