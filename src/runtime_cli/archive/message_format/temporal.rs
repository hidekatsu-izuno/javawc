//! Java 25 MessageFormat adapters for DateTimeFormatter.toFormat().
use super::{
    pattern::{Context as CompileContext, Error},
    *,
};
use crate::runtime_cli::archive::date_format;
use unjw::wasm::archive_runtime::{
    instant::Instant,
    zoned_date_time::{
        self as time,
        pattern::{self as fields, Names, Pattern},
    },
};

pub(super) enum Temporal {
    Fixed(i32),
    Instant,
    Pattern(Pattern, Names<'static>),
}

pub(super) fn compile(
    name: &str,
    keyword: &str,
    style: &[u16],
    ctx: &CompileContext,
) -> Result<Option<Temporal>, Error> {
    let mode = match name {
        "basic_iso_date" => time::BASIC_ISO_DATE,
        "iso_local_date" => time::ISO_DATE,
        "iso_offset_date" => time::ISO_OFFSET_DATE,
        "iso_date" => time::ISO_OPTIONAL_DATE,
        "iso_local_time" => time::ISO_TIME,
        "iso_offset_time" => time::ISO_OFFSET_TIME,
        "iso_time" => time::ISO_OPTIONAL_TIME,
        "iso_local_date_time" => time::ISO_LOCAL,
        "iso_offset_date_time" => time::ISO_OFFSET,
        "iso_zoned_date_time" => time::ISO_ZONED,
        "iso_date_time" => time::ISO_OPTIONAL_DATE_TIME,
        "iso_ordinal_date" => time::ISO_ORDINAL_DATE,
        "iso_week_date" => time::ISO_WEEK_DATE,
        "rfc_1123_date_time" => time::RFC_1123,
        "iso_instant" => return Ok(Some(Temporal::Instant)),
        "dtf_date" | "dtf_time" | "dtf_datetime" => {
            let index = match keyword {
                "full" => Some(0),
                "long" => Some(1),
                "" | "medium" => Some(2),
                "short" => Some(3),
                _ => None,
            };
            let (pattern, symbols) = if let Some(index) = index {
                let location = ctx.location.ok_or_else(|| Error {
                    status: abi::NULL_LOCALE,
                    message: vec![],
                })?;
                let symbols = date_format::symbols(ctx.release, location);
                let index = match name {
                    "dtf_date" => index,
                    "dtf_time" => 4 + index,
                    _ => 8 + 5 * index,
                };
                (Pattern::localized(symbols.time_styles[index]), symbols)
            } else {
                // JDK 25 calls ofPattern(pattern) without the MessageFormat locale.
                let location = locale::default_format_locale(ctx.runtime, true);
                (
                    Pattern::compile(style).map_err(Error::invalid)?,
                    date_format::symbols(ctx.release, &location),
                )
            };
            return Ok(Some(Temporal::Pattern(pattern, symbols.time_names())));
        }
        _ => return Ok(None),
    };
    Ok(Some(Temporal::Fixed(mode)))
}

pub(super) fn render<T>(
    mut caller: Caller<'_, T>,
    handle: Handle,
    template: GuestArray,
    index: i32,
    seconds: i64,
    nanos: i32,
    offset: i32,
    zone: Option<GuestArray>,
    available: i32,
) -> Result<(GuestArray, i32)> {
    let zone = zone
        .map(|array| units(&mut caller, &array).map(|text| String::from_utf16_lossy(&text)))
        .transpose()?;
    let Some(Part::Argument {
        format: Format::Temporal(format),
        ..
    }) = program(&caller, &handle)?.parts.get(index as usize)
    else {
        wasmtime::bail!("invalid temporal message format position");
    };
    let value = time::DateTime {
        seconds,
        nanos,
        offset,
    };
    let result = match format.as_ref() {
        Temporal::Fixed(mode) => value
            .format_temporal(*mode, zone.as_deref(), available)
            .map(|s| s.encode_utf16().collect()),
        Temporal::Pattern(pattern, names) => {
            pattern.format(value, available, zone.as_deref(), names, 25)
        }
        Temporal::Instant => {
            let full = fields::DATE | fields::TIME | fields::OFFSET;
            if available & full == full || available == abi::INSTANT_ONLY {
                Ok(Instant { seconds, nanos }.format().encode_utf16().collect())
            } else {
                Err(("Unsupported field: InstantSeconds".to_string(), true))
            }
        }
    };
    let (text, status) = match result {
        Ok(text) => (text, 0),
        Err((message, unsupported)) => (
            message.encode_utf16().collect(),
            if unsupported { 2 } else { 1 },
        ),
    };
    Ok((char_array(&mut caller, &template, text)?, status))
}

impl Temporal {
    pub(super) fn parse(&self, text: &[u16]) -> Option<(Option<fields::Resolved>, usize)> {
        use unjw::wasm::archive_runtime::instant;
        match self {
            Self::Fixed(mode) => time::parse_temporal_prefix(text, *mode, 25).ok(),
            Self::Pattern(pattern, names) => pattern.parse_prefix(text, names, 25).ok(),
            Self::Instant => {
                let (value, length) = match instant::parse(text, 25) {
                    Ok(value) => (value, text.len()),
                    Err(error) if matches!(error.kind, instant::ParseErrorKind::Trailing) => {
                        (instant::parse(&text[..error.index], 25).ok()?, error.index)
                    }
                    Err(_) => return None,
                };
                Some((Some(fields::Resolved::from_instant(value)), length))
            }
        }
    }
}

pub(super) fn allocate<T>(
    caller: &mut Caller<'_, T>,
    templates: &GuestArray,
    string: &PayloadAllocator,
    chars: &GuestArray,
    value: fields::Resolved,
) -> Result<Val> {
    let zone = if let Some(id) = value.zone_id() {
        let object = if id == "Z" || id.starts_with(['+', '-']) {
            let allocator = layout(caller, templates, 2)?;
            let offset = time::zone(id, true)
                .map_err(|_| wasmtime::Error::msg("invalid parsed zone offset"))?
                .offset(0);
            PayloadAllocator::allocate(&mut *caller, &allocator, &[Val::I32(offset)])?
        } else {
            let allocator = layout(caller, templates, 1)?;
            let name = locale::java_string(caller, string, chars, id.encode_utf16().collect())?;
            PayloadAllocator::allocate(&mut *caller, &allocator, &[name, Val::AnyRef(None)])?
        };
        Val::AnyRef(Some(object.to_anyref().into()))
    } else {
        Val::AnyRef(None)
    };
    let parsed = layout(caller, templates, 0)?;
    let handle = ExternRef::new(&mut *caller, value)?;
    let object =
        PayloadAllocator::allocate(caller, &parsed, &[Val::ExternRef(Some(handle.into())), zone])?;
    Ok(Val::AnyRef(Some(object.to_anyref().into())))
}
