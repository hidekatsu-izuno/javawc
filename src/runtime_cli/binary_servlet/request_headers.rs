//! Repeated HTTP fields and date parsing for HttpServletRequest.

use hyper::header::{self, HeaderMap};
use javawc::wasm::archive_runtime::{Import, MODULE, SERVLET_INVALID_HEADER_DATE};
use wasmtime::{ArrayRefPre, Caller, Linker, Result, Rooted, StructRef};

use crate::runtime_cli::archive::{http::units, object::PayloadAllocator, servlet_parse_http_date};

use super::{GuestArray, Host, active, parameters::text_values, string};

pub(super) fn link(linker: &mut Linker<Host>) -> Result<()> {
    linker.func_wrap(MODULE, Import::ServletRequestHeaders.name(), headers)?;
    linker.func_wrap(
        MODULE,
        Import::ServletRequestLocales.name(),
        super::request_locales::locales,
    )?;
    linker.func_wrap(
        MODULE,
        Import::ServletRequestLocalePreferences.name(),
        super::request_locales::limited_locales,
    )?;
    linker.func_wrap(
        MODULE,
        Import::ServletContentLength.name(),
        |mut caller: Caller<'_, Host>, token: i64| {
            active(&mut caller, token).map_or(-1, |exchange| exchange.request_content_length)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ServletParseHeaderDate.name(),
        |mut caller: Caller<'_, Host>, value: GuestArray| {
            let value = units(&mut caller, &value)?;
            Ok(servlet_parse_http_date(&value).unwrap_or(SERVLET_INVALID_HEADER_DATE))
        },
    )?;
    Ok(())
}

pub(super) fn content_length(headers: &HeaderMap) -> i64 {
    headers
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok()?.parse::<i64>().ok())
        .filter(|&length| length >= 0)
        .unwrap_or(-1)
}

fn headers(
    mut caller: Caller<'_, Host>,
    token: i64,
    names: i32,
    name: Option<GuestArray>,
    array: GuestArray,
    text: Rooted<StructRef>,
    chars: GuestArray,
) -> Result<GuestArray> {
    let name = name.map(|value| string(&mut caller, &value)).transpose()?;
    let mut values = Vec::new();
    if let Some(exchange) = active(&mut caller, token) {
        let headers = &exchange.request_headers;
        if names != 0 {
            values.extend(headers.keys().map(|name| name.as_str().to_owned()));
        } else if let Some(name) = name {
            values.extend(
                headers
                    .get_all(name)
                    .iter()
                    .map(|value| value.as_bytes().iter().copied().map(char::from).collect()),
            );
        }
    }
    let text_type = text.ty(&caller)?;
    let array_type = array.ty(&caller)?;
    let allocator = PayloadAllocator::new(&mut caller, text_type);
    let array = ArrayRefPre::new(&mut caller, array_type);
    text_values(&mut caller, &allocator, &array, &chars, &values)
}
