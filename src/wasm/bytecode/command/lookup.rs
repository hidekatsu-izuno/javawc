//! Resolve the erased types observed by the launcher's reflective main lookup.
use std::io::{Read, Seek};

use anyhow::Result;

use super::super::{
    classes::Classes,
    signature_resolution::{LookupDepth, MethodSearch, SignatureFailure, signature_failure},
};
use crate::java::classfile::{PRIVATE, PUBLIC, STATIC};

pub fn missing_constructor_type<R: Read + Seek>(
    classes: &mut Classes<R>,
    initial: u32,
) -> Result<bool> {
    if let Some(file) = classes.file(initial) {
        for method in &file.methods {
            if method.name == "<init>" && signature_failure(classes, method)?.is_some() {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

pub(in crate::wasm::bytecode) enum MainLookup {
    Unresolved(SignatureFailure, LookupDepth),
    Absent,
    Found {
        owner: u32,
        descriptor: String,
        access: u16,
    },
}

pub(in crate::wasm::bytecode) fn lookup_main<R: Read + Seek>(
    classes: &mut Classes<R>,
    initial: u32,
    preview21: bool,
) -> Result<MainLookup> {
    // Class.getMethod resolves all public method types in each visited class,
    // even when the selected main does not call those methods. Java 25 retries
    // without the public filter and finally searches for main().
    let mut found_public = false;
    for (public, params) in [
        (true, "([Ljava/lang/String;)"),
        (false, "([Ljava/lang/String;)"),
        (false, "()"),
    ] {
        if !public && classes.target_release() < 25 {
            break;
        }
        if found_public && params != "()" {
            continue;
        }
        let mut candidates = Vec::new();
        let mut search = MethodSearch::new(initial);
        while let Some((owner, interface_base)) = search.next() {
            let Some(file) = classes.file(owner) else {
                continue;
            };
            let mut declared = false;
            for method in &file.methods {
                if method.name.starts_with('<')
                    || (public && !preview21 && method.access & PUBLIC == 0)
                {
                    continue;
                }
                if let Some(failure) = signature_failure(classes, method)? {
                    return Ok(MainLookup::Unresolved(failure, search.depth));
                }
                if method.name == "main"
                    && method.descriptor.starts_with(params)
                    && (owner == initial
                        || !classes.is_interface(owner)
                        || method.access & STATIC == 0)
                {
                    declared = true;
                    found_public |= public;
                    candidates.push((owner, method.descriptor.clone(), method.access));
                }
            }
            if preview21 {
                // Preview launchers collect declared methods from the entire
                // superclass chain, even if the initial class declares main.
                search.push_parent(classes, owner);
            } else {
                search.advance(classes, owner, interface_base, declared);
            }
        }
        // Java 21 preview ranks declarations separately after resolving
        // every method signature in the superclass chain.
        if preview21 {
            break;
        }
        // Reflection searches by parameter types. Prefer a declaration on
        // the class chain, then the most specific declaring interface.
        let selected = candidates.iter().find(|(owner, _, _)| {
            !classes.is_interface(*owner)
                || !candidates
                    .iter()
                    .any(|(other, _, _)| other != owner && classes.is_assignable(*other, *owner))
        });
        if let Some((owner, descriptor, access)) = selected
            && (classes.target_release() < 25
                || descriptor.ends_with(")V") && access & PRIVATE == 0)
        {
            return Ok(MainLookup::Found {
                owner: *owner,
                descriptor: descriptor.clone(),
                access: *access,
            });
        }
    }
    Ok(MainLookup::Absent)
}
