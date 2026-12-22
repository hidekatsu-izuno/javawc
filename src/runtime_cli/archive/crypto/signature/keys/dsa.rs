//! SUN AlgorithmParameters backed by OpenSSL DSA domains.
use super::*;
use foreign_types::ForeignType;
use openssl::pkey::Params;
use std::{
    ffi::{c_char, c_long},
    ptr,
};

// openssl-rs exposes key encodings, but not the parameter-only sequence or
// the EVP subprime length control.
unsafe extern "C" {
    fn EVP_PKEY_CTX_ctrl_str(
        ctx: *mut ffi::EVP_PKEY_CTX,
        name: *const c_char,
        value: *const c_char,
    ) -> i32;
    fn EVP_PKEY_param_check(ctx: *mut ffi::EVP_PKEY_CTX) -> i32;
    fn i2d_DSAparams(dsa: *const ffi::DSA, out: *mut *mut u8) -> i32;
    fn d2i_DSAparams(out: *mut *mut ffi::DSA, bytes: *mut *const u8, len: c_long) -> *mut ffi::DSA;
}

fn generate(bits: i32, qbits: i32) -> Option<Dsa<Params>> {
    let qbits = match (bits, qbits) {
        (512..=1024, 0 | 160) if bits % 64 == 0 => 160,
        (2048, 0 | 224) => 224,
        (2048 | 3072, 256) | (3072, 0) => 256,
        _ => return None,
    };
    let domain = if qbits == 160 {
        Dsa::generate_params(bits as u32).ok()?
    } else {
        let mut ctx = PkeyCtx::new_id(Id::DSA).ok()?;
        ctx.paramgen_init().ok()?;
        ctx.set_dsa_paramgen_bits(bits as u32).ok()?;
        let value = if qbits == 224 { c"224" } else { c"256" };
        // SAFETY: The context is exclusively owned and the arguments are static C strings.
        if unsafe {
            EVP_PKEY_CTX_ctrl_str(
                ctx.as_ptr(),
                c"dsa_paramgen_q_bits".as_ptr(),
                value.as_ptr(),
            )
        } <= 0
        {
            let _ = ErrorStack::get();
            return None;
        }
        ctx.paramgen().ok()?.dsa().ok()?
    };
    (domain.p().num_bits() == bits && domain.q().num_bits() == qbits).then_some(domain)
}

fn der(domain: &Dsa<Params>) -> Option<Vec<u8>> {
    // SAFETY: Query the encoded size first. The domain cannot change between calls.
    let len = unsafe { i2d_DSAparams(domain.as_ptr(), ptr::null_mut()) };
    if len <= 0 {
        let _ = ErrorStack::get();
        return None;
    }
    let mut bytes = vec![0; len as usize];
    let mut cursor = bytes.as_mut_ptr();
    // SAFETY: The unchanged domain fits the buffer sized by the preceding query.
    if unsafe { i2d_DSAparams(domain.as_ptr(), &mut cursor) } != len {
        let _ = ErrorStack::get();
        return None;
    }
    Some(bytes)
}

fn decode(bytes: &[u8]) -> Option<Dsa<Params>> {
    let mut cursor = bytes.as_ptr();
    // SAFETY: A null output slot requests a new, owned DSA object.
    let raw = unsafe { d2i_DSAparams(ptr::null_mut(), &mut cursor, bytes.len().try_into().ok()?) };
    if raw.is_null() {
        let _ = ErrorStack::get();
        return None;
    }
    // SAFETY: The non-null decoder result transfers ownership to Dsa.
    let domain = unsafe { Dsa::<Params>::from_ptr(raw) };
    (der(&domain)? == bytes).then_some(domain)
}

fn domain(p: &BigNum, q: &BigNum, g: &BigNum) -> Option<Dsa<Params>> {
    use openssl::bn::BigNumRef;
    Dsa::from_pqg(
        BigNumRef::to_owned(p).ok()?,
        BigNumRef::to_owned(q).ok()?,
        BigNumRef::to_owned(g).ok()?,
    )
    .ok()
}

fn encode(p: &BigNum, q: &BigNum, g: &BigNum) -> Option<Vec<u8>> {
    der(&domain(p, q, g)?)
}

fn configure(p: &BigNum, q: &BigNum, g: &BigNum) -> Option<PKey<Params>> {
    let bits = p.num_bits();
    if !matches!(
        (bits, q.num_bits()),
        (512..=1024, 160) | (2048, 224 | 256) | (3072, 256)
    ) || bits % 64 != 0
        || p.is_negative()
        || q.is_negative()
        || g.is_negative()
        || g.num_bits() > bits
    {
        return None;
    }
    let key = PKey::from_dsa(domain(p, q, g)?).ok()?;
    let ctx = PkeyCtx::new(&key).ok()?;
    // SAFETY: The context borrows a live EVP_PKEY containing the caller's domain.
    if unsafe { EVP_PKEY_param_check(ctx.as_ptr()) } != 1 {
        let _ = ErrorStack::get();
        return None;
    }
    Some(key)
}

fn pair(params: &PKey<Params>) -> std::result::Result<(PKey<Private>, PKey<Public>), ErrorStack> {
    let mut ctx = PkeyCtx::new(params)?;
    ctx.keygen_init()?;
    let private = ctx.keygen()?;
    let public = PKey::public_key_from_der(&private.public_key_to_der()?)?;
    Ok((private, public))
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::DsaConfigure.name(),
        |mut caller: Caller<'_, T>, p: Handle, q: Handle, g: Handle| {
            let configured = configure(
                object(&caller, &p)?,
                object(&caller, &q)?,
                object(&caller, &g)?,
            );
            configured
                .map(|params| ExternRef::new(&mut caller, params))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::DsaGenerate.name(),
        |mut caller: Caller<'_, T>, params: Handle| match pair(object(&caller, &params)?) {
            Ok((private, public)) => Ok((
                Some(ExternRef::new(&mut caller, private)?),
                Some(ExternRef::new(&mut caller, public)?),
            )),
            Err(_) => Ok((None, None)),
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::DsaParameters.name(),
        |mut caller: Caller<'_, T>, size: i32, subprime: i32, input: Option<GuestArray>| {
            let domain = if let Some(input) = input {
                let n = input.len(&caller)? as usize;
                input.with_i8_range(&mut caller, 0, n, decode)?
            } else {
                generate(size, subprime)
            };
            let Some(domain) = domain else {
                return Ok((None, None, None));
            };
            Ok((
                Some(ExternRef::new(&mut caller, domain.p().to_owned()?)?),
                Some(ExternRef::new(&mut caller, domain.q().to_owned()?)?),
                Some(ExternRef::new(&mut caller, domain.g().to_owned()?)?),
            ))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::DsaParameterDer.name(),
        |mut caller: Caller<'_, T>, p: Handle, q: Handle, g: Handle, template: GuestArray| {
            encode(
                object(&caller, &p)?,
                object(&caller, &q)?,
                object(&caller, &g)?,
            )
            .map(|bytes| bytes_array(&mut caller, &template, &bytes))
            .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::DsaParameterText.name(),
        |mut caller: Caller<'_, T>, p: Handle, q: Handle, g: Handle, template: GuestArray| {
            let text = format!(
                "\n\tp: {}\n\tq: {}\n\tg: {}\n",
                parameter_hex(object(&caller, &p)?),
                parameter_hex(object(&caller, &q)?),
                parameter_hex(object(&caller, &g)?)
            );
            char_array(&mut caller, &template, text.encode_utf16())
        },
    )?;
    Ok(())
}
