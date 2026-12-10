//! OpenSSL PKCS#12 writing with a safe bag for each Java keystore entry.

use std::collections::BTreeSet;

use openssl::hash::MessageDigest;

use super::*;
use crate::runtime_cli::archive::crypto::trust::cert_path::{der, next_element};

const ITERATIONS: c_int = 10_000;
const TRUSTED_KEY_USAGE: &CStr = c"2.16.840.1.113894.746875.1.1";

unsafe extern "C" {
    fn PKCS12_SAFEBAG_create_cert(certificate: *mut ffi::X509) -> *mut RawBag;
    fn PKCS12_SAFEBAG_create_pkcs8_encrypt(
        cipher: c_int,
        password: *const c_char,
        password_len: c_int,
        salt: *mut u8,
        salt_len: c_int,
        iterations: c_int,
        key: *mut ffi::PKCS8_PRIV_KEY_INFO,
    ) -> *mut RawBag;
    fn PKCS12_add_localkeyid(bag: *mut RawBag, id: *const u8, length: c_int) -> c_int;
    fn PKCS12_add_friendlyname_utf8(bag: *mut RawBag, name: *const c_char, length: c_int) -> c_int;
    fn PKCS12_add1_attr_by_txt(
        bag: *mut RawBag,
        oid: *const c_char,
        kind: c_int,
        value: *const u8,
        length: c_int,
    ) -> c_int;
    fn PKCS12_pack_p7data(bags: *mut ffi::OPENSSL_STACK) -> *mut ffi::PKCS7;
    fn PKCS12_pack_p7encdata(
        cipher: c_int,
        password: *const c_char,
        password_len: c_int,
        salt: *mut u8,
        salt_len: c_int,
        iterations: c_int,
        bags: *mut ffi::OPENSSL_STACK,
    ) -> *mut ffi::PKCS7;
    fn PKCS12_add_safes(safes: *mut ffi::OPENSSL_STACK, kind: c_int) -> *mut ffi::PKCS12;
    fn PKCS12_pbe_crypt(
        algorithm: *const ffi::X509_ALGOR,
        password: *const c_char,
        password_len: c_int,
        input: *const u8,
        input_len: c_int,
        output: *mut *mut u8,
        output_len: *mut c_int,
        encrypt: c_int,
    ) -> *mut u8;
}

pub(in crate::runtime_cli::archive::crypto::trust) fn protect(
    key: &PKey<Private>,
    password: Option<&str>,
) -> Result<ProtectedKey, ErrorStack> {
    let bag = encrypted_key(key, password.unwrap_or_default())?;
    ProtectedKey::from_bag(&bag)
}

