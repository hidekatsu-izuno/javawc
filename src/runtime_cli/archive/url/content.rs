//! URLConnection's default MIME guesses, independent of web.xml mappings.
use super::super::{Runtime, filesystem};
use std::collections::HashMap;

// URLConnection loads its own Properties file when the default FileNameMap
// is requested. An empty table replaces the defaults too.
pub(super) fn initialize(runtime: &Runtime, release: i32) {
    runtime.url_mime_types.get_or_init(|| {
        let path = runtime.properties.get("content.types.user.table")?;
        let units: Vec<_> = path.encode_utf16().collect();
        let bytes = filesystem::read_bytes(runtime, &units, release).ok()?;
        let text: Vec<_> = bytes.into_iter().map(u16::from).collect();
        let (entries, _) = javawc::java::properties::Lines::new(release >= 11).feed(&text, true);
        let mut types = HashMap::new();
        for (key, value) in entries
            .into_iter()
            .collect::<std::collections::BTreeMap<_, _>>()
        {
            let mime = String::from_utf16_lossy(&key);
            if mime == "temp.file.template" {
                continue;
            }
            let attrs = String::from_utf16_lossy(&value);
            for pair in attrs.split(';') {
                let Some((name, extensions)) = pair.split_once('=') else {
                    continue;
                };
                if name.trim().eq_ignore_ascii_case("file_extensions") {
                    for ext in extensions.trim().split(',') {
                        if let Some(suffix) = ext.strip_prefix('.') {
                            types.insert(suffix.to_owned(), mime.clone());
                        }
                    }
                }
            }
        }
        Some(Box::new(types))
    });
}

pub(super) fn name<'a>(runtime: &'a Runtime, path: &str, release: i32) -> Option<&'a str> {
    let path = if release >= 21 {
        path.split_once('#').map_or(path, |(file, _)| file)
    } else {
        path
    };
    let ext = path
        .rsplit('/')
        .next()?
        .rsplit_once('.')?
        .1
        .to_ascii_lowercase();
    if let Some(Some(table)) = runtime.url_mime_types.get() {
        return table.get(&ext).map(String::as_str);
    }
    Some(match ext.as_str() {
        "txt" | "text" | "java" => "text/plain",
        "htm" | "html" => "text/html",
        "xml" => "application/xml",
        "bin" | "exe" => "application/octet-stream",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "tar" => "application/x-tar",
        "gz" if release == 8 => "application/octet-stream",
        "gz" => "application/gzip",
        "bmp" => "image/bmp",
        "png" => "image/png",
        "gif" => "image/gif",
        "jpeg" | "jpg" | "jpe" | "jfif" => "image/jpeg",
        "tiff" | "tif" => "image/tiff",
        "xbm" | "xpm" => "image/x-xbitmap",
        "wav" => "audio/x-wav",
        "au" | "snd" => "audio/basic",
        "eps" | "ps" | "ai" => "application/postscript",
        "sh" => "application/x-shar",
        "mpeg" | "mpg" => "video/mpeg",
        "avi" => "application/x-troff-msvideo",
        "mov" => "video/quicktime",
        "aiff" | "aif" => "audio/x-aiff",
        "wasm" if release >= 21 => "application/wasm",
        _ if release == 8 => return None,
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "odt" => "application/vnd.oasis.opendocument.text",
        "ods" => "application/vnd.oasis.opendocument.spreadsheet",
        "odp" => "application/vnd.oasis.opendocument.presentation",
        "7z" => "application/x-7z-compressed",
        "rar" => "application/vnd.rar",
        "bz2" => "application/bz2",
        "ogg" | "oga" => "audio/ogg",
        "ogv" => "video/ogg",
        "flac" => "audio/flac",
        "aac" => "audio/aac",
        "css" => "text/css",
        "js" => "text/javascript",
        "csv" => "text/csv",
        "md" => "text/markdown",
        "json" => "application/json",
        "jar" => "application/java-archive",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "mp3" => "audio/mpeg",
        "mp4" => "video/mp4",
        "rtf" => "application/rtf",
        _ => return None,
    })
}

pub(super) fn prefix(units: &[u16], release: i32) -> Option<&'static str> {
    let mut bytes = [0u8; 16];
    let mut count = 0;
    for (&unit, byte) in units.iter().zip(&mut bytes) {
        let Ok(value) = u8::try_from(unit) else { break };
        *byte = value;
        count += 1;
    }
    let data = &bytes[..count];
    Some(match data {
        [0xca, 0xfe, 0xba, 0xbe, ..] => "application/java-vm",
        [0xac, 0xed, ..] => "application/x-java-serialized-object",
        [0xff, 0xd8, 0xff, 0xe0 | 0xee, ..]
        | [0xff, 0xd8, 0xff, 0xe1, _, _, b'E', b'x', b'i', b'f', 0, ..] => "image/jpeg",
        [0x89, b'P', b'N', b'G', 13, 10, 26, 10, ..] => "image/png",
        [b'M', b'M', 0, 42, ..] | [b'I', b'I', 42, 0, ..] if release >= 11 => "image/tiff",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [b'#', b'd', b'e', b'f', ..] => "image/x-bitmap",
        _ if data.starts_with(b"! XPM2") => "image/x-pixmap",
        _ if data.starts_with(b"RIFF") => "audio/x-wav",
        _ if data.starts_with(b".snd") || data.starts_with(b"dns.") => "audio/basic",
        _ if [
            b"<!".as_slice(),
            b"<html",
            b"<HTML",
            b"<head",
            b"<HEAD",
            b"<body",
            b"<BODY",
        ]
        .iter()
        .any(|s| data.starts_with(s)) =>
        {
            "text/html"
        }
        _ if [
            b"<?xml ".as_slice(),
            b"\xef\xbb\xbf<?xml ",
            b"\xff\xfe<\0?\0x\0",
            b"\xfe\xff\0<\0?\0x",
            b"\0\0\xfe\xff\0\0\0<\0\0\0?\0\0\0x",
            b"\xff\xfe\0\0<\0\0\0?\0\0\0x\0\0\0",
        ]
        .iter()
        .any(|s| data.starts_with(s)) =>
        {
            "application/xml"
        }
        _ => return None,
    })
}
