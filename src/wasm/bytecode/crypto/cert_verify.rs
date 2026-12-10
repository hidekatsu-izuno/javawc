//! Certificate verification through the native X.509 and public-key handles.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::archive_runtime::crypto::certificate_verify as status;
use crate::wasm::bytecode::documents::virtual_call;

use super::{Builtin, Class, EXTERN, Import, Linker, PAYLOAD, cert_path::fail, field, instance, native};

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const KEY: u32 = 2;
    const ENCODED: u32 = 3;
    const RESULT: u32 = 4;
    let invalid = Builtin::Crypto(Class::InvalidKey);
    let implementation = instance(Class::PublicKeyImpl, linker);
    let key_bytes = virtual_call(Builtin::Crypto(Class::Key), "getEncoded", "()[B", linker)?;
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    fail(invalid, "Key must not be null", linker, code);
    code.extend([
        W::End, W::LocalGet(1), W::RefTestNonNull(HeapType::Concrete(implementation)),
        W::If(BlockType::Empty),
    ]);
    field(implementation, 0, 1, code);
    code.extend([
        W::LocalSet(KEY), W::Else, W::LocalGet(1), W::Call(key_bytes), W::LocalSet(ENCODED),
        W::End,
    ]);
    native(class, code);
    code.extend([
        W::LocalGet(KEY), W::LocalGet(ENCODED),
        W::RefCastNullable(HeapType::Concrete(linker.classes.load("[B")?)),
        W::Call(linker.import(Import::CertificateVerify)), W::LocalSet(RESULT),
    ]);
    for (value, error, detail) in [
        (status::KEY, invalid, "Invalid public key"),
        (status::MISMATCH, Builtin::Crypto(Class::SignatureException), "Signature does not match."),
        (status::ALGORITHM, Builtin::Crypto(Class::NoAlgorithm), "Unsupported certificate signature"),
    ] {
        code.extend([W::LocalGet(RESULT), W::I32Const(value), W::I32Eq, W::If(BlockType::Empty)]);
        fail(error, detail, linker, code);
        code.push(W::End);
    }
    Ok(vec![EXTERN, PAYLOAD, ValType::I32])
}
