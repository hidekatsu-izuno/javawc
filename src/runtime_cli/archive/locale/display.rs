//! Display language and region names for the selected Java release.

use std::{
    collections::HashMap,
    io::{Cursor, Read},
    sync::OnceLock,
};

use wasmtime::Result;
use zip::ZipArchive;

use super::Locale;

const ROOT: &str = "|||";
const ARCHIVE: &[u8] = include_bytes!("../../../runtime_data/locale-display.zip");
static TEXT: [OnceLock<String>; 5] = [const { OnceLock::new() }; 5];
static TABLES: [OnceLock<Table>; 5] = [const { OnceLock::new() }; 5];

#[derive(Default)]
struct Names {
    parent: &'static str,
    language: HashMap<&'static str, &'static str>,
    country: HashMap<&'static str, &'static str>,
}

struct Table(HashMap<&'static str, Names>);

pub(super) fn name(
    component: Vec<u16>,
    display: Locale,
    country: bool,
    release: i32,
) -> Result<Vec<u16>> {
    if component.is_empty() {
        return Ok(component);
    }
    let raw = String::from_utf16_lossy(&component);
    let key = if country {
        raw.as_str()
    } else {
        canonical_language(&raw)
    };
    let index = super::super::string_case::release_index(release)?;
    let data = TEXT[index].get_or_init(|| read(release));
    let table = TABLES[index].get_or_init(|| Table::parse(data));
    let [language, script, territory, variant] = display
        .fields()
        .map(|field| String::from_utf16_lossy(&field));
    let mut display = display_id(
        &table.0,
        canonical_language(&language),
        &script,
        &territory,
        &variant,
    );
    while let Some(names) = table.0.get(display.as_str()) {
        let names_for_kind = if country {
            &names.country
        } else {
            &names.language
        };
        if let Some(name) = names_for_kind.get(key) {
            return Ok(name.encode_utf16().collect());
        }
        if names.parent.is_empty() {
            break;
        }
        display.clear();
        display.push_str(names.parent);
    }
    Ok(component)
}

fn display_id(
    tables: &HashMap<&str, Names>,
    language: &str,
    script: &str,
    territory: &str,
    variant: &str,
) -> String {
    for script in [script, ""] {
        let mut variant = variant;
        loop {
            let key = format!("{language}|{script}|{territory}|{variant}");
            if tables.contains_key(key.as_str()) {
                return key;
            }
            if variant.is_empty() {
                break;
            }
            variant = variant.rsplit_once('_').map_or("", |(prefix, _)| prefix);
        }
        let key = format!("{language}|{script}||");
        if tables.contains_key(key.as_str()) {
            return key;
        }
    }
    ROOT.into()
}

fn canonical_language(language: &str) -> &str {
    match language {
        "iw" => "he",
        "ji" => "yi",
        "in" => "id",
        _ => language,
    }
}

fn read(release: i32) -> String {
    let mut archive = ZipArchive::new(Cursor::new(ARCHIVE)).expect("embedded locale name archive");
    let mut file = archive
        .by_name(&format!("{release}.tsv"))
        .expect("locale names for the release");
    let mut text = String::new();
    file.read_to_string(&mut text)
        .expect("reading embedded locale names");
    text
}

impl Table {
    fn parse(text: &'static str) -> Self {
        let mut tables = HashMap::new();
        let mut locale = ROOT;
        let mut current = Names::default();
        for row in text.lines() {
            let mut fields = row.splitn(3, '\t');
            let (kind, key, value) = (
                fields.next().expect("locale name row kind"),
                fields.next().expect("locale name key"),
                fields.next().expect("locale name value"),
            );
            match kind {
                "@" => {
                    tables.insert(locale, current);
                    locale = key;
                    current = Names {
                        parent: value,
                        ..Names::default()
                    };
                }
                "L" => {
                    current.language.insert(key, value);
                }
                "C" => {
                    current.country.insert(key, value);
                }
                _ => unreachable!("unknown locale name row"),
            }
        }
        tables.insert(locale, current);
        Self(tables)
    }
}
