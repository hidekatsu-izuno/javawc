//! PKIX policy settings kept in Java-visible objects.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, MethodRef, PUBLIC};
use crate::wasm::bytecode::{
    collections::{self, Class as Collection},
    documents::virtual_call,
    instant::static_call,
    link::NULL_REF,
};

use super::{Builtin, Class, Linker, PAYLOAD, STRING, cast, cert_path::fail, field, set_field};

const ANCHORS: u32 = 0;
const POLICIES: u32 = 1;
const DATE: u32 = 2;
const PROVIDER: u32 = 3;
const FLAGS: u32 = 4;
const STORES: u32 = 5;
const TARGET: u32 = 6;
const CHECKERS: u32 = 7;
const MAX_PATH: u32 = 8;
const CHECKER: Builtin = Builtin::Crypto(Class::PkixChecker);
const CHECK: &str = "(Ljava/security/cert/Certificate;Ljava/util/Collection;)V";

const REVOCATION: i32 = 1;
const EXPLICIT_POLICY: i32 = 2;
const POLICY_MAPPING_INHIBITED: i32 = 4;
const ANY_POLICY_INHIBITED: i32 = 8;
const REJECT_QUALIFIERS: i32 = 16;

const SET: Builtin = Builtin::Collections(Collection::Set);
const COLLECTIONS: Builtin = Builtin::Collections(Collection::Collections);
const HASH_SET: Builtin = Builtin::Collections(Collection::HashSet);
const PARAMS: Builtin = Builtin::Crypto(Class::PkixParameters);
const LIST: Builtin = Builtin::Collections(Collection::List);
const ARRAY_LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const SELECTOR: Builtin = Builtin::Crypto(Class::CertSelector);
const ITERATOR: Builtin = Builtin::Collections(Collection::Iterator);
const SET_RESULT: &str = "()Ljava/util/Set;";
const SET_V: &str = "(Ljava/util/Set;)V";
const OBJECT_RESULT: &str = "()Ljava/lang/Object;";
const GET_LIST: &str = "()Ljava/util/List;";
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
];

