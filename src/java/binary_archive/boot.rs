//! Deployment configuration for Spring Boot's PropertiesLauncher.
use super::*;
use std::path::{Path, PathBuf};
use url::Url;

#[derive(Default)]
pub(super) struct Launch {
    pub main: Option<String>,
    pub command: Vec<u8>,
    pub paths: Vec<String>,
    home: Option<PathBuf>,
    explicit_paths: bool,
    pub external: Vec<(usize, String)>,
}

pub(super) fn load<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    manifest: &Manifest,
    release: u16,
    mut system: HashMap<String, String>,
    env: &HashMap<String, String>,
    local_config: bool,
) -> Result<Launch> {
    let home = setting("loader.home", &system, env)
        .map(PathBuf::from)
        .or_else(|| {
            manifest
                .get("Loader-Home")
                .filter(|name| relative(name))
                .map(PathBuf::from)
        });
    let mut properties = BTreeMap::new();
    for location in locations(manifest, &system, env, home.as_deref()) {
        let (name, bytes) = match location {
            Location::Archive(path) => {
                let Some(index) = archive.index_for_name(&path) else {
                    continue;
                };
                (path, read(archive, index)?)
            }
            Location::Local(path) => {
                if !local_config || !path.is_file() {
                    continue;
                }
                let bytes =
                    fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
                (path.display().to_string(), bytes)
            }
        };
        properties = parse(&bytes, release)
            .with_context(|| format!("reading Boot launcher settings in {name}"))?;
        break;
    }
    let config = Command {
        properties,
        args: manifest.get("Loader-Args").map(str::to_owned),
        system: manifest.get("Loader-System").map(str::to_owned),
    };
    let explicit_paths = setting("loader.path", &system, env).is_some();
    config.publish(&mut system, env)?;
    let lookup = |key: &str| config.lookup(key, &system, env);
    let resolve = |value: &str| expand(value, &lookup, &mut Vec::new());
    let main = lookup("loader.main")
        .or_else(|| manifest.get("Start-Class"))
        .map(resolve)
        .transpose()?;
    let paths = lookup("loader.path")
        .or_else(|| manifest.get("Loader-Path"))
        .map(resolve)
        .transpose()?
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.contains(':'))
        .map(|s| {
            let s = s.strip_prefix("./").unwrap_or(s);
            if archive_name(s) || s.ends_with('/') {
                s.to_owned()
            } else if let Some(directory) = s.strip_suffix("/*") {
                format!("{directory}/")
            } else {
                format!("{s}/")
            }
        })
        .collect();
    // Keep runtime overrides out of the compiled code and AOT cache key.
    let command = serde_json::to_vec(&config)?;
    Ok(Launch {
        main,
        command,
        paths,
        home,
        explicit_paths,
        external: Vec::new(),
    })
}

enum Location {
    Local(PathBuf),
    Archive(String),
}

fn relative(name: &str) -> bool {
    Path::new(name).components().all(|c| {
        matches!(
            c,
            std::path::Component::Normal(_) | std::path::Component::CurDir
        )
    })
}

fn locations(
    manifest: &Manifest,
    system: &HashMap<String, String>,
    env: &HashMap<String, String>,
    home: Option<&Path>,
) -> Vec<Location> {
    let explicit = setting("loader.config.location", system, env);
    if let Some(location) = explicit.or_else(|| manifest.get("Loader-Config-Location")) {
        if let Some(name) = location.strip_prefix("classpath:") {
            return vec![Location::Archive(name.trim_start_matches('/').to_owned())];
        }
        // An explicit file location is relative to the working directory,
        // whereas the default search begins under loader.home.
        let path = location.strip_prefix("file:").unwrap_or(location);
        if !path.contains(':') && (explicit.is_some() || relative(path)) {
            return vec![Location::Local(path.into())];
        }
        return Vec::new();
    }
    let home = home.unwrap_or_else(|| Path::new("."));
    let mut locations = Vec::new();
    for name in setting("loader.config.name", system, env)
        .or_else(|| manifest.get("Loader-Config-Name"))
        .unwrap_or("loader")
        .split(',')
    {
        let file = format!("{name}.properties");
        if relative(&file) {
            locations.push(Location::Local(home.join(&file)));
        }
        locations.push(Location::Archive(file.clone()));
        locations.push(Location::Archive(format!("BOOT-INF/classes/{file}")));
    }
    locations
}

fn parse(bytes: &[u8], release: u16) -> Result<BTreeMap<String, String>> {
    let text: Vec<_> = bytes.iter().copied().map(u16::from).collect();
    let (entries, malformed) = crate::java::properties::Lines::new(release >= 11).feed(&text, true);
    ensure!(!malformed, "invalid Unicode escape in launcher properties");
    Ok(entries
        .into_iter()
        .map(|(k, v)| (String::from_utf16_lossy(&k), String::from_utf16_lossy(&v)))
        .collect())
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Command {
    properties: BTreeMap<String, String>,
    args: Option<String>,
    system: Option<String>,
}

fn setting<'a>(
    key: &str,
    system: &'a HashMap<String, String>,
    env: &'a HashMap<String, String>,
) -> Option<&'a str> {
    let alias = key.replace('.', "_");
    system
        .get(key)
        .or_else(|| env.get(key))
        .or_else(|| env.get(&alias))
        .or_else(|| env.get(&alias.to_ascii_uppercase()))
        .map(String::as_str)
}

