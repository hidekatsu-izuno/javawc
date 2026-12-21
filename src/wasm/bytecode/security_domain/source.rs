//! Certificate and signer views of explicit code sources.

mod location;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{FINAL, PUBLIC};
use crate::wasm::bytecode::{
    arrays::Helper as ArrayHelper,
    collections::{self, Class as Collection},
    crypto::{self, cert_path},
    documents::throw,
    instant::static_call,
};

use super::{Builtin, Class, Linker, NULL_REF, PAYLOAD, field, virtual_call};

const LOCATION: u32 = 0;
const CERTS: u32 = 1;
const SIGNERS: u32 = 2;
const X509: Builtin = Builtin::Crypto(crypto::Class::X509Certificate);
const ARRAY_LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const PATH: Builtin = Builtin::Crypto(crypto::Class::CertPath);
const CERT_ARRAY: &str = "[Ljava/security/cert/Certificate;";
const SIGNER_ARRAY: &str = "[Ljava/security/CodeSigner;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Read(bool),
    Compare { exact: bool },
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::CodeSource, "<init>", "(Ljava/net/URL;[Ljava/security/cert/Certificate;)V") => Self::Init(false),
        (Class::CodeSource, "<init>", "(Ljava/net/URL;[Ljava/security/CodeSigner;)V") => Self::Init(true),
        (Class::CodeSource, "getCertificates", "()[Ljava/security/cert/Certificate;") => Self::Read(false),
        (Class::CodeSource, "getCodeSigners", "()[Ljava/security/CodeSigner;") => Self::Read(true),
        (Class::CodeSource, "equals", "(Ljava/lang/Object;)Z") => Self::Compare { exact: true },
        (Class::CodeSource, "implies", "(Ljava/security/CodeSource;)Z") => Self::Compare { exact: false },
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Read(_)) {
                FINAL
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let signers = match self {
            Self::Init(signers) | Self::Read(signers) => signers,
            Self::Compare { exact } => return compare(class, exact, linker, code),
        };
        let (slot, other, descriptor) = if signers {
            (SIGNERS, CERTS, SIGNER_ARRAY)
        } else {
            (CERTS, SIGNERS, CERT_ARRAY)
        };
        let target = linker.classes.load(descriptor)?;
        if matches!(self, Self::Init(_)) {
            store(class, LOCATION, 1, code);
            code.extend([W::LocalGet(0), cast(class), W::LocalGet(2)]);
            clone_array(3, linker, code);
            code.push(W::StructSet {
                struct_type_index: class,
                field_index: slot,
            });
            return Ok(vec![PAYLOAD]);
        }

        const OUTPUT: u32 = 1;
        field(class, slot, 0, code);
        code.extend([W::LocalTee(OUTPUT), W::RefIsNull, W::If(BlockType::Empty)]);
        field(class, other, 0, code);
        code.extend([
            W::LocalTee(INPUT),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        if signers {
            signers_from_certificates(class, target, linker, code)?;
        } else {
            certificates_from_signers(class, target, linker, code)?;
        }
        code.push(W::LocalSet(OUTPUT));
        store(class, slot, OUTPUT, code);
        code.extend([W::End, W::End, W::LocalGet(OUTPUT)]);
        clone_array(OUTPUT, linker, code);
        Ok(vec![
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            ValType::I32,
        ])
    }
}

const INPUT: u32 = 3;
const LIST: u32 = 4;
const CHAIN: u32 = 5;
const CERT: u32 = 6;
const CURSOR: u32 = 7;
const LENGTH: u32 = 8;

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

pub(super) fn clone_array<R: Read + Seek>(slot: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalTee(slot),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(slot),
        W::Call(linker.array_helper(ArrayHelper::Clone)),
        W::End,
    ]);
}

fn store(class: u32, field_index: u32, value: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(value),
        W::StructSet {
            struct_type_index: class,
            field_index,
        },
    ]);
}

fn list(class: u32, init: u32, local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(local),
        W::Call(init),
    ]);
}

fn input_length(array: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Const(0),
        W::LocalSet(CURSOR),
        W::LocalGet(INPUT),
        cast(array),
        W::ArrayLen,
        W::LocalSet(LENGTH),
    ]);
}

fn next_element(array: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(INPUT),
        cast(array),
        W::LocalGet(CURSOR),
        W::ArrayGet(array),
    ]);
}

fn step(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(CURSOR),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(CURSOR),
    ]);
}

fn emit_array<R: Read + Seek>(
    target: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let to_array = virtual_call(
        ARRAY_LIST,
        "toArray",
        "([Ljava/lang/Object;)[Ljava/lang/Object;",
        linker,
    )?;
    code.extend([
        W::LocalGet(LIST),
        W::I32Const(0),
        W::ArrayNewDefault(target),
        W::Call(to_array),
    ]);
    Ok(())
}

fn certificates_from_signers<R: Read + Seek>(
    caller: u32,
    target: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load(SIGNER_ARRAY)?;
    let (array_list, init) = collections::constructor(caller, ARRAY_LIST, "()V", linker)?;
    let path = virtual_call(
        Class::CodeSigner.builtin(),
        "getSignerCertPath",
        "()Ljava/security/cert/CertPath;",
        linker,
    )?;
    let certificates = virtual_call(PATH, "getCertificates", "()Ljava/util/List;", linker)?;
    let add_all = virtual_call(ARRAY_LIST, "addAll", "(Ljava/util/Collection;)Z", linker)?;
    list(array_list, init, LIST, code);
    input_length(array, code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(LIST),
    ]);
    next_element(array, code);
    code.extend([
        W::Call(path),
        W::Call(certificates),
        W::Call(add_all),
        W::Drop,
    ]);
    step(code);
    code.extend([W::Br(0), W::End, W::End]);
    emit_array(target, linker, code)
}

