//! A ZIP is an API view. Its class entries are generated from records, just
//! like the same files opened through ClassLoader and ServletContext.
use anyhow::{Context, Result, ensure};
use std::io::{Cursor, Read, Seek, Write};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{Builder, Payload};
use crate::java::bound_declaration_stub;

const MAX_DEPTH: usize = 16;
const MAX_EXPANDED: u64 = i32::MAX as u64;

pub(crate) fn is_archive(name: &str, bytes: &[u8]) -> bool {
    // Some executable JARs have a launcher prefix. Conversely a resource
    // with a .jar suffix or a PK prefix can be ordinary application data.
    (bytes.starts_with(b"PK\x03\x04") || nested(name))
        && ZipArchive::new(Cursor::new(bytes)).is_ok()
}

pub(crate) fn nested(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| {
        ["jar", "war", "zip"]
            .iter()
            .any(|s| ext.eq_ignore_ascii_case(s))
    }) || name.starts_with("BOOT-INF/lib/")
        || name.starts_with("WEB-INF/lib/")
        || name.starts_with("WEB-INF/lib-provided/")
}

fn signed<R: Read + std::io::Seek>(zip: &ZipArchive<R>) -> bool {
    zip.file_names().flatten().any(|path| {
        let path = path.to_ascii_uppercase();
        path.strip_prefix("META-INF/")
            .is_some_and(|n| n.ends_with(".SF") || n.starts_with("SIG-"))
    })
}

// Class members must be STORED in the temporary layout so their spans can be
// replaced by declaration records. Nothing is written to disk. For the private
// JarFile view of signed entries only, regenerate the signed input to let the
// existing verifier authenticate it before exposing the virtual declaration.
pub(crate) fn virtualize(bytes: &[u8], internal: bool) -> Result<Vec<u8>> {
    let mut budget = MAX_EXPANDED;
    rewrite(bytes, internal, 0, &mut budget)
}

fn rewrite(bytes: &[u8], internal: bool, depth: usize, budget: &mut u64) -> Result<Vec<u8>> {
    ensure!(depth <= MAX_DEPTH, "nested resource archive too deep");
    let mut zip = ZipArchive::new(Cursor::new(bytes))?;
    if !zip
        .file_names()
        .flatten()
        .any(|p| p.ends_with(".class") || nested(&p))
    {
        return Ok(bytes.to_vec());
    }
    rewrite_zip(&mut zip, internal, depth, budget)
}

// The deployment ZIP is already indexed and seekable. Copy unchanged members
// directly from that reader instead of buffering a second copy of the input.
pub(crate) fn virtualize_root<R: Read + Seek>(zip: &mut ZipArchive<R>) -> Result<Vec<u8>> {
    let mut budget = MAX_EXPANDED;
    rewrite_zip(zip, true, 0, &mut budget)
}

fn rewrite_zip<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    internal: bool,
    depth: usize,
    budget: &mut u64,
) -> Result<Vec<u8>> {
    let signed_internal = internal && signed(zip);
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    output.set_raw_comment(zip.comment().into())?;
    for index in 0..zip.len() {
        let mut item = zip.by_index(index)?;
        let name = item.name()?.into_owned();
        if item.is_dir() || !name.ends_with(".class") && !nested(&name) {
            output.raw_copy_file(item)?;
            continue;
        }
        let mut options =
            SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        if let Some(time) = item.last_modified() {
            options = options.last_modified_time(time);
        }
        if let Some(mode) = item.unix_mode() {
            options = options.unix_permissions(mode);
        }
        ensure!(item.size() <= *budget, "oversized nested entry {name}");
        let mut body = Vec::new();
        (&mut item).take(*budget + 1).read_to_end(&mut body)?;
        *budget = budget
            .checked_sub(body.len() as u64)
            .context("nested resource size limit")?;
        if name.ends_with(".class") {
            if !signed_internal {
                body = bound_declaration_stub(&body)
                    .with_context(|| format!("virtualizing {name}"))?;
            }
        } else if is_archive(&name, &body) {
            body = rewrite(&body, false, depth + 1, budget)?;
        }
        output.start_file(name, options)?;
        output.write_all(&body)?;
    }
    Ok(output.finish()?.into_inner())
}

impl Builder {
    // Only immutable dependency inputs share this cache. The root archive
    // and directory views have already been virtualized by their readers.
    pub(crate) fn dependency_jar(&mut self, bytes: &[u8]) -> Result<i64> {
        let digest = openssl::sha::sha256(bytes);
        if let Some(&key) = self.jar_keys.get(&digest) {
            return Ok(key);
        }
        let start = self.hashes.len();
        let key = self.virtual_jar(&virtualize(bytes, true)?)?;
        crate::wasm::split::mark(
            crate::wasm::split::resource_owner("", bytes),
            &self.hashes[start..],
        );
        self.jar_keys.insert(digest, key);
        Ok(key)
    }

    pub(crate) fn virtual_jar(&mut self, bytes: &[u8]) -> Result<i64> {
        let mut payload = Payload::default();
        payload.archive(self, bytes, true, 0)?;
        payload.finish(self)
    }
}

impl Payload {
    pub(crate) fn archive(
        &mut self,
        pack: &mut Builder,
        bytes: &[u8],
        internal: bool,
        depth: usize,
    ) -> Result<()> {
        ensure!(depth <= MAX_DEPTH, "nested resource archive too deep");
        let mut zip = ZipArchive::new(Cursor::new(bytes))?;
        let preserve = internal && signed(&zip);
        let mut spans = Vec::new();
        for i in 0..zip.len() {
            let f = zip.by_index(i)?;
            let name = f.name()?;
            if f.size() == 0 {
                continue;
            }
            if f.compression() != CompressionMethod::Stored {
                ensure!(
                    !name.ends_with(".class"),
                    "unprocessed class in nested archive"
                );
                continue;
            }
            let start = usize::try_from(f.data_start().context("missing ZIP data offset")?)?;
            let end = start
                .checked_add(usize::try_from(f.size())?)
                .context("oversized ZIP member")?;
            let owner = if nested(&name) {
                crate::wasm::split::resource_owner(
                    &name,
                    bytes.get(start..end).context("invalid nested JAR")?,
                )
            } else {
                0
            };
            spans.push((start, end, name.ends_with(".class"), nested(&name), owner));
        }
        spans.sort_unstable();
        let mut pos = 0;
        for (start, end, class, nested, owner) in spans {
            ensure!(
                start >= pos && end <= bytes.len(),
                "invalid ZIP member bounds"
            );
            let value = &bytes[start..end];
            let archive = nested && is_archive("", value);
            // Align large STORED bodies with the classpath chunk grid. Keep small
            // entries coalesced unless an existing block can be reused.
            let share = value.len() >= super::BLOCK
                || (value.len() >= 4096
                    && pack
                        .ids
                        .contains_key(&(super::RAW, openssl::sha::sha256(value))));
            if (class && value.len() > 8) || archive || share {
                self.bytes(pack, &bytes[pos..start])?;
                if class {
                    if preserve {
                        self.push(pack.implementation(value)?, value.len())?;
                    } else {
                        self.resource(pack, "entry.class", value)?;
                    }
                } else if archive {
                    let first = pack.hashes.len();
                    self.archive(pack, value, false, depth + 1)?;
                    crate::wasm::split::mark(owner, &pack.hashes[first..]);
                } else {
                    self.bytes(pack, value)?;
                }
                pos = end;
            }
        }
        self.bytes(pack, &bytes[pos..])
    }
}