impl Command {
    fn lookup<'a>(
        &'a self,
        key: &str,
        system: &'a HashMap<String, String>,
        env: &'a HashMap<String, String>,
    ) -> Option<&'a str> {
        setting(key, system, env).or_else(|| self.properties.get(key).map(String::as_str))
    }

    fn publish(
        &self,
        system: &mut HashMap<String, String>,
        env: &HashMap<String, String>,
    ) -> Result<()> {
        let lookup = |key: &str| self.lookup(key, system, env);
        let publish = lookup("loader.system")
            .or(self.system.as_deref())
            .map(|value| expand(value, &lookup, &mut Vec::new()))
            .transpose()?
            .is_some_and(|value| value.eq_ignore_ascii_case("true"));
        if publish {
            // Resolve all values against the original properties before publishing any.
            let resolved = self
                .properties
                .iter()
                .map(|(key, value)| Ok((key.clone(), expand(value, &lookup, &mut Vec::new())?)))
                .collect::<Result<Vec<_>>>()?;
            system.extend(resolved);
        }
        Ok(())
    }
}

/// Resolve PropertiesLauncher settings using only the guest's launch environment.
pub fn boot_arguments(
    data: &[u8],
    system: &mut HashMap<String, String>,
    env: &HashMap<String, String>,
) -> Result<Vec<String>> {
    let command: Command = serde_json::from_slice(data).context("invalid Boot command metadata")?;
    command.publish(system, env)?;
    let lookup = |key: &str| command.lookup(key, system, env);
    let mut args = Vec::new();
    if let Some(value) = lookup("loader.args").or(command.args.as_deref()) {
        let value = expand(value, &lookup, &mut Vec::new())?;
        // Java String.split("\\s+") preserves the leading empty item.
        let space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c');
        if value.is_empty() || (value.starts_with(space) && !value.trim_matches(space).is_empty()) {
            args.push(String::new());
        }
        args.extend(
            value
                .split(space)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
        );
    }
    Ok(args)
}

fn expand<'a>(
    mut text: &str,
    lookup: &impl Fn(&str) -> Option<&'a str>,
    stack: &mut Vec<String>,
) -> Result<String> {
    let mut output = String::new();
    while let Some((before, tail)) = text.split_once("${") {
        // Find the matching brace so defaults and property names can themselves
        // contain placeholders, e.g. ${a:${b:default}}.
        let mut depth = 0;
        let Some(end) = tail.find(|c| match c {
            '{' => {
                depth += 1;
                false
            }
            '}' if depth == 0 => true,
            '}' => {
                depth -= 1;
                false
            }
            _ => false,
        }) else {
            break;
        };
        let name = &tail[..end];
        let rest = &tail[end + 1..];
        output.push_str(before);
        ensure!(stack.len() < 64, "launcher property nesting too deep");
        stack.push(name.to_owned());
        let expanded = expand(name, lookup, stack)?;
        stack.pop();
        let (key, default) = expanded
            .split_once(':')
            .map_or((expanded.as_str(), None), |(k, v)| (k, Some(v)));
        if let Some(value) = lookup(key) {
            ensure!(
                !stack.iter().any(|k| k == key),
                "recursive launcher property {key}"
            );
            stack.push(key.to_owned());
            output.push_str(&expand(value, lookup, stack)?);
            stack.pop();
        } else if let Some(value) = default {
            output.push_str(value);
        } else {
            output.push_str("${");
            output.push_str(name);
            output.push('}');
        }
        ensure!(
            output.len() <= 1 << 20,
            "expanded launcher property is too large"
        );
        text = rest;
    }
    output.push_str(text);
    Ok(output)
}

fn archive_name(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, suffix)| {
        suffix.eq_ignore_ascii_case("jar") || suffix.eq_ignore_ascii_case("zip")
    })
}

impl Launch {
    pub fn priority(&self, name: &str) -> Option<usize> {
        if self.paths.is_empty() || !(name.ends_with('/') || archive_name(name)) {
            return None;
        }
        self.paths.iter().position(|prefix| {
            name == prefix
                || (!name.ends_with('/') && prefix.ends_with('/') && name.starts_with(prefix))
        })
    }
}

