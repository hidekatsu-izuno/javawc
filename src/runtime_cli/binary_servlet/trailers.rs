//! Expose completed HTTP request trailers as detached Java map entries.

use hyper::{Version, header, http::request::Parts};
use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{ArrayRef, ArrayRefPre, Caller, Linker, Result, Rooted, StructRef, Val};

use crate::runtime_cli::archive::object::PayloadAllocator;

use super::{GuestArray, Host, active, parameters::text_value};

pub(super) fn request_can_have_trailers(request: &Parts) -> bool {
    match request.version {
        Version::HTTP_2 | Version::HTTP_3 => true,
        Version::HTTP_11 => request
            .headers
            .get_all(header::TRANSFER_ENCODING)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(','))
            .any(|coding| coding.trim().eq_ignore_ascii_case("chunked")),
        _ => false,
    }
}

pub(super) fn link(linker: &mut Linker<Host>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ServletRequestTrailers.name(),
        request_trailers,
    )?;
    Ok(())
}

fn request_trailers(
    mut caller: Caller<'_, Host>,
    token: i64,
    pairs: GuestArray,
    text: Rooted<StructRef>,
    chars: GuestArray,
) -> Result<Option<GuestArray>> {
    let Some(request) = active(&mut caller, token).map(|exchange| &exchange.request_body) else {
        return Ok(None);
    };
    if !request.trailers_ready() {
        return Ok(None);
    }
    let entries: Vec<_> = request
        .frames
        .trailers()
        .into_iter()
        .flat_map(|trailers| {
            trailers.keys().map(|name| {
                let value = trailers
                    .get_all(name)
                    .iter()
                    .map(|part| {
                        part.as_bytes()
                            .iter()
                            .copied()
                            .map(char::from)
                            .collect::<String>()
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                (name.as_str().to_owned(), value)
            })
        })
        .collect();

    let ty = text.ty(&caller)?;
    let allocator = PayloadAllocator::new(&mut caller, ty);
    let mut result = Vec::with_capacity(entries.len() * 2);
    for (name, value) in entries {
        for part in [name, value] {
            let text = text_value(&mut caller, &allocator, &chars, &part)?;
            result.push(Val::AnyRef(Some(text.into())));
        }
    }
    let ty = pairs.ty(&caller)?;
    let array = ArrayRefPre::new(&mut caller, ty);
    Ok(Some(ArrayRef::new_fixed(&mut caller, &array, &result)?))
}
