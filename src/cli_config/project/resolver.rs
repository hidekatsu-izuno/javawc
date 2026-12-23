//! Ordered Maven dependency traversal. Repository locations come only from the
//! project, never from downloaded POMs.
use super::{Dependencies, Dependency, Scope, component, coordinate};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    env, fs,
    io::Write,
    path::{Path, PathBuf},
};
mod metadata;
mod pom;
mod tree;
pub(super) use tree::tree;
mod updates;
mod version;
pub(super) use updates::Updates;

#[derive(Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Lock {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    versions: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    constraints: BTreeMap<String, Vec<String>>,
    files: BTreeMap<String, Record>,
    classpath: Vec<Entry>,
}

#[derive(Serialize, Deserialize, PartialEq)]
struct Entry {
    path: String,
    via: Vec<String>,
    compile: bool,
    runtime: bool,
}

#[derive(Serialize, Deserialize, PartialEq)]
struct Record {
    source: String,
    sha256: String,
}

pub(super) struct Paths {
    pub compile: Vec<PathBuf>,
    pub runtime: Vec<PathBuf>,
}

struct Resolver {
    root: PathBuf,
    repositories: Vec<String>,
    cache: PathBuf,
    offline: bool,
    locked: bool,
    previous: Lock,
    next: Lock,
    active: HashSet<String>,
    models: HashMap<String, pom::Model>,
    metadata: HashMap<String, Vec<fastxml::XmlRoNode>>,
}

pub(super) fn digest(data: &[u8]) -> String {
    openssl::sha::sha256(data)
        .iter()
        .map(|v| format!("{v:02x}"))
        .collect()
}

impl Dependency {
    fn excludes(&self, key: &str) -> bool {
        let Some((group, name)) = key.split_once(':') else {
            return false;
        };
        self.exclusions.iter().any(|rule| {
            rule.split_once(':')
                .is_some_and(|(g, a)| (g == "*" || g == group) && (a == "*" || a == name))
        })
    }

    pub(super) fn identity(&self, key: &str) -> String {
        format!(
            "{key}:{}:{}",
            self.kind.as_deref().unwrap_or("jar"),
            self.classifier.as_deref().unwrap_or("")
        )
    }
}

impl Resolver {
    fn local_path(&self, source: &str, path: &str) -> PathBuf {
        if source.starts_with("https://") {
            self.cache.join(digest(source.as_bytes())).join(path)
        } else {
            self.root.join(source).join(path)
        }
    }

    fn check_offline_lock(&self, name: &str) -> Result<()> {
        let mut missing = Vec::new();
        for (path, record) in &self.previous.files {
            ensure!(
                path.split('/').all(component),
                "invalid artifact path in {name}"
            );
            ensure!(
                self.repositories.contains(&record.source),
                "repository changed for {path}"
            );
            if !self.local_path(&record.source, path).is_file() {
                missing.push(path.as_str());
            }
        }
        ensure!(
            missing.is_empty(),
            "missing Maven artifacts (offline) in {name}:\n{}",
            missing.join("\n")
        );
        Ok(())
    }

