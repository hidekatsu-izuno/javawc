//! Certificate verification through the native X.509 and public-key handles.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::archive_runtime::crypto::certificate_verify as status;
use crate::wasm::bytecode::documents::virtual_call;

use super::{
    Builtin, Class, EXTERN, Import, Linker, PAYLOAD, cert_path::fail, field, instance, native,
};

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
        W::End,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(implementation)),
        W::If(BlockType::Empty),
    ]);
    field(implementation, 0, 1, code);
    code.extend([
        W::LocalSet(KEY),
        W::Else,
        W::LocalGet(1),
        W::Call(key_bytes),
        W::LocalSet(ENCODED),
        W::End,
    ]);
    native(class, code);
    code.extend([
        W::LocalGet(KEY),
        W::LocalGet(ENCODED),
        W::RefCastNullable(HeapType::Concrete(linker.classes.load("[B")?)),
        W::Call(linker.import(Import::CertificateVerify)),
        W::LocalSet(RESULT),
    ]);
    for (value, error, detail) in [
        (status::KEY, invalid, "Invalid public key"),
        (
            status::MISMATCH,
            Builtin::Crypto(Class::SignatureException),
            "Signature does not match.",
        ),
        (
            status::ALGORITHM,
            Builtin::Crypto(Class::NoAlgorithm),
            "Unsupported certificate signature",
        ),
    ] {
        code.extend([
            W::LocalGet(RESULT),
            W::I32Const(value),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        fail(error, detail, linker, code);
        code.push(W::End);
    }
    Ok(vec![EXTERN, PAYLOAD, ValType::I32])
}

// Resolve the requested engine before verification. Native X.509 handles
// retain AlgorithmIdentifier parameters (notably RSA-PSS) for X509_verify.
// Application X509Certificate subclasses supply their own signed bytes.
pub(super) fn with_provider<R: Read + Seek>(
    class: u32,
    native_provider: Option<bool>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::instant::static_call;
    let signature = Builtin::Crypto(Class::Signature);
    let x509 = Builtin::Crypto(Class::X509Certificate);
    let named = native_provider == Some(true);
    code.extend([W::LocalGet(2), W::RefIsNull, W::I32Eqz]);
    if named {
        code.extend([
            W::If(BlockType::Result(ValType::I32)),
            W::LocalGet(2),
            W::Call(virtual_call(Builtin::String, "length", "()I", linker)?),
            W::Else,
            W::I32Const(0),
            W::End,
        ]);
    }
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(
            x509,
            "getSigAlgName",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalGet(2),
        W::Call(static_call(
            class,
            signature,
            "getInstance",
            if named {
                "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Signature;"
            } else {
                "(Ljava/lang/String;Ljava/security/Provider;)Ljava/security/Signature;"
            },
            linker,
        )?),
    ]);
    if native_provider.is_some() {
        code.extend([
            W::Drop,
            W::End,
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(
                Builtin::Crypto(Class::Certificate),
                "verify",
                "(Ljava/security/PublicKey;)V",
                linker,
            )?),
        ]);
        return Ok(vec![]);
    }
    code.extend([
        W::LocalSet(3),
        W::Else,
        W::LocalGet(0),
        W::Call(virtual_call(
            x509,
            "getSigAlgName",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::Call(static_call(
            class,
            signature,
            "getInstance",
            "(Ljava/lang/String;)Ljava/security/Signature;",
            linker,
        )?),
        W::LocalSet(3),
        W::End,
        W::LocalGet(3),
        W::LocalGet(1),
        W::Call(virtual_call(
            signature,
            "initVerify",
            "(Ljava/security/PublicKey;)V",
            linker,
        )?),
        W::LocalGet(3),
        W::LocalGet(0),
        W::Call(virtual_call(x509, "getTBSCertificate", "()[B", linker)?),
        W::Call(virtual_call(signature, "update", "([B)V", linker)?),
        W::LocalGet(3),
        W::LocalGet(0),
        W::Call(virtual_call(x509, "getSignature", "()[B", linker)?),
        W::Call(virtual_call(signature, "verify", "([B)Z", linker)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    fail(
        Builtin::Crypto(Class::SignatureException),
        "Signature does not match.",
        linker,
        code,
    );
    code.push(W::End);
    Ok(vec![PAYLOAD])
}
