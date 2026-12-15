//! Archive imports for immutable date-time patterns and locale names.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use javawc::wasm::archive_runtime::zoned_date_time::pattern::{self, Pattern};
use wasmtime::{ExternRef, Rooted, StructRef, error::Context};

use super::*;
use crate::runtime_cli::archive::locale;
use javawc::wasm::archive_runtime::chrono::{ABSENT, Field};

type Handle = Rooted<ExternRef>;
type TextEntries = Mutex<Vec<pattern::LookupEntry>>;

fn entries<'a, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a TextEntries> {
    handle
        .data(caller)?
        .and_then(|value| value.downcast_ref())
        .context("invalid date-time text lookup")
}
type Object = Rooted<StructRef>;

#[derive(Clone)]
enum Compiled {
    Preset(&'static pattern::Preset),
    Layout(Arc<pattern::Layout>),
    Other(Arc<Pattern>),
}

impl std::ops::Deref for Compiled {
    type Target = Pattern;

    fn deref(&self) -> &Pattern {
        match self {
            Self::Preset(preset) => preset.pattern(),
            Self::Layout(layout) => &layout.pattern,
            Self::Other(pattern) => pattern,
        }
    }
}

impl Compiled {
    fn fast_format(&self, value: abi::DateTime, available: i32) -> Option<Vec<u16>> {
        match self {
            Self::Preset(preset) => preset.format(value, available),
            Self::Layout(layout) => layout.format(value, available),
            Self::Other(_) => None,
        }
    }

