//! Check the standalone DER name-constraints value accepted by TrustAnchor.

use openssl::x509::X509Name;
use wasmtime::{Caller, Linker, Result};

use super::super::read_bytes;
use super::{GuestArray, Import, abi, cert_path::next_element};
use crate::runtime_cli::archive::http::char_array;

const OUTER: &str = "Invalid encoding for NameConstraintsExtension.";
const SUBTREE: &str = "Invalid encoding for GeneralSubtree.";
const NAME: &str = "Invalid encoding of GeneralName.";

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::CertificateAnchorConstraints.name(),
        |mut caller: Caller<'_, T>, encoded: GuestArray, template: GuestArray| {
            let length = encoded.len(&caller)? as i32;
            let bytes = read_bytes(&mut caller, &encoded, 0, length)?;
            match validate(&bytes) {
                Ok(()) => Ok(None),
                Err(message) => {
                    char_array(&mut caller, &template, message.encode_utf16()).map(Some)
                }
            }
        },
    )?;
    Ok(())
}

pub(super) fn validate(mut bytes: &[u8]) -> std::result::Result<(), &'static str> {
    let (0x30, mut constraints) = next_element(&mut bytes).ok_or(OUTER)? else {
        return Err(OUTER);
    };
    let mut seen = [false; 2];
    while !constraints.is_empty() {
        let (tag, mut subtrees) = next_element(&mut constraints).ok_or(OUTER)?;
        let (slot, duplicate) = match tag {
            0xa0 => (
                0,
                "Duplicate permitted GeneralSubtrees in NameConstraintsExtension.",
            ),
            0xa1 => (
                1,
                "Duplicate excluded GeneralSubtrees in NameConstraintsExtension.",
            ),
            _ => return Err("Invalid encoding of NameConstraintsExtension."),
        };
        if std::mem::replace(&mut seen[slot], true) {
            return Err(duplicate);
        }
        while !subtrees.is_empty() {
            let (0x30, tree) = next_element(&mut subtrees).ok_or(SUBTREE)? else {
                return Err(SUBTREE);
            };
            subtree(tree)?;
        }
    }
    Ok(())
}

fn subtree(mut bytes: &[u8]) -> std::result::Result<(), &'static str> {
    let (tag, value) = next_element(&mut bytes).ok_or(NAME)?;
    let valid = match tag {
        0xa0 | 0xa3 | 0xa5 => !value.is_empty(),
        0x81 | 0x82 | 0x86 => !value.is_empty() && value.is_ascii(),
        0xa4 => X509Name::from_der(value).is_ok(),
        0x87 => matches!(value.len(), 4 | 8 | 16 | 32),
        0x88 => value.last().is_some_and(|byte| *byte < 128),
        _ => false,
    };
    if !valid {
        return Err(NAME);
    }
    while !bytes.is_empty() {
        let (tag, distance) = next_element(&mut bytes).ok_or(SUBTREE)?;
        if !matches!(tag, 0x80 | 0x81) || !(1..=4).contains(&distance.len()) {
            return Err("Invalid encoding of GeneralSubtree.");
        }
    }
    Ok(())
}
