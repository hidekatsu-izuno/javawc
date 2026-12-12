//! Binary metadata for the embedded web document root.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::str;
use std::sync::Arc;

use anyhow::{Context, Result, ensure};

pub const LEGACY_SECTION: &str = "javawc-archive-web";
pub const SECTION: &str = "javawc-archive-web-data";
pub const WEB_RESOURCES: &str = "META-INF/resources/";
pub const DEFAULT_SERVLET: i32 = i32::MAX;
pub const INVALID_PATH: i32 = -1;
pub const NO_RESOURCE: i32 = 0;
pub const ADDRESS: i32 = 0;
pub const MIME_TYPE: i32 = 1;
pub const ENTRY_PATH: i32 = 2;

pub fn resource_address(archive: Option<&str>, member: &str) -> String {
    let mut address = String::from("jar:");
    address.push_str(&deployment_address(archive));
    address.push_str("!/");
    encode_path(&mut address, member);
    address
}

pub fn nested_address(archive: &str) -> String {
    let mut address = String::from("nested:/deployment/!");
    encode_path(&mut address, archive);
    address
}

pub fn nested_resource_address(archive: &str, member: &str) -> String {
    let mut address = format!("jar:{}!/", nested_address(archive));
    encode_path(&mut address, member);
    address
}

pub fn deployment_address(archive: Option<&str>) -> String {
    let mut address = String::from("javawc:/deployment");
    if let Some(archive) = archive.filter(|archive| !matches!(*archive, "" | ".")) {
        address.push('/');
        encode_path(&mut address, archive);
    }
    address
}

pub fn context_path(path: &str) -> String {
    let mut encoded = String::with_capacity(path.len());
    encode_path(&mut encoded, path);
    encoded
}

fn encode_path(output: &mut String, path: &str) {
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            output.push(char::from(byte));
        } else {
            write!(output, "%{byte:02X}").unwrap();
        }
    }
}

pub struct File {
    pub content_type: String,
    pub bytes: Vec<u8>,
    pub static_file: bool,
    /// The archive entry's modification time in seconds since the Unix epoch.
    pub modified: Option<i64>,
}

#[derive(Default)]
pub struct Resources {
    pub files: BTreeMap<String, File>,
    pub directories: BTreeSet<String>,
    /// A file and directory from distinct web resource roots share this path.
    /// The normal tables hold the first match for a lookup without a slash.
    pub collisions: BTreeSet<String>,
    /// Winning library for a context path. Directory keys end with a slash.
    /// All paths absent from this map belong to the outer WAR.
    pub origins: BTreeMap<String, Arc<str>>,
    pub welcome: Vec<String>,
    pub mime_types: Vec<(String, String)>,
}

impl Resources {
    pub fn encode(self, segment: u32) -> Result<(Vec<u8>, Vec<u8>)> {
        let mut output = Vec::new();
        output.extend(segment.to_le_bytes());
        write_length(&mut output, self.mime_types.len())?;
        for (extension, mime) in self.mime_types {
            write_field(&mut output, extension.as_bytes())?;
            write_field(&mut output, mime.as_bytes())?;
        }
        write_length(&mut output, self.welcome.len())?;
        for name in &self.welcome {
            write_field(&mut output, name.as_bytes())?;
        }
        write_length(&mut output, self.directories.len())?;
        for path in &self.directories {
            write_field(&mut output, path.as_bytes())?;
        }
        write_length(&mut output, self.files.len())?;
        let mut payload = Vec::new();
        for (path, file) in self.files {
            write_field(&mut output, path.as_bytes())?;
            write_field(&mut output, file.content_type.as_bytes())?;
            write_length(&mut output, file.bytes.len())?;
            output.push(u8::from(file.static_file) | (u8::from(file.modified.is_some()) << 1));
            if let Some(modified) = file.modified {
                output.extend(modified.to_le_bytes());
            }
            payload.extend(file.bytes);
        }
        // Older deployments end immediately after the file table.
        if !self.collisions.is_empty() || !self.origins.is_empty() {
            write_length(&mut output, self.collisions.len())?;
            for path in self.collisions {
                write_field(&mut output, path.as_bytes())?;
            }
        }
        if !self.origins.is_empty() {
            // Store each archive name once, even for large asset libraries.
            let mut groups = BTreeMap::<Arc<str>, Vec<String>>::new();
            for (path, archive) in self.origins {
                groups.entry(archive).or_default().push(path);
            }
            write_length(&mut output, groups.len())?;
            for (archive, paths) in groups {
                write_field(&mut output, archive.as_bytes())?;
                write_length(&mut output, paths.len())?;
                for path in paths {
                    write_field(&mut output, path.as_bytes())?;
                }
            }
        }
        i32::try_from(payload.len()).context("web resources exceed Java array limits")?;
        Ok((output, payload))
    }

