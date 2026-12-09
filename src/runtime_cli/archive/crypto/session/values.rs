//! Application bindings stored as traced references in a guest-owned list.

use crate::runtime_cli::archive::object::{Payload as _, PayloadAllocator};

use javawc::wasm::archive_runtime::{self as abi, Import, crypto as jca};
use wasmtime::{
    AnyRef, ArrayRef, ArrayRefPre, Caller, EqRef, Linker, Result, Rooted, StructRef, Val,
    error::Context,
};

use super::GuestArray;
use crate::runtime_cli::archive::http::units;

const HEAD: usize = 0;
const NAME: usize = 0;
const VALUE: usize = 1;
const NEXT: usize = 2;

fn reference<T>(
    caller: &mut Caller<'_, T>,
    object: &Rooted<StructRef>,
    field: usize,
) -> Result<Option<Rooted<AnyRef>>> {
    Ok(object
        .payload_field(caller, field)?
        .anyref()
        .flatten()
        .copied())
}

fn next<T>(
    caller: &mut Caller<'_, T>,
    object: &Rooted<StructRef>,
    field: usize,
) -> Result<Option<Rooted<StructRef>>> {
    reference(caller, object, field)?
        .map(|value| {
            value
                .as_struct(&*caller)?
                .context("invalid SSLSession binding link")
        })
        .transpose()
}

fn text<T>(caller: &mut Caller<'_, T>, name: &Rooted<StructRef>) -> Result<Vec<u16>> {
    let chars = reference(caller, name, 0)?
        .context("missing SSLSession binding key")?
        .as_array(&*caller)?
        .context("invalid SSLSession binding key")?;
    // Java String equality covers all UTF-16 units, including unpaired surrogates.
    units(caller, &chars)
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::TlsBindingValue.name(),
        |mut caller: Caller<'_, T>,
         state: Rooted<StructRef>,
         name: Rooted<StructRef>,
         operation: i32,
         value: Option<Rooted<EqRef>>,
         template: Option<Rooted<StructRef>>| {
            let key = text(&mut caller, &name)?;
            let mut previous = None;
            let mut current = next(&mut caller, &state, HEAD)?;
            while let Some(entry) = current {
                let stored =
                    next(&mut caller, &entry, NAME)?.context("missing SSLSession binding name")?;
                if text(&mut caller, &stored)? == key {
                    let old = reference(&mut caller, &entry, VALUE)?
                        .map(|value| value.as_eqref(&mut caller))
                        .transpose()?
                        .flatten();
                    if operation == jca::BIND_PUT {
                        entry.set_payload_field(
                            &mut caller,
                            VALUE,
                            Val::AnyRef(value.map(|v| v.to_anyref())),
                        )?;
                    } else if operation == jca::BIND_REMOVE {
                        let link = reference(&mut caller, &entry, NEXT)?;
                        let (parent, field) = previous
                            .as_ref()
                            .map_or((&state, HEAD), |previous| (previous, NEXT));
                        parent.set_payload_field(&mut caller, field, Val::AnyRef(link))?;
                    }
                    return Ok(old);
                }
                previous = Some(entry);
                current = next(&mut caller, &entry, NEXT)?;
            }
            if operation == jca::BIND_PUT {
                let template = template.context("missing SSLSession binding entry template")?;
                let ty = template.ty(&caller)?;
                let pre = PayloadAllocator::new(&mut caller, ty);
                let link = reference(&mut caller, &state, HEAD)?;
                let entry = PayloadAllocator::allocate(
                    &mut caller,
                    &pre,
                    &[
                        Val::AnyRef(Some(name.to_anyref())),
                        Val::AnyRef(value.map(|value| value.to_anyref())),
                        Val::AnyRef(link),
                    ],
                )?;
                state.set_payload_field(&mut caller, HEAD, Val::AnyRef(Some(entry.to_anyref())))?;
            }
            Ok(None)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsBindingNames.name(),
        |mut caller: Caller<'_, T>, state: Rooted<StructRef>, template: GuestArray| {
            let mut values = Vec::new();
            let mut current = next(&mut caller, &state, HEAD)?;
            while let Some(entry) = current {
                values.push(Val::AnyRef(reference(&mut caller, &entry, NAME)?));
                current = next(&mut caller, &entry, NEXT)?;
            }
            let ty = template.ty(&caller)?;
            let pre = ArrayRefPre::new(&mut caller, ty);
            ArrayRef::new_fixed(&mut caller, &pre, &values)
        },
    )?;
    Ok(())
}
