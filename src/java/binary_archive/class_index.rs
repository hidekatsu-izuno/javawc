//! Class path candidates in defining-loader order, without decoding class bodies.

use std::{
    collections::HashMap,
    io::{Read, Seek},
};

use super::{BinaryArchive, Scope};

type Location = (usize, usize);

// Most class names occur only once. Keep their coordinates inline, retaining
// all alternatives for shadowing and declaration-only runtime bindings.
enum Locations {
    One(Location),
    Many(Vec<Location>),
}

impl Locations {
    fn push(&mut self, location: Location) {
        match self {
            Self::One(first) => *self = Self::Many(vec![*first, location]),
            Self::Many(all) => all.push(location),
        }
    }
}

pub struct ClassIndex {
    classes: HashMap<Box<str>, Locations>,
}

impl<R: Read + Seek> BinaryArchive<R> {
    /// Snapshot the selected release after resolving class path dependencies.
    pub fn class_index(&self) -> ClassIndex {
        self.class_index_with_namespace(false)
    }

    pub(crate) fn class_index_with_namespace(&self, remap: bool) -> ClassIndex {
        let mut classes = HashMap::new();
        for id in self.class_unit_order() {
            let unit = &self.units()[id];
            if unit.scope == Scope::WebRoot {
                continue;
            }
            for (offset, entry) in unit.entries.iter().enumerate() {
                let Some(name) = entry.name.strip_suffix(".class") else {
                    continue;
                };
                let location = (id, offset);
                let key = if remap
                    && let Some(suffix) = crate::java::classfile::jakarta_suffix(name, '/')
                {
                    format!("jakarta/{suffix}").into_boxed_str()
                } else {
                    Box::<str>::from(name)
                };
                classes
                    .entry(key)
                    .and_modify(|locations: &mut Locations| locations.push(location))
                    .or_insert(Locations::One(location));
            }
        }
        ClassIndex { classes }
    }
}

impl ClassIndex {
    /// Unit and entry offsets for an internal JVM name such as com/example/App.
    pub fn candidates(&self, name: &str) -> &[(usize, usize)] {
        match self.classes.get(name) {
            None => &[],
            Some(Locations::One(location)) => std::slice::from_ref(location),
            Some(Locations::Many(all)) => all,
        }
    }

    fn definitions(&self) -> impl Iterator<Item = (&str, &Locations)> {
        self.classes
            .iter()
            .map(|(name, locations)| (name.as_ref(), locations))
            .filter(|(name, _)| !name.is_empty() && *name != "module-info")
    }

    /// Owned so a whole-deployment scan can load classes while traversing names.
    pub(crate) fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = self
            .definitions()
            .map(|(name, _)| name.to_owned())
            .collect();
        names.sort_unstable();
        names
    }

    /// Sort only the conflicting names, retaining loader order within each group.
    pub fn duplicates(&self) -> Vec<(&str, &[Location])> {
        let mut groups: Vec<_> = self
            .definitions()
            .filter_map(|(name, locations)| match locations {
                Locations::One(_) => None,
                Locations::Many(entries) => Some((name, entries.as_slice())),
            })
            .collect();
        groups.sort_unstable_by_key(|&(name, _)| name);
        groups
    }
}
