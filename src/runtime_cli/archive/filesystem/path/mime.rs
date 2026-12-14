//! Guest MIME configuration is cached per runtime. The public system table
//! is the only configuration read directly from the host.

use super::Runtime;
use crate::runtime_cli::archive::structured::Encoding;

use std::{collections::HashMap, sync::OnceLock};

const FALLBACK: &str = "
text/plain txt text
text/html htm html
application/json json
application/xml xml
text/css css
text/javascript js mjs
application/pdf pdf
image/png png
image/jpeg jpg jpeg
image/gif gif
image/svg+xml svg
application/java-archive jar
application/zip zip
application/gzip gz
application/wasm wasm
";

type Types = HashMap<String, String>;

fn parse(table: &str) -> Types {
    let mut types = Types::new();
    let mut entry = String::new();
    for line in table.lines() {
        if let Some(prefix) = line.strip_suffix('\\') {
            entry.push_str(prefix);
            continue;
        }
        entry.push_str(line);
        parse_entry(&entry, &mut types);
        entry.clear();
    }
    parse_entry(&entry, &mut types);
    types
}

fn parse_entry(entry: &str, types: &mut Types) {
    let entry = entry.split('#').next().unwrap_or_default().trim();
    if entry.contains('=') {
        // Netscape style entries accept quoted and unquoted attribute values.
        if let (Some(mime), Some(exts)) = (attribute(entry, "type="), attribute(entry, "exts=")) {
            register(
                types,
                mime,
                exts.split(|c: char| c.is_ascii_punctuation() || c.is_ascii_whitespace()),
            );
        }
    } else {
        let mut fields = entry.split_ascii_whitespace();
        if let Some(mime) = fields.next() {
            register(types, mime, fields);
        }
    }
}

fn attribute<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let mut rest = line;
    while !rest.is_empty() {
        let value = rest.strip_prefix(key);
        let start = rest.split_once('=')?.1;
        let (token, tail) = if let Some(quoted) = start.strip_prefix('"') {
            quoted.split_once('"')?
        } else {
            start.split_once(char::is_whitespace).unwrap_or((start, ""))
        };
        if value.is_some() {
            return Some(token);
        }
        rest = tail.trim_start();
    }
    None
}

fn register<'a>(types: &mut Types, mime: &str, extensions: impl Iterator<Item = &'a str>) {
    let Some((major, minor)) = mime.split_once('/') else {
        return;
    };
    let valid = |token: &str| {
        !token.is_empty()
            && token
                .bytes()
                .all(|c| c.is_ascii_graphic() && !b"()<>@,;:\\\"/[]?=".contains(&c))
    };
    if !valid(major) || !valid(minor) {
        return;
    }
    for extension in extensions.filter(|ext| !ext.is_empty()) {
        types
            .entry(extension.to_owned())
            .or_insert_with(|| mime.to_ascii_lowercase());
    }
}

fn user_types(runtime: &Runtime, release: i32) -> Option<Types> {
    // Java 8 consults the mutable property; newer JDKs use the startup value.
    let home = if release == 8 {
        runtime.properties.get("user.home")?
    } else {
        runtime.environment.get(&format!(
            "{}user.home",
            javawc::wasm::SYSTEM_PROPERTY_ENV_PREFIX
        ))?
    };
    let mut path: Vec<u16> = home.encode_utf16().collect();
    if !path.is_empty() && path.last() != Some(&super::SEPARATOR) {
        path.push(super::SEPARATOR);
    }
    path.extend(".mime.types".encode_utf16());
    // This path comes from guest properties. Always resolve through WASI,
    // even when user.home happens to be an absolute host path.
    let bytes = super::super::read_bytes(runtime, &path, release).ok()?;
    let charset = runtime.startup_charset.unwrap_or(Encoding::Utf8);
    Some(parse(&charset.decode_strict(&bytes)?))
}

fn find<'a>(types: &'a Types, mut extension: &str) -> Option<&'a str> {
    while !extension.is_empty() {
        if let Some(mime) = types.get(extension) {
            return Some(mime);
        }
        extension = extension.split_once('.')?.1;
    }
    None
}

pub(super) fn lookup<'a>(runtime: &'a Runtime, name: &str, release: i32) -> Option<&'a str> {
    let extension = name.split_once('.')?.1;
    if extension.is_empty() {
        return None;
    }
    let user = runtime
        .user_mime_types
        .get_or_init(|| user_types(runtime, release).unwrap_or_default());
    // Search every suffix in the user's table before consulting the system.
    if let Some(mime) = find(user, extension) {
        return Some(mime);
    }
    static SYSTEM: OnceLock<Types> = OnceLock::new();
    let table = SYSTEM.get_or_init(|| {
        let config = std::fs::read_to_string("/etc/mime.types").unwrap_or_default();
        let mut types = parse(&config);
        for (key, value) in parse(FALLBACK) {
            types.entry(key).or_insert(value);
        }
        types
    });
    find(table, extension)
}
