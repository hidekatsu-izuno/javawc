//! Copy the selected locale’s legacy date symbols into the guest object.

use javawc::wasm::archive_runtime::{Import, MODULE, zoned_date_time as abi};
use wasmtime::{ArrayRef, ArrayRefPre, Caller, Linker, Result, Rooted, StructRef, Val};

use super::{char_array, locale, symbols};
use crate::runtime_cli::archive::{
    http::{GuestArray, units},
    object::{Payload, PayloadAllocator},
};

type Object = Rooted<StructRef>;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    for (import, legacy) in [
        (Import::ZoneDisplayName, false),
        (Import::LegacyZoneDisplayName, true),
    ] {
        linker.func_wrap(
            MODULE,
            import.name(),
            move |mut caller: Caller<'_, T>,
                  location: Object,
                  chars: GuestArray,
                  release: i32,
                  style: i32| {
                let id = String::from_utf16_lossy(&units(&mut caller, &chars)?);
                let locale = locale::decimal_locale(&mut caller, &location)?;
                let name = zone_name(release, &locale, &id, style as usize, legacy)?;
                char_array(&mut caller, &chars, name.encode_utf16())
            },
        )?;
    }
    linker.func_wrap(
        MODULE,
        Import::TimeDisplayName.name(),
        |mut caller: Caller<'_, T>,
         location: Object,
         chars: GuestArray,
         release: i32,
         kind: i32,
         style: i32,
         value: i32| {
            let locale = locale::decimal_locale(&mut caller, &location)?;
            if kind == abi::TEXT_CHRONO_FIELD {
                let name = field_name(release, &locale, value)?;
                return char_array(&mut caller, &chars, name.encode_utf16());
            }
            let data = symbols(release, &locale);
            let text = display_name(data, kind, style, value);
            char_array(&mut caller, &chars, text.encode_utf16())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DateSymbolsLoad.name(),
        |mut caller: Caller<'_, T>,
         target: Object,
         location: Object,
         string: Object,
         chars: GuestArray,
         template: GuestArray,
         release: i32| {
            let locale = locale::decimal_locale(&mut caller, &location)?;
            let symbols = symbols(release, &locale);
            let array_type = template.ty(&caller)?;
            let string_type = string.ty(&caller)?;
            let array = ArrayRefPre::new(&mut caller, array_type);
            let string = PayloadAllocator::new(&mut caller, string_type);
            for (index, names) in [
                &symbols.months,
                &symbols.short_months,
                &symbols.weekdays,
                &symbols.short_weekdays,
                &symbols.am_pm,
                &symbols.eras,
            ]
            .into_iter()
            .enumerate()
            {
                let mut values = Vec::with_capacity(names.len());
                for name in names {
                    let characters = char_array(&mut caller, &chars, name.encode_utf16())?;
                    let text = PayloadAllocator::allocate(
                        &mut caller,
                        &string,
                        &[Val::AnyRef(Some(characters.to_anyref()))],
                    )?;
                    values.push(Val::AnyRef(Some(text.to_anyref())));
                }
                let names = ArrayRef::new_fixed(&mut caller, &array, &values)?;
                target.set_payload_field(
                    &mut caller,
                    index,
                    Val::AnyRef(Some(names.to_anyref())),
                )?;
            }
            Ok(())
        },
    )?;
    Ok(())
}

// The first 18 entries are BCE, CE and ISO for each TextStyle. The remaining
// two groups contain narrow months and Monday-first weekdays.
fn display_name(
    data: &'static super::Symbols,
    kind: i32,
    style: i32,
    value: i32,
) -> std::borrow::Cow<'static, str> {
    use std::borrow::Cow;
    let fallback = || Cow::Owned(value.to_string());
    if !(0..6).contains(&style) {
        return fallback();
    }
    let calendar = match kind {
        abi::TEXT_JAPANESE_CALENDAR => Some(0),
        abi::TEXT_MINGUO_CALENDAR => Some(1),
        abi::TEXT_THAI_CALENDAR => Some(2),
        abi::TEXT_HIJRAH_CALENDAR => Some(3),
        _ => None,
    };
    if let Some(index) = calendar {
        return Cow::Borrowed(data.calendar_eras.chronology(index));
    }
    let style = style as usize;
    // The calendar table has six TextStyles for each era, in values()
    // order. JapaneseEra starts at -1 and HijrahEra starts at 1.
    let era = match (kind, value) {
        (abi::TEXT_JAPANESE, -1..=3) => Some(value + 1),
        (abi::TEXT_MINGUO, 0..=1) => Some(5 + value),
        (abi::TEXT_THAI, 0..=1) => Some(7 + value),
        (abi::TEXT_HIJRAH, 1) => Some(9),
        _ => None,
    };
    if let Some(index) = era {
        return Cow::Borrowed(data.calendar_eras.era(index as usize * 6 + style));
    }
    let text = &data.time_text.era_and_calendar;
    let names = data.time_names();
    let standalone = style % 2 == 1;
    let width = [4, 3, 5][style / 2];
    let name = match (kind, value) {
        (abi::TEXT_ERA, 0..=1) => text[3 * style + value as usize],
        (abi::TEXT_ISO, _) => text[3 * style + 2],
        (abi::TEXT_MONTH, 1..=12) => names.months(standalone, width)[value as usize - 1],
        (abi::TEXT_DAY, 1..=7) => names.weekdays(standalone, width)[value as usize % 7 + 1],
        _ => return fallback(),
    };
    Cow::Borrowed(name)
}

