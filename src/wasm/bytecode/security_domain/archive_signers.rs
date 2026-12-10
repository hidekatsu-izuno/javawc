//! Emit certified archive provenance into the linked Wasm component.

use std::{
    io::{Read, Seek},
    sync::Arc,
};

use anyhow::Result;
use openssl::x509::X509;
use wasm_encoder::{Instruction as W, RefType, ValType};

use crate::wasm::{
    archive_runtime::Import,
    bytecode::{Body, Signature, Value, crypto, instant::static_call, streams},
};

use super::{Builtin, Class, Linker, NULL_REF, PAYLOAD};

pub(in crate::wasm::bytecode) type SignerChains = Arc<[Vec<Vec<u8>>]>;

pub(in crate::wasm::bytecode) fn encode_signers(chains: &[Vec<X509>]) -> Result<SignerChains> {
    let chains = chains
        .iter()
        .map(|chain| {
            chain
                .iter()
                .map(|cert| cert.to_der())
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(chains.into())
}

pub(in crate::wasm::bytecode) fn archive_code_signers<R: Read + Seek>(
    chains: &[Vec<Vec<u8>>],
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const BLOCK: u32 = 0;
    const LIST: u32 = 1;
    let bytes = linker.classes.load("[B")?;
    let certs = linker.classes.load("[Ljava/security/cert/Certificate;")?;
    let result = linker.classes.load("[Ljava/security/CodeSigner;")?;
    let cert = linker.builtin_instance(Builtin::Crypto(crypto::Class::CertificateImpl));
    let signer = linker.builtin_instance(Class::CodeSigner.builtin());
    let start = linker.import(Import::DocumentBuffer);
    let append = linker.import(Import::DocumentAppend);
    let decode = linker.import(Import::CertificateRead);
    let to_list = static_call(
        signer,
        Builtin::Streams(streams::Class::Arrays),
        "asList",
        "([Ljava/lang/Object;)Ljava/util/List;",
        linker,
    )?;
    let mut code = Vec::new();
    for chain in chains {
        for certificate in chain {
            let length = i32::try_from(certificate.len())?;
            let data = linker.passive_data(certificate.clone());
            code.extend([
                W::I32Const(0),
                W::Call(start),
                W::LocalTee(BLOCK),
                W::RefAsNonNull,
                W::I32Const(0),
                W::I32Const(length),
                W::ArrayNewData {
                    array_type_index: bytes,
                    array_data_index: data,
                },
                W::I32Const(length),
                W::Call(append),
                W::LocalGet(BLOCK),
                W::RefAsNonNull,
                W::Call(decode),
                W::RefAsNonNull,
                W::StructNew(cert),
            ]);
        }
        code.extend([
            W::ArrayNewFixed {
                array_type_index: certs,
                array_size: u32::try_from(chain.len())?,
            },
            W::Call(to_list),
            W::LocalSet(LIST),
        ]);
        crypto::cert_path::make_path(signer, LIST, linker, &mut code)?;
        code.extend([W::RefNull(NULL_REF), W::I32Const(-1), W::StructNew(signer)]);
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: result,
            array_size: u32::try_from(chains.len())?,
        },
        W::End,
    ]);
    Ok((
        Signature {
            params: Vec::new(),
            result: Some(Value::Ref(result)),
        },
        Body::new([ValType::Ref(RefType::EXTERNREF), PAYLOAD], code),
    ))
}
