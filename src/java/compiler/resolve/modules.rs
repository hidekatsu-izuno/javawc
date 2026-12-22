use std::collections::{HashMap, HashSet};

use crate::java::{classfile::ModuleDescriptor, platform::SystemModules};

use super::{
    ClassPath, Declarations, Source, qualified_name,
    syntax::{Directive, UnitDeclaration},
};

pub(super) struct Modules {
    descriptors: HashMap<String, ModuleDescriptor>,
    roots: Option<Vec<String>>,
    platform: Option<&'static SystemModules>,
    reads: HashMap<String, Vec<String>>,
}

impl Modules {
    pub fn new(
        sources: &[Source<'_>],
        declarations: &Declarations<'_>,
        classpath: &ClassPath,
    ) -> Self {
        let mut descriptors = classpath.modules.clone();
        if let Some(system) = classpath.platform {
            descriptors.extend(
                system
                    .descriptors
                    .iter()
                    .map(|(&name, descriptor)| (name.to_owned(), descriptor.clone())),
            );
        }
        for (index, source) in sources.iter().enumerate() {
            if let UnitDeclaration::Modular(tree) = &source.tree.declaration {
                let name = qualified_name(&tree.name);
                if declarations.module_info(&name) != Some(index) {
                    continue;
                }
                let mut descriptor = ModuleDescriptor {
                    name: name.clone(),
                    ..ModuleDescriptor::default()
                };
                for directive in &tree.directives {
                    match &directive.directive {
                        Directive::Requires {
                            module, transitive, ..
                        } => descriptor
                            .requires
                            .push((qualified_name(module), *transitive)),
                        Directive::Exports { package, targets } => descriptor.exports.push((
                            qualified_name(package),
                            targets
                                .iter()
                                .map(|target| qualified_name(target))
                                .collect(),
                        )),
                        _ => {}
                    }
                }
                descriptors.insert(name, descriptor);
            }
        }
        let mut graph = Self {
            descriptors,
            roots: classpath.module_roots.clone(),
            platform: classpath.platform,
            reads: HashMap::new(),
        };
        for name in graph.descriptors.keys().map(String::as_str).chain([""]) {
            graph.reads.insert(name.into(), graph.readable(name));
        }
        for source in declarations.sources() {
            let name = source.module.as_deref().unwrap_or_default();
            if !graph.reads.contains_key(name) {
                graph.reads.insert(name.into(), graph.readable(name));
            }
        }
        graph
    }

    pub fn contains(&self, module: &str) -> bool {
        self.descriptors.contains_key(module)
    }

    // Cycle checks follow every requires edge, including non-transitive ones.
    pub fn depends_on(&self, root: &str, required: &str) -> bool {
        let mut pending = vec![root];
        let mut seen = HashSet::new();
        while let Some(module) = pending.pop() {
            if module == required {
                return true;
            }
            if let Some(descriptor) = self.descriptors.get(module).filter(|_| seen.insert(module)) {
                pending.extend(descriptor.requires.iter().map(|(name, _)| name.as_str()));
            }
        }
        false
    }

    pub fn readable_from(&self, module: &str) -> &[String] {
        self.reads.get(module).map_or(&[], Vec::as_slice)
    }

    fn is_automatic(&self, name: &str) -> bool {
        self.descriptors
            .get(name)
            .is_some_and(|descriptor| descriptor.automatic)
    }

    fn automatic_modules(&self) -> impl Iterator<Item = &str> {
        self.descriptors
            .values()
            .filter(|descriptor| descriptor.automatic)
            .map(|descriptor| descriptor.name.as_str())
    }

    fn readable(&self, from: &str) -> Vec<String> {
        let mut readable = vec![from.to_owned()];
        if (from.is_empty() && self.roots.is_none()) || self.is_automatic(from) {
            let mut named: Vec<_> = self
                .descriptors
                .keys()
                .filter(|name| {
                    !from.is_empty()
                        || self.platform.is_none_or(|system| {
                            !system.descriptors.contains_key(name.as_str())
                                || system.default_modules.contains(name.as_str())
                        })
                })
                .cloned()
                .collect();
            named.sort();
            named.retain(|name| name != from);
            readable.extend(named);
            if !from.is_empty() {
                readable.push(String::new());
            }
            return readable;
        }
        if from.is_empty() {
            let mut seen = HashSet::new();
            let mut pending: Vec<_> = self.roots.iter().flatten().map(String::as_str).collect();
            if let Some(system) = self.platform {
                let mut platform: Vec<_> = system.default_modules.iter().copied().collect();
                platform.sort_unstable();
                pending.extend(platform);
            }
            pending.reverse();
            while let Some(module) = pending.pop() {
                let Some(descriptor) = self.descriptors.get(module).filter(|_| seen.insert(module))
                else {
                    continue;
                };
                readable.push(module.to_owned());
                pending.extend(
                    descriptor
                        .requires
                        .iter()
                        .rev()
                        .map(|(name, _)| name.as_str()),
                );
                if descriptor.automatic {
                    let mut automatic: Vec<_> = self
                        .automatic_modules()
                        .filter(|name| !seen.contains(name))
                        .collect();
                    automatic.sort_unstable_by(|first, second| second.cmp(first));
                    pending.extend(automatic);
                }
            }
            return readable;
        }
        let requested = self
            .descriptors
            .get(from)
            .into_iter()
            .flat_map(|descriptor| descriptor.requires.iter().map(|(name, _)| name.as_str()));
        let mut seen = HashSet::from([from]);
        for module in self.transitive(requested.chain(std::iter::once("java.base"))) {
            if seen.insert(module) {
                readable.push(module.into());
            }
        }
        if readable.iter().any(|module| self.is_automatic(module)) {
            let mut automatic: Vec<_> = self
                .automatic_modules()
                .filter(|name| seen.insert(name))
                .map(str::to_owned)
                .collect();
            automatic.sort();
            readable.extend(automatic);
        }
        readable
    }

    pub fn exported_to(&self, from: &str, package: &str, to: &str) -> bool {
        self.exports(from, to).any(|export| export == package)
    }

    pub fn imports(&self, name: &str, from: &str) -> Option<Vec<(String, String)>> {
        if !self.readable_from(from).iter().any(|module| module == name)
            || !self.descriptors.contains_key(name)
        {
            return None;
        }
        let mut packages = Vec::new();
        for module in self.transitive([name]) {
            packages.extend(
                self.exports(module, from)
                    .map(|package| (module.into(), package.into())),
            );
        }
        Some(packages)
    }

    fn exports<'a>(&'a self, name: &str, to: &'a str) -> impl Iterator<Item = &'a str> {
        self.descriptors
            .get(name)
            .into_iter()
            .flat_map(|descriptor| &descriptor.exports)
            .filter(move |(_, targets)| {
                targets.is_empty() || targets.iter().any(|module| module == to)
            })
            .map(|(package, _)| package.as_str())
    }

    fn transitive<'a>(&'a self, roots: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
        let mut modules = Vec::new();
        let mut seen = HashSet::new();
        let mut pending: Vec<_> = roots.into_iter().collect();
        pending.reverse();
        while let Some(name) = pending.pop() {
            if let Some(descriptor) = self.descriptors.get(name).filter(|_| seen.insert(name)) {
                modules.push(name);
                pending.extend(
                    descriptor
                        .requires
                        .iter()
                        .rev()
                        .filter(|(_, transitive)| *transitive)
                        .map(|(name, _)| name.as_str()),
                );
            }
        }
        modules
    }
}
