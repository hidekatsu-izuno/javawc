//! Resolve additional reflection roots against the same class path as the linker.

use super::exceptions::Builtin;
use crate::java::{JavaVersion, binary_archive::BinaryArchive};
use anyhow::{Context, Result, ensure};
use regex::RegexSet;
use std::io::{Read, Seek};

fn pattern(text: &str) -> Result<String> {
    let mut result = String::from(r"\A");
    let mut parts = text.split('.').peekable();
    while let Some(part) = parts.next() {
        ensure!(
            !part.is_empty()
                && !part.contains(['/', '[', ';', '?'])
                && !part.chars().any(char::is_whitespace),
            "invalid --keep-class pattern {text:?}"
        );
        if part == "**" {
            if parts.peek().is_none() {
                result.push_str(".+");
            } else {
                result.push_str("(?:[^/]+/)*");
            }
        } else {
            ensure!(
                !part.contains("**"),
                "** must occupy a whole segment in --keep-class {text}"
            );
            result.push_str(
                &part
                    .split('*')
                    .map(regex::escape)
                    .collect::<Vec<_>>()
                    .join("[^/]*"),
            );
            if parts.peek().is_some() {
                result.push('/');
            }
        }
    }
    result.push_str(r"\z");
    Ok(result)
}

/// Select the local, single-image ABI and the extra classes accessible by name.
pub fn select_native_classes<R: Read + Seek>(
    archive: &mut BinaryArchive<R>,
    patterns: &[String],
    target: JavaVersion,
    remap: bool,
) -> Result<()> {
    let mut roots = Vec::new();
    if !patterns.is_empty() {
        let set = RegexSet::new(
            patterns
                .iter()
                .map(|s| pattern(s))
                .collect::<Result<Vec<_>>>()?,
        )
        .context("compiling --keep-class patterns")?;
        let mut seen = vec![false; patterns.len()];
        let names = archive.class_index_with_namespace(remap).names();
        let builtins = Builtin::all()
            .filter(|b| b.enabled(archive.opentelemetry) && b.available(target.release()))
            .map(|b| b.name().to_owned());
        for name in names.into_iter().chain(builtins) {
            if name == "module-info" || name.starts_with("javawc/internal/") {
                continue;
            }
            let matches = set.matches(&name);
            if matches.matched_any() {
                for index in matches.iter() {
                    seen[index] = true;
                }
                roots.push(name);
            }
        }
        for (found, spec) in seen.into_iter().zip(patterns) {
            ensure!(found, "--keep-class {spec}: no matching class");
        }
        roots.sort_unstable();
        roots.dedup();
    }
    archive.native_classes = Some(roots);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_patterns_respect_package_boundaries() {
        let matches = |text: &str, name: &str| {
            regex::Regex::new(&pattern(text).unwrap())
                .unwrap()
                .is_match(name)
        };
        assert!(matches("foo.*", "foo/A$B"));
        assert!(!matches("foo.*", "foo/bar/A"));
        assert!(matches("foo.**", "foo/A"));
        assert!(matches("foo.**.A$*", "foo/A$B"));
        assert!(matches("foo.**.A$*", "foo/sub/inner/A$B"));
        assert!(!matches("foo.**.A", "other/foo/A"));
        for text in ["", "a..B", "a/b", "A**", ".B", "A."] {
            assert!(pattern(text).is_err());
        }
    }
}
