//! Proxy interface lists registered in archive reachability metadata.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use serde_json::Value;

use crate::java::classfile::jakarta_suffix;

use super::Linker;

pub(super) fn interfaces<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Vec<Vec<u32>>> {
    let mut lists = Vec::new();
    for (name, resources) in linker.classes.resource_names() {
        let Ok(name) = String::from_utf16(&name) else {
            continue;
        };
        if !name.starts_with("META-INF/native-image/") {
            continue;
        }
        let legacy = match name.rsplit('/').next() {
            Some("proxy-config.json") => true,
            Some("reachability-metadata.json") => false,
            _ => continue,
        };
        for resource in resources.entries {
            let (bytes, ..) = linker.classes.read_resource(resource)?;
            let metadata: Value =
                sonic_rs::from_slice(&bytes).with_context(|| format!("invalid {name}"))?;
            let entries = if legacy {
                metadata.as_array()
            } else {
                metadata["reflection"].as_array()
            };
            for entry in entries.into_iter().flatten() {
                let interfaces = if legacy {
                    entry.as_array().or_else(|| entry["interfaces"].as_array())
                } else {
                    entry["type"]["proxy"].as_array()
                };
                let Some(interfaces) = interfaces else {
                    continue;
                };
                // Conditions are an upper bound on reachability. Retaining an
                // optional proxy never changes which ordered list Java supplies.
                let classes: Option<Vec<_>> = interfaces
                    .iter()
                    .map(|interface| {
                        let mut name = interface.as_str()?.replace('.', "/");
                        if linker.classes.servlet_namespace_remapped()
                            && let Some(suffix) = jakarta_suffix(&name, '/')
                        {
                            name = format!("jakarta/{suffix}");
                        }
                        linker.classes.load(&name).ok()
                    })
                    .collect();
                if let Some(classes) = classes {
                    lists.push(classes);
                }
            }
        }
    }
    Ok(lists)
}
