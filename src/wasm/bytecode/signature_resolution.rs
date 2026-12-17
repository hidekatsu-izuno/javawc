//! Erased types resolved by reflective member lookup and Java launchers.
use super::{
    Signature,
    classes::{Classes, package},
    exceptions::{Builtin, DefinitionTrace, LinkageFailure},
    platform,
};
use crate::java::classfile::Method;
use anyhow::Result;
use std::io::{Read, Seek};

/// A descriptor may refer to an absent class or to a class whose definition
/// failed. Only the former has a ClassNotFoundException cause.
pub(super) struct SignatureFailure {
    pub detail: String,
    pub definitions: DefinitionTrace,
    pub exception_index: Option<u16>,
}

pub(super) fn type_failure<R: Read + Seek>(
    classes: &mut Classes<R>,
    name: &str,
) -> Option<SignatureFailure> {
    let component = if name.starts_with('[') {
        name.trim_start_matches('[')
            .strip_prefix('L')?
            .strip_suffix(';')?
    } else {
        name
    };
    // A package can predate a class by many releases. Check known
    // declarations before the package fallback for unimplemented APIs.
    let release = classes.target_release();
    if classes.runtime_class(component).is_some() {
        return None;
    }
    if Builtin::by_name(component).is_some() {
        // An application can supply a backport outside the reserved java.* namespace.
        if component.starts_with("java/") {
            return Some(SignatureFailure {
                detail: name.to_owned(),
                definitions: DefinitionTrace::default(),
                exception_index: None,
            });
        }
    } else if classes.loaded(component).is_some()
        || platform::module_of(release.max(11), package(component)).is_some()
    {
        return None;
    }
    let error = classes.load(component).err()?;
    let failure = error.downcast_ref::<LinkageFailure>()?;
    if failure.class != Builtin::NoClassDefFoundError && failure.definitions.direct.is_none() {
        return None;
    }
    let missing = failure.message.as_deref()?;
    Some(SignatureFailure {
        detail: if failure.definitions.direct.is_none() && missing == component {
            name
        } else {
            missing
        }
        .to_owned(),
        definitions: failure.definitions,
        exception_index: None,
    })
}

pub(super) fn signature_failure<R: Read + Seek>(
    classes: &mut Classes<R>,
    method: &Method,
) -> Result<Option<SignatureFailure>> {
    let mut failure = None;
    Signature::parse(&method.descriptor, |name| {
        if failure.is_none() {
            failure = type_failure(classes, name);
        }
        Ok(0)
    })?;
    Ok(failure.or_else(|| {
        method
            .exceptions
            .iter()
            .zip(&method.exception_indices)
            .find_map(|(name, &index)| {
                let mut failure = type_failure(classes, name)?;
                failure.exception_index = Some(index);
                Some(failure)
            })
    }))
}

// A method search follows superclasses, then superinterfaces. Java 8
// reports each edge as a recursive call when signature resolution fails.
#[derive(Clone, Copy, Default)]
pub(super) struct LookupDepth {
    pub parents: usize,
    pub interfaces: usize,
}

/// Class.getMethod searches the superclass first. Java 8 returns its result
/// immediately, while later releases also merge the subclass's interfaces.
pub(super) struct MethodSearch {
    pending: Vec<(u32, usize, LookupDepth)>,
    pub depth: LookupDepth,
    visited: std::collections::HashSet<u32>,
    floor: usize,
}

impl MethodSearch {
    pub fn new(initial: u32) -> Self {
        Self {
            pending: vec![(initial, 0, LookupDepth::default())],
            depth: LookupDepth::default(),
            visited: Default::default(),
            floor: 0,
        }
    }

    pub fn next(&mut self) -> Option<(u32, usize)> {
        while self.pending.len() > self.floor {
            let entry = self.pending.pop()?;
            if self.visited.insert(entry.0) {
                self.depth = entry.2;
                return Some((entry.0, entry.1));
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
        let depth = LookupDepth {
            interfaces: self.depth.interfaces + 1,
            ..self.depth
        };
        self.pending.extend(
            classes
                .interfaces(current)
                .iter()
                .rev()
                .map(|&ty| (ty, base, depth)),
        );
        self.push_parent(classes, current);
    }

    pub fn push_parent<R: Read + Seek>(&mut self, classes: &Classes<R>, current: u32) {
        if !classes.is_interface(current)
            && let Some(parent) = classes.parent(current)
        {
            self.pending.push((
                parent,
                0,
                LookupDepth {
                    parents: self.depth.parents + 1,
                    ..self.depth
                },
            ));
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
