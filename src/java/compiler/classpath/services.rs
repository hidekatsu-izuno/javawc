//! Service binding for external compiler module paths.
use super::*;
use std::collections::BTreeMap;

/// Preserve descriptor exports separately from reflective access grants.
/// The target of a qualified export may not be present until a later binding.
pub type ParentModules = BTreeMap<String, ParentModule>;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct ParentModule {
    exports: Vec<(String, Vec<String>)>,
    transitive: Vec<(String, bool)>,
}

impl From<&ModuleDescriptor> for ParentModule {
    fn from(module: &ModuleDescriptor) -> Self {
        Self {
            exports: module.exports.clone(),
            transitive: module
                .requires
                .iter()
                .filter(|(_, transitive)| *transitive)
                .map(|(dep, _)| (dep.clone(), module.static_requires.contains(dep)))
                .collect(),
        }
    }
}

#[derive(Debug)]
pub enum BindingFailure {
    Resolution(String),
    Layer(String),
}

impl std::fmt::Display for BindingFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Resolution(message) | Self::Layer(message) => f.write_str(message),
        }
    }
}
impl std::error::Error for BindingFailure {}

pub struct ServiceModule(ModuleDescriptor);

#[derive(Default)]
pub struct Bindings {
    pub paths: Vec<String>,
    pub providers: Vec<String>,
    /// Only explicitly named modules may use a static provider method.
    pub explicit: Vec<String>,
}

impl ServiceModule {
    pub fn exploded(bytes: &[u8], version: JavaVersion) -> Result<Self> {
        ClassPath::read_module(bytes, version, false).map(Self)
    }

    pub fn add_package(&mut self, package: String) {
        self.0.packages.insert(package);
    }

    pub fn archive<R: Read + Seek>(
        mut jar: BinaryArchive<R>,
        name: String,
        version: JavaVersion,
    ) -> Result<Self> {
        if jar.units()[0]
            .entries
            .iter()
            .any(|e| e.name == "module-info.class")
        {
            return jar.read_module(None, version, false, false).map(Self);
        }
        jar.read_automatic_module(name, version, false).map(Self)
    }

    /// Bind against the parent configuration, including application modules.
    /// Older images without a module graph use the platform defaults.
    pub fn bind(
        modules: &[(Self, String)],
        service: &str,
        version: JavaVersion,
    ) -> Result<Bindings> {
        Self::bind_with_parent(
            modules,
            service,
            version,
            std::iter::empty(),
            std::iter::empty(),
        )
    }

    pub fn bind_with_parent<'a>(
        modules: &[(Self, String)],
        service: &str,
        version: JavaVersion,
        parent_names: impl Iterator<Item = &'a str>,
        parent_uses: impl Iterator<Item = &'a str>,
    ) -> Result<Bindings> {
        Self::bind_with_graph(
            modules,
            service,
            version,
            parent_names,
            parent_uses,
            &ParentModules::new(),
        )
    }

    pub fn bind_with_graph<'a>(
        modules: &[(Self, String)],
        service: &str,
        version: JavaVersion,
        parent_names: impl Iterator<Item = &'a str>,
        parent_uses: impl Iterator<Item = &'a str>,
        application: &ParentModules,
    ) -> Result<Bindings> {
        let system = system_modules(version.release()).context("no platform modules")?;
        let mut parent: HashSet<_> = parent_names.collect();
        let declared: Vec<_> = parent_uses.map(|s| s.replace('.', "/")).collect();
        let mut uses: HashSet<_> = declared.iter().map(String::as_str).collect();
        if parent.is_empty() {
            parent.extend(system.default_modules.iter().copied());
            for name in &parent {
                if let Some(module) = system.descriptors.get(*name) {
                    uses.extend(module.uses.iter().map(String::as_str));
                }
            }
        }
        let mut selected = HashSet::new();
        let mut automatic = false;
        let mut required = HashMap::new();
        loop {
            let before = selected.len();
            for (Self(module), _) in modules {
                let name = module.name.as_str();
                if selected.contains(name) || parent.contains(name) {
                    continue;
                }
                if !required.contains_key(name)
                    && !(automatic && module.automatic)
                    && !module
                        .provides
                        .iter()
                        .any(|(s, _)| uses.contains(s.as_str()))
                {
                    continue;
                }
                selected.insert(name);
                automatic |= module.automatic;
                uses.extend(module.uses.iter().map(String::as_str));
                for (dep, _) in &module.requires {
                    if !module.static_requires.contains(dep) && !parent.contains(dep.as_str()) {
                        required.entry(dep.as_str()).or_insert(name);
                    }
                }
            }
            if selected.len() == before {
                break;
            }
        }
        for (name, owner) in required {
            ensure!(
                selected.contains(name),
                "Module {name} not found, required by {owner}"
            );
        }
        let descriptors = modules
            .iter()
            .filter(|(module, _)| selected.contains(module.0.name.as_str()))
            .map(|(module, _)| (module.0.name.as_str(), &module.0))
            .collect();
        validate_configuration(
            &descriptors,
            &parent,
            application,
            system,
            version.release(),
        )?;
        let service = service.replace('.', "/");
        let mut result = Bindings::default();
        for (Self(module), path) in modules {
            if selected.contains(module.name.as_str()) {
                result.paths.push(path.clone());
                for (name, classes) in &module.provides {
                    if name == &service {
                        for class in classes {
                            let binary = class.replace('/', ".");
                            if !module.automatic {
                                result.explicit.push(binary.clone());
                            }
                            result.providers.push(binary);
                        }
                    }
                }
            }
        }
        Ok(result)
    }
}

