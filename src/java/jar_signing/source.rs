//! Find the signature files and blocks stored beside a JAR manifest.

use std::io::{Read, Seek};

use zip::ZipArchive;

use super::*;

pub(super) fn load<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    release: u16,
) -> Result<Plan, Error> {
    let has_signature_block = archive.file_names().any(|name| {
        name.ok().is_some_and(|name| {
            let upper = name.to_ascii_uppercase();
            upper.strip_prefix("META-INF/").is_some_and(|file| {
                !file.contains('/')
                    && file
                        .rsplit_once('.')
                        .is_some_and(|(_, suffix)| matches!(suffix, "RSA" | "DSA" | "EC"))
            })
        })
    });
    if !has_signature_block {
        return Ok(Plan {
            entries: BTreeMap::new(),
        });
    }
    let mut manifest = None;
    let mut signatures = Vec::new();
    for index in 0..archive.len() {
        let name = archive
            .by_index_data(index)
            .map_err(|_| Error::Metadata)?
            .name()
            .map_err(|_| Error::Metadata)?
            .to_ascii_uppercase();
        let Some(file) = name.strip_prefix("META-INF/") else {
            continue;
        };
        if file.contains('/') {
            continue;
        }
        if file == "MANIFEST.MF" {
            if manifest.is_some() {
                return Err(Error::Manifest);
            }
            let mut bytes = Vec::new();
            archive
                .by_index(index)
                .map_err(|_| Error::Metadata)?
                .read_to_end(&mut bytes)
                .map_err(|_| Error::Metadata)?;
            manifest = Some(bytes);
            continue;
        }
        let Some((_, suffix)) = file.rsplit_once('.') else {
            continue;
        };
        if !matches!(suffix, "SF" | "RSA" | "DSA" | "EC") {
            continue;
        }
        let mut bytes = Vec::new();
        archive
            .by_index(index)
            .map_err(|_| Error::Metadata)?
            .read_to_end(&mut bytes)
            .map_err(|_| Error::Metadata)?;
        signatures.push((file.to_owned(), bytes));
    }
    Plan::from_metadata_files(manifest.as_deref(), &signatures, release)
}