pub(in crate::runtime_cli::archive::crypto::trust) fn encode(
    entries: &BTreeMap<String, Entry>,
    password: Option<&str>,
) -> Result<Vec<u8>, ErrorStack> {
    let mut key_bags = Vec::new();
    let mut cert_bags = Vec::new();
    let mut issuer_certs = BTreeSet::new();
    for (name, entry) in entries {
        match &entry.contents {
            EntryContents::Trusted(cert) => {
                let bag = certificate(cert)?;
                let encoded = if let Some(metadata) = &entry.bag {
                    ordered_bag(&bag, metadata, metadata.key_id.as_deref())?
                } else {
                    friendly_name(&bag, name)?;
                    trusted(&bag)?;
                    bag_der(&bag)?
                };
                cert_bags.extend(encoded);
            }
            EntryContents::Private { key, chain } => {
                let super::super::ProtectedKey::Pkcs12(key) = key else {
                    return Err(ErrorStack::get());
                };
                let bag = key.bag()?;
                let bag = if unsafe { PKCS12_SAFEBAG_get_nid(bag.as_ptr()) } == ffi::NID_keyBag {
                    encrypted_key(&key.recover(None)?, password.unwrap_or_default())?
                } else {
                    bag
                };
                let id = if let Some(existing) = local_key_id(&bag) {
                    existing
                } else {
                    let id = entry
                        .bag
                        .as_ref()
                        .and_then(|metadata| metadata.key_id.clone())
                        .unwrap_or_else(|| format!("Time {}", entry.created).into_bytes());
                    id
                };
                let encoded = if let Some(metadata) = &entry.bag {
                    ordered_bag(&bag, metadata, Some(&id))?
                } else {
                    if alias(&bag).is_none() {
                        friendly_name(&bag, name)?;
                    }
                    if local_key_id(&bag).is_none() {
                        key_id(&bag, &id)?;
                    }
                    bag_der(&bag)?
                };
                if let Some((leaf, chain)) = chain.split_first() {
                    let leaf_bag = certificate(leaf)?;
                    friendly_name(
                        &leaf_bag,
                        entry.bag.as_ref().map_or(name.as_str(), |bag| &bag.alias),
                    )?;
                    key_id(&leaf_bag, &id)?;
                    cert_bags.extend(bag_der(&leaf_bag)?);
                    for cert in chain {
                        if issuer_certs.insert(cert.to_der()?) {
                            let issuer = certificate(cert)?;
                            cert_bags.extend(bag_der(&issuer)?);
                        }
                    }
                }
                key_bags.extend(encoded);
            }
        }
    }

    let pass = password.map(password_bytes).transpose()?;
    let mut safes = Stack::<Safe>::new()?;
    if !key_bags.is_empty() {
        safes.push(data_safe(&key_bags, None)?)?;
    }
    safes.push(data_safe(&cert_bags, pass)?)?;

    // OpenSSL copies the serialized safe contents into its PKCS12 object.
    let pointer = unsafe { PKCS12_add_safes(safes.as_ptr(), ffi::NID_pkcs7_data) };
    if pointer.is_null() {
        return Err(ErrorStack::get());
    }
    let file = unsafe { Pkcs12::from_ptr(pointer) };
    if let Some((pass, len)) = pass {
        success(unsafe {
            ffi::PKCS12_set_mac(
                file.as_ptr(),
                pass,
                len,
                ptr::null_mut(),
                0,
                ITERATIONS,
                MessageDigest::sha256().as_ptr(),
            )
        })?;
    }
    file.to_der()
}

fn bag_der(bag: &BagRef) -> Result<Vec<u8>, ErrorStack> {
    metadata::der_output(|output| unsafe { i2d_PKCS12_SAFEBAG(bag.as_ptr(), output) })
}

fn ordered_bag(
    bag: &BagRef,
    metadata: &Metadata,
    key_id: Option<&[u8]>,
) -> Result<Vec<u8>, ErrorStack> {
    let encoded = bag_der(bag)?;
    let (_, body) = next_element(&mut encoded.as_slice()).ok_or_else(ErrorStack::get)?;
    let mut rest = body;
    next_element(&mut rest).ok_or_else(ErrorStack::get)?;
    next_element(&mut rest).ok_or_else(ErrorStack::get)?;
    let mut updated = body[..body.len() - rest.len()].to_vec();
    updated.extend(der(0x31, &metadata.attributes_der(key_id)?));
    Ok(der(0x30, &updated))
}

fn encrypted_key(key: &PKey<Private>, password: &str) -> Result<Bag, ErrorStack> {
    let (pass, len) = password_bytes(password)?;
    let pkcs8 = unsafe { ffi::EVP_PKEY2PKCS8(key.as_ptr()) };
    if pkcs8.is_null() {
        return Err(ErrorStack::get());
    }
    // Bag creation encrypts the input and leaves ownership of the PKCS8 structure with us.
    let bag = unsafe {
        let bag = PKCS12_SAFEBAG_create_pkcs8_encrypt(
            ffi::NID_aes_256_cbc,
            pass,
            len,
            ptr::null_mut(),
            0,
            ITERATIONS,
            pkcs8,
        );
        ffi::PKCS8_PRIV_KEY_INFO_free(pkcs8);
        bag
    };
    owned_bag(bag)
}

