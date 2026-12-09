use crate::runtime_cli::archive::object::{Payload as _, PayloadType as _};

use std::collections::BTreeMap;

use javawc::wasm::archive_runtime::{self as abi, Import, crypto as jca};
use openssl::pkey::{PKey, Private};
use wasmtime::{Caller, ExternRef, Linker, Result, Rooted, StructRef};
use zeroize::Zeroizing;

use super::{
    Entry, GuestArray, Handle, KeyStore, certificate_array, object, password, state, string,
};
use crate::runtime_cli::tls::identity::{issuer_matches, key_type};
use crate::runtime_cli::{archive::http::char_array, http_io::bytes_array, tls::Identity};

struct KeySet(BTreeMap<String, Identity>);

pub(in crate::runtime_cli::archive::crypto) fn manager_identities<T>(
    caller: &Caller<'_, T>,
    handle: &Handle,
) -> Result<Vec<Identity>> {
    Ok(object::<KeySet, _>(caller, handle)?
        .0
        .values()
        .cloned()
        .collect())
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::KeyManagerAliases.name(),
        |mut caller: Caller<'_, T>,
         manager: Handle,
         types: Option<GuestArray>,
         issuers: Option<GuestArray>,
         first: i32,
         array: GuestArray,
         text: Rooted<StructRef>| {
            let Some(types) = types else { return Ok(None) };
            let types = super::super::strings(&mut caller, &types)?;
            let requested = issuers.as_ref().map_or(Ok(0), |items| items.len(&caller))?;
            let mut authorities = Vec::new();
            if let Some(issuers) = issuers {
                for index in 0..requested {
                    let value = issuers.get(&mut caller, index)?;
                    let Some(value) = value.anyref().flatten() else {
                        continue;
                    };
                    let Some(value) = value.as_struct(&caller)? else {
                        continue;
                    };
                    if value.ty(&caller)?.payload_field(0).is_none() {
                        continue;
                    }
                    let field = value.payload_field(&mut caller, 0)?;
                    if let Some(handle) = field.externref().flatten()
                        && let Some(name) = super::principal::from_handle(&caller, handle)?
                    {
                        authorities.push(name);
                    }
                }
            }
            if requested != 0 && authorities.is_empty() {
                return Ok(None);
            }
            let manager = object::<KeySet, _>(&caller, &manager)?;
            let mut names = Vec::new();
            'types: for kind in types.into_iter().flatten() {
                let (kind, signer) = kind
                    .split_once('_')
                    .map_or((kind.as_str(), None), |(kind, signer)| (kind, Some(signer)));
                for (alias, identity) in &manager.0 {
                    if key_type(identity.key.id()) != Some(kind) {
                        continue;
                    }
                    if let Some(signer) = signer {
                        let matched = if let Some(issuer) = identity.certificates.get(1) {
                            issuer
                                .public_key()
                                .is_ok_and(|key| key_type(key.id()) == Some(signer))
                        } else {
                            let leaf = &identity.certificates[0];
                            leaf.signature_algorithm()
                                .object()
                                .nid()
                                .long_name()
                                .is_ok_and(|name| name.to_ascii_uppercase().contains(signer))
                        };
                        if !matched {
                            continue;
                        }
                    }
                    if requested != 0
                        && !authorities
                            .iter()
                            .any(|name| issuer_matches(&identity.certificates, name))
                    {
                        continue;
                    }
                    names.push(alias.clone());
                    if first != 0 {
                        break 'types;
                    }
                }
            }
            if names.is_empty() {
                return Ok(None);
            }
            super::super::engine::java_names(
                &mut caller,
                &array,
                &text,
                names.iter().map(String::as_str),
            )
            .map(Some)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::KeyStoreEntryType.name(),
        |mut caller: Caller<'_, T>, store: Handle, alias: GuestArray| {
            let alias = string(&mut caller, &alias)?.to_lowercase();
            let store = state::<KeyStore, _>(&caller, &store)?;
            let store = store.lock().expect("keystore");
            let entry = store
                .entries
                .as_ref()
                .and_then(|entries| entries.get(&alias));
            Ok(match entry {
                Some(Entry::Private { .. }) => jca::STORE_PRIVATE_KEY,
                Some(Entry::Trusted(_)) => jca::STORE_TRUSTED_CERTIFICATE,
                None => 0,
            })
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::KeyStorePrivateKey.name(),
        |mut caller: Caller<'_, T>,
         store: Handle,
         alias: GuestArray,
         password_array: Option<GuestArray>| {
            let alias = string(&mut caller, &alias)?.to_lowercase();
            let password = password(&mut caller, password_array)?;
            let store = state::<KeyStore, _>(&caller, &store)?;
            let store = store.lock().expect("keystore");
            let entry = store
                .entries
                .as_ref()
                .and_then(|entries| entries.get(&alias));
            let Some(Entry::Private { key, .. }) = entry else {
                return Ok((jca::OK, None));
            };
            match key.recover(password.as_ref().map(|pass| pass.as_str())) {
                Ok(key) => Ok((jca::OK, Some(ExternRef::new(&mut caller, key)?))),
                Err(_) => Ok((jca::INVALID_KEY, None)),
            }
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::KeyManagerOpen.name(),
        |mut caller: Caller<'_, T>, store: Option<Handle>, password_array: Option<GuestArray>| {
            let password = password(&mut caller, password_array)?;
            let mut keys = BTreeMap::new();
            if let Some(store) = store {
                let store = state::<KeyStore, _>(&caller, &store)?;
                let store = store.lock().expect("keystore");
                let Some(entries) = &store.entries else {
                    return Ok((jca::UNINITIALIZED, None));
                };
                for (alias, entry) in entries {
                    let Entry::Private { key, chain } = entry else {
                        continue;
                    };
                    let Ok(key) = key.recover(password.as_ref().map(|pass| pass.as_str())) else {
                        return Ok((jca::INVALID_KEY, None));
                    };
                    let Some(certificate) = chain.first() else {
                        continue;
                    };
                    let matches = certificate
                        .public_key()
                        .is_ok_and(|certificate| key.public_eq(&certificate));
                    if !matches {
                        return Ok((jca::INVALID_KEY, None));
                    }
                    keys.insert(
                        alias.clone(),
                        Identity {
                            key,
                            certificates: chain.clone(),
                        },
                    );
                }
            }
            Ok((jca::OK, Some(ExternRef::new(&mut caller, KeySet(keys))?)))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::KeyManagerPrivateKey.name(),
        |mut caller: Caller<'_, T>, manager: Handle, alias: GuestArray| {
            let alias = string(&mut caller, &alias)?;
            let keys = object::<KeySet, _>(&caller, &manager)?;
            let key = keys.0.get(&alias).map(|entry| entry.key.clone());
            key.map(|key| ExternRef::new(&mut caller, key)).transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::KeyCertificateChain.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         manager: i32,
         alias: GuestArray,
         array: GuestArray,
         template: Rooted<StructRef>| {
            let alias = string(&mut caller, &alias)?;
            let chain = if manager != 0 {
                object::<KeySet, _>(&caller, &handle)?
                    .0
                    .get(&alias)
                    .map(|entry| entry.certificates.clone())
            } else {
                let alias = alias.to_lowercase();
                let store = state::<KeyStore, _>(&caller, &handle)?;
                let store = store.lock().expect("keystore");
                match store
                    .entries
                    .as_ref()
                    .and_then(|entries| entries.get(&alias))
                {
                    Some(Entry::Private { chain, .. }) if !chain.is_empty() => Some(chain.clone()),
                    _ => None,
                }
            };
            chain
                .map(|chain| certificate_array(&mut caller, &array, &template, chain))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::PrivateKeyAlgorithm.name(),
        |mut caller: Caller<'_, T>, key: Handle, template: GuestArray| {
            let key = object::<PKey<Private>, _>(&caller, &key)?;
            let name = super::super::signature::keys::key_name(key.id());
            char_array(&mut caller, &template, name.encode_utf16())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::PrivateKeyEncode.name(),
        |mut caller: Caller<'_, T>, key: Handle, template: GuestArray| {
            let key = object::<PKey<Private>, _>(&caller, &key)?;
            let encoding = Zeroizing::new(key.private_key_to_pkcs8()?);
            bytes_array(&mut caller, &template, &encoding)
        },
    )?;
    Ok(())
}
