//! Selects the document root compiled into a binary Servlet deployment.

use std::io::{Read, Seek};

use anyhow::Result;

use crate::{
    java::{binary_archive::BinaryArchive, classfile::declaration_stub},
    wasm::archive_runtime::web::{File, Resources, extension},
};

use super::fragments::{Libraries, WEB_RESOURCES, web_resource_path};

pub(super) fn collect<R: Read + Seek>(
    archive: &mut BinaryArchive<R>,
    libraries: &Libraries,
    mime_types: Vec<(String, String)>,
    mut welcome: Vec<String>,
    is_jsp: impl Fn(&str) -> bool,
) -> Result<Resources> {
    if welcome.is_empty() {
        welcome = ["index.html", "index.htm", "index.jsp"]
            .map(str::to_owned)
            .to_vec();
    } else {
        for name in &mut welcome {
            let mut segments = Vec::new();
            for segment in name.split('/') {
                match segment {
                    "." => {}
                    ".." => {
                        segments.pop();
                    }
                    _ => segments.push(segment),
                }
            }
            *name = segments.join("/");
        }
    }
    let mut web = Resources {
        welcome,
        mime_types,
        ..Resources::default()
    };
    web.directories.insert("/".to_owned());
    let mut files = Vec::new();
    for path in archive.root_names() {
        let path = path?;
        if let Some(dir) = path.strip_suffix('/') {
            if web_resource_path(dir) {
                add_directory(&mut web, format!("/{dir}"));
            }
        } else if web_resource_path(&path) {
            files.push(format!("/{path}"));
        }
    }
    files.sort_unstable();
    for path in files {
        if available(&web, &path) {
            let (bytes, modified) = archive.with_member(0, &path[1..], |entry| {
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes)?;
                Ok((bytes, entry.modified_seconds()))
            })?;
            let bytes = if path.ends_with(".class") {
                declaration_stub(&bytes)?
            } else {
                bytes
            };
            let static_file = statically_served(&path) && !is_jsp(&path);
            add_file(&mut web, path, bytes, static_file, modified);
        }
    }
    for library in libraries.classpath() {
        for path in &library.archive.directories {
            if let Some(path) = path
                .strip_prefix(WEB_RESOURCES)
                .filter(|path| web_resource_path(path))
            {
                add_directory(&mut web, format!("/{path}"));
            }
        }
        for resource in &library.archive.resources {
            if let Some(path) = resource
                .path
                .strip_prefix(WEB_RESOURCES)
                .filter(|path| eligible(path))
            {
                let path = format!("/{path}");
                if available(&web, &path) {
                    let static_file = statically_served(&path) && !is_jsp(&path);
                    add_file(
                        &mut web,
                        path,
                        resource.bytes.clone(),
                        static_file,
                        resource.modified,
                    );
                }
            }
        }
    }
    Ok(web)
}

fn eligible(path: &str) -> bool {
    web_resource_path(path) && !extension(path).eq_ignore_ascii_case("class")
}

fn statically_served(path: &str) -> bool {
    let suffix = extension(path).to_ascii_lowercase();
    !matches!(
        suffix.as_str(),
        "class" | "java" | "jsp" | "jspx" | "jspf" | "tag" | "tagx"
    ) && !path.starts_with("/WEB-INF/lib/")
        && !path.starts_with("/WEB-INF/lib-provided/")
}

fn ancestors(path: &str) -> impl Iterator<Item = &str> {
    path.rmatch_indices('/')
        .filter(|(index, _)| *index != 0)
        .map(|(index, _)| &path[..index])
}

fn available(web: &Resources, path: &str) -> bool {
    !web.directories.contains(path)
        && !web.files.contains_key(path)
        && !ancestors(path).any(|parent| web.files.contains_key(parent))
}

fn add_directory(web: &mut Resources, path: String) {
    if !web.files.contains_key(&path)
        && !ancestors(&path).any(|parent| web.files.contains_key(parent))
    {
        web.directories.extend(ancestors(&path).map(str::to_owned));
        web.directories.insert(path);
    }
}

fn add_file(
    web: &mut Resources,
    path: String,
    bytes: Vec<u8>,
    static_file: bool,
    modified: Option<i64>,
) {
    let content_type = web.mime_type(&path).to_owned();
    web.directories.extend(ancestors(&path).map(str::to_owned));
    web.files.insert(
        path,
        File {
            content_type,
            bytes,
            static_file,
            modified,
        },
    );
}
