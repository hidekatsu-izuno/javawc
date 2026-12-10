//! Candidate certification paths discovered through OpenSSL.

use openssl::{
    stack::Stack,
    x509::{
        X509, X509StoreContext,
        store::X509StoreBuilder,
        verify::{X509VerifyFlags, X509VerifyParam},
    },
};
use wasmtime::{ArrayRef, ArrayRefPre, Caller, Linker, Result, Val};

use super::{GuestArray, Import, abi, certificates};

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::CertificatePathBuild.name(),
        |mut caller: Caller<'_, T>,
         targets: GuestArray,
         candidates: GuestArray,
         anchors: GuestArray,
         target_index: i32,
         depth: i32,
         time: i64,
         template: GuestArray| {
            let Some(targets) = certificates(&mut caller, &targets)? else {
                return Ok(None);
            };
            let Some(candidates) = certificates(&mut caller, &candidates)? else {
                return Ok(None);
            };
            let Some(anchors) = certificates(&mut caller, &anchors)? else {
                return Ok(None);
            };
            let Some(target) = targets.get(target_index as usize) else {
                return Ok(None);
            };
            let Some(path) = build(target, &candidates, &anchors, depth, time)? else {
                return Ok(None);
            };
            let ty = template.ty(&caller)?;
            let array = ArrayRefPre::new(&mut caller, ty);
            let values: Vec<_> = path.into_iter().map(Val::I32).collect();
            ArrayRef::new_fixed(&mut caller, &array, &values).map(Some)
        },
    )?;
    Ok(())
}

fn build(
    target: &X509,
    candidates: &[X509],
    anchors: &[X509],
    depth: i32,
    time: i64,
) -> Result<Option<Vec<i32>>> {
    if anchors.is_empty() {
        return Ok(None);
    }
    let mut params = X509VerifyParam::new()?;
    params.set_flags(X509VerifyFlags::PARTIAL_CHAIN | X509VerifyFlags::TRUSTED_FIRST)?;
    if depth >= 0 {
        params.set_depth(depth);
    }
    if time != i64::MIN {
        params.set_time(time.div_euclid(1000).try_into()?);
    }
    let mut store = X509StoreBuilder::new()?;
    store.set_param(&params)?;
    let mut added = Vec::new();
    for cert in anchors {
        if !added.contains(&cert) {
            store.add_cert(cert.clone())?;
            added.push(cert);
        }
    }
    let store = store.build();
    let mut untrusted = Stack::new()?;
    for cert in candidates {
        if cert != target {
            untrusted.push(cert.clone())?;
        }
    }
    let mut context = X509StoreContext::new()?;
    let path = context.init(&store, target, &untrusted, |context| {
        if !context.verify_cert()? {
            return Ok(None);
        }
        Ok(context
            .chain()
            .map(|chain| chain.iter().map(|cert| cert.to_owned()).collect::<Vec<_>>()))
    })?;
    let Some(path) = path else { return Ok(None) };
    path_indices(&path, target, candidates, anchors)
}

fn path_indices(
    path: &[X509],
    target: &X509,
    candidates: &[X509],
    anchors: &[X509],
) -> Result<Option<Vec<i32>>> {
    let Some((anchor, chain)) = path.split_last() else {
        return Ok(None);
    };
    let Some(anchor) = anchors.iter().position(|cert| cert == anchor) else {
        return Ok(None);
    };
    let mut indices = vec![i32::try_from(anchor)?];
    for (depth, cert) in chain.iter().enumerate() {
        if depth == 0 && cert == target {
            indices.push(-1);
        } else if let Some(index) = candidates.iter().position(|present| present == cert) {
            indices.push(i32::try_from(index)?);
        } else {
            return Ok(None);
        }
    }
    Ok(Some(indices))
}
