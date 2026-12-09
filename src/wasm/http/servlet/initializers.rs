//! Servlet container initializer registrations in WARs.

use std::collections::HashSet;

use crate::wasm::{CompileError, Result, archive::Resource, package_name};

const FILE: &str = "META-INF/services/jakarta.servlet.ServletContainerInitializer";
const LEGACY_FILE: &str = "META-INF/services/javax.servlet.ServletContainerInitializer";

pub(super) struct Provider {
    name: String,
    file: String,
    line: usize,
}

impl Provider {
    fn error(&self, message: &str) -> CompileError {
        CompileError::Input(format!(
            "{}:{}: {}: {message}",
            self.file, self.line, self.name
        ))
    }
}

pub(super) fn providers<'a>(
    resources: impl IntoIterator<Item = (Option<&'a str>, &'a Resource)>,
    remap: bool,
) -> Result<Vec<Provider>> {
    let mut providers = Vec::new();
    let mut seen = HashSet::new();
    for (jar, resource) in resources
        .into_iter()
        .filter(|(_, resource)| resource.path == FILE || remap && resource.path == LEGACY_FILE)
    {
        let path = jar.map_or_else(
            || resource.path.clone(),
            |jar| format!("{jar}!/{}", resource.path),
        );
        let text = std::str::from_utf8(&resource.bytes).map_err(|error| {
            CompileError::Input(format!("{path}: expected a UTF-8 service file: {error}"))
        })?;
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        for (line, entry) in text.lines().enumerate() {
            let entry = entry.split('#').next().unwrap().trim();
            if entry.is_empty() {
                continue;
            }
            let provider = Provider {
                name: package_name(entry, remap).into_owned(),
                file: path.clone(),
                line: line + 1,
            };
            if !provider.name.split('.').all(super::java_identifier) {
                return Err(provider.error("invalid service provider binary name"));
            }
            if seen.insert(provider.name.clone()) {
                providers.push(provider);
            }
        }
    }
    Ok(providers)
}
