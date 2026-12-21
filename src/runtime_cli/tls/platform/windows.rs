//! Use the current user's chain engine (including inherited machine roots).
use std::{ptr, slice};
use windows_sys::Win32::Security::Cryptography::*;

struct Store(HCERTSTORE);
struct Cert(*const CERT_CONTEXT);
struct Chain(*const CERT_CHAIN_CONTEXT);

impl Drop for Store {
    fn drop(&mut self) {
        unsafe {
            CertCloseStore(self.0, 0);
        }
    }
}
impl Drop for Cert {
    fn drop(&mut self) {
        unsafe {
            CertFreeCertificateContext(self.0);
        }
    }
}
impl Drop for Chain {
    fn drop(&mut self) {
        unsafe {
            CertFreeCertificateChain(self.0);
        }
    }
}

// The owning store/chain keeps the encoded buffer alive during the copy.
unsafe fn der(cert: *const CERT_CONTEXT) -> Vec<u8> {
    unsafe { slice::from_raw_parts((*cert).pbCertEncoded, (*cert).cbCertEncoded as usize).to_vec() }
}

pub(super) fn issuers() -> Option<Vec<Vec<u8>>> {
    unsafe {
        let store = CertOpenStore(
            CERT_STORE_PROV_SYSTEM_W,
            0,
            0,
            CERT_SYSTEM_STORE_CURRENT_USER
                | CERT_STORE_OPEN_EXISTING_FLAG
                | CERT_STORE_READONLY_FLAG,
            windows_sys::core::w!("ROOT").cast(),
        );
        if store.is_null() {
            return None;
        }
        let store = Store(store);
        let mut result = Vec::new();
        let mut cert = ptr::null();
        loop {
            // Each call releases the previous context, including the last one.
            cert = CertEnumCertificatesInStore(store.0, cert);
            if cert.is_null() {
                break;
            }
            result.push(der(cert));
        }
        Some(result)
    }
}

pub(super) fn evaluate(input: &[Vec<u8>], client: bool) -> Option<Vec<Vec<u8>>> {
    let (first, rest) = input.split_first()?;
    unsafe {
        let store = CertOpenStore(CERT_STORE_PROV_MEMORY, 0, 0, 0, ptr::null());
        if store.is_null() {
            return None;
        }
        let store = Store(store);
        for bytes in rest {
            if CertAddEncodedCertificateToStore(
                store.0,
                X509_ASN_ENCODING,
                bytes.as_ptr(),
                bytes.len().try_into().ok()?,
                CERT_STORE_ADD_ALWAYS,
                ptr::null_mut(),
            ) == 0
            {
                return None;
            }
        }
        let leaf = CertCreateCertificateContext(
            X509_ASN_ENCODING,
            first.as_ptr(),
            first.len().try_into().ok()?,
        );
        if leaf.is_null() {
            return None;
        }
        let leaf = Cert(leaf);
        let mut usage = if client {
            szOID_PKIX_KP_CLIENT_AUTH
        } else {
            szOID_PKIX_KP_SERVER_AUTH
        }
        .cast_mut();
        let params = CERT_CHAIN_PARA {
            cbSize: size_of::<CERT_CHAIN_PARA>() as u32,
            RequestedUsage: CERT_USAGE_MATCH {
                dwType: USAGE_MATCH_TYPE_AND,
                Usage: CTL_USAGE {
                    cUsageIdentifier: 1,
                    rgpszUsageIdentifier: &mut usage,
                },
            },
            ..Default::default()
        };
        let mut chain = ptr::null_mut();
        if CertGetCertificateChain(
            ptr::null_mut(),
            leaf.0,
            ptr::null(),
            store.0,
            &params,
            CERT_CHAIN_CACHE_ONLY_URL_RETRIEVAL | CERT_CHAIN_DISABLE_AUTH_ROOT_AUTO_UPDATE,
            ptr::null(),
            &mut chain,
        ) == 0
            || chain.is_null()
        {
            return None;
        }
        let chain = Chain(chain);
        let mut ssl = HTTPSPolicyCallbackData {
            Anonymous: HTTPSPolicyCallbackData_0 {
                cbSize: size_of::<HTTPSPolicyCallbackData>() as u32,
            },
            dwAuthType: if client {
                AUTHTYPE_CLIENT
            } else {
                AUTHTYPE_SERVER
            },
            ..Default::default()
        };
        let policy = CERT_CHAIN_POLICY_PARA {
            cbSize: size_of::<CERT_CHAIN_POLICY_PARA>() as u32,
            pvExtraPolicyPara: ptr::from_mut(&mut ssl).cast(),
            ..Default::default()
        };
        let mut status = CERT_CHAIN_POLICY_STATUS {
            cbSize: size_of::<CERT_CHAIN_POLICY_STATUS>() as u32,
            ..Default::default()
        };
        if CertVerifyCertificateChainPolicy(CERT_CHAIN_POLICY_SSL, chain.0, &policy, &mut status)
            == 0
            || status.dwError != 0
            || (*chain.0).cChain == 0
        {
            return None;
        }
        let path = &**(*chain.0).rgpChain;
        Some(
            (0..path.cElement as usize)
                .map(|i| der((**path.rgpElement.add(i)).pCertContext))
                .collect(),
        )
    }
}
