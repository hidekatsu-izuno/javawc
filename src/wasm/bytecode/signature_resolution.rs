//! Erased types resolved by reflective member lookup and Java launchers.
use super::{
    Signature,
    classes::{Classes, package},
    exceptions::{Builtin, DefinitionDepth, LinkageFailure},
    platform,
};
use crate::java::classfile::Method;
use anyhow::Result;
use std::io::{Read, Seek};

pub(super) fn missing_type<R: Read + Seek>(classes: &mut Classes<R>, name: &str) -> Option<String> {
    missing_type_detail(classes, name).map(|(name, _)| name)
}

fn missing_type_detail<R: Read + Seek>(
    classes: &mut Classes<R>,
    name: &str,
) -> Option<(String, DefinitionDepth)> {
    let component = if name.starts_with('[') {
        name.trim_start_matches('[')
            .strip_prefix('L')?
            .strip_suffix(';')?
    } else {
        name
    };
    // A platform declaration need not have an executable implementation to
    // occur in an unrelated method's signature. Avoid initializing any class.
    if classes.loaded(component).is_some()
        || platform::module_of(classes.target_release().max(11), package(component)).is_some()
    {
        return None;
    }
    let error = classes.load(component).err()?;
    let failure = error.downcast_ref::<LinkageFailure>()?;
    if failure.class != Builtin::NoClassDefFoundError {
        return None;
    }
    let missing = failure.message.as_deref()?;
    Some((
        if missing == component { name } else { missing }.to_owned(),
        failure.definitions,
    ))
}

pub(super) fn missing_signature<R: Read + Seek>(
    classes: &mut Classes<R>,
    method: &Method,
) -> Result<Option<(String, Option<u16>, DefinitionDepth)>> {
    let mut missing = None;
    Signature::parse(&method.descriptor, |name| {
        if missing.is_none() {
            missing = missing_type_detail(classes, name);
        }
        Ok(0)
    })?;
    Ok(missing
        .map(|(name, depth)| (name, None, depth))
        .or_else(|| {
            method
                .exceptions
                .iter()
                .zip(&method.exception_indices)
                .find_map(|(name, &index)| {
                    missing_type_detail(classes, name)
                        .map(|(missing, depth)| (missing, Some(index), depth))
                })
        }))
}

/// Class.getMethod searches the superclass first. Java 8 returns its result
/// immediately, while later releases also merge the subclass's interfaces.
pub(super) struct MethodSearch {
    pending: Vec<(u32, usize)>,
    visited: std::collections::HashSet<u32>,
    floor: usize,
}

impl MethodSearch {
    pub fn new(initial: u32) -> Self {
        Self {
            pending: vec![(initial, 0)],
            visited: Default::default(),
            floor: 0,
        }
    }

    pub fn next(&mut self) -> Option<(u32, usize)> {
        while self.pending.len() > self.floor {
            let entry = self.pending.pop()?;
            if self.visited.insert(entry.0) {
                return Some(entry);
            }
        }
        None
    }

    pub fn advance<R: Read + Seek>(
        &mut self,
        classes: &Classes<R>,
        current: u32,
        interface_base: usize,
        matched: bool,
    ) {
        let interface = classes.is_interface(current);
        if matched {
            if classes.target_release() == 8 {
                // Finish sibling interfaces of this class only.
                self.floor = if interface {
                    interface_base
                } else {
                    self.pending.len()
                };
            }
            return;
        }
        let base = if interface {
            interface_base
        } else {
            self.pending.len()
        };
        self.pending.extend(
            classes
                .interfaces(current)
                .iter()
                .rev()
                .map(|&ty| (ty, base)),
        );
        self.push_parent(classes, current);
    }

    pub fn push_parent<R: Read + Seek>(&mut self, classes: &Classes<R>, current: u32) {
        if !classes.is_interface(current)
            && let Some(parent) = classes.parent(current)
        {
            self.pending.push((parent, 0));
        }
    }
}

pub(super) fn missing_binary_name(name: &str) -> String {
    name.trim_start_matches('[')
        .strip_prefix('L')
        .and_then(|s| s.strip_suffix(';'))
        .unwrap_or(name)
        .replace('/', ".")
}