#[derive(Clone, Copy)]
pub(super) enum Method {
    Abstract,
    CheckerInit,
    Check,
    CheckerClone,
    Checkers(bool),
    AddChecker,
    Init(bool),
    BuilderInit(bool),
    MaxPath(bool),
    Set(bool),
    Field(u32),
    SetProvider,
    Date(bool),
    Flag(i32, bool),
    SetStores,
    AddStore,
    GetStores,
    Target(bool),
    Clone(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::CertPathChecker | Class::PkixChecker, "init", "(Z)V") => Self::Abstract,
        (Class::CertPathChecker | Class::PkixChecker, "isForwardCheckingSupported", "()Z") => Self::Abstract,
        (Class::CertPathChecker, "check", "(Ljava/security/cert/Certificate;)V") => Self::Abstract,
        (Class::PkixChecker, "<init>", "()V") => Self::CheckerInit,
        (Class::PkixChecker, "getSupportedExtensions", SET_RESULT) => Self::Abstract,
        (Class::PkixChecker, "check", CHECK) => Self::Abstract,
        (Class::PkixChecker, "check", "(Ljava/security/cert/Certificate;)V") => Self::Check,
        (Class::PkixChecker, "clone", OBJECT_RESULT) => Self::CheckerClone,
        (Class::PkixParameters, "setCertPathCheckers", "(Ljava/util/List;)V") => Self::Checkers(true),
        (Class::PkixParameters, "getCertPathCheckers", GET_LIST) => Self::Checkers(false),
        (Class::PkixParameters, "addCertPathChecker", "(Ljava/security/cert/PKIXCertPathChecker;)V") => Self::AddChecker,
        (Class::PkixParameters, "<init>", SET_V) => Self::Init(false),
        (Class::PkixParameters, "<init>", "(Ljava/security/KeyStore;)V") => Self::Init(true),
        (Class::PkixBuilderParameters, "<init>", "(Ljava/util/Set;Ljava/security/cert/CertSelector;)V") => Self::BuilderInit(false),
        (Class::PkixBuilderParameters, "<init>", "(Ljava/security/KeyStore;Ljava/security/cert/CertSelector;)V") => Self::BuilderInit(true),
        (Class::PkixBuilderParameters, "getMaxPathLength", "()I") => Self::MaxPath(false),
        (Class::PkixBuilderParameters, "setMaxPathLength", "(I)V") => Self::MaxPath(true),
        (Class::PkixParameters, "setTrustAnchors" | "setInitialPolicies", SET_V) => Self::Set(name == "setTrustAnchors"),
        (Class::PkixParameters, "getTrustAnchors", SET_RESULT) => Self::Field(ANCHORS),
        (Class::PkixParameters, "getInitialPolicies", SET_RESULT) => Self::Field(POLICIES),
        (Class::PkixParameters, "getSigProvider", STRING) => Self::Field(PROVIDER),
        (Class::PkixParameters, "setSigProvider", "(Ljava/lang/String;)V") => Self::SetProvider,
        (Class::PkixParameters, "getDate", "()Ljava/util/Date;") => Self::Date(false),
        (Class::PkixParameters, "setDate", "(Ljava/util/Date;)V") => Self::Date(true),
        (Class::PkixParameters, "setCertStores", "(Ljava/util/List;)V") => Self::SetStores,
        (Class::PkixParameters, "addCertStore", "(Ljava/security/cert/CertStore;)V") => Self::AddStore,
        (Class::PkixParameters, "getCertStores", GET_LIST) => Self::GetStores,
        (Class::PkixParameters, "getTargetCertConstraints", "()Ljava/security/cert/CertSelector;") => Self::Target(false),
        (Class::PkixParameters, "setTargetCertConstraints", "(Ljava/security/cert/CertSelector;)V") => Self::Target(true),
        (Class::PkixParameters, "isRevocationEnabled", "()Z") => Self::Flag(REVOCATION, false),
        (Class::PkixParameters, "setRevocationEnabled", "(Z)V") => Self::Flag(REVOCATION, true),
        (Class::PkixParameters, "isExplicitPolicyRequired", "()Z") => Self::Flag(EXPLICIT_POLICY, false),
        (Class::PkixParameters, "setExplicitPolicyRequired", "(Z)V") => Self::Flag(EXPLICIT_POLICY, true),
        (Class::PkixParameters, "isPolicyMappingInhibited", "()Z") => Self::Flag(POLICY_MAPPING_INHIBITED, false),
        (Class::PkixParameters, "setPolicyMappingInhibited", "(Z)V") => Self::Flag(POLICY_MAPPING_INHIBITED, true),
        (Class::PkixParameters, "isAnyPolicyInhibited", "()Z") => Self::Flag(ANY_POLICY_INHIBITED, false),
        (Class::PkixParameters, "setAnyPolicyInhibited", "(Z)V") => Self::Flag(ANY_POLICY_INHIBITED, true),
        (Class::PkixParameters, "getPolicyQualifiersRejected", "()Z") => Self::Flag(REJECT_QUALIFIERS, false),
        (Class::PkixParameters, "setPolicyQualifiersRejected", "(Z)V") => Self::Flag(REJECT_QUALIFIERS, true),
        (Class::CertPathParameters, "clone", OBJECT_RESULT) => Self::Clone(true),
        (Class::PkixParameters, "clone", OBJECT_RESULT) => Self::Clone(false),
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::CheckerInit) {
            return crate::java::classfile::PROTECTED;
        }
        PUBLIC
            | if matches!(self, Self::Clone(true) | Self::Abstract) {
                ABSTRACT
            } else {
                0
            }
    }
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::CheckerInit => {}
            Self::CheckerClone => code.extend([W::LocalGet(0), W::Call(linker.object_clone())]),
            Self::Check => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(static_call(
                        class,
                        COLLECTIONS,
                        "emptySet",
                        SET_RESULT,
                        linker,
                    )?),
                    W::Call(virtual_call(CHECKER, "check", CHECK, linker)?),
                ]);
            }
            Self::AddChecker => {
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                field(class, CHECKERS, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(CHECKER, "clone", OBJECT_RESULT, linker)?),
                    W::Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", linker)?),
                    W::Drop,
                ]);
            }
            Self::Checkers(set) => {
                if !set {
                    field(class, CHECKERS, 0, code);
                    code.push(W::LocalSet(1));
                }
                clone_checkers(class, 1, 2, linker, code)?;
                if set {
                    set_field(class, CHECKERS, [W::LocalGet(2)], code);
                } else {
                    code.extend([
                        W::LocalGet(2),
                        W::Call(static_call(
                            class,
                            COLLECTIONS,
                            "unmodifiableList",
                            "(Ljava/util/List;)Ljava/util/List;",
                            linker,
                        )?),
                    ]);
                }
                return Ok(vec![PAYLOAD; if set { 3 } else { 4 }]);
            }
            Self::BuilderInit(from_store) => {
                let descriptor = if from_store {
                    "(Ljava/security/KeyStore;)V"
                } else {
                    SET_V
                };
                let parent = MethodRef {
                    class: PARAMS.name().into(),
                    name: "<init>".into(),
                    descriptor: descriptor.into(),
                };
                let owner = linker.classes.load_builtin(PARAMS);
                let init = linker
                    .construct(class, &parent, owner, class)?
                    .context("missing PKIXParameters constructor")?;
                let set_target = virtual_call(
                    PARAMS,
                    "setTargetCertConstraints",
                    "(Ljava/security/cert/CertSelector;)V",
                    linker,
                )?;
                code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(init)]);
                set_field(class, MAX_PATH, [W::I32Const(5)], code);
                code.extend([W::LocalGet(0), W::LocalGet(2), W::Call(set_target)]);
            }
            Self::MaxPath(false) => field(class, MAX_PATH, 0, code),
            Self::MaxPath(true) => {
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(-1),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                ]);
                fail(
                    Builtin::IllegalArgumentException,
                    "the maximum path length parameter can not be less than -1",
                    linker,
                    code,
                );
                code.push(W::End);
                set_field(class, MAX_PATH, [W::LocalGet(1)], code);
            }
            Self::Init(from_store) => {
                let empty = static_call(class, COLLECTIONS, "emptySet", SET_RESULT, linker)?;
                set_field(class, POLICIES, [W::Call(empty)], code);
                set_field(
                    class,
                    FLAGS,
                    [W::I32Const(REVOCATION | REJECT_QUALIFIERS)],
                    code,
                );
                code.extend([W::LocalGet(0), cast(class)]);
                copy_stores(class, None, 2, linker, code)?;
                code.push(W::StructSet {
                    struct_type_index: class,
                    field_index: STORES,
                });
                copy_stores(class, None, 2, linker, code)?;
                code.push(W::Drop);
                set_field(class, CHECKERS, [W::LocalGet(2)], code);
                if from_store {
                    return from_key_store(class, linker, code);
                }
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(PARAMS, "setTrustAnchors", SET_V, linker)?),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Set(anchors) => return set_copy(class, anchors, linker, code),
            Self::Field(slot) => field(class, slot, 0, code),
            Self::SetProvider => set_field(class, PROVIDER, [W::LocalGet(1)], code),
            Self::Date(modify) => return date(class, modify, linker, code),
            Self::SetStores => return set_stores(class, linker, code),
            Self::AddStore => {
                let add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", linker)?;
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                field(class, STORES, 0, code);
                code.extend([W::LocalGet(1), W::Call(add), W::Drop, W::End]);
            }
            Self::GetStores => {
                let wrap = static_call(
                    class,
                    COLLECTIONS,
                    "unmodifiableList",
                    "(Ljava/util/List;)Ljava/util/List;",
                    linker,
                )?;
                field(class, STORES, 0, code);
                code.push(W::LocalSet(1));
                copy_stores(class, Some(1), 2, linker, code)?;
                code.push(W::Call(wrap));
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Target(modify) => return target(class, modify, linker, code),
            Self::Flag(mask, true) => {
                code.extend([W::LocalGet(0), cast(class)]);
                field(class, FLAGS, 0, code);
                code.extend([
                    W::I32Const(!mask),
                    W::I32And,
                    W::I32Const(mask),
                    W::I32Const(0),
                    W::LocalGet(1),
                    W::Select,
                    W::I32Or,
                    W::StructSet {
                        struct_type_index: class,
                        field_index: FLAGS,
                    },
                ]);
            }
            Self::Flag(mask, false) => {
                field(class, FLAGS, 0, code);
                code.extend([W::I32Const(mask), W::I32And, W::I32Const(0), W::I32Ne]);
            }
            Self::Clone(true) => code.push(W::Unreachable),
            Self::Clone(false) => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.object_clone()),
                    W::LocalTee(1),
                    cast(class),
                ]);
                field(class, STORES, 0, code);
                code.push(W::LocalSet(2));
                copy_stores(class, Some(2), 3, linker, code)?;
                code.extend([W::StructSet {
                    struct_type_index: class,
                    field_index: STORES,
                }]);
                field(class, CHECKERS, 0, code);
                code.push(W::LocalSet(2));
                clone_checkers(class, 2, 3, linker, code)?;
                code.extend([
                    W::LocalGet(1),
                    cast(class),
                    W::LocalGet(3),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: CHECKERS,
                    },
                    W::LocalGet(1),
                ]);
                return Ok(vec![PAYLOAD; 5]);
            }
        }
        Ok(Vec::new())
    }
}

