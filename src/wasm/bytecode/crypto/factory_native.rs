//! Guest stream framing for native certificate-factory operations.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::bytecode::{
    collections::{self, Class as Collection},
    documents::virtual_call,
    instant::static_call,
};

use super::{
    Builtin, Class, EXTERN, Import, Linker, PAYLOAD,
    cert_path::{fail, read_block},
    instance,
};

const SCRATCH: u32 = 2;
const BUFFER: u32 = 3;
const READ_STATUS: u32 = 4;
const CERT_ARRAY: &str = "[Ljava/security/cert/X509Certificate;";
const CRL_ARRAY: &str = "[Ljava/security/cert/X509CRL;";
const ARRAY_LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const CERT_ERROR: Builtin = Builtin::Crypto(Class::CertificateException);

pub(super) fn one<R: Read + Seek>(
    crl: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let error = if crl {
        Builtin::Crypto(Class::CrlError)
    } else {
        CERT_ERROR
    };
    require_input(error, linker, code);
    read_block(SCRATCH, error, false, linker, code)?;
    certificate(crl, 6, error, linker, code);
    Ok(vec![PAYLOAD, EXTERN, ValType::I32, ValType::I32, EXTERN])
}

fn require_input<R: Read + Seek>(
    error: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    fail(error, "Missing input stream", linker, code);
    code.push(W::End);
}

fn certificate<R: Read + Seek>(
    crl: bool,
    parsed: u32,
    error: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(BUFFER),
        W::RefAsNonNull,
        W::I32Const(i32::from(crl)),
        W::Call(linker.import(Import::CertificateBlockDecode)),
        W::LocalTee(parsed),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    fail(
        error,
        if crl {
            "Could not parse CRL"
        } else {
            "Could not parse certificate"
        },
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(parsed),
        W::StructNew(instance(
            if crl {
                Class::X509CrlImpl
            } else {
                Class::CertificateImpl
            },
            linker,
        )),
    ]);
}

pub(super) fn many<R: Read + Seek>(
    caller: u32,
    crl: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LIST: u32 = 6;
    const FIRST: u32 = 7;
    const PARSED: u32 = 8;
    const CHAIN: u32 = 9;
    let (list, init) = collections::constructor(caller, ARRAY_LIST, "()V", linker)?;
    let add = virtual_call(ARRAY_LIST, "add", "(Ljava/lang/Object;)Z", linker)?;
    let error = if crl {
        Builtin::Crypto(Class::CrlError)
    } else {
        CERT_ERROR
    };
    require_input(error, linker, code);
    code.extend([
        W::StructNewDefault(list),
        W::LocalTee(LIST),
        W::Call(init),
        W::I32Const(1),
        W::LocalSet(FIRST),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    read_block(SCRATCH, error, true, linker, code)?;
    code.extend([
        W::LocalGet(READ_STATUS),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
        W::LocalGet(FIRST),
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(FIRST),
    ]);
    let array = linker
        .classes
        .load(if crl { CRL_ARRAY } else { CERT_ARRAY })?;
    let certificate_type = instance(
        if crl {
            Class::X509CrlImpl
        } else {
            Class::CertificateImpl
        },
        linker,
    );
    let pkcs7 = if crl {
        Import::CertificateBlockPkcs7Crls
    } else {
        Import::CertificateBlockPkcs7
    };
    code.extend([
        W::LocalGet(BUFFER),
        W::RefAsNonNull,
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::RefNull(HeapType::EXTERN),
        W::StructNew(certificate_type),
        W::Call(linker.import(pkcs7)),
        W::LocalTee(CHAIN),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let arrays = Builtin::Streams(crate::wasm::bytecode::streams::Class::Arrays);
    let as_list = static_call(
        caller,
        arrays,
        "asList",
        "([Ljava/lang/Object;)Ljava/util/List;",
        linker,
    )?;
    let add_all = virtual_call(ARRAY_LIST, "addAll", "(Ljava/util/Collection;)Z", linker)?;
    code.extend([
        W::LocalGet(LIST),
        W::LocalGet(CHAIN),
        W::Call(as_list),
        W::Call(add_all),
        W::Drop,
        W::LocalGet(LIST),
        W::Return,
        W::End,
        W::End,
        W::LocalGet(LIST),
    ]);
    certificate(crl, PARSED, error, linker, code);
    code.extend([
        W::Call(add),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(LIST),
    ]);
    Ok(vec![
        PAYLOAD,
        EXTERN,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        EXTERN,
        PAYLOAD,
    ])
}
