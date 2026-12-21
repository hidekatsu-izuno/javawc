//! DER criteria for X509CertSelector, including guest certificate subclasses.
use super::super::{cert_path::next_element, pkcs12_attribute::oid_bytes};
use super::*;
use crate::runtime_cli::{
    archive::{crypto::strings, http::string},
    http_io::GuestBytes,
};
use openssl::pkey::PKey;
use wasmtime::ExternRef;

pub(super) fn bytes<T>(caller: &mut Caller<'_, T>, array: &GuestArray) -> Result<Vec<u8>> {
    let len = i32::try_from(array.len(&*caller)?)?;
    let mut buf = vec![0; len as usize];
    GuestBytes::new(&*caller, array, 0, len)?.copy_to(caller, 0, &mut buf)?;
    Ok(buf)
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::SelectorOidValid.name(),
        |mut caller: Caller<'_, T>, name: GuestArray| {
            let oid = string(&mut caller, &name)?;
            Ok(i32::from(oid_bytes(&oid).is_some_and(|v| v.len() <= 4096)))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SelectorPublicKey.name(),
        |mut caller: Caller<'_, T>, array: GuestArray| {
            let raw = bytes(&mut caller, &array)?;
            if single(&raw, 0x30).is_none() {
                return Ok(None);
            }
            PKey::public_key_from_der(&raw)
                .ok()
                .map(|k| ExternRef::new(&mut caller, k))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SelectorKeyAlgorithm.name(),
        |mut caller: Caller<'_, T>, array: GuestArray, alg: GuestArray| {
            let raw = bytes(&mut caller, &array)?;
            let oid = oid_bytes(&string(&mut caller, &alg)?);
            let actual = single(&raw, 0x30)
                .and_then(|mut input| element(&mut input, 0x30))
                .and_then(|mut alg| element(&mut alg, 6));
            Ok(i32::from(actual.is_some() && actual == oid.as_deref()))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SelectorExtension.name(),
        |mut caller: Caller<'_, T>,
         extension: Option<GuestArray>,
         values: Option<GuestArray>,
         time: i64,
         mode: i32| {
            let Some(extension) = extension else {
                return Ok(i32::from(mode != 1));
            };
            let raw = bytes(&mut caller, &extension)?;
            let Some(seq) = single(&raw, 4).and_then(|v| single(v, 0x30)) else {
                return Ok(0);
            };
            if mode == 2 {
                return Ok(i32::from(period(seq, time).unwrap_or(false)));
            }
            let Some(values) = values else { return Ok(0) };
            let required: Option<Vec<_>> = strings(&mut caller, &values)?
                .iter()
                .map(|name| oid_bytes(name.as_ref()?))
                .collect();
            Ok(i32::from(required.is_some_and(|oids| {
                match_oids(seq, &oids, mode == 1).unwrap_or(false)
            })))
        },
    )?;
    Ok(())
}

fn element<'a>(input: &mut &'a [u8], expected: u8) -> Option<&'a [u8]> {
    let (tag, value) = next_element(input)?;
    (tag == expected).then_some(value)
}
fn single(mut input: &[u8], expected: u8) -> Option<&[u8]> {
    let value = element(&mut input, expected)?;
    input.is_empty().then_some(value)
}

fn period(mut seq: &[u8], time: i64) -> Option<bool> {
    let epoch = Asn1Time::from_unix(0).ok()?;
    for tag in [0x80, 0x81] {
        if seq.first() != Some(&tag) {
            continue;
        }
        let raw = element(&mut seq, tag)?;
        if raw.contains(&0) {
            return None;
        }
        let bound = Asn1Time::from_str_x509(std::str::from_utf8(raw).ok()?).ok()?;
        let span = epoch.diff(&bound).ok()?;
        let bound = (i64::from(span.days) * 86400 + i64::from(span.secs)) * 1000;
        if (tag == 0x80 && time < bound) || (tag == 0x81 && time > bound) {
            return Some(false);
        }
    }
    Some(seq.is_empty())
}

fn match_oids(mut seq: &[u8], required: &[Vec<u8>], policy: bool) -> Option<bool> {
    let mut found = std::collections::HashSet::new();
    while !seq.is_empty() {
        let oid = if policy {
            let mut info = element(&mut seq, 0x30)?;
            element(&mut info, 6)?
        } else {
            element(&mut seq, 6)?
        };
        found.insert(oid);
    }
    Some(if policy {
        if required.is_empty() {
            !found.is_empty()
        } else {
            required.iter().any(|v| found.contains(v.as_slice()))
        }
    } else {
        found.contains(oid_bytes("2.5.29.37.0")?.as_slice())
            || required.iter().all(|v| found.contains(v.as_slice()))
    })
}
