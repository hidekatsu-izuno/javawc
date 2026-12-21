//! Java algorithm metadata for a certificate's signed AlgorithmIdentifier.

use openssl::{bn::BigNum, x509::X509};
use wasmtime::{Caller, Linker, Result};

use super::{GuestArray, Handle, Import, abi, bytes_array, cert_path::next_element, object};
use crate::runtime_cli::archive::http::char_array;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::CertificateAlgorithm.name(),
        |mut caller: Caller<'_, T>, certificate: Handle, mode: i32, template: GuestArray| {
            let encoded = object::<X509, _>(&caller, &certificate)?.to_der()?;
            let (oid, _) = algorithm(&encoded)
                .ok_or_else(|| wasmtime::format_err!("invalid certificate signature algorithm"))?;
            let oid = oid_string(oid)?;
            let text = match (mode, oid.as_str()) {
                (1, oid) | (2, oid @ ("1.3.101.112" | "1.3.101.113")) => oid,
                (_, oid) => name(oid),
            };
            char_array(&mut caller, &template, text.encode_utf16())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::CertificateParameters.name(),
        |mut caller: Caller<'_, T>, certificate: Handle, template: GuestArray| {
            let encoded = object::<X509, _>(&caller, &certificate)?.to_der()?;
            let (_, parameters) = algorithm(&encoded)
                .ok_or_else(|| wasmtime::format_err!("invalid certificate signature algorithm"))?;
            if parameters.is_empty() || parameters == [0x05, 0] {
                return Ok(None);
            }
            bytes_array(&mut caller, &template, parameters).map(Some)
        },
    )?;
    Ok(())
}

pub(super) fn algorithm(mut encoded: &[u8]) -> Option<(&[u8], &[u8])> {
    let (0x30, mut body) = next_element(&mut encoded)? else {
        return None;
    };
    next_element(&mut body)?;
    let (0x30, mut signature) = next_element(&mut body)? else {
        return None;
    };
    let (0x06, oid) = next_element(&mut signature)? else {
        return None;
    };
    Some((oid, signature))
}

pub(super) fn oid_string(bytes: &[u8]) -> Result<String> {
    let mut oid = String::new();
    let mut part = BigNum::new()?;
    let mut complete = false;
    for &byte in bytes {
        part.mul_word(128)?;
        part.add_word(u32::from(byte & 0x7f))?;
        complete = byte < 128;
        if !complete {
            continue;
        }
        if oid.is_empty() {
            let first = if part.num_bits() > 7 {
                2
            } else {
                u32::from(part.to_vec().first().copied().unwrap_or(0) / 40).min(2)
            };
            oid.push(char::from(b'0' + first as u8));
            part.sub_word(first * 40)?;
        }
        oid.push('.');
        oid.push_str(&part.to_dec_str()?);
        part = BigNum::new()?;
    }
    wasmtime::ensure!(complete, "unterminated signature algorithm OID");
    Ok(oid)
}

pub(super) fn name(oid: &str) -> &str {
    match oid {
        "1.2.840.113549.1.1.2" => "MD2withRSA",
        "1.2.840.113549.1.1.4" => "MD5withRSA",
        "1.2.840.113549.1.1.5" | "1.3.14.3.2.29" => "SHA1withRSA",
        "1.2.840.113549.1.1.10" => "RSASSA-PSS",
        "1.2.840.113549.1.1.11" => "SHA256withRSA",
        "1.2.840.113549.1.1.12" => "SHA384withRSA",
        "1.2.840.113549.1.1.13" => "SHA512withRSA",
        "1.2.840.113549.1.1.14" => "SHA224withRSA",
        "1.2.840.113549.1.1.15" => "SHA512/224withRSA",
        "1.2.840.113549.1.1.16" => "SHA512/256withRSA",
        "1.2.840.10040.4.3" | "1.3.14.3.2.27" => "SHA1withDSA",
        "1.2.840.10045.4.1" => "SHA1withECDSA",
        "1.2.840.10045.4.3.1" => "SHA224withECDSA",
        "1.2.840.10045.4.3.2" => "SHA256withECDSA",
        "1.2.840.10045.4.3.3" => "SHA384withECDSA",
        "1.2.840.10045.4.3.4" => "SHA512withECDSA",
        "2.16.840.1.101.3.4.3.1" => "SHA224withDSA",
        "2.16.840.1.101.3.4.3.2" => "SHA256withDSA",
        "2.16.840.1.101.3.4.3.3" => "SHA384withDSA",
        "2.16.840.1.101.3.4.3.4" => "SHA512withDSA",
        "2.16.840.1.101.3.4.3.9" => "SHA3-224withECDSA",
        "2.16.840.1.101.3.4.3.10" => "SHA3-256withECDSA",
        "2.16.840.1.101.3.4.3.11" => "SHA3-384withECDSA",
        "2.16.840.1.101.3.4.3.12" => "SHA3-512withECDSA",
        "2.16.840.1.101.3.4.3.13" => "SHA3-224withRSA",
        "2.16.840.1.101.3.4.3.14" => "SHA3-256withRSA",
        "2.16.840.1.101.3.4.3.15" => "SHA3-384withRSA",
        "2.16.840.1.101.3.4.3.16" => "SHA3-512withRSA",
        "1.3.101.112" => "Ed25519",
        "1.3.101.113" => "Ed448",
        _ => oid,
    }
}
