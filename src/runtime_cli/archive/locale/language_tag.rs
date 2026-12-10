//! Conversions between Java Locale fields and BCP 47 language tags.

use std::collections::{BTreeMap, BTreeSet};

use super::Locale;

pub(super) fn parse(input: &str) -> Locale {
    let input = grandfathered(input);
    let mut subtags = input.split('-').peekable();
    let mut language = take(&mut subtags, is_language).unwrap_or_default();
    let has_language = !language.is_empty();
    if has_language {
        for index in 0..3 {
            let Some(extlang) = take(&mut subtags, |text| text.len() == 3 && alphabetic(text))
            else {
                break;
            };
            if index == 0 {
                language = extlang;
            }
        }
    }
    if language.eq_ignore_ascii_case("und") {
        language = "";
    }
    let mut result = Locale {
        language: units(language),
        ..Locale::default()
    };
    let mut variants = Vec::new();
    let mut extensions = BTreeMap::new();
    let mut incomplete_extension = false;
    if has_language {
        result.script = units(take(&mut subtags, is_script).unwrap_or_default());
        result.country = units(take(&mut subtags, is_region).unwrap_or_default());
        while let Some(variant) = take(&mut subtags, is_variant) {
            variants.push(variant);
        }
        while let Some(singleton) = take(&mut subtags, is_extension) {
            let mut extension = Vec::new();
            while let Some(value) = take(&mut subtags, |text| valid(text, 2)) {
                extension.push(value.to_ascii_lowercase());
            }
            if extension.is_empty() {
                incomplete_extension = true;
                break;
            }
            let key = singleton.as_bytes()[0].to_ascii_lowercase();
            extensions.entry(key).or_insert_with(|| {
                if key == b'u' {
                    unicode_extension(&extension)
                } else {
                    extension.join("-")
                }
            });
        }
    }
    if !incomplete_extension && take(&mut subtags, |text| text.eq_ignore_ascii_case("x")).is_some()
    {
        let mut private = Vec::new();
        while let Some(value) = take(&mut subtags, |text| valid(text, 1)) {
            private.push(value);
        }
        if let Some(start) = private
            .iter()
            .take(private.len().saturating_sub(1))
            .position(|part| part.eq_ignore_ascii_case("lvariant"))
        {
            variants.extend(&private[start + 1..]);
            private.truncate(start);
        }
        if !private.is_empty() {
            extensions.insert(b'x', private.join("-").to_ascii_lowercase());
        }
    }
    result.variant = units(&variants.join("_"));
    if !extensions.is_empty() {
        let mut identifiers = Vec::new();
        let private = extensions.remove(&b'x');
        for (key, value) in extensions {
            identifiers.push(format!("{}-{value}", char::from(key)));
        }
        if let Some(private) = private {
            identifiers.push(format!("x-{private}"));
        }
        result.extensions = Some(identifiers.join("-"));
    }
    result
}

pub(super) fn render(locale: Locale) -> String {
    let base = String::from_utf16_lossy(&locale.language);
    let script = String::from_utf16_lossy(&locale.script);
    let region = String::from_utf16_lossy(&locale.country);
    let variant = String::from_utf16_lossy(&locale.variant);
    let (language, variant) = match (base.as_str(), region.as_str(), variant.as_str()) {
        ("no", "NO", "NY") => ("nn", ""),
        ("iw", _, variant) => ("he", variant),
        ("in", _, variant) => ("id", variant),
        ("ji", _, variant) => ("yi", variant),
        (language, _, variant) => (language, variant),
    };
    let has_language = is_language(language);
    let mut parts = Vec::new();
    if has_language {
        parts.push(language);
    }
    if is_script(&script) {
        parts.push(&script);
    }
    if is_region(&region) {
        parts.push(&region);
    }

    let mut private_variant = Vec::new();
    for part in variant.split('_') {
        if !valid(part, 1) {
            break;
        }
        if is_variant(part) && private_variant.is_empty() {
            parts.push(part);
        } else {
            private_variant.push(part);
        }
    }
    let extensions = locale.extensions.as_deref().unwrap_or_default();
    let (regular, private) = if let Some(private) = extensions.strip_prefix("x-") {
        ("", Some(private))
    } else if let Some((regular, private)) = extensions.split_once("-x-") {
        (regular, Some(private))
    } else {
        (extensions, None)
    };
    if !regular.is_empty() {
        parts.push(regular);
    }
    if !has_language && (!parts.is_empty() || private_variant.is_empty() && private.is_none()) {
        parts.insert(0, "und");
    }
    if private.is_some() || !private_variant.is_empty() {
        parts.push("x");
        parts.extend(private);
        if !private_variant.is_empty() {
            parts.push("lvariant");
            parts.extend(private_variant);
        }
    }
    parts.join("-")
}