// The external configuration is defined with one loader. Check resolution
// before enforcing the loader's stricter package ownership requirement.
fn validate_configuration(
    modules: &BTreeMap<&str, &ModuleDescriptor>,
    parent: &HashSet<&str>,
    application: &ParentModules,
    system: &SystemModules,
    release: u16,
) -> Result<()> {
    use BindingFailure::{Layer, Resolution};
    let mut done = HashSet::new();
    for &root in modules.keys() {
        if done.contains(root) {
            continue;
        }
        // Iterative DFS keeps a long chain of external requires off the native stack.
        let mut active = HashMap::from([(root, 0)]);
        let mut stack = vec![(root, modules[root].requires.iter())];
        while let Some((name, deps)) = stack.last_mut() {
            let Some((dep, _)) = deps.next() else {
                done.insert(*name);
                active.remove(*name);
                stack.pop();
                continue;
            };
            let dep = dep.as_str();
            if dep == *name || done.contains(dep) {
                continue;
            }
            let Some(other) = modules.get(dep) else {
                continue;
            };
            if let Some(&start) = active.get(dep) {
                let path = stack[start..]
                    .iter()
                    .map(|(n, _)| *n)
                    .chain(std::iter::once(dep))
                    .collect::<Vec<_>>()
                    .join(" -> ");
                return Err(Resolution(format!("Cycle detected: {path}")).into());
            }
            active.insert(dep, stack.len());
            stack.push((dep, other.requires.iter()));
        }
    }
    let mut owners = HashSet::new();
    let duplicate = modules
        .values()
        .flat_map(|m| &m.packages)
        .find(|p| !owners.insert(*p));
    for (&name, module) in modules {
        let mut sources: HashMap<_, _> =
            module.packages.iter().map(|p| (p.as_str(), name)).collect();
        let mut seen = HashSet::from([name]);
        let mut reads_automatic = module.automatic;
        let mut pending: Vec<_> = if module.automatic {
            modules.keys().chain(parent.iter()).copied().collect()
        } else {
            module
                .requires
                .iter()
                .map(|(dep, _)| dep.as_str())
                .collect()
        };
        let mut optional: Vec<_> = module.static_requires.iter().map(String::as_str).collect();
        let mut incomplete = false;
        while let Some(dep) = pending.pop() {
            if seen.contains(dep) {
                continue;
            }
            let external = modules.get(dep).copied();
            let exports = if let Some(other) = external.or_else(|| {
                parent
                    .contains(dep)
                    .then(|| system.descriptors.get(dep))
                    .flatten()
            }) {
                if other.automatic && !reads_automatic {
                    reads_automatic = true;
                    pending.extend(modules.iter().filter(|(_, m)| m.automatic).map(|(&n, _)| n));
                }
                for (next, transitive) in &other.requires {
                    if *transitive {
                        if other.static_requires.contains(next) {
                            optional.push(next);
                        }
                        if external.is_some() || parent.contains(next.as_str()) {
                            pending.push(next.as_str());
                        }
                    }
                }
                &other.exports
            } else if let Some(other) = application.get(dep) {
                for (next, is_static) in &other.transitive {
                    if *is_static {
                        optional.push(next);
                    }
                    if parent.contains(next.as_str()) {
                        pending.push(next.as_str());
                    }
                }
                &other.exports
            } else {
                // Old images can identify parent modules without preserving exports.
                incomplete |= parent.contains(dep);
                continue;
            };
            seen.insert(dep);
            for (package, targets) in exports {
                if !targets.is_empty() && !targets.iter().any(|target| target == name) {
                    continue;
                }
                if let Some(first) = sources.insert(package.as_str(), dep) {
                    let message = if first == name {
                        format!(
                            "Module {name} contains package {package}, module {dep} exports package {package} to {name}"
                        )
                    } else {
                        format!(
                            "Modules {first} and {dep} export package {package} to module {name}"
                        )
                    };
                    return Err(Resolution(message).into());
                }
            }
        }
        if module.automatic
            || incomplete
            || (release >= 25 && optional.iter().any(|dependency| !seen.contains(dependency)))
        {
            continue;
        }
        let services = module
            .uses
            .iter()
            .map(|s| ("uses", s))
            .chain(module.provides.iter().map(|(s, _)| ("provides", s)));
        for (directive, service) in services {
            let service = service.replace('/', ".");
            let package = service.rsplit_once('.').map_or("", |(p, _)| p);
            if !sources.contains_key(package) {
                let message = if release >= 25 {
                    format!(
                        "Module {name} {directive} {service} but does not read a module that exports {package} to {name}"
                    )
                } else {
                    format!("Module {name} does not read a module that exports {package}")
                };
                return Err(Resolution(message).into());
            }
        }
    }
    if let Some(package) = duplicate {
        return Err(Layer(format!("Package {package} in more than one module")).into());
    }
    Ok(())
}
