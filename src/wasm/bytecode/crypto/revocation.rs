//! PKIXRevocationChecker configuration for application-provided checkers.
//! Configuration is replaced atomically. No mutable collection or response
//! bytes escape, so an Object.clone snapshot may safely share these fields.
use super::{
    Builtin, Class, Linker, PAYLOAD, clone_array, field, nonnull, set_field, virtual_call,
};
use crate::java::classfile::{ABSTRACT, BRIDGE, FINAL, PROTECTED, PUBLIC, STATIC, SYNTHETIC};
use crate::wasm::bytecode::{
    collections::{self, Class as C},
    enums,
    instant::static_call,
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

const CHECKER: &str = "()Ljava/security/cert/CertPathChecker;";
const URI: u32 = 0;
const CERT: u32 = 1;
const EXTENSIONS: u32 = 2;
const OPTIONS: u32 = 3;
const RESPONSES: u32 = 4;
const COLLECTIONS: Builtin = Builtin::Collections(C::Collections);
const OPTION: Builtin = Builtin::Crypto(Class::PkixRevocationOption);

#[derive(Clone, Copy)]
pub(super) enum Method {
    Delegate(Class),
    Unsupported,
    Factory,
    Start,
    Forward,
    Supported,
    Failures,
    Check,
    Init,
    Get(u32),
    Set(u32),
    Snapshot(bool),
    Responses(bool),
    SoftFailures,
    Clone(bool),
    Values,
    ValueOf,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::CertPathBuilder | Class::CertPathValidator, "getRevocationChecker", CHECKER) => Self::Delegate(class),
        (Class::CertPathBuilderSpi | Class::CertPathValidatorSpi, "engineGetRevocationChecker", CHECKER) => Self::Unsupported,
        (Class::PkixBuilderSpi | Class::PkixValidatorSpi, "engineGetRevocationChecker", CHECKER) => Self::Factory,
        (Class::ProviderRevocationChecker, "init", "(Z)V") => Self::Start,
        (Class::ProviderRevocationChecker, "isForwardCheckingSupported", "()Z") => Self::Forward,
        (Class::ProviderRevocationChecker, "getSupportedExtensions", "()Ljava/util/Set;") => Self::Supported,
        (Class::ProviderRevocationChecker, "getSoftFailExceptions", "()Ljava/util/List;") => Self::Failures,
        (Class::ProviderRevocationChecker, "check", "(Ljava/security/cert/Certificate;Ljava/util/Collection;)V") => Self::Check,
        (Class::PkixRevocationChecker | Class::ProviderRevocationChecker, "<init>", "()V") => Self::Init,
        (Class::PkixRevocationChecker, "getOcspResponder", "()Ljava/net/URI;") => Self::Get(URI),
        (Class::PkixRevocationChecker, "setOcspResponder", "(Ljava/net/URI;)V") => Self::Set(URI),
        (Class::PkixRevocationChecker, "getOcspResponderCert", "()Ljava/security/cert/X509Certificate;") => Self::Get(CERT),
        (Class::PkixRevocationChecker, "setOcspResponderCert", "(Ljava/security/cert/X509Certificate;)V") => Self::Set(CERT),
        (Class::PkixRevocationChecker, "getOcspExtensions", "()Ljava/util/List;") => Self::Get(EXTENSIONS),
        (Class::PkixRevocationChecker, "setOcspExtensions", "(Ljava/util/List;)V") => Self::Snapshot(false),
        (Class::PkixRevocationChecker, "getOptions", "()Ljava/util/Set;") => Self::Get(OPTIONS),
        (Class::PkixRevocationChecker, "setOptions", "(Ljava/util/Set;)V") => Self::Snapshot(true),
        (Class::PkixRevocationChecker, "getOcspResponses", "()Ljava/util/Map;") => Self::Responses(false),
        (Class::PkixRevocationChecker, "setOcspResponses", "(Ljava/util/Map;)V") => Self::Responses(true),
        (Class::PkixRevocationChecker, "getSoftFailExceptions", "()Ljava/util/List;") => Self::SoftFailures,
        (Class::PkixRevocationChecker, "clone", "()Ljava/security/cert/PKIXRevocationChecker;") => Self::Clone(false),
        (Class::PkixRevocationChecker, "clone", "()Ljava/lang/Object;") => Self::Clone(true),
        (Class::PkixRevocationOption, "values", "()[Ljava/security/cert/PKIXRevocationChecker$Option;") => Self::Values,
        (Class::PkixRevocationOption, "valueOf", "(Ljava/lang/String;)Ljava/security/cert/PKIXRevocationChecker$Option;") => Self::ValueOf,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Delegate(_) => PUBLIC | FINAL,
            Self::Init => PROTECTED,
            Self::SoftFailures => PUBLIC | ABSTRACT,
            Self::Values | Self::ValueOf => PUBLIC | STATIC,
            Self::Clone(true) => PUBLIC | BRIDGE | SYNTHETIC,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        use W::*;
        match self {
            Self::Delegate(owner) => {
                field(class, 2, 0, c);
                let spi = if owner == Class::CertPathBuilder {
                    Class::CertPathBuilderSpi
                } else {
                    Class::CertPathValidatorSpi
                };
                c.push(Call(virtual_call(
                    Builtin::Crypto(spi),
                    "engineGetRevocationChecker",
                    CHECKER,
                    l,
                )?));
            }
            Self::Unsupported => c.extend(crate::wasm::bytecode::exceptions::throw_new(
                l.exception(Builtin::UnsupportedOperationException),
            )),
            Self::Factory => {
                let (ty, init) = collections::constructor(
                    class,
                    Builtin::Crypto(Class::ProviderRevocationChecker),
                    "()V",
                    l,
                )?;
                c.extend([StructNewDefault(ty), LocalTee(1), Call(init), LocalGet(1)]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Forward => c.push(I32Const(0)),
            Self::Supported => c.push(RefNull(crate::wasm::bytecode::link::NULL_REF)),
            Self::Failures => c.push(Call(static_call(
                class,
                COLLECTIONS,
                "emptyList",
                "()Ljava/util/List;",
                l,
            )?)),
            Self::Start | Self::Check => {
                // CertPathValidatorException adds path, index and reason fields.
                // Run its constructor even when no validation context exists.
                let (ty, init) = collections::constructor(
                    class,
                    Builtin::Crypto(Class::CertPathValidatorError),
                    "(Ljava/lang/String;)V",
                    l,
                )?;
                let (local, message) = if matches!(self, Self::Start) {
                    c.extend([LocalGet(1), If(BlockType::Empty)]);
                    (2, "forward checking not supported")
                } else {
                    (3, "Could not determine revocation status")
                };
                c.extend([
                    StructNewDefault(ty),
                    LocalTee(local),
                    Call(crate::wasm::bytecode::concat::word(message, l)),
                    Call(init),
                    LocalGet(local),
                    Throw(crate::wasm::bytecode::exceptions::TAG),
                ]);
                if matches!(self, Self::Start) {
                    c.push(End);
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::Init => {
                for (slot, name, desc) in [
                    (EXTENSIONS, "emptyList", "()Ljava/util/List;"),
                    (OPTIONS, "emptySet", "()Ljava/util/Set;"),
                ] {
                    set_field(
                        class,
                        slot,
                        [Call(static_call(class, COLLECTIONS, name, desc, l)?)],
                        c,
                    );
                }
            }
            Self::Get(slot) => field(class, slot, 0, c),
            Self::Set(slot) => set_field(class, slot, [LocalGet(1)], c),
            Self::SoftFailures => c.push(Unreachable),
            Self::Clone(false) => c.extend([LocalGet(0), Call(l.object_clone())]),
            Self::Clone(true) => c.extend([
                LocalGet(0),
                Call(virtual_call(
                    Builtin::Crypto(Class::PkixRevocationChecker),
                    "clone",
                    "()Ljava/security/cert/PKIXRevocationChecker;",
                    l,
                )?),
            ]),
            Self::Values => enums::values(OPTION, l, c)?,
            Self::ValueOf => enums::value_of(OPTION, l, c),
            Self::Snapshot(set) => {
                let (slot, kind, empty, getter, wrap, desc) = if set {
                    (
                        OPTIONS,
                        C::HashSet,
                        "emptySet",
                        "()Ljava/util/Set;",
                        "unmodifiableSet",
                        "(Ljava/util/Set;)Ljava/util/Set;",
                    )
                } else {
                    (
                        EXTENSIONS,
                        C::ArrayList,
                        "emptyList",
                        "()Ljava/util/List;",
                        "unmodifiableList",
                        "(Ljava/util/List;)Ljava/util/List;",
                    )
                };
                let (ty, init) = collections::constructor(
                    class,
                    Builtin::Collections(kind),
                    "(Ljava/util/Collection;)V",
                    l,
                )?;
                c.extend([
                    LocalGet(1),
                    RefIsNull,
                    If(BlockType::Result(PAYLOAD)),
                    Call(static_call(class, COLLECTIONS, empty, getter, l)?),
                    Else,
                    StructNewDefault(ty),
                    LocalTee(2),
                    LocalGet(1),
                    Call(init),
                    LocalGet(2),
                    Call(static_call(class, COLLECTIONS, wrap, desc, l)?),
                    End,
                    LocalSet(2),
                ]);
                set_field(class, slot, [LocalGet(2)], c);
                return Ok(vec![PAYLOAD]);
            }
            Self::Responses(set) => return responses(set, class, l, c),
        }
        Ok(vec![])
    }
}

fn responses<R: Read + Seek>(
    set: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use W::*;
    let source = 1;
    let result = 2;
    let iter = 3;
    let entry = 4;
    let bytes = 5;
    let copy = 6;
    let length = 7;
    if !set {
        field(class, RESPONSES, 0, c);
        c.push(LocalSet(source));
    }
    let map = Builtin::Collections(C::Map);
    let iterator = Builtin::Collections(C::Iterator);
    let pair = Builtin::Collections(C::MapEntry);
    let (ty, init) = collections::constructor(class, Builtin::Collections(C::HashMap), "()V", l)?;
    c.extend([
        StructNewDefault(ty),
        LocalTee(result),
        Call(init),
        LocalGet(source),
        RefIsNull,
        I32Eqz,
        If(BlockType::Empty),
        LocalGet(source),
        Call(virtual_call(map, "entrySet", "()Ljava/util/Set;", l)?),
        Call(virtual_call(
            Builtin::Collections(C::Set),
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        LocalSet(iter),
        Block(BlockType::Empty),
        Loop(BlockType::Empty),
        LocalGet(iter),
        Call(virtual_call(iterator, "hasNext", "()Z", l)?),
        I32Eqz,
        BrIf(1),
        LocalGet(iter),
        Call(virtual_call(iterator, "next", "()Ljava/lang/Object;", l)?),
        LocalTee(entry),
        Call(virtual_call(pair, "getValue", "()Ljava/lang/Object;", l)?),
        LocalSet(bytes),
    ]);
    nonnull(bytes, l, c);
    clone_array(l.classes.load("[B")?, bytes, copy, length, false, c);
    c.extend([
        LocalGet(result),
        LocalGet(entry),
        Call(virtual_call(pair, "getKey", "()Ljava/lang/Object;", l)?),
        LocalGet(copy),
        Call(virtual_call(
            map,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        Drop,
        Br(0),
        End,
        End,
        End,
    ]);
    if set {
        set_field(class, RESPONSES, [LocalGet(result)], c);
    } else {
        c.push(LocalGet(result));
    }
    let mut locals = vec![PAYLOAD; 6 - usize::from(set)];
    locals.push(ValType::I32);
    Ok(locals)
}