    fn fetch(&mut self, path: &str) -> Result<PathBuf> {
        let prior = self.previous.files.get(path);
        ensure!(
            !self.locked || prior.is_some(),
            "{path} absent from jwc.lock"
        );
        for source in &self.repositories {
            let location = format!("{source}/{path}");
            if prior.is_some_and(|p| self.repositories.contains(&p.source) && p.source != *source) {
                continue;
            }
            let remote = source.starts_with("https://");
            let file = self.local_path(source, path);
            let bytes = match fs::read(&file) {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    if !remote || self.offline {
                        continue;
                    }
                    let Some(bytes) = crate::runtime_cli::project::fetch(&location)
                        .with_context(|| location.clone())?
                    else {
                        continue;
                    };
                    let dir = file.parent().unwrap();
                    fs::create_dir_all(dir)?;
                    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
                    temp.write_all(&bytes)?;
                    if let Some(p) = prior {
                        ensure!(digest(&bytes) == p.sha256, "checksum mismatch for {path}");
                    }
                    temp.persist(&file)?;
                    bytes
                }
                Err(e) => return Err(e.into()),
            };
            let record = Record {
                source: source.clone(),
                sha256: digest(&bytes),
            };
            if let Some(p) = prior {
                ensure!(record.sha256 == p.sha256, "checksum mismatch for {path}");
                ensure!(
                    !self.locked || record == *p,
                    "repository changed for {path}"
                );
            }
            self.next.files.insert(path.to_owned(), record);
            return Ok(file);
        }
        bail!(
            "missing Maven artifact {path}{}",
            if self.offline { " (offline)" } else { "" }
        )
    }

    fn management(&mut self, entries: &Dependencies) -> Result<HashMap<String, String>> {
        let mut managed = HashMap::new();
        for (key, dep) in &entries.0 {
            ensure!(
                !dep.version.is_empty()
                    && dep.scope == Scope::Compile
                    && dep.exclusions.is_empty()
                    && dep.processors.is_empty(),
                "invalid dependencyManagement entry for {key}"
            );
            match dep.kind.as_deref().unwrap_or("jar") {
                "pom" if dep.classifier.is_none() => {
                    let bom = self
                        .model(key, &dep.version)
                        .with_context(|| format!("import BOM {key}:{}", dep.version))?;
                    for (id, version) in bom.managed {
                        managed.entry(id).or_insert(version);
                    }
                }
                "jar" => {
                    managed.insert(dep.identity(key), dep.version.clone());
                }
                _ => bail!("unsupported dependencyManagement type for {key}"),
            }
        }
        Ok(managed)
    }

    fn resolve(
        &mut self,
        deps: Dependencies,
        management: &Dependencies,
        mut tree: Option<&mut tree::Tree>,
    ) -> Result<Paths> {
        // A later path can impose a hard range on an earlier selection.
        // Rewalk the graph if it changes, discarding dependencies reachable
        // only from the superseded POM. Do not download JARs until stable.
        let mut known = self.previous.constraints.clone();
        let mut visited = HashSet::new();
        loop {
            ensure!(
                visited.insert(known.clone()),
                "inconsistent Maven dependency ranges"
            );
            if let Some(nodes) = tree.as_deref_mut() {
                nodes.clear();
            }
            let managed = self.management(management)?;
            let mut pending = Vec::new();
            let mut queue = VecDeque::new();
            for (index, (key, dep)) in deps.0.iter().enumerate() {
                queue.push_back((key.clone(), dep.clone(), Vec::new(), vec![index]));
            }
            let mut result = Paths {
                compile: vec![],
                runtime: vec![],
            };
            let mut selected = HashSet::new();
            while let Some((key, mut dep, mut via, order)) = queue.pop_front() {
                if dep.scope == Scope::Test {
                    continue;
                }
                let ext = dep.kind.as_deref().unwrap_or("jar");
                ensure!(
                    matches!(ext, "jar" | "pom"),
                    "unsupported Maven type {ext} for {key}"
                );
                let identity = dep.identity(&key);
                if (dep.version.is_empty() || !via.is_empty())
                    && let Some(version) = managed.get(&identity)
                {
                    dep.version = version.clone();
                }
                ensure!(!dep.version.is_empty(), "missing managed version for {key}");
                if dep.version.starts_with(['[', '(']) {
                    version::Range::parse(&dep.version)?;
                    let specs = self.next.constraints.entry(identity.clone()).or_default();
                    if !specs.contains(&dep.version) {
                        specs.push(dep.version.clone());
                    }
                }
                if !selected.insert(identity.clone()) {
                    continue;
                }
                let version = if let Some(specs) = known.get(&identity)
                    && !specs.is_empty()
                    && (!dep.version.starts_with(['[', '(']) || specs.contains(&dep.version))
                {
                    self.intersection(&key, specs)?
                } else {
                    self.version(&key, &dep.version)?
                };
                via.push(format!("{key}:{version}"));
                let model = self
                    .model(&key, &version)
                    .with_context(|| via.join(" -> "))?;
                if let Some(nodes) = tree.as_deref_mut() {
                    nodes.push((order.clone(), tree::label(&key, &version, &dep)));
                }
                if ext == "jar" && (tree.is_none() || self.locked) {
                    pending.push((
                        order.clone(),
                        key,
                        version,
                        dep.classifier.clone(),
                        via.clone(),
                        dep.scope,
                    ));
                }
                for (index, (name, mut child)) in model.dependencies.into_iter().enumerate() {
                    if dep.excludes(&name) || matches!(child.scope, Scope::Test | Scope::Provided) {
                        continue;
                    }
                    if dep.scope != Scope::Compile {
                        child.scope = dep.scope;
                    }
                    child.exclusions.extend_from_slice(&dep.exclusions);
                    let mut child_order = order.clone();
                    child_order.push(index);
                    queue.push_back((name, child, via.clone(), child_order));
                }
            }
            if known != self.next.constraints {
                known = std::mem::take(&mut self.next.constraints);
                self.next = Lock::default();
                self.models.clear();
                continue;
            }
            // Breadth-first conflict mediation, then Maven's pre-order classpath.
            pending.sort_unstable_by(|a, b| a.0.cmp(&b.0));
            for (_, key, version, classifier, via, scope) in pending {
                let path = self.artifact(&key, &version, classifier.as_deref(), "jar")?;
                let file = self.fetch(&path).with_context(|| via.join(" -> "))?;
                let compile = scope != Scope::Runtime;
                let runtime = scope != Scope::Provided;
                if compile {
                    result.compile.push(file.clone());
                }
                if runtime {
                    result.runtime.push(file);
                }
                self.next.classpath.push(Entry {
                    path,
                    via,
                    compile,
                    runtime,
                });
            }
            return Ok(result);
        }
    }
}