// ZoneId has no instant, so its display text is the generic zone name.
// ZoneId has six TextStyle columns. TimeZone has short and long names for both standard and daylight time.
fn zone_name<'a>(
    release: i32,
    locale: &[String; 4],
    id: &'a str,
    style: usize,
    legacy: bool,
) -> Result<&'a str> {
    use std::{
        collections::HashMap,
        io::{Cursor, Read},
        sync::OnceLock,
    };
    type Table = HashMap<&'static str, HashMap<&'static str, &'static str>>;
    static TEXT: [OnceLock<String>; 10] = [const { OnceLock::new() }; 10];
    static NAMES: [OnceLock<Table>; 10] = [const { OnceLock::new() }; 10];
    if (legacy && (id.starts_with("GMT+") || id.starts_with("GMT-")))
        || (!legacy && (id.starts_with(['+', '-']) || id == "Z"))
    {
        return Ok(id);
    }
    let index = super::super::string_case::release_index(release)? + if legacy { 5 } else { 0 };
    let names = NAMES[index].get_or_init(|| {
        let text = TEXT[index].get_or_init(|| {
            let bytes: &[u8] = if legacy {
                include_bytes!("../../../runtime_data/legacy-zone-names.zip")
            } else {
                include_bytes!("../../../runtime_data/zone-names.zip")
            };
            let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("embedded zone names");
            let mut file = zip
                .by_name(&release.to_string())
                .expect("zone name profile");
            let mut text = String::with_capacity(file.size() as usize);
            file.read_to_string(&mut text).expect("zone name text");
            text
        });
        let mut table = Table::new();
        for row in text.lines() {
            let (tag, rest) = row.split_once('\t').unwrap();
            let (zone, styles) = rest.split_once('\t').unwrap();
            table.entry(tag).or_default().insert(zone, styles);
        }
        table
    });
    let [language, script, country, _] = locale.each_ref().map(String::as_str);
    let regional = format!("{language}-{country}");
    let scripted = format!("{language}-{script}");
    let fallback = if language.is_empty() { "und" } else { "en" };
    let text = [scripted.as_str(), regional.as_str(), language, fallback]
        .into_iter()
        .find_map(|tag| names.get(tag)?.get(id))
        .and_then(|styles| styles.split('\t').nth(style))
        .filter(|value| !value.is_empty());
    Ok(text.unwrap_or(if legacy { "" } else { id }))
}

// The table groups locale tags that share the same ChronoField labels.
// An empty column denotes the enum's standard toString spelling.
fn field_name(release: i32, locale: &[String; 4], index: i32) -> Result<&'static str> {
    use javawc::wasm::archive_runtime::chrono::Field;
    use std::{collections::HashMap, sync::OnceLock};
    type Table = HashMap<&'static str, &'static str>;
    static TABLES: [OnceLock<Table>; 5] = [const { OnceLock::new() }; 5];
    let slot = super::super::string_case::release_index(release)?;
    let table = TABLES[slot].get_or_init(|| {
        let mut table = Table::new();
        let version = release.to_string();
        for row in include_str!("../../../runtime_data/chrono-field-names.tsv").lines() {
            let (profile, row) = row.split_once('\t').unwrap();
            if profile != version {
                continue;
            }
            let (tags, names) = row.split_once('\t').unwrap();
            table.extend(tags.split(',').map(|tag| (tag, names)));
        }
        table
    });
    let [language, script, country, _] = locale.each_ref().map(String::as_str);
    let language = match language {
        "iw" => "he",
        "in" => "id",
        "ji" => "yi",
        "" => "und",
        other => other,
    };
    let full = [language, script, country]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let scripted = format!("{language}-{script}");
    let region = format!("{language}-{country}");
    // The last column is the localized ISO week label.
    let fallback = if index as usize == Field::NAMES.len() {
        "WeekOfWeekBasedYear"
    } else {
        Field::at(index)
            .ok_or_else(|| wasmtime::Error::msg("invalid ChronoField"))?
            .label()
    };
    Ok([
        full.as_str(),
        scripted.as_str(),
        region.as_str(),
        language,
        "en",
        "und",
    ]
    .into_iter()
    .find_map(|tag| table.get(tag))
    .and_then(|row| row.split('\t').nth(index as usize))
    .filter(|value| !value.is_empty())
    .unwrap_or(fallback))
}
