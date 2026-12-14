//! PKCS #3 key material and PBKDF2 for SunJCE-compatible factories.

use super::*;
use openssl::dh::Dh;

pub(super) fn generate(size: u32) -> std::result::Result<PKey<Private>, ErrorStack> {
    let p = match size {
        768 => BigNum::get_rfc2409_prime_768(),
        1024 => BigNum::get_rfc2409_prime_1024(),
        1536 => BigNum::get_rfc3526_prime_1536(),
        2048 => BigNum::get_rfc3526_prime_2048(),
        3072 => BigNum::get_rfc3526_prime_3072(),
        4096 => BigNum::get_rfc3526_prime_4096(),
        6144 => BigNum::get_rfc3526_prime_6144(),
        8192 => BigNum::get_rfc3526_prime_8192(),
        _ => return Err(ErrorStack::get()),
    }?;
    PKey::from_dh(Dh::from_pqg(p, None, BigNum::from_u32(2)?)?.generate_key()?)
}

const DIGESTS: [(&str, fn() -> MessageDigest); 5] = [
    ("PBKDF2WithHmacSHA1", MessageDigest::sha1),
    ("PBKDF2WithHmacSHA224", MessageDigest::sha224),
    ("PBKDF2WithHmacSHA256", MessageDigest::sha256),
    ("PBKDF2WithHmacSHA384", MessageDigest::sha384),
    ("PBKDF2WithHmacSHA512", MessageDigest::sha512),
];

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::DhComponent.name(),
        |mut caller: Caller<'_, T>, key: Handle, private: i32, component: i32| {
            let value = if private != 0 {
                let dh = object::<PKey<Private>, _>(&caller, &key)?.dh()?;
                match component {
                    0 => dh.prime_p(),
                    1 => dh.generator(),
                    _ => dh.private_key(),
                }
                .to_owned()?
            } else {
                let dh = object::<PKey<Public>, _>(&caller, &key)?.dh()?;
                match component {
                    0 => dh.prime_p(),
                    1 => dh.generator(),
                    _ => dh.public_key(),
                }
                .to_owned()?
            };
            ExternRef::new(&mut caller, value)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::DhImport.name(),
        |mut caller: Caller<'_, T>, private: i32, value: Handle, p: Handle, g: Handle| {
            let p = openssl::bn::BigNumRef::to_owned(object::<BigNum, _>(&caller, &p)?)?;
            let g = openssl::bn::BigNumRef::to_owned(object::<BigNum, _>(&caller, &g)?)?;
            let value = openssl::bn::BigNumRef::to_owned(object::<BigNum, _>(&caller, &value)?)?;
            if p.is_negative()
                || !p.is_odd()
                || p.num_bits() > 8192
                || g.is_negative()
                || value.is_negative()
                || value.num_bits() > 8192
                || g >= p
            {
                return Ok(None);
            }
            let dh = Dh::from_pqg(p, None, g);
            if private != 0 {
                dh.and_then(|dh| dh.set_private_key(value))
                    .and_then(PKey::from_dh)
                    .ok()
                    .map(|key| ExternRef::new(&mut caller, key))
                    .transpose()
            } else {
                dh.and_then(|dh| dh.set_public_key(value))
                    .and_then(PKey::from_dh)
                    .ok()
                    .map(|key| ExternRef::new(&mut caller, key))
                    .transpose()
            }
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::PbkdfOpen.name(),
        |mut caller: Caller<'_, T>,
         name: GuestArray,
         provider: Option<GuestArray>,
         _release: i32| {
            if let Some(provider) = provider {
                let name = string(&mut caller, &provider)?;
                if !known_provider(&name) {
                    return Ok((sig::NO_PROVIDER, 0));
                }
                if name != "SunJCE" {
                    return Ok((sig::ALGORITHM, 0));
                }
            }
            let name = string(&mut caller, &name)?;
            Ok(
                match DIGESTS
                    .iter()
                    .position(|(n, _)| n.eq_ignore_ascii_case(&name))
                {
                    Some(i) => (sig::OK, i as i32),
                    None => (sig::ALGORITHM, 0),
                },
            )
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::PbkdfDerive.name(),
        |mut caller: Caller<'_, T>,
         kind: i32,
         password: GuestArray,
         salt: GuestArray,
         iterations: i32,
         bits: i32,
         template: GuestArray| {
            let Some((_, digest)) = DIGESTS.get(kind as usize) else {
                return Ok(None);
            };
            if iterations <= 0 || bits <= 0 {
                return Ok(None);
            }
            let password = Zeroizing::new(string(&mut caller, &password)?);
            let len = salt.len(&caller)? as i32;
            let salt = read_bytes(&mut caller, &salt, 0, len)?;
            let mut derived = Zeroizing::new(vec![0u8; (bits / 8) as usize]);
            if openssl::pkcs5::pbkdf2_hmac(
                password.as_bytes(),
                &salt,
                iterations as usize,
                digest(),
                &mut derived,
            )
            .is_err()
            {
                return Ok(None);
            }
            Ok(Some(bytes_array(&mut caller, &template, &derived)?))
        },
    )?;
    Ok(())
}
