//! Java key-manager input and credentials for OpenSSL's certificate callback.

use crate::runtime_cli::archive::object::PayloadAllocator;

use unjw::wasm::archive_runtime::{self as abi, Import, crypto as jca};
use openssl::{
    pkey::{PKey, Private},
    x509::X509,
};
use wasmtime::{ArrayRef, ArrayRefPre, Caller, ExternRef, Linker, Result, Rooted, StructRef, Val};

use super::{GuestArray, Handle, engine, string, trust};
use crate::runtime_cli::tls::{
    Identity,
    identity::{Request, Task},
};

pub(super) fn guest_task<T>(
    caller: &mut Caller<'_, T>,
    task: Option<(Task, Request)>,
    types: GuestArray,
    text: Rooted<StructRef>,
    issuers: GuestArray,
    principal: Rooted<StructRef>,
) -> Result<(Option<Handle>, Option<GuestArray>, Option<GuestArray>)> {
    let Some((task, request)) = task else {
        return Ok((None, None, None));
    };
    let project = |caller: &mut Caller<'_, T>| -> Result<_> {
        let types = engine::java_names(caller, &types, &text, request.types)?;
        let issuers = if request.issuers.is_empty() {
            None
        } else {
            let ty = issuers.ty(&*caller)?;
            let array = ArrayRefPre::new(&mut *caller, ty);
            let ty = principal.ty(&*caller)?;
            let principal = PayloadAllocator::new(&mut *caller, ty);
            let mut values = Vec::with_capacity(request.issuers.len());
            for issuer in request.issuers {
                let issuer = trust::principal::from_der(caller, &issuer)?;
                let issuer = PayloadAllocator::allocate(
                    &mut *caller,
                    &principal,
                    &[Val::ExternRef(Some(issuer.into()))],
                )?;
                values.push(Val::AnyRef(Some(issuer.to_anyref().into())));
            }
            Some(ArrayRef::new_fixed(&mut *caller, &array, &values)?)
        };
        Ok((types, issuers))
    };
    let (types, issuers) = project(caller).inspect_err(|_| task.finish_without_key(true))?;
    Ok((Some(ExternRef::new(caller, task)?), Some(types), issuers))
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::TlsKeyDecision.name(),
        |mut caller: Caller<'_, T>,
         task: Handle,
         key: Option<Handle>,
         encoded_key: Option<GuestArray>,
         chain: Option<GuestArray>,
         expected: Option<GuestArray>,
         action: i32| {
            if action != jca::TLS_KEY_TRY {
                super::session::data::<Task, _>(&caller, &task)?
                    .finish_without_key(action == jca::TLS_KEY_ERROR);
                return Ok(0);
            }
            let Some(chain) = chain else {
                return Ok(0);
            };
            let key = if let Some(key) = key {
                super::session::data::<PKey<Private>, _>(&caller, &key)?.clone()
            } else if let Some(encoded) = encoded_key {
                let length = i32::try_from(encoded.len(&caller)?)?;
                let bytes = super::read_bytes(&mut caller, &encoded, 0, length)?;
                let Ok(key) = PKey::private_key_from_pkcs8(&bytes) else {
                    return Ok(0);
                };
                key
            } else {
                return Ok(0);
            };
            let Some(certificates) = trust::certificates(&mut caller, &chain)? else {
                return Ok(0);
            };
            let expected = expected
                .map(|expected| string(&mut caller, &expected))
                .transpose()?;
            let selected = super::session::data::<Task, _>(&caller, &task)?
                .select(Identity { key, certificates }, expected.as_deref());
            Ok(i32::from(selected))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsKeyCertificate.name(),
        |mut caller: Caller<'_, T>, encoded: Option<GuestArray>| {
            let Some(encoded) = encoded else {
                return Ok(None);
            };
            let length = i32::try_from(encoded.len(&caller)?)?;
            let bytes = super::read_bytes(&mut caller, &encoded, 0, length)?;
            X509::from_der(&bytes)
                .ok()
                .map(|cert| ExternRef::new(&mut caller, cert))
                .transpose()
        },
    )?;
    Ok(())
}