pub(super) fn resolve(
    root: &Path,
    repositories: Option<Vec<String>>,
    deps: Dependencies,
    management: &Dependencies,
    lock_name: &str,
    locked: bool,
    offline: bool,
) -> Result<Paths> {
    let (paths, update) = prepare(
        root,
        repositories,
        deps,
        management,
        lock_name,
        locked,
        offline,
        None,
    )?;
    if let Some(file) = update {
        file.persist(root.join(lock_name))?;
    }
    Ok(paths)
}

fn open(
    root: &Path,
    repositories: Option<Vec<String>>,
    lock_name: &str,
    locked: bool,
    offline: bool,
) -> Result<Resolver> {
    let lock = root.join(lock_name);
    let previous = match fs::read(&lock) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).with_context(|| format!("reading {lock_name}"))?
        }
        Err(e) if !locked && e.kind() == std::io::ErrorKind::NotFound => Lock::default(),
        Err(e) => return Err(e).with_context(|| format!("reading {lock_name}")),
    };
    let mut repositories =
        repositories.unwrap_or_else(|| vec!["https://repo.maven.apache.org/maven2".into()]);
    for repo in &mut repositories {
        if repo.starts_with("https://") {
            let url = url::Url::parse(repo)?;
            ensure!(
                url.username().is_empty()
                    && url.password().is_none()
                    && url.query().is_none()
                    && url.fragment().is_none(),
                "repository credentials and query strings are not supported"
            );
            *repo = repo.trim_end_matches('/').to_owned();
        } else {
            ensure!(
                !repo.is_empty() && !repo.contains("://"),
                "repository must be HTTPS or a directory"
            );
        }
    }
    let cache = env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::home_dir().map(|p| p.join(".cache")))
        .context("missing cache directory")?
        .join("javawc/maven");
    let resolver = Resolver {
        root: root.to_owned(),
        repositories,
        cache,
        offline,
        locked,
        previous,
        next: Lock::default(),
        active: HashSet::new(),
        models: HashMap::new(),
        metadata: HashMap::new(),
    };
    if offline && locked {
        resolver.check_offline_lock(lock_name)?;
    }
    Ok(resolver)
}

// A bare coordinate follows dependencyManagement before consulting repository metadata.
pub(super) fn default_version(
    root: &Path,
    repositories: Option<Vec<String>>,
    management: &Dependencies,
    key: &str,
    offline: bool,
) -> Result<Option<String>> {
    let mut resolver = open(root, repositories, "jwc.lock", false, offline)?;
    if resolver
        .management(management)?
        .contains_key(&Dependency::default().identity(key))
    {
        return Ok(None);
    }
    resolver
        .release(key)?
        .with_context(|| format!("no release metadata for {key}, specify {key}:version"))
        .map(Some)
}

pub(super) fn prepare(
    root: &Path,
    repositories: Option<Vec<String>>,
    deps: Dependencies,
    management: &Dependencies,
    lock_name: &str,
    locked: bool,
    offline: bool,
    updates: Option<&Updates>,
) -> Result<(Paths, Option<tempfile::NamedTempFile>)> {
    let lock = root.join(lock_name);
    let mut resolver = open(root, repositories, lock_name, locked, offline)?;
    let original = updates.map(|plan| {
        let original = resolver.previous.versions.clone();
        plan.apply(lock_name, &mut resolver.previous.versions);
        original
    });
    let paths = resolver.resolve(deps, management, None)?;
    if let Some(original) = original {
        resolver.previous.versions = original;
    }
    if !lock.exists() || resolver.previous != resolver.next {
        ensure!(!locked, "{lock_name} needs an update");
        let mut file = tempfile::NamedTempFile::new_in(root)?;
        serde_json::to_writer_pretty(&mut file, &resolver.next)?;
        writeln!(file)?;
        return Ok((paths, Some(file)));
    }
    Ok((paths, None))
}
