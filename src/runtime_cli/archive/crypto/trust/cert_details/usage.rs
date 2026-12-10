//! Decode the Java boolean form of the X.509 key-usage extension.

use foreign_types::ForeignTypeRef;
use openssl::x509::{X509, X509Ref};
use openssl_sys as ffi;

use super::*;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::CertificateKeyUsage.name(),
        |mut caller: Caller<'_, T>, handle: Handle, template: GuestArray| {
            let cert = object::<X509, _>(&caller, &handle)?;
            let usage = key_usage(cert);
            usage
                .map(|usage| bytes_array(&mut caller, &template, &usage))
                .transpose()
        },
    )?;
    Ok(())
}

fn key_usage(cert: &X509Ref) -> Option<Vec<u8>> {
    let mut encoded = extension(cert, ffi::NID_key_usage)?;
    let (tag, value) = super::super::cert_path::next_element(&mut encoded)?;
    let (&unused, bytes) = value.split_first()?;
    if tag != 3 || !encoded.is_empty() || unused >= 8 {
        return None;
    }
    let bit_count = (bytes.len() * 8).checked_sub(usize::from(unused))?;
    let mut result = vec![0; bit_count.max(9)];
    for (bit, enabled) in result.iter_mut().take(bit_count).enumerate() {
        *enabled = u8::from(bytes[bit / 8] & (0x80 >> (bit % 8)) != 0);
    }
    Some(result)
}

pub(super) fn extension(cert: &X509Ref, nid: i32) -> Option<&[u8]> {
    // SAFETY: certificate points to a live X509 object.
    let index = unsafe { ffi::X509_get_ext_by_NID(cert.as_ptr(), nid, -1) };
    extension_at(cert, index)
}

pub(super) fn extension_at(cert: &X509Ref, index: i32) -> Option<&[u8]> {
    // SAFETY: extension and string pointers borrow storage from the live certificate.
    unsafe {
        if index < 0 {
            return None;
        }
        let extension = ffi::X509_get_ext(cert.as_ptr(), index);
        if extension.is_null() {
            return None;
        }
        let octets = ffi::X509_EXTENSION_get_data(extension);
        if octets.is_null() {
            return None;
        }
        let len = ffi::ASN1_STRING_length(octets.cast());
        let data = ffi::ASN1_STRING_get0_data(octets.cast());
        if len == 0 {
            return Some(&[]);
        }
        if len < 0 || data.is_null() {
            return None;
        }
        Some(std::slice::from_raw_parts(data, len as usize))
    }
}
