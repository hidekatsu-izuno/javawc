//! Verify an X.509 certificate signature with a supplied public key.

use openssl::{pkey::{Id, PKey, Public}, x509::X509};
use wasmtime::{Caller, Linker, Result};

use super::{GuestArray, Handle, Import, abi, object};
use super::super::read_bytes;
use javawc::wasm::archive_runtime::crypto::certificate_verify as status;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::CertificateVerify.name(),
        |mut caller: Caller<'_, T>, certificate: Handle, key: Option<Handle>, bytes: Option<GuestArray>| {
            let key = if let Some(key) = key {
                Some(object::<PKey<Public>, _>(&caller, &key)?.clone())
            } else if let Some(bytes) = bytes {
                let length = bytes.len(&caller)? as i32;
                let encoded = read_bytes(&mut caller, &bytes, 0, length)?;
                PKey::public_key_from_der(&encoded).ok()
            } else {
                None
            };
            let Some(key) = key else { return Ok(status::KEY) };
            let cert = object::<X509, _>(&caller, &certificate)?;
            let algorithm = cert.signature_algorithm().object().nid().signature_algorithms();
            if let Some(algorithm) = algorithm {
                let expected = Id::from_raw(algorithm.pkey.as_raw());
                let rsa_family = matches!(expected, Id::RSA | Id::RSA_PSS)
                    && matches!(key.id(), Id::RSA | Id::RSA_PSS);
                if algorithm.pkey.as_raw() != 0 && key.id() != expected && !rsa_family {
                    return Ok(status::KEY);
                }
            }
            Ok(match cert.verify(&key) {
                Ok(true) => status::OK,
                Ok(false) => status::MISMATCH,
                Err(_) => status::ALGORITHM,
            })
        },
    )?;
    Ok(())
}