fn signers_from_certificates<R: Read + Seek>(
    caller: u32,
    target: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.reference_array().expect("reference array");
    let x509 = HeapType::Concrete(linker.builtin_instance(X509));
    let signer = linker.builtin_instance(Class::CodeSigner.builtin());
    let (array_list, init) = collections::constructor(caller, ARRAY_LIST, "()V", linker)?;
    let add = virtual_call(ARRAY_LIST, "add", "(Ljava/lang/Object;)Z", linker)?;
    let constraints = virtual_call(X509, "getBasicConstraints", "()I", linker)?;
    input_length(array, code);
    code.extend([W::LocalGet(LENGTH), W::I32Eqz, W::If(BlockType::Empty)]);
    throw(Builtin::NullPointerException, linker, code);
    code.push(W::End);
    list(array_list, init, LIST, code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
    ]);
    list(array_list, init, CHAIN, code);
    next_element(array, code);
    code.extend([
        W::LocalTee(CERT),
        W::RefTestNonNull(x509),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::NullPointerException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(CHAIN),
        W::LocalGet(CERT),
        W::Call(add),
        W::Drop,
    ]);
    step(code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
    ]);
    next_element(array, code);
    code.extend([
        W::LocalTee(CERT),
        W::RefTestNonNull(x509),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(CERT),
        W::Call(constraints),
        W::I32Const(-1),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(CHAIN),
        W::LocalGet(CERT),
        W::Call(add),
        W::Drop,
    ]);
    step(code);
    code.extend([W::Br(0), W::End, W::End, W::LocalGet(LIST)]);
    cert_path::make_path(caller, CHAIN, linker, code)?;
    code.extend([
        W::RefNull(NULL_REF),
        W::I32Const(-1),
        W::StructNew(signer),
        W::Call(add),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
    ]);
    emit_array(target, linker, code)
}

fn compare<R: Read + Seek>(
    class: u32,
    exact: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LEFT: u32 = 2;
    const RIGHT: u32 = 3;
    const EQUIVALENT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Z";
    let same_location = static_call(class, Builtin::Objects, "equals", EQUIVALENT, linker)?;
    linker.classes.load("[Ljava/lang/Object;")?;
    let array = linker.classes.reference_array().expect("reference array");
    let equals = virtual_call(Builtin::Object, "equals", "(Ljava/lang/Object;)Z", linker)?;
    if exact {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    if exact {
        field(class, LOCATION, 0, code);
        field(class, LOCATION, 1, code);
        code.push(W::Call(same_location));
        location::reject_if_false(code);
    }
    code.push(W::Block(BlockType::Result(ValType::I32)));
    field(class, CERTS, 0, code);
    code.push(W::RefIsNull);
    field(class, SIGNERS, 0, code);
    code.extend([W::RefIsNull, W::I32And, W::If(BlockType::Empty)]);
    if exact {
        field(class, CERTS, 1, code);
        code.push(W::RefIsNull);
        field(class, SIGNERS, 1, code);
        code.extend([W::RefIsNull, W::I32And]);
    } else {
        code.push(W::I32Const(1));
    }
    code.extend([W::Br(1), W::End]);
    for slot in [SIGNERS, CERTS] {
        field(class, slot, 0, code);
        code.extend([W::LocalTee(LEFT), W::RefIsNull]);
        field(class, slot, 1, code);
        code.extend([
            W::LocalTee(RIGHT),
            W::RefIsNull,
            W::I32Or,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        same_members(array, equals, exact, code);
        code.extend([W::I32Const(1), W::Br(1), W::End]);
    }
    code.extend([W::I32Const(0), W::End]);
    let mut locals = vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
    ];
    if !exact {
        location::reject_if_false(code);
        locals.extend(location::emit(class, linker, code)?);
    }
    Ok(locals)
}

pub(super) fn same_members(array: u32, equals: u32, exact: bool, code: &mut Vec<W<'static>>) {
    const LEFT: u32 = 2;
    const RIGHT: u32 = 3;
    const COUNT: u32 = 4;
    const OUTER: u32 = 5;
    const INNER: u32 = 6;
    const ELEMENT: u32 = 7;
    const CANDIDATES: u32 = 8;
    code.extend([
        W::LocalGet(LEFT),
        cast(array),
        W::ArrayLen,
        W::LocalSet(COUNT),
        W::LocalGet(RIGHT),
        cast(array),
        W::ArrayLen,
        W::LocalSet(CANDIDATES),
    ]);
    if exact {
        code.extend([W::LocalGet(COUNT), W::LocalGet(CANDIDATES), W::I32Eq]);
        location::reject_if_false(code);
    }
    code.extend([
        W::I32Const(0),
        W::LocalSet(OUTER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(OUTER),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(LEFT),
        cast(array),
        W::LocalGet(OUTER),
        W::ArrayGet(array),
        W::LocalSet(ELEMENT),
        W::I32Const(0),
        W::LocalSet(INNER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INNER),
        W::LocalGet(CANDIDATES),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(ELEMENT),
        W::LocalGet(RIGHT),
        cast(array),
        W::LocalGet(INNER),
        W::ArrayGet(array),
        W::Call(equals),
        W::BrIf(1),
        W::LocalGet(INNER),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INNER),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(OUTER),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(OUTER),
        W::Br(0),
        W::End,
        W::End,
    ]);
}