fn data_safe(bags: &[u8], password: Option<(*const c_char, c_int)>) -> Result<Safe, ErrorStack> {
    let empty = Stack::<Bag>::new()?;
    // Let OpenSSL allocate the content object and generate the PBE parameters.
    let pointer = unsafe {
        match password {
            Some((pass, len)) => PKCS12_pack_p7encdata(
                ffi::NID_aes_256_cbc,
                pass,
                len,
                ptr::null_mut(),
                0,
                ITERATIONS,
                empty.as_ptr(),
            ),
            None => PKCS12_pack_p7data(empty.as_ptr()),
        }
    };
    if pointer.is_null() {
        return Err(ErrorStack::get());
    }
    let safe = unsafe { Safe::from_ptr(pointer) };
    let encoded = der(0x30, bags);
    let length = c_int::try_from(encoded.len()).map_err(|_| ErrorStack::get())?;
    // Using the opaque SafeContents bytes retains the original order of attribute values.
    if let Some((pass, len)) = password {
        replace_encrypted_contents(&safe, pass, len, &encoded, length)?;
    } else {
        // The data packing function initialized the data arm of this owned PKCS7.
        let contents = unsafe { (*safe.as_ptr()).d.data };
        success(unsafe { ffi::ASN1_OCTET_STRING_set(contents, encoded.as_ptr(), length) })?;
    }
    Ok(safe)
}

fn replace_encrypted_contents(
    safe: &SafeRef,
    pass: *const c_char,
    pass_len: c_int,
    contents: &[u8],
    length: c_int,
) -> Result<(), ErrorStack> {
    // The encrypted data packing function initialized this union arm and both fields.
    let content = unsafe { &*(*(*safe.as_ptr()).d.encrypted).enc_data };
    let mut encrypted_len = 0;
    let encrypted = unsafe {
        PKCS12_pbe_crypt(
            content.algorithm,
            pass,
            pass_len,
            contents.as_ptr(),
            length,
            ptr::null_mut(),
            &mut encrypted_len,
            1,
        )
    };
    if encrypted.is_null() {
        return Err(ErrorStack::get());
    }
    // The setter copies the bytes. Release the temporary buffer through OpenSSL.
    let status = unsafe {
        let status = ffi::ASN1_OCTET_STRING_set(content.enc_data, encrypted, encrypted_len);
        ffi::OPENSSL_free(encrypted.cast());
        status
    };
    success(status)
}

fn certificate(certificate: &X509) -> Result<Bag, ErrorStack> {
    owned_bag(unsafe { PKCS12_SAFEBAG_create_cert(certificate.as_ptr()) })
}

fn owned_bag(bag: *mut RawBag) -> Result<Bag, ErrorStack> {
    if bag.is_null() {
        Err(ErrorStack::get())
    } else {
        Ok(unsafe { Bag::from_ptr(bag) })
    }
}

fn friendly_name(bag: &BagRef, name: &str) -> Result<(), ErrorStack> {
    let (name, len) = password_bytes(name)?;
    success(unsafe { PKCS12_add_friendlyname_utf8(bag.as_ptr(), name, len) })
}

fn key_id(bag: &BagRef, id: &[u8]) -> Result<(), ErrorStack> {
    let len = c_int::try_from(id.len()).map_err(|_| ErrorStack::get())?;
    success(unsafe { PKCS12_add_localkeyid(bag.as_ptr(), id.as_ptr(), len) })
}

fn trusted(bag: &BagRef) -> Result<(), ErrorStack> {
    // A length of -1 tells the attribute writer to copy the supplied ASN.1 object.
    let usage = unsafe { ffi::OBJ_nid2obj(ffi::NID_anyExtendedKeyUsage) };
    success(unsafe {
        PKCS12_add1_attr_by_txt(
            bag.as_ptr(),
            TRUSTED_KEY_USAGE.as_ptr(),
            ffi::V_ASN1_OBJECT,
            usage.cast(),
            -1,
        )
    })
}

fn success(result: c_int) -> Result<(), ErrorStack> {
    if result == 1 {
        Ok(())
    } else {
        Err(ErrorStack::get())
    }
}
