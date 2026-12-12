//! Currency metadata and localized display data for the selected Java release.

use std::{
    collections::HashMap,
    io::{Cursor, Read},
    sync::OnceLock,
};

use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, Linker, Result};
use zip::ZipArchive;

use super::{Array, Object, char_array, read_locale, region_override, unicode_value, units};

const ROOT: &str = "|||";
const ARCHIVE: &[u8] = include_bytes!("../../../runtime_data/currency.zip");
static TEXT: [OnceLock<String>; 5] = [const { OnceLock::new() }; 5];
static TABLES: [OnceLock<Table>; 5] = [const { OnceLock::new() }; 5];

#[derive(Default)]
struct Names {
    parent: &'static str,
    symbols: HashMap<&'static str, &'static str>,
    display: HashMap<&'static str, &'static str>,
}

#[derive(Default)]
struct Table {
    codes: HashMap<&'static str, (i32, i32)>,
    regions: HashMap<&'static str, Option<&'static str>>,
    names: HashMap<&'static str, Names>,
    code_list: String,
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::CurrencyCodeInfo.name(),
        |mut caller: Caller<'_, T>, code: Array, release: i32| {
            let units = units(&mut caller, &code)?;
            let raw = String::from_utf16_lossy(&units);
            if let Some(&(numeric, fraction)) = table(release)?.codes.get(raw.as_str()) {
                return Ok((numeric, fraction, None));
            }
            let detail = if detailed_errors(release) {
                let detail = if units.len() == 3
                    && !units[..2]
                        .iter()
                        .all(|unit| (u16::from(b'A')..=u16::from(b'Z')).contains(unit))
                {
                    let country = String::from_utf16_lossy(&units[..2]);
                    format!("The country code: \"{country}\" is not a valid ISO 3166 code")
                } else {
                    format!("The input currency code: \"{raw}\" is not a valid ISO 4217 code")
                };
                Some(char_array(&mut caller, &code, detail.encode_utf16())?)
            } else {
                None
            };
            Ok((-1, -1, detail))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CurrencyRegion.name(),
        |mut caller: Caller<'_, T>, locale: Object, chars: Array, release: i32| {
            let locale = read_locale(&mut caller, &locale)?;
            let table = table(release)?;
            let extension = (release >= 10)
                .then(|| unicode_value(locale.extensions.as_deref(), "cu"))
                .flatten()
                .map(str::to_ascii_uppercase)
                .and_then(|code| {
                    table
                        .codes
                        .get_key_value(code.as_str())
                        .map(|(&key, _)| key)
                });
            let region = region_override(&locale, release)
                .unwrap_or_else(|| String::from_utf16_lossy(&locale.country));
            let code = extension
                .map(|code| Some(Some(code)))
                .unwrap_or_else(|| table.regions.get(region.as_str()).copied());
            match code {
                Some(Some(code)) => Ok((
                    0,
                    Some(char_array(&mut caller, &chars, code.encode_utf16())?),
                )),
                Some(None) => Ok((0, None)),
                None if detailed_errors(release) => {
                    let input = String::from_utf16_lossy(&locale.legacy_text());
                    let detail = format!(
                        "The country of the input locale: \"{input}\" is not a valid ISO 3166 country code"
                    );
                    Ok((1, Some(char_array(&mut caller, &chars, detail.encode_utf16())?)))
                }
                None => Ok((1, None)),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CurrencyText.name(),
        |mut caller: Caller<'_, T>, code: Array, locale: Object, display: i32, release: i32| {
            let raw = String::from_utf16_lossy(&units(&mut caller, &code)?);
            let locale = read_locale(&mut caller, &locale)?;
            let region_override = region_override(&locale, release);
            let [language, script, country, variant] = locale
                .fields()
                .map(|field| String::from_utf16_lossy(&field));
            let region = region_override.as_deref().unwrap_or(&country);
            let text = localized_text(
                release,
                &raw,
                [&language, &script, region, &variant],
                display != 0,
            )?;
            char_array(&mut caller, &code, text.encode_utf16())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CurrencyCodes.name(),
        |mut caller: Caller<'_, T>, chars: Array, release: i32| {
            char_array(
                &mut caller,
                &chars,
                table(release)?.code_list.encode_utf16(),
            )
        },
    )?;
    Ok(())
}

