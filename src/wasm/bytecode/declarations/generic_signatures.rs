//! JVM Signature attributes shared by reflection, compiler and virtual classes.
//! The profile interval distinguishes changes to the same erased descriptor.

use std::{collections::HashMap, sync::LazyLock};

type Key = (&'static str, &'static str, &'static str);

struct Entry {
    signature: &'static str,
    first: u16,
    last: u16,
}

static SIGNATURES: LazyLock<HashMap<Key, Vec<Entry>>> = LazyLock::new(|| {
    let mut table = HashMap::<Key, Vec<Entry>>::new();
    for row in include_str!("../../../runtime_data/collection-signatures.tsv")
        .lines()
        .chain(include_str!("../../../runtime_data/cdi-signatures.tsv").lines())
        .chain(include_str!("../../../runtime_data/field-signatures.tsv").lines())
        .chain(include_str!("../../../runtime_data/http-signatures.tsv").lines())
        .chain(include_str!("../../../runtime_data/structured-signatures.tsv").lines())
        .chain(include_str!("../../../runtime_data/model-signatures.tsv").lines())
        .chain(include_str!("../../../runtime_data/platform-signatures.tsv").lines())
        .filter(|row| !row.starts_with('#'))
    {
        let [owner, name, descriptor, signature, first, last] =
            row.split('\t').collect::<Vec<_>>()[..]
        else {
            panic!("invalid generic signature row {row}");
        };
        let first = first.parse().expect("first signature profile");
        let last = last.parse().expect("last signature profile");
        let variants = table.entry((owner, name, descriptor)).or_default();
        assert!(first <= last && variants.iter().all(|v| v.last < first || last < v.first));
        variants.push(Entry {
            signature,
            first,
            last,
        });
    }
    table
});

pub(super) fn lookup(
    owner: &str,
    name: &str,
    descriptor: &str,
    release: u16,
) -> Option<&'static str> {
    SIGNATURES
        .get(&(owner, name, descriptor))?
        .iter()
        .find(|v| (v.first..=v.last).contains(&release))
        .map(|v| v.signature)
}

#[test]
fn registered_signatures_parse_for_each_profile() {
    use crate::java::classfile::signatures;

    for (release, expected) in [(8, 991), (11, 1106), (17, 1175), (21, 1272), (25, 1293)] {
        let mut collections = 0;
        for &(owner, name, descriptor) in SIGNATURES.keys() {
            let Some(signature) = lookup(owner, name, descriptor, release) else {
                continue;
            };
            if name == "-" {
                assert_eq!(descriptor, "-");
                assert!(signatures::class(signature).is_some(), "{owner}");
            } else if !descriptor.starts_with('(') {
                assert!(signatures::field(signature).is_some(), "{owner}.{name}");
                assert!(signatures::field(descriptor).is_some(), "{owner}.{name}");
                continue;
            } else {
                let parsed = signatures::method(signature).expect(signature);
                let erased = signatures::method(descriptor).expect(descriptor);
                assert_eq!(parsed.formals.len(), erased.formals.len(), "{owner}.{name}");
            }
            if !owner.starts_with("java/net/http/") && !owner.starts_with("jakarta/") {
                collections += 1;
            }
        }
        assert_eq!(collections, expected, "Java {release}");
    }
}

#[test]
fn generic_hierarchies_match_erased_platform_types() {
    use crate::java::classfile::signatures::{self, Type};

    let mut differences = Vec::new();
    for release in [8, 11, 17, 21, 25] {
        for &(owner, name, descriptor) in SIGNATURES.keys() {
            if name != "-" {
                continue;
            }
            let Some(signature) = lookup(owner, name, descriptor, release) else {
                continue;
            };
            let module = if release == 8 || owner.starts_with("jakarta/") {
                ""
            } else if owner.starts_with("javax/management/") {
                "java.management"
            } else if owner.starts_with("javax/lang/model/") {
                "java.compiler"
            } else if owner.starts_with("java/sql/") {
                "java.sql"
            } else if owner.starts_with("java/net/http/") {
                "java.net.http"
            } else {
                "java.base"
            };
            let class = super::platform_class(release, module, owner).expect(owner);
            let parsed = signatures::class(signature).unwrap();
            let expected: Vec<_> = parsed
                .parents
                .iter()
                .map(|ty| match ty {
                    Type::Class { name, .. } => name.as_str(),
                    _ => panic!("invalid supertype in {signature}"),
                })
                .collect();
            let actual: Vec<_> = std::iter::once(class.parent.unwrap_or("java/lang/Object"))
                .chain(class.interfaces)
                .collect();
            if expected != actual {
                differences.push(format!(
                    "{release} {owner} expected {expected:?}, got {actual:?}"
                ));
            }
        }
    }
    differences.sort();
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
