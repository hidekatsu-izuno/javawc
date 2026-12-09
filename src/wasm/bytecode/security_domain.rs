//! Code provenance for class mirrors and explicit CodeSource values.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{FINAL, PUBLIC};

use super::{
    Body,
    documents::{field, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    resource,
};

pub(super) const MIRROR_DOMAIN: u32 = 7;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    ProtectionDomain,
    CodeSource,
}

impl Class {
    pub const ALL: [Self; 2] = [Self::ProtectionDomain, Self::CodeSource];

    pub fn name(self) -> &'static str {
        match self {
            Self::ProtectionDomain => "java/security/ProtectionDomain",
            Self::CodeSource => "java/security/CodeSource",
        }
    }

    pub fn builtin(self) -> Builtin {
        Builtin::SecurityDomain(self)
    }

    pub fn fields(self) -> &'static [ValType] {
        &[PAYLOAD, PAYLOAD]
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Field(u32),
    Principals,
    CertificateSource,
    Certificates,
    LocationHash,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::ProtectionDomain, "getCodeSource", "()Ljava/security/CodeSource;") => Self::Field(0),
        (Class::ProtectionDomain, "getClassLoader", "()Ljava/lang/ClassLoader;") => Self::Field(1),
        (Class::ProtectionDomain, "getPrincipals", "()[Ljava/security/Principal;") => Self::Principals,
        (Class::CodeSource, "getLocation", "()Ljava/net/URL;") => Self::Field(0),
        (Class::CodeSource, "<init>", "(Ljava/net/URL;[Ljava/security/cert/Certificate;)V") => Self::CertificateSource,
        (Class::CodeSource, "getCertificates", "()[Ljava/security/cert/Certificate;") => Self::Certificates,
        (Class::CodeSource, "hashCode", "()I") => Self::LocationHash,
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::CertificateSource | Self::LocationHash) {
                0
            } else {
                FINAL
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        match self {
            Self::Field(index) => field(class, index, 0, &mut code),
            Self::Principals => {
                let principals = linker.classes.load("[Ljava/security/Principal;")?;
                code.extend([W::I32Const(0), W::ArrayNewDefault(principals)]);
            }
            Self::CertificateSource => {
                let certificates = linker.classes.load("[Ljava/security/cert/Certificate;")?;
                let owner = HeapType::Concrete(class);
                code.extend([
                    W::LocalGet(0),
                    W::RefCastNonNull(owner),
                    W::LocalGet(1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: 0,
                    },
                    W::LocalGet(0),
                    W::RefCastNonNull(owner),
                    W::LocalGet(2),
                ]);
                copy_certificates(certificates, 3, &mut code);
                code.push(W::StructSet {
                    struct_type_index: class,
                    field_index: 1,
                });
                locals.extend([PAYLOAD; 2]);
            }
            Self::Certificates => {
                let certificates = linker.classes.load("[Ljava/security/cert/Certificate;")?;
                field(class, 1, 0, &mut code);
                copy_certificates(certificates, 1, &mut code);
                locals.extend([PAYLOAD; 2]);
            }
            Self::LocationHash => {
                let hash = virtual_call(Builtin::Url, "hashCode", "()I", linker)?;
                field(class, 0, 0, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                    W::LocalGet(1),
                    W::Call(hash),
                    W::End,
                ]);
                locals.push(PAYLOAD);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn copy_certificates(array: u32, local: u32, code: &mut Vec<W<'static>>) {
    let heap = HeapType::Concrete(array);
    code.extend([
        W::LocalTee(local),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(local),
        W::RefCastNonNull(heap),
        W::ArrayLen,
        W::ArrayNewDefault(array),
        W::LocalTee(local + 1),
        W::RefCastNonNull(heap),
    ]);
    // The original array is kept in the caller-supplied scratch local.
    code.extend([
        W::I32Const(0),
        W::LocalGet(local),
        W::RefCastNonNull(heap),
        W::I32Const(0),
        W::LocalGet(local),
        W::RefCastNonNull(heap),
        W::ArrayLen,
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(local + 1),
        W::End,
    ]);
}

pub(super) fn domain_fields<R: Read + Seek>(
    scope: u8,
    location: Option<&str>,
    linker: &mut Linker<R>,
) -> Vec<W<'static>> {
    let mut code = Vec::new();
    if let Some(location) = location {
        resource::location_url(location, linker, &mut code);
        code.extend([
            W::RefNull(NULL_REF),
            W::StructNew(linker.builtin_instance(Class::CodeSource.builtin())),
        ]);
    } else {
        code.push(W::RefNull(NULL_REF));
    }
    if scope == 0 {
        code.push(W::RefNull(NULL_REF));
    } else {
        code.push(W::Call(linker.loader(scope)));
    }
    code
}
