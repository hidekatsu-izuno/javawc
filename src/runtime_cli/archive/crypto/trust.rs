//! Certificate trust material for Java KeyStore and JSSE.

use crate::runtime_cli::archive::object::{Payload as _, PayloadAllocator, PayloadType as _};

mod keys;
mod pkcs12;
pub(super) mod principal;

pub(super) use keys::manager_identities;

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use javawc::wasm::archive_runtime::{self as abi, Import, crypto as jca};
use openssl::{
    stack::Stack,
    x509::{CrlStatus, X509, X509Crl, X509PurposeId, X509StoreContext},
};
use wasmtime::{
    ArrayRef, ArrayRefPre, Caller, ExternRef, Linker, Result, Rooted, StructRef, Val,
    error::Context,
};
use zeroize::Zeroizing;

use super::{GuestArray, Handle, state, string};
use crate::runtime_cli::{
    archive::{http::units, structured::take_bytes},
    http_io::bytes_array,
    tls,
};

#[derive(Default)]
struct KeyStore {
    entries: Option<BTreeMap<String, Entry>>,
}

enum Entry {
    Trusted(X509),
    Private {
        key: pkcs12::ProtectedKey,
        chain: Vec<X509>,
    },
}

impl Entry {
    fn certificate(&self) -> Option<&X509> {
        match self {
            Self::Trusted(certificate) => Some(certificate),
            Self::Private { chain, .. } => chain.first(),
        }
    }
}

pub(super) enum Trust {
    Platform,
    Anchors(Vec<X509>),
}

impl Trust {
    pub(super) fn anchors(&self) -> Option<&[X509]> {
        match self {
            Self::Platform => None,
            Self::Anchors(certs) => Some(certs),
        }
    }

    fn issuers(&self) -> Result<Vec<X509>> {
        if let Self::Anchors(certs) = self {
            return Ok(certs.clone());
        }
        let store = tls::trust_store(None)?.build();
        // This store is local and remains unchanged while its certificates are copied.
        #[allow(deprecated)]
        Ok(store
            .objects()
            .iter()
            .filter_map(|entry| entry.x509().map(ToOwned::to_owned))
            .collect())
    }

    fn accepts(&self, chain: Vec<X509>, client: bool) -> Result<bool> {
        let mut certificates = chain.into_iter();
        let Some(leaf) = certificates.next() else {
            return Ok(false);
        };
        let mut others = Stack::new()?;
        for certificate in certificates {
            others.push(certificate)?;
        }
        let mut store = tls::trust_store(self.anchors())?;
        let purpose = if client {
            X509PurposeId::SSL_CLIENT
        } else {
            X509PurposeId::SSL_SERVER
        };
        store.set_purpose(purpose)?;
        let mut context = X509StoreContext::new()?;
        Ok(context.init(&store.build(), &leaf, &others, |verify| {
            verify.verify_cert()
        })?)
    }
}

pub(super) fn object<'a, V: 'static, T>(caller: &'a Caller<'_, T>, ref_: &Handle) -> Result<&'a V> {
    ref_.data(caller)?
        .and_then(|data| data.downcast_ref::<V>())
        .context("invalid TLS state")
}

pub(super) fn manager<'a, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a Trust> {
    object(caller, handle)
}

