//! Display language and region names for the selected Java release.

use std::{
    io::{Cursor, Read},
    sync::OnceLock,
};

use wasmtime::Result;
use zip::ZipArchive;

use super::{
    Locale,
    names::{Kind, Names, canonical_language},
};

const ARCHIVE: &[u8] = include_bytes!("../../../runtime_data/locale-display.zip");
static TEXT: [OnceLock<String>; 5] = [const { OnceLock::new() }; 5];
static TABLES: [OnceLock<Names>; 5] = [const { OnceLock::new() }; 5];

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
    let table = TABLES[index].get_or_init(|| Names::new(data));
    let fields = display
        .fields()
        .map(|field| String::from_utf16_lossy(&field));
    let kind = if country {
        Kind::Country
    } else {
        Kind::Language
    };
    Ok(
        match table.get(fields.each_ref().map(String::as_str), kind, key) {
            Some(value) => value.encode_utf16().collect(),
            None => component,
        },
    )
}

fn read(release: i32) -> String {
    let mut archive = ZipArchive::new(Cursor::new(ARCHIVE)).expect("embedded locale name archive");
    let mut file = archive
        .by_name(&format!("{release}.tsv"))
        .expect("locale names for the release");
    let mut text = String::with_capacity(file.size() as usize);
    file.read_to_string(&mut text)
        .expect("reading embedded locale names");
    text
}
