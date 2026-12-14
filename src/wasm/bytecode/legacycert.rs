use super::{
    Body, concat,
    crypto::Class as Crypto,
    documents::{field, nonnull, throw, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
};
use crate::java::classfile::{ABSTRACT, FINAL, MethodRef, PUBLIC, STATIC};
use Class::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};
const NIL: W<'static> = W::RefNull(NULL_REF);
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    Certificate,
    X509,
    Failure,
    Encoding,
    Expired,
    NotValid,
    Parsing,
    Impl,
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        Certificate,
        X509,
        Failure,
        Encoding,
        Expired,
        NotValid,
        Parsing,
        Impl,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            Certificate => "javax/security/cert/Certificate",
            X509 => "javax/security/cert/X509Certificate",
            Failure => "javax/security/cert/CertificateException",
            Encoding => "javax/security/cert/CertificateEncodingException",
            Expired => "javax/security/cert/CertificateExpiredException",
            NotValid => "javax/security/cert/CertificateNotYetValidException",
            Parsing => "javax/security/cert/CertificateParsingException",
            Impl => "javawc/internal/LegacyX509",
        }
    }
    pub(super) fn since(self) -> u16 {
        8
    }
}
#[derive(Clone, Copy)]
pub(super) struct Method(Class, &'static str, &'static str);
impl Method {
    pub(super) fn signatures(owner: Class) -> std::vec::IntoIter<(&'static str, &'static str)> {
        let entries: &'static [(&str, &str)] = match owner {
            Certificate => &[
                ("<init>", "()V"),
                ("equals", "(Ljava/lang/Object;)Z"),
                ("hashCode", "()I"),
                ("getEncoded", "()[B"),
                ("verify", "(Ljava/security/PublicKey;)V"),
                ("verify", "(Ljava/security/PublicKey;Ljava/lang/String;)V"),
                ("toString", "()Ljava/lang/String;"),
                ("getPublicKey", "()Ljava/security/PublicKey;"),
            ],
            X509 => &[
                ("<init>", "()V"),
                (
                    "getInstance",
                    "(Ljava/io/InputStream;)Ljavax/security/cert/X509Certificate;",
                ),
                ("getInstance", "([B)Ljavax/security/cert/X509Certificate;"),
                ("checkValidity", "()V"),
                ("checkValidity", "(Ljava/util/Date;)V"),
                ("getVersion", "()I"),
                ("getSerialNumber", "()Ljava/math/BigInteger;"),
                ("getIssuerDN", "()Ljava/security/Principal;"),
                ("getSubjectDN", "()Ljava/security/Principal;"),
                ("getNotBefore", "()Ljava/util/Date;"),
                ("getNotAfter", "()Ljava/util/Date;"),
                ("getSigAlgName", "()Ljava/lang/String;"),
                ("getSigAlgOID", "()Ljava/lang/String;"),
                ("getSigAlgParams", "()[B"),
            ],
            _ => &[],
        };
        let mut result = entries.to_vec();
        if owner == Impl {
            for ty in [Certificate, X509] {
                result.extend(Self::signatures(ty).filter(|(n, _)| {
                    !matches!(*n, "<init>" | "equals" | "hashCode" | "getInstance")
                }));
            }
        }
        result.into_iter()
    }
    pub(super) fn find(owner: Class, name: &str, desc: &str) -> Option<Self> {
        Self::signatures(owner)
            .find(|&(a, b)| (name, desc) == (a, b))
            .map(|(a, b)| Self(owner, a, b))
    }
}
fn init<R: Read + Seek>(owner: Builtin, desc: &str, l: &mut Linker<R>) -> Result<u32> {
    let class = l.classes.load_builtin(owner);
    Ok(l.construct(
        class,
        &MethodRef {
            class: owner.name().into(),
            name: "<init>".into(),
            descriptor: desc.into(),
        },
        class,
        class,
    )?
    .expect("built-in constructor"))
}
impl Class {
    pub(super) fn is_exception(self) -> bool {
        !matches!(self, Certificate | X509 | Impl)
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            Certificate => Builtin::Object,
            X509 => Builtin::LegacyCert(Certificate),
            Impl => Builtin::LegacyCert(X509),
            Failure => Builtin::Exception,
            _ => Builtin::LegacyCert(Failure),
        }
    }
    pub(super) fn interfaces(self) -> &'static [Builtin] {
        &[]
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        if self == Impl { &[PAYLOAD] } else { &[] }
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Certificate | X509 => PUBLIC | ABSTRACT,
            Impl => FINAL,
            _ => PUBLIC,
        }
    }
}
pub(super) fn method_exceptions(name: &str, desc: &str) -> &'static [&'static str] {
    match name {
        "getInstance" => &["javax/security/cert/CertificateException"],
        "getEncoded" => &["javax/security/cert/CertificateEncodingException"],
        "checkValidity" => &[
            "javax/security/cert/CertificateExpiredException",
            "javax/security/cert/CertificateNotYetValidException",
        ],
        "verify" if desc.contains("String") => &[
            "javax/security/cert/CertificateException",
            "java/security/NoSuchAlgorithmException",
            "java/security/InvalidKeyException",
            "java/security/NoSuchProviderException",
            "java/security/SignatureException",
        ],
        "verify" => &[
            "javax/security/cert/CertificateException",
            "java/security/NoSuchAlgorithmException",
            "java/security/InvalidKeyException",
            "java/security/SignatureException",
        ],
        _ => &[],
    }
}
impl Method {
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match (self.0, self.1) {
                (_, "getInstance") => STATIC | FINAL,
                (Impl, _) | (_, "<init>" | "equals" | "hashCode") => 0,
                _ => ABSTRACT,
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let Self(_, name, desc) = self;
        let mut locals = vec![];
        if self.access() & ABSTRACT != 0 {
            c.push(W::Unreachable)
        } else if name != "<init>" {
            let cmp = matches!(name, "equals" | "hashCode");
            let failure = if name == "getInstance" {
                1
            } else {
                1 + desc.split(')').next().unwrap().matches(';').count() as u32
            };
            locals.push(PAYLOAD);
            exceptions::open_catch(c);
            match name {
                "equals" | "hashCode" => {
                    let base = Builtin::LegacyCert(Certificate);
                    let encode = virtual_call(base, "getEncoded", "()[B", l)?;
                    if name == "equals" {
                        c.extend([
                            W::LocalGet(0),
                            W::LocalGet(1),
                            W::RefEq,
                            W::If(BlockType::Empty),
                            W::I32Const(1),
                            W::Return,
                            W::End,
                            W::LocalGet(1),
                            W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(base))),
                            W::I32Eqz,
                            W::If(BlockType::Empty),
                            W::I32Const(0),
                            W::Return,
                            W::End,
                        ]);
                    }
                    c.extend([W::LocalGet(0), W::Call(encode)]);
                    if name == "equals" {
                        c.extend([W::LocalGet(1), W::Call(encode)])
                    }
                    let sig = if name == "equals" { "([B[B)Z" } else { "([B)I" };
                    c.push(W::Call(static_call(
                        class,
                        Builtin::Streams(super::streams::Class::Arrays),
                        name,
                        sig,
                        l,
                    )?));
                }
                "getInstance" => {
                    let factory = Builtin::Crypto(Crypto::CertificateFactory);
                    c.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
                    throw(Builtin::LegacyCert(Failure), l, c);
                    c.push(W::End);
                    c.extend([
                        W::Call(concat::word("X.509", l)),
                        W::Call(static_call(
                            class,
                            factory,
                            "getInstance",
                            "(Ljava/lang/String;)Ljava/security/cert/CertificateFactory;",
                            l,
                        )?),
                    ]);
                    if desc.starts_with("([B") {
                        let stream = Builtin::ByteArrayInputStream;
                        c.extend([
                            W::StructNewDefault(l.builtin_instance(stream)),
                            W::LocalTee(1),
                            W::LocalGet(0),
                            W::Call(init(stream, "([B)V", l)?),
                            W::LocalGet(1),
                        ]);
                    } else {
                        c.push(W::LocalGet(0))
                    }
                    c.extend([
                        W::Call(virtual_call(
                            factory,
                            "generateCertificate",
                            "(Ljava/io/InputStream;)Ljava/security/cert/Certificate;",
                            l,
                        )?),
                        W::StructNew(l.builtin_instance(Builtin::LegacyCert(Impl))),
                    ]);
                }
                _ => {
                    field(class, 0, 0, c);
                    let mut target = Builtin::Crypto(Crypto::X509Certificate);
                    let (op, sig) = match name {
                        "getIssuerDN" | "getSubjectDN" => (
                            if name == "getIssuerDN" {
                                "getIssuerX500Principal"
                            } else {
                                "getSubjectX500Principal"
                            },
                            "()Ljavax/security/auth/x500/X500Principal;",
                        ),
                        "verify" => {
                            if desc.contains("String") {
                                nonnull(2, l, c);
                                c.extend([
                                    W::LocalGet(2),
                                    W::Call(concat::word("SunRsaSign", l)),
                                    W::Call(l.string_equals()),
                                    W::LocalGet(2),
                                    W::Call(concat::word("SunEC", l)),
                                    W::Call(l.string_equals()),
                                    W::I32Or,
                                    W::I32Eqz,
                                    W::If(BlockType::Empty),
                                ]);
                                throw(Builtin::Crypto(Crypto::NoProvider), l, c);
                                c.push(W::End)
                            }
                            target = Builtin::Crypto(Crypto::Certificate);
                            c.push(W::LocalGet(1));
                            ("verify", "(Ljava/security/PublicKey;)V")
                        }
                        "getEncoded" | "getPublicKey" => {
                            target = Builtin::Crypto(Crypto::Certificate);
                            (name, desc)
                        }
                        "toString" => {
                            target = Builtin::Object;
                            (name, desc)
                        }
                        _ => {
                            if desc.starts_with("(L") {
                                c.push(W::LocalGet(1))
                            }
                            (name, desc)
                        }
                    };
                    c.push(W::Call(virtual_call(target, op, sig, l)?));
                    if name == "getVersion" {
                        c.extend([W::I32Const(1), W::I32Sub])
                    }
                }
            }
            c.push(W::Return);
            exceptions::close_catch(c);
            c.push(W::LocalSet(failure));
            if cmp {
                c.extend([
                    W::LocalGet(failure),
                    W::RefTestNonNull(HeapType::Concrete(
                        l.classes.load_builtin(Builtin::LegacyCert(Failure)),
                    )),
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ])
            } else {
                for (modern, legacy) in [
                    (Crypto::CertificateExpired, Expired),
                    (Crypto::CertificateNotYetValid, NotValid),
                    (Crypto::CertificateEncodingException, Encoding),
                    (Crypto::CertificateParsingException, Parsing),
                    (Crypto::CertificateException, Failure),
                ] {
                    c.extend([
                        W::LocalGet(failure),
                        W::RefTestNonNull(HeapType::Concrete(
                            l.classes.load_builtin(Builtin::Crypto(modern)),
                        )),
                        W::If(BlockType::Empty),
                    ]);
                    c.extend(exceptions::new_throwable(
                        l.exception(Builtin::LegacyCert(legacy)),
                        W::LocalGet(failure),
                        NIL,
                        true,
                    ));
                    c.extend([W::Throw(exceptions::TAG), W::End]);
                }
            }
            c.extend([W::LocalGet(failure), W::Throw(exceptions::TAG)]);
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
