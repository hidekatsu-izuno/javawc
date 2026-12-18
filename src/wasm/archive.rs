//! Deployment metadata and web resources from Servlet libraries.

use std::collections::HashSet;
use std::io::{Read, Seek};

use super::{CompileError, Result, archive_runtime::web::WEB_RESOURCES};
use crate::java::{binary_archive::ArchiveMember, jar_signing::Plan};

#[derive(Default)]
pub(super) struct Archive {
    pub resources: Vec<Resource>,
    pub directories: Vec<String>,
}

#[derive(Clone)]
pub(super) struct Resource {
    pub path: String,
    pub bytes: Vec<u8>,
    pub modified: Option<i64>,
}

impl Resource {
    pub(super) fn new(path: String, bytes: Vec<u8>) -> Self {
        Self {
            path,
            bytes,
            modified: None,
        }
    }
}

pub(super) fn web_entries<R: Read + Seek>(input: R, release: u16) -> Result<Archive> {
    let mut archive = zip::ZipArchive::new(input)
        .map_err(|error| CompileError::Input(format!("invalid web library JAR: {error}")))?;
    let signatures = Plan::load(&mut archive, release).map_err(|error| {
        CompileError::Input(format!(
            "JAR signature metadata verification failed: {error:?}"
        ))
    })?;
    let mut contents = Archive::default();
    let mut names = HashSet::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| {
            CompileError::Input(format!("invalid web library JAR entry {index}: {error}"))
        })?;
        let path = entry
            .name()
            .map_err(|error| {
                CompileError::Input(format!(
                    "invalid web library JAR entry name {index}: {error}"
                ))
            })?
            .into_owned();
        if entry.is_dir() {
            contents
                .directories
                .push(path.trim_end_matches('/').to_owned());
        }
        // Classes packaged as web assets also participate in ServletContext
        // lookups. Verify their original bytes before building virtual files.
        if !entry.is_file()
            || path.ends_with(".java")
            || (path.ends_with(".class") && !path.starts_with(WEB_RESOURCES))
        {
            continue;
        }
        if !names.insert(path.clone()) {
            return Err(CompileError::Input(format!("duplicate JAR entry {path}")));
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(|error| {
            CompileError::Input(format!("unable to read resource {path}: {error}"))
        })?;
        signatures.verify(&path, &bytes).map_err(|error| {
            CompileError::Input(format!(
                "JAR signature verification failed for {path}: {error:?}"
            ))
        })?;
        contents.resources.push(Resource {
            path,
            bytes,
            modified: entry.modified_seconds(),
        });
    }
    contents
        .resources
        .sort_unstable_by(|left, right| left.path.cmp(&right.path));
    Ok(contents)
}