    pub fn decode(input: &[u8], wasm: &[u8]) -> Result<Self> {
        use wasmparser::{DataKind, Parser, Payload};

        let mut input = input;
        let index = read_length(&mut input)?;
        let mut bytes = None;
        for section in Parser::new(0).parse_all(wasm) {
            if let Payload::DataSection(data) = section? {
                let segment = data
                    .into_iter()
                    .nth(index)
                    .context("missing web resource data")??;
                ensure!(
                    matches!(segment.kind, DataKind::Passive),
                    "expected passive web resource data"
                );
                bytes = Some(segment.data);
                break;
            }
        }
        let mut bytes = bytes.context("missing web resource data section")?;
        let mut mime_types = Vec::new();
        for _ in 0..read_length(&mut input)? {
            mime_types.push((
                read_text(&mut input)?.to_owned(),
                read_text(&mut input)?.to_owned(),
            ));
        }
        let mut resources = Self::decode_table(input, Some(&mut bytes))?;
        ensure!(bytes.is_empty(), "unreferenced web resource data");
        resources.mime_types = mime_types;
        Ok(resources)
    }

    pub fn decode_legacy(input: &[u8]) -> Result<Self> {
        Self::decode_table(input, None)
    }

    fn decode_table(mut input: &[u8], mut data: Option<&mut &[u8]>) -> Result<Self> {
        let mut resources = Self::default();
        for _ in 0..read_length(&mut input)? {
            resources.welcome.push(read_text(&mut input)?.to_owned());
        }
        for _ in 0..read_length(&mut input)? {
            let path = read_text(&mut input)?.to_owned();
            resources.directories.insert(path);
        }
        for _ in 0..read_length(&mut input)? {
            let path = read_text(&mut input)?.to_owned();
            let content_type = read_text(&mut input)?.to_owned();
            let (bytes, static_file, modified) = if let Some(data) = data.as_deref_mut() {
                let length = read_length(&mut input)?;
                let (flag, rest) = input.split_first().context("missing web resource flags")?;
                input = rest;
                ensure!(*flag <= 3, "unknown web resource flags");
                ensure!(
                    resources
                        .files
                        .last_key_value()
                        .is_none_or(|(previous, _)| previous < &path),
                    "web resources must be ordered by path"
                );
                let modified = if *flag & 2 != 0 {
                    let (seconds, rest) = input
                        .split_first_chunk()
                        .context("truncated web resource timestamp")?;
                    input = rest;
                    Some(i64::from_le_bytes(*seconds))
                } else {
                    None
                };
                (read_bytes(data, length)?, *flag & 1 != 0, modified)
            } else {
                (read_field(&mut input)?, true, None)
            };
            let previous = resources.files.insert(
                path,
                File {
                    content_type,
                    bytes: bytes.to_vec(),
                    static_file,
                    modified,
                },
            );
            ensure!(previous.is_none(), "duplicate web resource");
        }
        if data.is_some() && !input.is_empty() {
            for _ in 0..read_length(&mut input)? {
                let path = read_text(&mut input)?;
                ensure!(
                    path != "/"
                        && (resources.files.contains_key(path)
                            || resources.directories.contains(path))
                        && resources.collisions.insert(path.to_owned()),
                    "invalid web resource collision"
                );
            }
        }
        if data.is_some() && !input.is_empty() {
            for _ in 0..read_length(&mut input)? {
                let archive = Arc::<str>::from(read_text(&mut input)?);
                ensure!(
                    crate::java::binary_archive::war_library_name(&archive).is_some(),
                    "invalid web resource archive"
                );
                for _ in 0..read_length(&mut input)? {
                    let path = read_text(&mut input)?;
                    let known = match path.strip_suffix('/') {
                        Some(dir) => {
                            resources.directories.contains(dir)
                                || resources.collisions.contains(dir)
                        }
                        None => resources.files.contains_key(path),
                    };
                    ensure!(
                        known
                            && resources
                                .origins
                                .insert(path.to_owned(), archive.clone())
                                .is_none(),
                        "invalid web resource origin"
                    );
                }
            }
        }
        ensure!(
            input.is_empty(),
            "trailing data in the web resource section"
        );
        Ok(resources)
    }