    fn fast_parse(&self, value: &[u16], resolver: abi::Resolver) -> Option<pattern::Resolved> {
        match self {
            Self::Preset(preset) => preset.parse_local(value, resolver),
            Self::Layout(layout) => layout.parse_local(value, resolver),
            Self::Other(_) => None,
        }
    }
}

struct Program {
    localized: Option<usize>,
    pattern: Compiled,
    names: pattern::Names<'static>,
    release: i32,
}

fn localized(release: i32, location: &[String; 4], style: usize) -> Program {
    let symbols = date_format::symbols(release, location);
    Program {
        pattern: Compiled::Other(Arc::new(Pattern::localized(symbols.time_styles[style]))),
        localized: Some(style),
        names: symbols.time_names(),
        release,
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ZonedLocalized.name(),
        |mut caller: Caller<'_, T>, locale: Object, release: i32, style: i32| {
            let location = locale::decimal_locale(&mut caller, &locale)?;
            wasmtime::ensure!((0..24).contains(&style), "invalid localized style");
            ExternRef::new(&mut caller, localized(release, &location, style as usize))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZonedLocalizedPattern.name(),
        |mut caller: Caller<'_, T>,
         template: GuestArray,
         locale: Object,
         release: i32,
         style: i32| {
            let location = locale::decimal_locale(&mut caller, &locale)?;
            let pattern = date_format::symbols(release, &location)
                .time_styles
                .get(style as usize)
                .context("invalid localized style")?;
            char_array(&mut caller, &template, pattern.encode_utf16())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZonedBuilderNew.name(),
        |mut caller: Caller<'_, T>| ExternRef::new(&mut caller, Mutex::new(Pattern::default())),
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZonedBuilderOptional.name(),
        |caller: Caller<'_, T>, handle: Handle, start: i32| -> Result<i32> {
            let mut pattern = builder(&caller, &handle)?.lock().unwrap();
            if start != 0 {
                pattern.optional_start();
                Ok(1)
            } else {
                Ok(i32::from(pattern.optional_end()))
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZonedBuilderCase.name(),
        |caller: Caller<'_, T>, handle: Handle, insensitive: i32| -> Result<()> {
            builder(&caller, &handle)?
                .lock()
                .unwrap()
                .case_insensitive(insensitive != 0);
            Ok(())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZonedBuilderAppend.name(),
        |mut caller: Caller<'_, T>, handle: Handle, text: GuestArray, pattern: i32| {
            let input = units(&mut caller, &text)?;
            let result = {
                let mut builder = builder(&caller, &handle)?.lock().unwrap();
                if pattern != 0 {
                    builder.append_pattern(&input)
                } else {
                    builder.append_literal(input);
                    Ok(())
                }
            };
            match result {
                Ok(()) => Ok(None),
                Err(message) => Ok(Some(char_array(
                    &mut caller,
                    &text,
                    message.encode_utf16(),
                )?)),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZonedBuilderCompose.name(),
        |caller: Caller<'_, T>, handle: Handle, child: Option<Handle>, style: i32| -> Result<()> {
            let child = child
                .as_ref()
                .map(|handle| get(&caller, handle))
                .transpose()?;
            builder(&caller, &handle)?
                .lock()
                .unwrap()
                .append_formatter(child.map(|child| &*child.pattern), style);
            Ok(())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZonedLookupNew.name(),
        |mut caller: Caller<'_, T>| ExternRef::new(&mut caller, TextEntries::default()),
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZonedLookupPut.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         missing: i32,
         key: i64,
         text: Option<GuestArray>|
         -> Result<()> {
            let key = (missing == 0).then_some(key);
            let label = text.map(|v| units(&mut caller, &v)).transpose()?;
            entries(&caller, &handle)?
                .lock()
                .unwrap()
                .push((key, label));
            Ok(())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZonedBuilderLookup.name(),
        |caller: Caller<'_, T>, handle: Handle, field: i32, lookup: Handle| -> Result<i32> {
            let field = Field::at(field).context("invalid ChronoField index")?;
            let values = std::mem::take(&mut *entries(&caller, &lookup)?.lock().unwrap());
            let success = builder(&caller, &handle)?
                .lock()
                .unwrap()
                .append_lookup(field, values);
            Ok(i32::from(success))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZonedBuilderNumber.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         field: i32,
         operation: i32,
         min: i32,
         max: i32,
         release: i32,
         template: GuestArray| {
            let field = Field::at(field).context("invalid ChronoField index")?;
            let result = {
                let mut builder = builder(&caller, &handle)?.lock().unwrap();
                match operation {
                    0 => builder.append_value(field, None),
                    1 => builder.append_value(field, Some(min)),
                    4 => builder.append_text(field, min),
                    2 | 3 => builder.append_fraction(field, min, max, operation == 3, release),
                    _ => unreachable!("invalid date-time formatter numeric operation"),
                }
            };
            match result {
                Ok(()) => Ok(None),
                Err(message) => Ok(Some(char_array(
                    &mut caller,
                    &template,
                    message.encode_utf16(),
                )?)),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZonedBuilderOffset.name(),
        |caller: Caller<'_, T>, handle: Handle| -> Result<()> {
            builder(&caller, &handle)?
                .lock()
                .unwrap()
                .append_offset_id();
            Ok(())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZonedBuilderFinish.name(),
        |mut caller: Caller<'_, T>, handle: Handle, locale: Object, release: i32| {
            let locale = locale::decimal_locale(&mut caller, &locale)?;
            let names = date_format::symbols(release, &locale).time_names();
            let pattern = {
                let mut active = builder(&caller, &handle)?.lock().unwrap();
                active.close_optionals();
                active.clone()
            };
            ExternRef::new(
                &mut caller,
                Program {
                    localized: None,
                    pattern: Compiled::Other(Arc::new(pattern)),
                    names,
                    release,
                },
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZonedPatternPreset.name(),
        |mut caller: Caller<'_, T>, id: i32, locale: Object, release: i32| {
            let preset = pattern::Preset::get(id).context("invalid date-time preset")?;
            let locale = locale::decimal_locale(&mut caller, &locale)?;
            let names = date_format::symbols(release, &locale).time_names();
            ExternRef::new(
                &mut caller,
                Program {
                    localized: None,
                    pattern: Compiled::Preset(preset),
                    names,
                    release,
                },
            )
        },
    )?;
    // Keys are the complete instruction stream. Locale data and guest
    // handles stay in the individual formatter, never in this bounded cache.
    let layouts = Mutex::new(HashMap::<[i64; 3], Arc<pattern::Layout>>::new());
    linker.func_wrap(
        MODULE,
        Import::ZonedPatternLayout.name(),
        move |mut caller: Caller<'_, T>, a: i64, b: i64, c: i64, locale: Object, release: i32| {
            let key = [a, b, c];
            let layout = {
                let mut cache = layouts.lock().unwrap();
                if let Some(layout) = cache.get(&key) {
                    layout.clone()
                } else {
                    let layout =
                        Arc::new(pattern::Layout::decode(key).context("invalid date-time layout")?);
                    if cache.len() < 64 {
                        cache.insert(key, layout.clone());
                    }
                    layout
                }
            };
            let locale = locale::decimal_locale(&mut caller, &locale)?;
            let names = date_format::symbols(release, &locale).time_names();
            ExternRef::new(
                &mut caller,
                Program {
                    localized: None,
                    pattern: Compiled::Layout(layout),
                    names,
                    release,
                },
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZonedPatternCompile.name(),
        |mut caller: Caller<'_, T>, template: GuestArray, locale: Object, release: i32| {
            let input = units(&mut caller, &template)?;
            match Pattern::compile(&input) {
                Ok(pattern) => {
                    let locale = locale::decimal_locale(&mut caller, &locale)?;
                    let names = date_format::symbols(release, &locale).time_names();
                    Ok((
                        Some(ExternRef::new(
                            &mut caller,
                            Program {
                                localized: None,
                                pattern: Compiled::Other(Arc::new(pattern)),
                                names,
                                release,
                            },
                        )?),
                        None,
                    ))
                }
                Err(message) => Ok((
                    None,
                    Some(char_array(&mut caller, &template, message.encode_utf16())?),
                )),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZonedPatternLocale.name(),
        |mut caller: Caller<'_, T>,
         handle: Option<Handle>,
         locale: Object|
         -> Result<Option<Handle>> {
            // ISO constants have no compiled pattern and keep their fixed syntax.
            let Some(handle) = handle else {
                return Ok(None);
            };
            let locale = locale::decimal_locale(&mut caller, &locale)?;
            let previous = get(&caller, &handle)?;
            let program = if let Some(style) = previous.localized {
                localized(previous.release, &locale, style)
            } else {
                Program {
                    localized: None,
                    pattern: previous.pattern.clone(),
                    names: date_format::symbols(previous.release, &locale).time_names(),
                    release: previous.release,
                }
            };
            Ok(Some(ExternRef::new(&mut caller, program)?))
        },
    )?;
    linker.func_wrap(MODULE, Import::ZonedPatternFormat.name(), render::<T>)?;
    linker.func_wrap(MODULE, Import::ZonedPatternParse.name(), parse::<T>)?;
    linker.func_wrap(MODULE, Import::ZonedTemporalParse.name(), temporal::<T>)?;
    linker.func_wrap(
        MODULE,
        Import::ZonedTemporalField.name(),
        |caller: Caller<'_, T>, value: Handle, field: i32, release: i32| {
            Ok(parsed_field(&caller, &value, field, release)?.unwrap_or(ABSENT))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZonedTemporalFieldValue.name(),
        |caller: Caller<'_, T>, value: Handle, field: i32, release: i32| {
            let value = parsed_field(&caller, &value, field, release)?;
            Ok((value.unwrap_or_default(), i32::from(value.is_some())))
        },
    )?;
    Ok(())
}

fn parsed_field<T>(
    caller: &Caller<'_, T>,
    value: &Handle,
    field: i32,
    release: i32,
) -> Result<Option<i64>> {
    let value = value
        .data(caller)?
        .and_then(|data| data.downcast_ref::<pattern::Resolved>())
        .context("invalid date-time parse result")?;
    let field = Field::at(field).context("invalid ChronoField index")?;
    Ok(value.get(field, release))
}

fn builder<'a, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a Mutex<Pattern>> {
    handle
        .data(caller)?
        .and_then(|value| value.downcast_ref())
        .context("invalid date-time formatter builder")
}

fn get<'a, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a Program> {
    handle
        .data(caller)?
        .and_then(|value| value.downcast_ref())
        .context("invalid date-time formatter pattern")
}

fn text<T>(caller: &mut Caller<'_, T>, array: Option<GuestArray>) -> Result<Option<String>> {
    array
        .map(|value| units(caller, &value).map(|units| String::from_utf16_lossy(&units)))
        .transpose()
}

fn render<T>(
    mut caller: Caller<'_, T>,
    output: GuestArray,
    style: i32,
    program: Option<Handle>,
    seconds: i64,
    nanos: i32,
    offset: i32,
    region: Option<GuestArray>,
    available: i32,
) -> Result<(GuestArray, i32)> {
    let value = abi::DateTime {
        seconds,
        nanos,
        offset,
    };
    let region = text(&mut caller, region)?;
    let result = if let Some(program) = program {
        let program = get(&caller, &program)?;
        if let Some(text) = program.pattern.fast_format(value, available) {
            Ok(text)
        } else {
            program.pattern.format(
                value,
                available,
                region.as_deref(),
                &program.names,
                program.release,
            )
        }
    } else {
        value
            .format_temporal(style, region.as_deref(), available)
            .map(|text| text.encode_utf16().collect())
    };
    let (text, status) = match result {
        Ok(text) => (text, 0),
        Err((text, unsupported)) => (
            text.encode_utf16().collect(),
            if unsupported { 2 } else { 1 },
        ),
    };
    Ok((char_array(&mut caller, &output, text)?, status))
}

fn parse<T>(
    mut caller: Caller<'_, T>,
    input: GuestArray,
    style: i32,
    program: Option<Handle>,
    resolver: i32,
    zone: Option<GuestArray>,
    release: i32,
) -> Result<Parsed> {
    let value = units(&mut caller, &input)?;
    let resolver =
        abi::Resolver::from_ordinal(resolver).context("invalid ResolverStyle ordinal")?;
    let zone = text(&mut caller, zone)?;
    let result = if let Some(program) = program {
        let program = get(&caller, &program)?;
        program
            .pattern
            .parse(&value, &program.names, zone.as_deref(), release, resolver)
    } else {
        abi::parse_with_resolver(&value, style, release, resolver)
    };
    super::parsed(&mut caller, &input, &value, result)
}

type TemporalResult = (
    Option<Handle>,
    Option<GuestArray>,
    i32,
    Option<GuestArray>,
    Option<GuestArray>,
);

fn temporal<T>(
    mut caller: Caller<'_, T>,
    input: GuestArray,
    style: i32,
    program: Option<Handle>,
    resolver: i32,
    zone: Option<GuestArray>,
    release: i32,
) -> Result<TemporalResult> {
    let value = units(&mut caller, &input)?;
    let resolver =
        abi::Resolver::from_ordinal(resolver).context("invalid ResolverStyle ordinal")?;
    let zone = text(&mut caller, zone)?;
    let result = if let Some(program) = program {
        let program = get(&caller, &program)?;
        if zone.is_none()
            && let Some(local) = program.pattern.fast_parse(&value, resolver)
        {
            Ok(local)
        } else {
            program.pattern.parse_temporal(
                &value,
                &program.names,
                zone.as_deref(),
                false,
                release,
                resolver,
            )
        }
    } else {
        abi::parse_temporal(&value, style, release, zone.as_deref(), resolver)
    };
    Ok(match result {
        Ok(value) => {
            let zone = value
                .zone_id()
                .map(|name| char_array(&mut caller, &input, name.encode_utf16()))
                .transpose()?;
            let result = ExternRef::new(&mut caller, value)?;
            (Some(result), zone, -1, None, None)
        }
        Err(error) => {
            let message = char_array(&mut caller, &input, error.message(&value))?;
            let cause = error
                .cause
                .map(|cause| char_array(&mut caller, &input, cause.encode_utf16()))
                .transpose()?;
            (None, None, error.index as i32, Some(message), cause)
        }
    })
}