fn unicode_extension(parts: &[String]) -> String {
    let mut parts = parts.iter().map(String::as_str).peekable();
    let mut attributes = BTreeSet::new();
    while let Some(attribute) = take(&mut parts, |text| text.len() >= 3) {
        attributes.insert(attribute);
    }
    let mut keywords = BTreeMap::new();
    while let Some(key) = parts.next() {
        let mut types = Vec::new();
        while let Some(value) = take(&mut parts, |text| text.len() >= 3) {
            types.push(value);
        }
        keywords.entry(key).or_insert(types);
    }
    attributes
        .into_iter()
        .chain(
            keywords
                .into_iter()
                .flat_map(|(key, values)| std::iter::once(key).chain(values)),
        )
        .collect::<Vec<_>>()
        .join("-")
}

fn take<'a>(
    parts: &mut std::iter::Peekable<impl Iterator<Item = &'a str>>,
    predicate: impl FnOnce(&str) -> bool,
) -> Option<&'a str> {
    parts.next_if(|part| predicate(part))
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn alphabetic(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_alphabetic())
}

fn is_language(text: &str) -> bool {
    (2..=8).contains(&text.len()) && alphabetic(text)
}

fn is_script(text: &str) -> bool {
    text.len() == 4 && alphabetic(text)
}

fn is_region(text: &str) -> bool {
    text.len() == 2 && alphabetic(text)
        || text.len() == 3 && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_variant(text: &str) -> bool {
    valid(text, 5) || text.len() == 4 && text.as_bytes()[0].is_ascii_digit() && valid(text, 4)
}

fn is_extension(text: &str) -> bool {
    text.len() == 1 && alphabetic(text) && !text.eq_ignore_ascii_case("x")
}

fn valid(text: &str, minimum: usize) -> bool {
    (minimum..=8).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

fn grandfathered(input: &str) -> &str {
    match input.to_ascii_lowercase().as_str() {
        "art-lojban" => "jbo",
        "cel-gaulish" => "xtg-x-cel-gaulish",
        "en-gb-oed" => "en-GB-x-oed",
        "i-ami" => "ami",
        "i-bnn" => "bnn",
        "i-default" => "en-x-i-default",
        "i-enochian" => "und-x-i-enochian",
        "i-hak" => "hak",
        "i-klingon" => "tlh",
        "i-lux" => "lb",
        "i-mingo" => "see-x-i-mingo",
        "i-navajo" => "nv",
        "i-pwn" => "pwn",
        "i-tao" => "tao",
        "i-tay" => "tay",
        "i-tsu" => "tsu",
        "no-bok" => "nb",
        "no-nyn" => "nn",
        "sgn-be-fr" => "sfb",
        "sgn-be-nl" => "vgt",
        "sgn-ch-de" => "sgg",
        "zh-guoyu" => "cmn",
        "zh-hakka" => "hak",
        "zh-min" => "nan-x-zh-min",
        "zh-min-nan" => "nan",
        "zh-xiang" => "hsn",
        _ => input,
    }
}