    pub fn static_file(&self, path: &str) -> Option<&File> {
        self.files.get(path).filter(|file| file.static_file)
    }

    pub fn mime_type(&self, path: &str) -> &str {
        let suffix = extension(path).to_ascii_lowercase();
        self.mime_types
            .iter()
            .find(|(extension, _)| extension == &suffix)
            .map_or_else(|| default_type(&suffix), |(_, mime)| mime.as_str())
    }
}

pub fn extension(path: &str) -> &str {
    path.rsplit('/')
        .next()
        .unwrap()
        .rsplit_once('.')
        .map_or("", |(_, suffix)| suffix)
}

fn default_type(extension: &str) -> &'static str {
    match extension {
        "htm" | "html" => "text/html",
        "txt" => "text/plain",
        "css" => "text/css",
        "csv" => "text/csv",
        "js" | "mjs" => "text/javascript",
        "json" => "application/json",
        "xml" => "application/xml",
        "png" => "image/png",
        "gif" => "image/gif",
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "wasm" => "application/wasm",
        "pdf" => "application/pdf",
        "bin" => "application/octet-stream",
        _ => "",
    }
}

fn write_length(output: &mut Vec<u8>, length: usize) -> Result<()> {
    output.extend(u32::try_from(length)?.to_le_bytes());
    Ok(())
}

fn write_field(output: &mut Vec<u8>, bytes: &[u8]) -> Result<()> {
    write_length(output, bytes.len())?;
    output.extend(bytes);
    Ok(())
}

fn read_length(input: &mut &[u8]) -> Result<usize> {
    let (length, rest) = input
        .split_first_chunk()
        .context("truncated web resources")?;
    *input = rest;
    Ok(usize::try_from(u32::from_le_bytes(*length))?)
}

fn read_field<'a>(input: &mut &'a [u8]) -> Result<&'a [u8]> {
    let length = read_length(input)?;
    read_bytes(input, length)
}

fn read_bytes<'a>(input: &mut &'a [u8], length: usize) -> Result<&'a [u8]> {
    let (field, rest) = input
        .split_at_checked(length)
        .context("truncated web resource field")?;
    *input = rest;
    Ok(field)
}

fn read_text<'a>(input: &mut &'a [u8]) -> Result<&'a str> {
    Ok(str::from_utf8(read_field(input)?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixes_entries_with_and_without_timestamps_in_the_same_payload() {
        let files = [
            ("/legacy.txt", b"old", None),
            ("/updated.txt", b"new", Some(1_704_067_200)),
            ("/wrapped.txt", b"war", None),
        ];
        let mut resources = Resources::default();
        for (path, bytes, modified) in files {
            resources.files.insert(
                path.into(),
                File {
                    content_type: "text/plain".into(),
                    bytes: bytes.to_vec(),
                    static_file: true,
                    modified,
                },
            );
        }
        let (table, bytes) = resources.encode(0).unwrap();
        let mut data = wasm_encoder::DataSection::new();
        data.passive(bytes);
        let mut module = wasm_encoder::Module::new();
        module.section(&data);
        let resources = Resources::decode(&table, &module.finish()).unwrap();
        for (path, bytes, modified) in files {
            let file = resources.static_file(path).unwrap();
            assert_eq!(&file.bytes, bytes);
            assert_eq!(file.modified, modified);
        }
    }
}
