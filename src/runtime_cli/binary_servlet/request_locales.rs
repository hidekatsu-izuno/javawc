//! Preferred Servlet request locales, ordered by HTTP Accept-Language quality.

use hyper::header;
use javawc::wasm::archive_runtime::SERVLET_MAX_LOCALES;
use wasmtime::{Caller, Result, Rooted, StructRef};

use crate::runtime_cli::archive::locale::{locale_array, old_language_codes};

use super::{GuestArray, Host, active};

pub(super) fn locales(
    mut caller: Caller<'_, Host>,
    token: i64,
    release: i32,
    layout: Rooted<StructRef>,
    text: Rooted<StructRef>,
    chars: GuestArray,
    array: GuestArray,
) -> Result<GuestArray> {
    let old_codes = old_language_codes(&caller.data().archive, release);
    let mut preferences: Vec<_> = active(&mut caller, token)
        .into_iter()
        .flat_map(|exchange| exchange.request_headers.get_all(header::ACCEPT_LANGUAGE))
        .flat_map(|value| value.as_bytes().split(|&byte| byte == b','))
        .filter_map(|member| std::str::from_utf8(member).ok())
        .flat_map(preferences)
        // Tomcat reads one extra positive-weight entry before sorting.
        // The guest caches the first ten and reports overflow on first access.
        .take(SERVLET_MAX_LOCALES as usize + 1)
        .map(|(quality, tag)| (quality, locale_parts(tag, old_codes)))
        .collect();
    preferences.sort_by_key(|(quality, _)| std::cmp::Reverse(*quality));
    locale_array(
        caller,
        layout,
        text,
        chars,
        array,
        preferences
            .iter()
            .map(|(_, parts)| parts.iter().map(String::as_str)),
    )
}

fn preferences(mut member: &str) -> impl Iterator<Item = (u16, &str)> {
    // Tomcat reads another token after whitespace when a comma is missing.
    // A weight consumes the rest of the member, even if it is malformed.
    std::iter::from_fn(move || {
        member = member.trim_start_matches([' ', '\t']);
        let end = member.bytes().take_while(|&byte| is_token(byte)).count();
        if end == 0 {
            return None;
        }
        let (tag, remainder) = member.split_at(end);
        member = remainder.trim_start_matches([' ', '\t']);
        let weight = if let Some(parameter) = member.strip_prefix(';') {
            member = "";
            quality(parameter.trim_matches([' ', '\t']))?
        } else {
            1000
        };
        (weight != 0).then_some((weight, tag))
    })
}

fn is_token(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte)
}

fn quality(parameter: &str) -> Option<u16> {
    if parameter.is_empty() {
        return Some(1000);
    }
    let value = parameter
        .strip_prefix('q')?
        .trim_start_matches([' ', '\t'])
        .strip_prefix('=')?
        .trim_start_matches([' ', '\t']);
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    let whole = match whole {
        "0" => 0,
        "1" => 1000,
        _ => return None,
    };
    if !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let fraction = fraction
        .bytes()
        .take(3)
        .zip([100, 10, 1])
        .fold(0_u16, |weight, (digit, place)| {
            weight + u16::from(digit - b'0') * place
        });
    let weight = whole + fraction;
    (weight <= 1000).then_some(weight)
}

fn locale_parts(tag: &str, old_codes: bool) -> [String; 4] {
    let mut subtags = tag.split('-');
    let Some(language) = subtags
        .next()
        .filter(|part| (2..=8).contains(&part.len()) && ascii_letters(part))
    else {
        return Default::default();
    };
    let mut language = language.to_ascii_lowercase();
    language = match (language.as_str(), old_codes) {
        ("he", true) => "iw".into(),
        ("id", true) => "in".into(),
        ("yi", true) => "ji".into(),
        ("iw", false) => "he".into(),
        ("in", false) => "id".into(),
        ("ji", false) => "yi".into(),
        _ => language,
    };
    let mut country = String::new();
    let mut variant = String::new();
    let mut first_script = true;
    for subtag in subtags {
        let length = subtag.len();
        if country.is_empty()
            && (length == 2 && ascii_letters(subtag)
                || length == 3 && subtag.bytes().all(|byte| byte.is_ascii_digit()))
        {
            country = subtag.to_ascii_uppercase();
            continue;
        }
        let legacy_script =
            first_script && country.is_empty() && length == 4 && ascii_letters(subtag);
        let variant_tag = ((5..=8).contains(&length)
            || length == 4 && subtag.as_bytes()[0].is_ascii_digit())
            && subtag.bytes().all(|byte| byte.is_ascii_alphanumeric());
        if !legacy_script && !variant_tag {
            break;
        }
        if variant.len() + length < 64 {
            if !variant.is_empty() {
                variant.push('_');
            }
            if legacy_script {
                variant.push_str(&subtag.to_ascii_uppercase());
            } else {
                variant.push_str(subtag);
            }
        }
        if legacy_script {
            first_script = false;
        }
    }
    // The default Tomcat parser maps the script to the legacy variant, if present.
    [language, String::new(), country, variant]
}

fn ascii_letters(subtag: &str) -> bool {
    subtag.bytes().all(|byte| byte.is_ascii_alphabetic())
}
