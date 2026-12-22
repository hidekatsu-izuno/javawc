//! Open older RC2 certificate bags without enabling the OpenSSL legacy provider globally.

use std::{ffi::c_void, sync::OnceLock};

use openssl::{lib_ctx::LibCtx, provider::Provider};

use super::*;

enum Asn1Item {}

unsafe extern "C" {
    fn PKCS12_SAFEBAGS_it() -> *const Asn1Item;
    fn PKCS12_item_decrypt_d2i_ex(
        algorithm: *const ffi::X509_ALGOR,
        item: *const Asn1Item,
        password: *const c_char,
        password_len: c_int,
        content: *const ffi::ASN1_OCTET_STRING,
        zero_plaintext: c_int,
        library_context: *mut ffi::OSSL_LIB_CTX,
        properties: *const c_char,
    ) -> *mut c_void;
}

struct LegacyContext {
    _default: Provider,
    _legacy: Provider,
    context: LibCtx,
}

fn legacy_context() -> Option<&'static LegacyContext> {
    static CONTEXT: OnceLock<Option<LegacyContext>> = OnceLock::new();
    CONTEXT
        .get_or_init(|| {
            let context = LibCtx::new().ok()?;
            Some(LegacyContext {
                _default: Provider::load(Some(&context), "default").ok()?,
                _legacy: Provider::load(Some(&context), "legacy").ok()?,
                context,
            })
        })
        .as_ref()
}

pub(super) fn unpack_rc2(
    safe: &SafeRef,
    password: Password<'_>,
) -> Option<*mut ffi::OPENSSL_STACK> {
    let (pass, len) = password.parts();
    // The caller identified this safe as PKCS7 encrypted data before selecting the union arm.
    // SAFETY: The caller matched encrypted data. Check each borrowed pointer.
    let encrypted = unsafe {
        safe.as_ptr()
            .as_ref()?
            .d
            .encrypted
            .as_ref()?
            .enc_data
            .as_ref()?
    };
    if encrypted.algorithm.is_null() || encrypted.enc_data.is_null() {
        return None;
    }
    let mut oid = ptr::null();
    // SAFETY: The checked algorithm is live and only the OID output is requested.
    unsafe {
        ffi::X509_ALGOR_get0(
            &mut oid,
            ptr::null_mut(),
            ptr::null_mut(),
            encrypted.algorithm,
        )
    };
    if oid.is_null()
        || !matches!(
            // SAFETY: The non-null OID is still owned by the algorithm.
            unsafe { ffi::OBJ_obj2nid(oid) },
            ffi::NID_pbe_WithSHA1And40BitRC2_CBC | ffi::NID_pbe_WithSHA1And128BitRC2_CBC
        )
    {
        return None;
    }
    let _ = ErrorStack::get();
    let context = legacy_context()?;
    // SAFETY: The context, algorithm, password and encrypted bytes remain live.
    let bags = unsafe {
        PKCS12_item_decrypt_d2i_ex(
            encrypted.algorithm,
            PKCS12_SAFEBAGS_it(),
            pass,
            len,
            encrypted.enc_data,
            1,
            context.context.as_ptr(),
            ptr::null(),
        )
    };
    (!bags.is_null()).then_some(bags.cast())
}
