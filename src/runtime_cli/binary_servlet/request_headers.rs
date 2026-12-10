//! Repeated HTTP fields and date parsing for HttpServletRequest.

use hyper::header::{self, HeaderMap};
use javawc::wasm::archive_runtime::{Import, MODULE, SERVLET_INVALID_HEADER_DATE};
use jiff::{Span, Timestamp, fmt::strtime::BrokenDownTime, tz::Offset};
use wasmtime::{ArrayRefPre, Caller, Linker, Result, Rooted, StructRef};

use crate::runtime_cli::archive::object::PayloadAllocator;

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
        Import::ServletContentLength.name(),
        |mut caller: Caller<'_, Host>, token: i64| {
            active(&mut caller, token).map_or(-1, |exchange| exchange.request_content_length)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ServletParseHeaderDate.name(),
        |mut caller: Caller<'_, Host>, value: GuestArray| {
            let value = string(&mut caller, &value)?;
            Ok(parse_date(&value).unwrap_or(SERVLET_INVALID_HEADER_DATE))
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

fn parse_date(value: &str) -> Option<i64> {
    let mut parsed = if let Ok(parsed) = BrokenDownTime::parse("%a, %d %b %Y %T GMT", value) {
        parsed
    } else if let Ok(mut parsed) = BrokenDownTime::parse("%A, %d-%b-%y %T GMT", value) {
        // Match the default two-digit year window of SimpleDateFormat used by Tomcat.
        let cutoff = Offset::UTC
            .to_datetime(Timestamp::now())
            .checked_sub(Span::new().years(80))
            .ok()?;
        let digits = parsed.year()?.rem_euclid(100);
        let cutoff_year = cutoff.year();
        let mut year = cutoff_year + (digits - cutoff_year.rem_euclid(100)).rem_euclid(100);
        parsed.set_weekday(None);
        parsed.set_year(Some(year)).ok()?;
        if year == cutoff_year && parsed.to_datetime().ok()? < cutoff {
            year += 100;
            parsed.set_year(Some(year)).ok()?;
        }
        parsed
    } else {
        BrokenDownTime::parse("%a %b %e %T %Y", value).ok()?
    };
    // The calendar date controls the result, as it does in Tomcat's parser.
    parsed.set_weekday(None);
    let timestamp = Offset::UTC.to_timestamp(parsed.to_datetime().ok()?).ok()?;
    Some(timestamp.as_millisecond())
}
