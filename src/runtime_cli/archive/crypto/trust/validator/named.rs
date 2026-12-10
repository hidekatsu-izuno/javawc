//! Decode a Java TrustAnchor supplied as an issuer name and public key.

use openssl::pkey::{PKey, Public};
use wasmtime::{Caller, Result};

use super::{Anchor, GuestArray};
use crate::runtime_cli::archive::{crypto::read_bytes, object::Payload as _};

pub(super) fn read<T>(
    caller: &mut Caller<'_, T>,
    anchors: &GuestArray,
    index: u32,
) -> Result<Option<Anchor>> {
    let value = anchors.get(&mut *caller, index)?;
    let Some(value) = value.anyref().flatten() else {
        return Ok(None);
    };
    let Some(anchor) = value.as_struct(&*caller)? else {
        return Ok(None);
    };
    let name = anchor.payload_field(&mut *caller, 0)?;
    let Some(name) = name.externref().flatten() else {
        return Ok(None);
    };
    let Some(name) = super::super::principal::from_handle(&*caller, &name)? else {
        return Ok(None);
    };
    let native_key = anchor.payload_field(&mut *caller, 1)?;
    if let Some(key) = native_key.externref().flatten() {
        if let Some(key) = key
            .data(&*caller)?
            .and_then(|value| value.downcast_ref::<PKey<Public>>())
        {
            return Ok(Some(Anchor::NameKey(name, key.clone())));
        }
    }
    let encoded = anchor.payload_field(&mut *caller, 2)?;
    let Some(encoded) = encoded.anyref().flatten() else {
        return Ok(None);
    };
    let Some(encoded) = encoded.as_array(&*caller)? else {
        return Ok(None);
    };
    let length = encoded.len(&*caller)? as i32;
    let bytes = read_bytes(caller, &encoded, 0, length)?;
    Ok(PKey::public_key_from_der(&bytes)
        .ok()
        .map(|key| Anchor::NameKey(name, key)))
}