fn copy_stores<R: Read + Seek>(
    class: u32,
    stores: Option<u32>,
    temporary: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let descriptor = if stores.is_some() {
        "(Ljava/util/Collection;)V"
    } else {
        "()V"
    };
    let (list, init) = collections::constructor(class, ARRAY_LIST, descriptor, linker)?;
    code.extend([
        W::StructNewDefault(list),
        W::LocalTee(temporary),
        W::LocalGet(temporary),
    ]);
    code.extend(stores.map(W::LocalGet));
    code.push(W::Call(init));
    Ok(())
}

fn set_stores<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let store = linker
        .classes
        .load_builtin(Builtin::Crypto(Class::CertStore));
    let iterator = virtual_call(LIST, "iterator", "()Ljava/util/Iterator;", linker)?;
    let has_next = virtual_call(ITERATOR, "hasNext", "()Z", linker)?;
    let next = virtual_call(ITERATOR, "next", OBJECT_RESULT, linker)?;
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    copy_stores(class, None, 2, linker, code)?;
    code.extend([
        W::Else,
        W::LocalGet(1),
        W::Call(iterator),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(2),
        W::Call(next),
        W::RefTestNonNull(HeapType::Concrete(store)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    fail(
        Builtin::ClassCastException,
        "all elements of list must be of type java.security.cert.CertStore",
        linker,
        code,
    );
    code.extend([W::End, W::Br(0), W::End, W::End]);
    copy_stores(class, Some(1), 2, linker, code)?;
    code.extend([
        W::End,
        W::StructSet {
            struct_type_index: class,
            field_index: STORES,
        },
    ]);
    Ok(vec![PAYLOAD])
}

fn target<R: Read + Seek>(
    class: u32,
    modify: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let clone = virtual_call(SELECTOR, "clone", OBJECT_RESULT, linker)?;
    let selector = linker.classes.load_builtin(SELECTOR);
    if modify {
        code.extend([W::LocalGet(0), cast(class)]);
    } else {
        field(class, TARGET, 0, code);
        code.push(W::LocalSet(1));
    }
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(1),
        W::Call(clone),
    ]);
    linker.checked_cast(selector, 1, code);
    code.push(W::End);
    if modify {
        code.push(W::StructSet {
            struct_type_index: class,
            field_index: TARGET,
        });
        return Ok(Vec::new());
    }
    Ok(vec![PAYLOAD])
}

