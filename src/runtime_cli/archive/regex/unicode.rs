//! OpenJDK block aliases, script ranges and binary emoji properties.
//! Generated with tools/regex-blocks.py and tools/RegexEmoji.java.
use super::classes::{Property, Set, query};
use javawc::java::identifier::CharacterProperty as Query;

const BLOCKS: &str = include_str!("../../../runtime_data/regex-blocks.tsv");
const SCRIPTS: &str = include_str!("../../../runtime_data/regex-scripts.tsv");

fn block(name: &str, release: i32) -> Option<Set> {
    // Deprecated alias for an empty block, split into three in Unicode 2.1.
    if name.eq_ignore_ascii_case("SURROGATES_AREA") {
        return Some(Set::Union(Vec::new()));
    }
    BLOCKS.lines().find_map(|row| {
        let mut columns = row.split('\t');
        let since = columns.next()?;
        let lo = columns.next()?;
        let hi = columns.next()?;
        if !columns.any(|alias| alias.eq_ignore_ascii_case(name))
            || release < since.parse::<i32>().ok()?
        {
            return None;
        }
        Some(Set::Range(
            u32::from_str_radix(lo, 16).ok()?,
            u32::from_str_radix(hi, 16).ok()?,
            0,
        ))
    })
}

pub(super) fn script(name: &str, release: i32) -> Option<Set> {
    SCRIPTS.lines().enumerate().find_map(|(index, row)| {
        let mut columns = row.split('\t');
        let since = columns.next()?;
        if !columns.any(|alias| alias.eq_ignore_ascii_case(name))
            || release < since.parse::<i32>().ok()?
        {
            return None;
        }
        Some(Set::Property(Property::Script(
            index as u8,
            row.split('\t').nth(1) == Some("UNKNOWN"),
        )))
    })
}

// Each big-endian record stores a 24-bit range start and an 8-bit value.
fn lookup(table: &[u8], point: u32) -> u8 {
    let records = table.as_chunks::<4>().0;
    let i = records.partition_point(|r| u32::from_be_bytes(*r) >> 8 <= point);
    records[i - 1][3]
}

pub(super) fn script_matches(point: u32, release: i32, index: u8, unknown: bool) -> bool {
    if query(point, release, Query::Type) == 0 {
        return unknown;
    }
    let table: &[u8] = match release {
        8 => include_bytes!("../../../runtime_data/regex-scripts-8.bin"),
        11 => include_bytes!("../../../runtime_data/regex-scripts-11.bin"),
        17 => include_bytes!("../../../runtime_data/regex-scripts-17.bin"),
        21 => include_bytes!("../../../runtime_data/regex-scripts-21.bin"),
        _ => include_bytes!("../../../runtime_data/regex-scripts-25.bin"),
    };
    lookup(table, point) == index
}

pub(super) fn emoji(point: u32, release: i32) -> u8 {
    let table: &[u8] = if release >= 25 {
        include_bytes!("../../../runtime_data/regex-emoji-25.bin")
    } else {
        include_bytes!("../../../runtime_data/regex-emoji-21.bin")
    };
    lookup(table, point)
}

pub(super) fn named(name: &str, flags: i32, release: i32) -> Option<Set> {
    let flags = if release <= 11 {
        flags & !javawc::wasm::archive_runtime::regex::CASE_INSENSITIVE
    } else {
        flags
    };
    let property = |value: &str, binary: bool| {
        let mut set = super::classes::property(value, flags, binary)?;
        // Until Java 9, the aggregate C category excluded unassigned characters.
        if release == 8
            && value == "C"
            && let Set::Property(Property::Category(mask)) = &mut set
        {
            *mask &= !1;
        }
        Some(set)
    };
    if let Some((key, value)) = name.split_once('=') {
        return match key.to_ascii_lowercase().as_str() {
            "sc" | "script" => script(value, release),
            "blk" | "block" => block(value, release),
            "gc" | "general_category" => property(value, false),
            _ => None,
        };
    }
    if let Some(value) = name.strip_prefix("In") {
        return block(value, release);
    }
    if let Some(value) = name.strip_prefix("Is") {
        let bit = match value.to_ascii_uppercase().as_str() {
            "EMOJI" => 1,
            "EMOJI_PRESENTATION" => 2,
            "EMOJI_MODIFIER" => 4,
            "EMOJI_MODIFIER_BASE" => 8,
            "EMOJI_COMPONENT" => 16,
            "EXTENDED_PICTOGRAPHIC" => 32,
            _ => 0,
        };
        if bit != 0 {
            return (release >= 21).then_some(Set::Property(Property::Emoji(bit)));
        }
        return property(value, true).or_else(|| script(value, release));
    }
    property(name, false)
}

pub(super) fn unknown(name: &str, release: i32) -> String {
    if let Some((key, value)) = name.split_once('=') {
        let key = key.to_ascii_lowercase();
        if release == 8 {
            match key.as_str() {
                "blk" | "block" => return format!("Unknown character block name {{{value}}}"),
                "sc" | "script" => return format!("Unknown character script name {{{value}}}"),
                "gc" | "general_category" => {
                    return format!("Unknown character property name {{{value}}}");
                }
                _ => {}
            }
        }
        return format!("Unknown Unicode property {{name=<{key}>, value=<{value}>}}");
    }
    if release == 8 {
        if let Some(value) = name.strip_prefix("Is") {
            return format!("Unknown character script name {{{value}}}");
        }
        if let Some(value) = name.strip_prefix("In") {
            return format!("Unknown character block name {{{value}}}");
        }
    }
    if release == 11 {
        return format!(
            "Unknown character property name {{In/Is{}}}",
            name.strip_prefix("Is").unwrap_or(name)
        );
    }
    format!("Unknown character property name {{{name}}}")
}