// Resolve filesystem roots only when the caller requests local dependencies.
// The child loader searches external entries before the corresponding nested
// prefix, while the outer manifest class path remains on the parent loader.
impl<R: Read + Seek> BinaryArchive<R> {
    pub(super) fn resolve_boot_path(&mut self, target: JavaVersion) -> Result<()> {
        if self.launch.paths.is_empty() {
            return Ok(());
        }
        ensure!(
            self.launch.external.is_empty() && self.named_modules.is_empty(),
            "the Boot application class path is already resolved"
        );
        let home = self
            .launch
            .home
            .as_deref()
            .unwrap_or_else(|| Path::new("."));
        let home = fs::canonicalize(home).unwrap_or_else(|_| home.to_owned());
        let mut seen = HashSet::new();
        // getURLs lists explicit paths, but class lookup expands manifests
        // immediately. A later explicit URL can already be in the lookup path.
        let mut indexed = HashMap::<Url, String>::new();
        let mut additions = Vec::new();
        let app_priority = self
            .launch
            .priority(&self.units[0].path)
            .unwrap_or(usize::MAX);

        for (priority, configured) in self.launch.paths.iter().enumerate() {
            let path = Path::new(configured);
            // Archive-supplied names stay below the launcher home. Absolute
            // locations can be explicitly supplied by the CLI caller.
            if !self.launch.explicit_paths && path.is_absolute() {
                continue;
            }
            let candidate = home.join(path);
            let path = fs::canonicalize(&candidate).unwrap_or(candidate);
            if !self.launch.explicit_paths && !path.starts_with(&home) {
                continue;
            }
            if path.parent().is_none() || !seen.insert(path.clone()) {
                continue;
            }
            let mut entries = Vec::new();
            if path.is_dir() {
                let (files, directory) = class_path::index_directory(path.clone());
                let mut jars: Vec<_> = files
                    .iter()
                    .filter(|file| archive_name(&file.name))
                    .map(|file| path.join(&file.name))
                    .collect();
                jars.sort();
                entries.push((path, Some((files, directory))));
                entries.extend(
                    jars.into_iter()
                        .filter(|jar| seen.insert(jar.clone()))
                        .map(|jar| (jar, None)),
                );
            } else if archive_name(configured) {
                entries.push((path, None));
            }
            for (path, mut scanned) in entries {
                let url = if scanned.is_some() {
                    Url::from_directory_path(&path)
                } else {
                    Url::from_file_path(&path)
                }
                .map_err(|()| anyhow::anyhow!("invalid external Boot path {}", path.display()))?;
                let mut pending = vec![url.clone()];
                while let Some(mut candidate) = pending.pop() {
                    let jar_fragment = class_path::take_jar_fragment(&mut candidate);
                    if indexed.contains_key(&candidate) {
                        continue;
                    }
                    let Ok(file) = candidate.to_file_path() else {
                        continue;
                    };
                    let Some(name) = file.file_name() else {
                        continue;
                    };
                    if !self.launch.explicit_paths
                        && !fs::canonicalize(&file)
                            .unwrap_or_else(|_| file.clone())
                            .starts_with(&home)
                    {
                        continue;
                    }
                    let directory = candidate.path().ends_with('/');
                    let suffix = if directory { "/" } else { "" };
                    let origin = format!(
                        "@external/{}/{}{suffix}",
                        indexed.len(),
                        name.to_string_lossy()
                    );
                    indexed.insert(candidate.clone(), origin.clone());
                    if jar_fragment && target.release() < 17 {
                        continue;
                    }
                    let Some((mut unit, dependency)) =
                        class_path::open_local(file, directory, target, scanned.take())
                    else {
                        continue;
                    };
                    class_path::extend(&mut pending, &candidate, &unit.manifest);
                    unit.jar_fragment = jar_fragment;
                    unit.path = origin;
                    additions.push((priority, unit, dependency));
                }
                if let Some(origin) = indexed.get(&url) {
                    self.launch.external.push((priority, origin.clone()));
                }
            }
        }
        if additions.is_empty() {
            return Ok(());
        }
        self.libraries_before_application +=
            additions.partition_point(|(p, _, _)| *p <= app_priority);
        // Merge once, retaining nested ZIP order and keeping the application
        // at unit zero and the outer launcher after all child entries.
        let mut external = additions.into_iter().peekable();
        let nested = self
            .units
            .drain(1..1 + self.dependencies.len())
            .zip(std::mem::take(&mut self.dependencies))
            .collect::<Vec<_>>();
        let mut units = Vec::new();
        for (unit, dependency) in nested {
            let priority = self.launch.priority(&unit.path).unwrap_or(usize::MAX);
            while external.peek().is_some_and(|(p, _, _)| *p <= priority) {
                let (_, unit, dependency) = external.next().unwrap();
                units.push((unit, dependency));
            }
            units.push((unit, dependency));
        }
        units.extend(external.map(|(_, unit, dependency)| (unit, dependency)));
        self.units.splice(
            1..1,
            units
                .into_iter()
                .enumerate()
                .map(|(i, (mut unit, dependency))| {
                    unit.library = Some(i);
                    self.dependencies.push(dependency);
                    unit
                }),
        );
        self.signing.retain(|library, _| library.is_none());
        Ok(())
    }
}