fn date<R: Read + Seek>(
    class: u32,
    modify: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let clone = virtual_call(Builtin::Date, "clone", OBJECT_RESULT, linker)?;
    let date = linker.classes.load_builtin(Builtin::Date);
    if !modify {
        field(class, DATE, 0, code);
        code.push(W::LocalSet(1));
    }
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    // Setting a null date leaves the current PKIX validation date in place.
    if !modify {
        code.push(W::RefNull(NULL_REF));
    }
    code.extend([W::Return, W::End]);
    if modify {
        code.extend([W::LocalGet(0), cast(class)]);
    }
    code.extend([W::LocalGet(1), W::Call(clone)]);
    linker.checked_cast(date, if modify { 2 } else { 1 }, code);
    if modify {
        code.push(W::StructSet {
            struct_type_index: class,
            field_index: DATE,
        });
    }
    Ok(vec![PAYLOAD])
}

fn set_copy<R: Read + Seek>(
    caller: u32,
    anchors: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITER: u32 = 2;
    const COPY: u32 = 3;
    const ITERATOR: Builtin = Builtin::Collections(Collection::Iterator);
    let (slot, element) = if anchors {
        (ANCHORS, Builtin::Crypto(Class::TrustAnchor))
    } else {
        (POLICIES, Builtin::String)
    };
    let element_class = linker.classes.load_builtin(element);
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    if anchors {
        fail(
            Builtin::NullPointerException,
            "the trustAnchors parameters must be non-null",
            linker,
            code,
        );
    } else {
        let empty = static_call(caller, COLLECTIONS, "emptySet", SET_RESULT, linker)?;
        set_field(caller, slot, [W::Call(empty)], code);
        code.push(W::Return);
    }
    code.push(W::End);
    if anchors {
        let empty = virtual_call(SET, "isEmpty", "()Z", linker)?;
        code.extend([W::LocalGet(1), W::Call(empty), W::If(BlockType::Empty)]);
        fail(
            Builtin::Crypto(Class::InvalidParameters),
            "the trustAnchors parameter must be non-empty",
            linker,
            code,
        );
        code.push(W::End);
    }
    let iterator = virtual_call(SET, "iterator", "()Ljava/util/Iterator;", linker)?;
    let has_next = virtual_call(ITERATOR, "hasNext", "()Z", linker)?;
    let next = virtual_call(ITERATOR, "next", OBJECT_RESULT, linker)?;
    code.extend([
        W::LocalGet(1),
        W::Call(iterator),
        W::LocalSet(ITER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(next),
        W::RefTestNonNull(HeapType::Concrete(element_class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let message = if anchors {
        "all elements of set must be of type java.security.cert.TrustAnchor"
    } else {
        "all elements of set must be of type java.lang.String"
    };
    fail(Builtin::ClassCastException, message, linker, code);
    code.extend([W::End, W::Br(0), W::End, W::End]);
    let (set, init) = collections::constructor(
        caller,
        Builtin::Collections(Collection::HashSet),
        "(Ljava/util/Collection;)V",
        linker,
    )?;
    let unmodifiable = static_call(
        caller,
        COLLECTIONS,
        "unmodifiableSet",
        "(Ljava/util/Set;)Ljava/util/Set;",
        linker,
    )?;
    code.extend([
        W::StructNewDefault(set),
        W::LocalTee(COPY),
        W::LocalGet(1),
        W::Call(init),
    ]);
    set_field(
        caller,
        slot,
        [W::LocalGet(COPY), W::Call(unmodifiable)],
        code,
    );
    Ok(vec![PAYLOAD; 2])
}

fn from_key_store<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const STORE: Builtin = Builtin::Crypto(Class::KeyStore);
    const ENUM: Builtin = Builtin::Collections(Collection::Enumeration);
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    fail(
        Builtin::NullPointerException,
        "the keystore parameter must be non-null",
        linker,
        code,
    );
    code.push(W::End);
    let (set, init) = collections::constructor(caller, HASH_SET, "()V", linker)?;
    let aliases = virtual_call(STORE, "aliases", "()Ljava/util/Enumeration;", linker)?;
    let more = virtual_call(ENUM, "hasMoreElements", "()Z", linker)?;
    let next = virtual_call(ENUM, "nextElement", OBJECT_RESULT, linker)?;
    let entry = virtual_call(STORE, "isCertificateEntry", "(Ljava/lang/String;)Z", linker)?;
    let cert = virtual_call(
        STORE,
        "getCertificate",
        "(Ljava/lang/String;)Ljava/security/cert/Certificate;",
        linker,
    )?;
    let add = virtual_call(HASH_SET, "add", "(Ljava/lang/Object;)Z", linker)?;
    let set_anchors = virtual_call(PARAMS, "setTrustAnchors", SET_V, linker)?;
    let x509 = super::instance(Class::X509Certificate, linker);
    let anchor = super::instance(Class::TrustAnchor, linker);
    const LIST: u32 = 2;
    const ALIASES: u32 = 3;
    const ALIAS: u32 = 4;
    const CERT: u32 = 5;
    code.extend([
        W::StructNewDefault(set),
        W::LocalTee(LIST),
        W::Call(init),
        W::LocalGet(1),
        W::Call(aliases),
        W::LocalSet(ALIASES),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ALIASES),
        W::Call(more),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ALIASES),
        W::Call(next),
        W::LocalSet(ALIAS),
        W::LocalGet(1),
        W::LocalGet(ALIAS),
        W::Call(entry),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(ALIAS),
        W::Call(cert),
        W::LocalTee(CERT),
        W::RefTestNonNull(HeapType::Concrete(x509)),
        W::If(BlockType::Empty),
        W::LocalGet(LIST),
        W::LocalGet(CERT),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(anchor),
        W::Call(add),
        W::Drop,
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        W::LocalGet(LIST),
        W::Call(set_anchors),
    ]);
    Ok(vec![PAYLOAD; 4])
}

// Snapshot every checker, including when parameters are cloned by the builder.
fn clone_checkers<R: Read + Seek>(
    class: u32,
    source: u32,
    list: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use W::*;
    let iter = list + 1;
    let value = list + 2;
    let checker = l.classes.load_builtin(CHECKER);
    copy_stores(class, None, list, l, c)?;
    c.extend([
        Drop,
        LocalGet(source),
        RefIsNull,
        I32Eqz,
        If(BlockType::Empty),
        LocalGet(source),
        Call(virtual_call(LIST, "iterator", "()Ljava/util/Iterator;", l)?),
        LocalSet(iter),
        Block(BlockType::Empty),
        Loop(BlockType::Empty),
        LocalGet(iter),
        Call(virtual_call(ITERATOR, "hasNext", "()Z", l)?),
        I32Eqz,
        BrIf(1),
        LocalGet(iter),
        Call(virtual_call(ITERATOR, "next", OBJECT_RESULT, l)?),
        LocalSet(value),
    ]);
    super::nonnull(value, l, c);
    c.extend([
        LocalGet(value),
        RefTestNonNull(HeapType::Concrete(checker)),
        I32Eqz,
    ]);
    super::fail_if(Builtin::ClassCastException, l, c);
    c.extend([
        LocalGet(list),
        LocalGet(value),
        Call(virtual_call(CHECKER, "clone", OBJECT_RESULT, l)?),
        Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?),
        Drop,
        Br(0),
        End,
        End,
        End,
    ]);
    Ok(())
}