fn password<T>(
    caller: &mut Caller<'_, T>,
    chars: Option<GuestArray>,
) -> Result<Option<Zeroizing<String>>> {
    chars
        .map(|chars| {
            let units = Zeroizing::new(units(caller, &chars)?);
            Ok(Zeroizing::new(String::from_utf16_lossy(&units)))
        })
        .transpose()
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::TlsSessionChain.name(),
        |mut caller: Caller<'_, T>,
         session: Option<Handle>,
         peer: i32,
         array: GuestArray,
         template: Rooted<StructRef>| {
            let Some(session) = session.as_ref() else {
                return Ok(None);
            };
            let certificates = object::<Arc<tls::Session>, _>(&caller, session)?
                .chain(peer != 0)
                .to_vec();
            if certificates.is_empty() {
                return Ok(None);
            }
            certificate_array(&mut caller, &array, &template, certificates).map(Some)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TrustAlgorithm.name(),
        |mut caller: Caller<'_, T>, kind: i32, algorithm: GuestArray| {
            let name = string(&mut caller, &algorithm)?.to_ascii_uppercase();
            let supported = match kind {
                jca::PKCS12_KEYSTORE => name == "PKCS12",
                jca::X509_CERTIFICATES => matches!(name.as_str(), "X.509" | "X509"),
                jca::X509_TRUST_MANAGER => matches!(name.as_str(), "PKIX" | "SUNX509"),
                jca::X509_KEY_MANAGER => matches!(name.as_str(), "NEWSUNX509" | "SUNX509" | "PKIX"),
                _ => false,
            };
            Ok(if supported { jca::OK } else { jca::UNSUPPORTED })
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::KeyStoreOpen.name(),
        |mut caller: Caller<'_, T>| {
            ExternRef::new(&mut caller, Arc::new(Mutex::new(KeyStore::default())))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::KeyStoreLoad.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         stream: Option<Handle>,
         password: Option<GuestArray>| {
            let entries = if let Some(stream) = stream {
                let bytes = Zeroizing::new(take_bytes(&caller, &stream)?);
                let password = self::password(&mut caller, password)?;
                match pkcs12::entries(&bytes, password.as_ref().map(|p| p.as_str())) {
                    Ok(entries) => entries,
                    Err(_) => return Ok(jca::FAILED),
                }
            } else {
                BTreeMap::new()
            };
            let state = state::<KeyStore, _>(&caller, &handle)?;
            state.lock().expect("keystore").entries = Some(entries);
            Ok(jca::OK)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::KeyStoreSize.name(),
        |caller: Caller<'_, T>, handle: Handle| {
            let state = state::<KeyStore, _>(&caller, &handle)?;
            let state = state.lock().expect("keystore");
            Ok(state
                .entries
                .as_ref()
                .map_or(-1, |entries| entries.len() as i32))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::KeyStoreCertificate.name(),
        |mut caller: Caller<'_, T>, handle: Handle, alias: GuestArray| {
            let alias = string(&mut caller, &alias)?.to_lowercase();
            let state = state::<KeyStore, _>(&caller, &handle)?;
            let certificate = state
                .lock()
                .expect("keystore")
                .entries
                .as_ref()
                .and_then(|entries| entries.get(&alias))
                .and_then(Entry::certificate)
                .cloned();
            certificate
                .map(|certificate| ExternRef::new(&mut caller, certificate))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::KeyStoreSetCertificate.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         alias: GuestArray,
         certificate: Option<Handle>| {
            let alias = string(&mut caller, &alias)?.to_lowercase();
            let cert = certificate
                .as_ref()
                .map(|cert| object::<X509, _>(&caller, cert))
                .transpose()?
                .cloned();
            let state = state::<KeyStore, _>(&caller, &handle)?;
            let mut state = state.lock().expect("keystore");
            let Some(entries) = state.entries.as_mut() else {
                return Ok(jca::UNINITIALIZED);
            };
            if let Some(cert) = cert {
                if matches!(entries.get(&alias), Some(Entry::Private { .. })) {
                    return Ok(jca::FAILED);
                }
                entries.insert(alias, Entry::Trusted(cert));
            } else {
                entries.remove(&alias);
            }
            Ok(jca::OK)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::CertificateRead.name(),
        |mut caller: Caller<'_, T>, stream: Handle| {
            let bytes = take_bytes(&caller, &stream)?;
            let cert = X509::from_der(&bytes)
                .or_else(|_| X509::from_pem(&bytes))
                .ok();
            cert.map(|cert| ExternRef::new(&mut caller, cert))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::CertificateEncode.name(),
        |mut caller: Caller<'_, T>, certificate: Handle, template: GuestArray| {
            let bytes = object::<X509, _>(&caller, &certificate)?.to_der()?;
            bytes_array(&mut caller, &template, &bytes)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::CertificateCompare.name(),
        |caller: Caller<'_, T>, left: Handle, right: Handle| {
            Ok(i32::from(
                object::<X509, _>(&caller, &left)? == object::<X509, _>(&caller, &right)?,
            ))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::CertificateHash.name(),
        |caller: Caller<'_, T>, certificate: Handle| {
            let encoding = object::<X509, _>(&caller, &certificate)?.to_der()?;
            Ok(encoding.into_iter().fold(1i32, |hash, byte| {
                hash.wrapping_mul(31).wrapping_add(i32::from(byte as i8))
            }))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsTrustManager.name(),
        |mut caller: Caller<'_, T>, store: Option<Handle>| {
            let trust = if let Some(store) = store {
                let store = state::<KeyStore, _>(&caller, &store)?;
                let state = store.lock().expect("keystore");
                let Some(entries) = state.entries.as_ref() else {
                    return Ok(None);
                };
                let mut anchors = Vec::new();
                for certificate in entries.values().filter_map(Entry::certificate) {
                    if !anchors.contains(certificate) {
                        anchors.push(certificate.clone());
                    }
                }
                Trust::Anchors(anchors)
            } else {
                Trust::Platform
            };
            Ok(Some(ExternRef::new(&mut caller, trust)?))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsTrustIssuers.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         array: GuestArray,
         template: Rooted<StructRef>| {
            let issuers = manager(&caller, &handle)?.issuers()?;
            certificate_array(&mut caller, &array, &template, issuers)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsTrustCheck.name(),
        |mut caller: Caller<'_, T>, handle: Handle, chain: GuestArray, client: i32| {
            let Some(chain) = certificates(&mut caller, &chain)? else {
                return Ok(jca::FAILED);
            };
            let accepted = manager(&caller, &handle)?
                .accepts(chain, client != 0)
                .unwrap_or(false);
            Ok(if accepted { jca::OK } else { jca::FAILED })
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsTrustEndpoint.name(),
        |mut caller: Caller<'_, T>,
         chain: GuestArray,
         algorithm: GuestArray,
         peer: Option<GuestArray>,
         names: Option<GuestArray>| {
            let algorithm = string(&mut caller, &algorithm)?;
            if !algorithm.eq_ignore_ascii_case("HTTPS") || chain.len(&caller)? == 0 {
                return Ok(jca::FAILED);
            }
            let Some(leaf) = certificate(&mut caller, &chain, 0)? else {
                return Ok(jca::FAILED);
            };
            let peer = peer
                .as_ref()
                .map(|peer| string(&mut caller, peer))
                .transpose()?;
            let sni = match names {
                Some(names) => requested_hostname(&mut caller, &names)?,
                None => None,
            };
            let matched = tls::verification::matches_endpoint(&leaf, peer.as_deref(), sni);
            Ok(if matched { jca::OK } else { jca::FAILED })
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::CertificateSerial.name(),
        |mut caller: Caller<'_, T>, handle: Handle| {
            let serial = object::<X509, _>(&caller, &handle)?
                .serial_number()
                .to_bn()?;
            ExternRef::new(&mut caller, serial)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::CrlRead.name(),
        |mut caller: Caller<'_, T>, stream: Handle| {
            let bytes = take_bytes(&caller, &stream)?;
            let crl = X509Crl::from_der(&bytes)
                .or_else(|_| X509Crl::from_pem(&bytes))
                .ok();
            crl.map(|crl| ExternRef::new(&mut caller, Arc::new(crl)))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::CrlEncode.name(),
        |mut caller: Caller<'_, T>, handle: Handle, template: GuestArray| {
            let bytes = object::<Arc<X509Crl>, _>(&caller, &handle)?.to_der()?;
            bytes_array(&mut caller, &template, &bytes)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::CrlRevoked.name(),
        |caller: Caller<'_, T>, crl: Handle, certificate: Handle| {
            let crl = object::<Arc<X509Crl>, _>(&caller, &crl)?;
            let cert = object::<X509, _>(&caller, &certificate)?;
            Ok(i32::from(matches!(
                crl.get_by_cert(cert),
                CrlStatus::Revoked(_)
            )))
        },
    )?;
    principal::link(linker)?;
    keys::link(linker)
}

pub(super) fn certificate_array<T>(
    caller: &mut Caller<'_, T>,
    array: &GuestArray,
    template: &Rooted<StructRef>,
    certificates: Vec<X509>,
) -> Result<GuestArray> {
    let array_type = array.ty(&*caller)?;
    let cert_type = template.ty(&*caller)?;
    let array = ArrayRefPre::new(&mut *caller, array_type);
    let cert = PayloadAllocator::new(&mut *caller, cert_type);
    let mut values = Vec::with_capacity(certificates.len());
    for certificate in certificates {
        let certificate = ExternRef::new(&mut *caller, certificate)?;
        let certificate =
            PayloadAllocator::allocate(&mut *caller, &cert, &[Val::ExternRef(Some(certificate))])?;
        values.push(Val::AnyRef(Some(certificate.to_anyref())));
    }
    ArrayRef::new_fixed(caller, &array, &values)
}

pub(super) fn certificates<T>(
    caller: &mut Caller<'_, T>,
    chain: &GuestArray,
) -> Result<Option<Vec<X509>>> {
    let mut certificates = Vec::new();
    for index in 0..chain.len(&*caller)? {
        let Some(certificate) = certificate(caller, chain, index)? else {
            return Ok(None);
        };
        certificates.push(certificate);
    }
    Ok(Some(certificates))
}

fn certificate<T>(
    caller: &mut Caller<'_, T>,
    chain: &GuestArray,
    index: u32,
) -> Result<Option<X509>> {
    let value = chain.get(&mut *caller, index)?;
    let Some(value) = value.anyref().flatten() else {
        return Ok(None);
    };
    let Some(value) = value.as_struct(&*caller)? else {
        return Ok(None);
    };
    if value.ty(&*caller)?.payload_field(0).is_none() {
        return Ok(None);
    }
    let field = value.payload_field(&mut *caller, 0)?;
    let Some(handle) = field.externref().flatten() else {
        return Ok(None);
    };
    Ok(handle
        .data(&*caller)?
        .and_then(|data| data.downcast_ref::<X509>())
        .cloned())
}

fn requested_hostname<T>(caller: &mut Caller<'_, T>, names: &GuestArray) -> Result<Option<String>> {
    for index in 0..names.len(&*caller)? {
        let name = names.get(&mut *caller, index)?;
        let Some(name) = name.anyref().flatten() else {
            continue;
        };
        let Some(name) = name.as_struct(&*caller)? else {
            continue;
        };
        if name.ty(&*caller)?.payload_field(1).is_none()
            || name.payload_field(&mut *caller, 0)?.i32() != Some(0)
        {
            continue;
        }
        let encoded = name.payload_field(&mut *caller, 1)?;
        if let Some(encoded) = encoded.anyref().flatten()
            && let Some(encoded) = encoded.as_array(&*caller)?
        {
            let bytes = super::session::sni::byte_values(caller, &encoded)?;
            if let Some(host) = std::str::from_utf8(&bytes).ok().and_then(tls::ascii_host) {
                return Ok(Some(host));
            }
        }
    }
    Ok(None)
}