fn detailed_errors(release: i32) -> bool {
    matches!(release, 17 | 25)
}

fn table(release: i32) -> Result<&'static Table> {
    let index = super::super::string_case::release_index(release)?;
    let text = TEXT[index].get_or_init(|| {
        let mut zip = ZipArchive::new(Cursor::new(ARCHIVE)).expect("embedded currency archive");
        let mut file = zip
            .by_name(&format!("{release}.tsv"))
            .expect("currency release table");
        let mut text = String::new();
        file.read_to_string(&mut text).expect("read currency table");
        text
    });
    Ok(TABLES[index].get_or_init(|| Table::parse(text)))
}

impl Table {
    fn parse(data: &'static str) -> Self {
        let mut table = Self::default();
        let mut locale = ROOT;
        for row in data.lines().filter(|line| !line.starts_with('#')) {
            let mut parts = row.split('\t');
            let kind = parts.next().expect("currency row kind");
            let key = parts.next().expect("currency row key");
            let value = parts.next().expect("currency row value");
            match kind {
                "C" => {
                    let digits = parts.next().expect("currency fraction digits");
                    table.codes.insert(
                        key,
                        (
                            value.parse().expect("currency numeric code"),
                            digits.parse().expect("currency fraction digits"),
                        ),
                    );
                    table.code_list.push_str(key);
                }
                "R" => {
                    table.regions.insert(key, (value != "-").then_some(value));
                }
                "@" => {
                    locale = key;
                    table.names.insert(
                        locale,
                        Names {
                            parent: value,
                            ..Names::default()
                        },
                    );
                }
                "N" => {
                    table
                        .names
                        .get_mut(locale)
                        .expect("currency display locale")
                        .display
                        .insert(key, value);
                }
                "S" => {
                    table
                        .names
                        .get_mut(locale)
                        .expect("currency symbol locale")
                        .symbols
                        .insert(key, value);
                }
                _ => unreachable!("currency row kind {kind}"),
            }
        }
        table
    }
}

fn canonical_language(language: &str) -> &str {
    match language {
        "iw" => "he",
        "ji" => "yi",
        "in" => "id",
        other => other,
    }
}

fn locale_key(
    names: &HashMap<&str, Names>,
    language: &str,
    script: &str,
    region: &str,
    variant: &str,
) -> String {
    for script in [script, ""] {
        let mut variant = variant;
        loop {
            let key = format!("{language}|{script}|{region}|{variant}");
            if names.contains_key(key.as_str()) {
                return key;
            }
            if variant.is_empty() {
                break;
            }
            variant = variant.rsplit_once('_').map_or("", |(parent, _)| parent);
        }
        let key = format!("{language}|{script}||");
        if names.contains_key(key.as_str()) {
            return key;
        }
    }
    ROOT.into()
}

pub(in crate::runtime_cli::archive) fn localized_text<'a>(
    release: i32,
    raw: &'a str,
    [language, script, region, variant]: [&str; 4],
    display: bool,
) -> Result<&'a str> {
    let table = table(release)?;
    let mut key = locale_key(
        &table.names,
        canonical_language(language),
        script,
        region,
        variant,
    );
    let mut text = raw;
    while let Some(names) = table.names.get(key.as_str()) {
        let values = if !display {
            &names.symbols
        } else {
            &names.display
        };
        if let Some(value) = values.get(raw) {
            text = value;
            break;
        }
        if names.parent.is_empty() {
            break;
        }
        key.clear();
        key.push_str(names.parent);
    }
    Ok(text)
}
