//! Deployment configuration for Spring Boot's PropertiesLauncher.
use super::*;
use std::path::{Path, PathBuf};
use url::Url;

// Only explicit launcher switches become startup defaults. Never capture
// the entire process environment or unrelated application properties.
pub const BOOT_PROPERTIES: &[&str] = &[
    "loader.home",
    "loader.config.location",
    "loader.config.name",
    "loader.path",
    "loader.main",
    "loader.classLoader",
    "loader.args",
    "loader.system",
];

#[derive(Default)]
pub(super) struct Launch {
    pub main: Option<String>,
    pub class_loader: Option<String>,
    pub command: Vec<u8>,
    pub paths: Vec<String>,
    home: Option<PathBuf>,
    explicit_paths: bool,
    embedded_prefixes: Vec<usize>,
    pub external: Vec<(usize, String)>,
    // Container attributes belong to the external ZIP, even when the
    // application launcher has a different manifest.
    containers: BTreeMap<String, Arc<ContainerManifest>>,
}

pub(super) fn load<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    outer_resources: &[Entry],
    parents: &mut [(Unit, Dependency)],
    manifest: &Manifest,
    release: u16,
    jar_view: JarView,
    mut system: HashMap<String, String>,
    env: &HashMap<String, String>,
    local_config: bool,
) -> Result<Launch> {
    add_profile_defaults(&mut system, release);
    // Resolve the home before consulting its own manifest or properties.
    // Only caller-supplied settings can select an absolute home directory.
    let explicit_home = setting("loader.home", &system, env);
    let home = explicit_home
        .or_else(|| manifest.get("Loader-Home"))
        .map(|value| bootstrap_value(value, &system, env))
        .transpose()?
        .filter(|value| explicit_home.is_some() || relative(value))
        .or_else(|| system.get("user.dir").cloned())
        .map(PathBuf::from);
    let home_dir = home.as_deref().unwrap_or_else(|| Path::new("."));
    let home_manifest = if local_config {
        let path = home_dir.join("META-INF/MANIFEST.MF");
        if path.is_file() {
            let bytes = fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
            Some(
                Manifest::parse(&bytes, release)
                    .with_context(|| format!("reading {}", path.display()))?,
            )
        } else {
            None
        }
    } else {
        None
    };
    // The fallback is per attribute. Home settings never replace the
    // executable archive's Main-Class, Class-Path or package metadata.
    let attribute = |name: &str| {
        home_manifest
            .as_ref()
            .and_then(|m| m.get(name))
            .or_else(|| manifest.get(name))
    };
    let mut properties = BTreeMap::new();
    for location in locations(&attribute, &system, env, home_dir)? {
        let (name, bytes) = match location {
            Location::Archive(path) => {
                // PropertiesLauncher uses Class.getResourceAsStream on the
                // parent loader. Reuse its release-selected resource index.
                if let Ok(index) = outer_resources.binary_search_by(|entry| entry.name.cmp(&path)) {
                    let entry = &outer_resources[index];
                    (entry.archive_name.clone(), read(archive, entry.index)?)
                } else if let Some(resource) = parent_resource(parents, &path)? {
                    resource
                } else {
                    continue;
                }
            }
            Location::Jar(url) => {
                if !local_config {
                    continue;
                }
                let force = system.get(ENABLE_MULTI_RELEASE).is_some_and(|s| s == "force");
                let Some(bytes) = jar_config(&url, release, jar_view, force)
                    .with_context(|| format!("reading Boot configuration {url}"))?
                else {
                    continue;
                };
                (url, bytes)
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
    let mut config = Command {
        jar: JarSettings::read(&system),
        jar_only: false,
        startup: BOOT_PROPERTIES
            .iter()
            .filter_map(|&key| system.get(key).map(|value| (key.to_owned(), value.clone())))
            .collect(),
        release: Some(release),
        properties,
        args: attribute("Loader-Args").map(str::to_owned),
        system: attribute("Loader-System").map(str::to_owned),
    };
    // Preserve unresolved values so each Wasm launch uses its own environment.
    let command = serde_json::to_vec(&config)?;
    let explicit_paths = setting("loader.path", &system, env).is_some();
    config.prepare(&mut system, env)?;
    let lookup = |key: &str| config.lookup(key, &system, env);
    let resolve = |value: &str| expand(value, &lookup, &mut Vec::new());
    let main = lookup("loader.main")
        .or_else(|| attribute("Start-Class"))
        .map(resolve)
        .transpose()?;
    let class_loader = lookup("loader.classLoader")
        .or_else(|| attribute("Loader-ClassLoader"))
        .map(resolve)
        .transpose()?;
    let configured = lookup("loader.path")
        .or_else(|| attribute("Loader-Path"))
        .map(resolve)
        .transpose()?;
    let mut paths = Vec::new();
    // Split before decoding so an encoded comma belongs to the filename.
    let mut parts = configured
        .as_deref()
        .into_iter()
        .flat_map(comma_list)
        .peekable();
    // PropertiesLauncher falls back to lib if split discarded every element.
    if configured.is_some() && parts.peek().is_none() {
        paths.push("lib/".to_owned());
    }
    for part in parts {
        let part = part.trim_matches(|c| c <= ' ');
        let part = part.strip_prefix("./").unwrap_or(part);
        let part = if part.starts_with("jar:file:") && part.contains('!') {
            &part[4..]
        } else {
            part
        };
        let path = file_path(part)?;
        let path = path.trim_matches(|c| c <= ' ');
        let path = path.strip_prefix("./").unwrap_or(path);
        if path.contains(':') {
            continue;
        }
        paths.push(if archive_name(path) || path.ends_with('/') {
            path.to_owned()
        } else if let Some(directory) = path.strip_suffix("/*") {
            format!("{directory}/")
        } else {
            format!("{path}/")
        });
    }
    // PropertiesLauncher searches a relative archive under loader.home
    // first. Only a missing archive becomes a prefix in the executable JAR.
    // Directory selections always include both locations.
    let mut embedded_prefixes = Vec::new();
    let canonical_home = local_config
        .then(|| fs::canonicalize(home_dir).ok())
        .flatten();
    for (priority, path) in paths.iter().enumerate() {
        if path.contains('!') || (path != "/" && Path::new(path).is_absolute()) {
            continue;
        }
        if local_config
            && archive_name(path)
            && let Ok(file) = fs::canonicalize(home_dir.join(path))
            && (explicit_paths
                || canonical_home
                    .as_ref()
                    .is_some_and(|base| file.starts_with(base)))
        {
            continue;
        }
        embedded_prefixes.push(priority);
    }
    Ok(Launch {
        main,
        class_loader,
        command,
        paths,
        home,
        explicit_paths,
        embedded_prefixes,
        external: Vec::new(),
        containers: BTreeMap::new(),
    })
}

// A classpath location searches every parent URL before the next
// location is tried. Only use members of the indexed deployment.
fn parent_resource(
    parents: &mut [(Unit, Dependency)],
    path: &str,
) -> Result<Option<(String, Vec<u8>)>> {
    for (unit, dependency) in parents {
        let entries =
            if path.starts_with("META-INF/versions/") && matches!(dependency, Dependency::Jar(_)) {
                &unit.version_resources
            } else {
                &unit.entries
            };
        let Ok(index) = entries.binary_search_by(|entry| entry.name.as_str().cmp(path)) else {
            continue;
        };
        let entry = &entries[index];
        let bytes = match dependency {
            Dependency::Jar(archive) => read(archive, entry.index)?,
            Dependency::Directory(directory) => fs::read(directory.member(&entry.archive_name))?,
            _ => continue,
        };
        return Ok(Some((
            format!("{}!/{}", unit.path, entry.archive_name),
            bytes,
        )));
    }
    Ok(None)
}

enum Location {
    Jar(String),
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

// PropertiesLauncher uses URLDecoder for file: locations, including relative
// ones. Plain paths keep literal plus signs and percent escapes.
fn file_path(value: &str) -> Result<Cow<'_, str>> {
    let Some(path) = value.strip_prefix("file:") else {
        return Ok(Cow::Borrowed(value));
    };
    let decoded = decode_url(path, true)?;
    Ok(Cow::Owned(
        decoded.strip_prefix("//").unwrap_or(&decoded).to_owned(),
    ))
}

fn decode_url(path: &str, form: bool) -> Result<String> {
    let mut bytes = path.bytes();
    let mut decoded = Vec::with_capacity(path.len());
    while let Some(byte) = bytes.next() {
        decoded.push(match byte {
            b'+' if form => b' ',
            b'%' => {
                let mut digit = || {
                    bytes
                        .next()
                        .and_then(|b| char::from(b).to_digit(16))
                        .context("invalid percent escape in Boot file URL")
                };
                (digit()? * 16 + digit()?) as u8
            }
            other => other,
        });
    }
    Ok(String::from_utf8_lossy(&decoded).into_owned())
}

// PropertiesLauncher first applies URLDecoder to the whole setting. The
// resulting jar: URL then decodes its paths, preserving literal plus signs.
fn jar_config(url: &str, release: u16, view: JarView, force: bool) -> Result<Option<Vec<u8>>> {
    let decoded = decode_url(url, true)?;
    let (location, fragment) = decoded.split_once('#').unwrap_or((&decoded, ""));
    let (archive, member) = location.strip_prefix("jar:")
        .and_then(|s| s.split_once("!/"))
        .context("missing !/ in Boot configuration JAR URL")?;
    let archive = Url::parse(archive)?;
    ensure!(archive.scheme() == "file" && archive.host().is_none(), "expected a local configuration JAR");
    let path = archive.to_file_path().map_err(|_| anyhow::anyhow!("invalid configuration JAR path"))?;
    if !path.is_file() {
        return Ok(None);
    }
    let member = decode_url(member, false)?;
    let mut jar = ZipArchive::new(fs::File::open(path)?)?;
    let mut index = jar.index_for_name(&member);
    if (force || fragment == "runtime") && release >= 9 && !view.disabled
        && !member.starts_with("META-INF/") && multi_release(&manifest(&mut jar, release)?)
    {
        let (entries, _) = index_for_loader(&jar, u32::from(release), view, false, true, |name| {
            (name == member || name.starts_with("META-INF/versions/")).then_some(name)
        })?;
        index = entries.iter().find(|entry| entry.name == member).map(|entry| entry.index);
    }
    index.map(|index| read(&mut jar, index)).transpose()
}

// These values select the properties file, so placeholders here only
// have access to launch properties and explicit environment entries.
fn bootstrap_value(
    value: &str,
    system: &HashMap<String, String>,
    env: &HashMap<String, String>,
) -> Result<String> {
    expand(value, &|name| setting(name, system, env), &mut Vec::new())
}

// Java String.split(",") drops trailing empty elements, but an empty
// input without a delimiter still yields a single empty string.
fn comma_list(value: &str) -> impl Iterator<Item = &str> {
    let list = value.trim_end_matches(',');
    list.split(',')
        .filter(move |_| value.is_empty() || !list.is_empty())
}

fn locations<'a>(
    attribute: &impl Fn(&str) -> Option<&'a str>,
    system: &HashMap<String, String>,
    env: &HashMap<String, String>,
    home: &Path,
) -> Result<Vec<Location>> {
    let explicit = setting("loader.config.location", system, env);
    if let Some(location) = explicit.or_else(|| attribute("Loader-Config-Location")) {
        let location = bootstrap_value(location, system, env)?;
        if let Some(name) = location.strip_prefix("classpath:") {
            return Ok(vec![Location::Archive(
                name.trim_start_matches('/').to_owned(),
            )]);
        }
        // Only caller-supplied settings can select an absolute archive.
        if explicit.is_some() && location.starts_with("jar:file://") {
            return Ok(vec![Location::Jar(location)]);
        }
        // An explicit file location is relative to the working directory,
        // whereas the default search begins under loader.home.
        let path = file_path(&location)?;
        if !path.contains(':') && (explicit.is_some() || relative(&path)) {
            return Ok(vec![Location::Local(PathBuf::from(path.as_ref()))]);
        }
        return Ok(Vec::new());
    }
    let mut locations = Vec::new();
    let names = setting("loader.config.name", system, env)
        .or_else(|| attribute("Loader-Config-Name"))
        .unwrap_or("loader");
    for name in comma_list(&bootstrap_value(names, system, env)?) {
        let file = format!("{name}.properties");
        if relative(&file) {
            locations.push(Location::Local(home.join(&file)));
        }
        locations.push(Location::Archive(file.clone()));
        locations.push(Location::Archive(format!("BOOT-INF/classes/{file}")));
    }
    Ok(locations)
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

// Persist only settings that determine the linked JAR view. Other system
// properties can include secrets and belong to the runtime environment.
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct JarSettings {
    version: Option<String>,
    enabled: Option<String>,
}

impl JarSettings {
    fn read(system: &HashMap<String, String>) -> Self {
        Self {
            version: system.get(JAR_VERSION).cloned(),
            enabled: system.get(ENABLE_MULTI_RELEASE).cloned(),
        }
    }

    fn empty(&self) -> bool {
        self.version.is_none() && self.enabled.is_none()
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Command {
    #[serde(default, skip_serializing_if = "JarSettings::empty")]
    jar: JarSettings,
    #[serde(default)]
    jar_only: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    startup: BTreeMap<String, String>,
    // Older artifacts carry no target release in this section.
    #[serde(default)]
    release: Option<u16>,
    properties: BTreeMap<String, String>,
    args: Option<String>,
    system: Option<String>,
}

fn add_profile_defaults(system: &mut HashMap<String, String>, release: u16) {
    use crate::java::properties::{PROFILE_KEYS, profile_value};

    crate::java::properties::normalize_encodings(system, i32::from(release));
    for &key in PROFILE_KEYS {
        if !system.contains_key(key)
            && let Some(value) = profile_value(key, i32::from(release))
        {
            system.insert(key.to_owned(), value);
        }
    }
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
        .or_else(|| env.get(&alias.to_uppercase()))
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

    fn prepare(
        &mut self,
        system: &mut HashMap<String, String>,
        env: &HashMap<String, String>,
    ) -> Result<()> {
        // Boot resolves every loaded property, including unused entries,
        // before checking loader.system or selecting a class path.
        let lookup = |key: &str| self.lookup(key, system, env);
        self.properties = self
            .properties
            .iter()
            .map(|(key, value)| Ok((key.clone(), expand(value, &lookup, &mut Vec::new())?)))
            .collect::<Result<_>>()?;
        let lookup = |key: &str| self.lookup(key, system, env);
        let publish = lookup("loader.system")
            .or(self.system.as_deref())
            .map(|value| expand(value, &lookup, &mut Vec::new()))
            .transpose()?
            .is_some_and(|value| value.eq_ignore_ascii_case("true"));
        if publish {
            system.extend(self.properties.clone());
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
    Ok(boot_launch(data, system, env)?.0)
}

/// Return the argument prefix and startup properties to restore on a Java
/// property reset. Values published later by loader.system are transient.
pub fn boot_launch(
    data: &[u8],
    system: &mut HashMap<String, String>,
    env: &HashMap<String, String>,
) -> Result<(Vec<String>, BTreeMap<String, String>)> {
    let mut command: Command =
        serde_json::from_slice(data).context("invalid Boot command metadata")?;
    let mut startup = BTreeMap::new();
    for (key, value) in [
        (JAR_VERSION, command.jar.version.take()),
        (ENABLE_MULTI_RELEASE, command.jar.enabled.take()),
    ] {
        if let Some(value) = value {
            startup.insert(key.to_owned(), value.clone());
            system.insert(key.to_owned(), value);
        }
    }
    if command.jar_only {
        return Ok((Vec::new(), startup));
    }
    for &key in BOOT_PROPERTIES {
        if let Some(value) = command.startup.remove(key)
            && !system.contains_key(key)
        {
            startup.insert(key.to_owned(), value.clone());
            system.insert(key.to_owned(), value);
        }
    }
    if let Some(release) = command.release {
        add_profile_defaults(system, release);
    }
    command.prepare(system, env)?;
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
    Ok((args, startup))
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
        ensure!(
            !stack.iter().any(|k| k == name),
            "recursive launcher property {name}"
        );
        stack.push(name.to_owned());
        let expanded = expand(name, lookup, stack)?;
        // Boot tries the entire expanded property name first. A colon only
        // introduces a default when that exact property is absent.
        let value = lookup(&expanded).or_else(|| {
            expanded
                .split_once(':')
                .map(|(key, default)| lookup(key).unwrap_or(default))
        });
        if let Some(value) = value {
            output.push_str(&expand(value, lookup, stack)?);
        } else {
            output.push_str("${");
            output.push_str(name);
            output.push('}');
        }
        stack.pop();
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
    pub(super) fn with_jar_settings(system: &HashMap<String, String>) -> Result<Self> {
        let jar = JarSettings::read(system);
        let mut launch = Self::default();
        if !jar.empty() {
            launch.command = serde_json::to_vec(&Command {
                jar,
                jar_only: true,
                startup: BTreeMap::new(),
                release: None,
                properties: BTreeMap::new(),
                args: None,
                system: None,
            })?;
        }
        Ok(launch)
    }

    pub fn priority(&self, name: &str) -> Option<usize> {
        if self.paths.is_empty() || !(name.ends_with('/') || archive_name(name)) {
            return None;
        }
        self.embedded_prefixes.iter().copied().find(|&priority| {
            let prefix = match self.paths[priority].as_str() {
                "/" | "./" => "",
                path => path,
            };
            name == prefix || (!name.ends_with('/') && name.starts_with(prefix))
        })
    }
}

// File.toURI keeps literal "." components, whereas both Path equality
// and Url::from_file_path discard them. Keep the spelling only when needed.
// File collapses repeated separators, including a trailing separator.
fn dot_spelling(path: &Path) -> Option<String> {
    let raw = path.to_str()?;
    raw.split(std::path::is_separator)
        .any(|part| part == ".")
        .then(|| {
            raw.split(std::path::is_separator)
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("/")
        })
}

// Indexed names use '/' between components. A separator sorts before
// every possible filename unit, just as a shorter sibling sorts first.
// Filesystem names cannot contain NUL.
fn directory_order(name: &str) -> impl Iterator<Item = u16> + '_ {
    name.encode_utf16()
        .map(|unit| if unit == u16::from(b'/') { 0 } else { unit })
}

// Resolve filesystem roots only when the caller requests local dependencies.
// The child loader searches external entries before the corresponding nested
// prefix, while the outer manifest class path remains on the parent loader.
impl<R: Read + Seek> BinaryArchive<R> {
    pub(super) fn resolve_boot_path(
        &mut self,
        target: JavaVersion,
        archives: &mut class_path::Archives,
    ) -> Result<()> {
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
        let mut jar_roots = HashSet::new();
        // getURLs lists explicit paths, but class lookup expands manifests
        // immediately. A later explicit URL can already be in the lookup path.
        let mut indexed = HashMap::<(class_path::LoaderUrl, Option<String>), String>::new();
        let mut additions = Vec::new();
        let app_priority = self
            .launch
            .priority(&self.units[0].path)
            .unwrap_or(usize::MAX);
        let mut nested_paths = NestedPaths {
            archives,
            containers: &mut self.launch.containers,
            manifests: HashMap::new(),
            views: HashMap::new(),
            next_member: 0,
        };

        for (priority, configured) in self.launch.paths.iter().enumerate() {
            // "/" selects nested archives only, never the filesystem root.
            if configured == "/" {
                continue;
            }
            let (outer, prefix) = match configured.split_once('!') {
                Some((file, prefix)) => (file, Some(prefix.trim_start_matches('/'))),
                None => (configured.as_str(), None),
            };
            let path = Path::new(outer);
            // Archive-supplied names stay below the launcher home. Absolute
            // locations can be explicitly supplied by the CLI caller.
            if !self.launch.explicit_paths && path.is_absolute() {
                continue;
            }
            // Check the physical destination, but resolve manifest entries and
            // identify loader URLs relative to the requested file name. The
            // archive cache independently shares snapshots by canonical path.
            let path = home.join(path);
            let resolved = fs::canonicalize(&path);
            if !self.launch.explicit_paths && !resolved.as_ref().is_ok_and(|p| p.starts_with(&home))
            {
                continue;
            }
            if let Some(prefix) = prefix {
                nested_paths.expand(
                    &path,
                    prefix,
                    priority,
                    target,
                    &mut self.launch.external,
                    &mut additions,
                )?;
                // Boot's jar:file:...!/ root is a distinct classpath URL
                // from file:... even when they share the same ZIP snapshot.
                if matches!(prefix, "" | "." | "./")
                    && jar_roots.insert((path.clone(), dot_spelling(&path)))
                    && let Some(name) = path.file_name()
                    && let Some((mut unit, dependency)) =
                        nested_paths
                            .archives
                            .open_local(path.clone(), false, target, None)
                {
                    unit.path = format!(
                        "@external/nested/root/{}/{}",
                        jar_roots.len(),
                        name.to_string_lossy()
                    );
                    self.launch.external.push((priority, unit.path.clone()));
                    additions.push((priority, unit, dependency));
                }
                continue;
            }
            if resolved.as_deref().unwrap_or(&path).parent().is_none() {
                continue;
            }
            // A directory scan contributes its JAR URLs, but only an
            // explicit archive path also contributes the JAR's nested URLs.
            let first_url = seen.insert((path.clone(), dot_spelling(&path)));
            let mut entries = Vec::new();
            if first_url && path.is_dir() {
                let (files, directory) = class_path::index_directory(path.clone());
                let mut jars: Vec<_> = files
                    .iter()
                    .filter(|file| archive_name(&file.name))
                    .map(|file| file.name.as_str())
                    .collect();
                // ExplodedArchive sorts siblings by Java String order and
                // descends into each directory before its next sibling.
                jars.sort_unstable_by(|a, b| directory_order(a).cmp(directory_order(b)));
                let jars: Vec<_> = jars.into_iter().map(|name| path.join(name)).collect();
                entries.push((path.clone(), Some((files, directory))));
                entries.extend(
                    jars.into_iter()
                        .filter(|jar| seen.insert((jar.clone(), dot_spelling(jar))))
                        .map(|jar| (jar, None)),
                );
            } else if first_url && archive_name(outer) {
                entries.push((path.clone(), None));
            }
            for (path, mut scanned) in entries {
                let url = if scanned.is_some() {
                    Url::from_directory_path(&path)
                } else {
                    Url::from_file_path(&path)
                }
                .map_err(|()| anyhow::anyhow!("invalid external Boot path {}", path.display()))?;
                let url = class_path::LoaderUrl::new(url);
                let explicit = (url.clone(), dot_spelling(&path));
                let mut pending = vec![url];
                let mut spelling = explicit.1.clone();
                while let Some(mut candidate) = pending.pop() {
                    let jar_fragment = class_path::take_jar_fragment(&mut candidate);
                    // Only the first URL came from loader.path. Manifest
                    // references retain their spelling in LoaderUrl itself.
                    let key = (candidate.clone(), spelling.take());
                    if indexed.contains_key(&key) {
                        continue;
                    }
                    let Some((file, directory)) = class_path::local_path(&candidate) else {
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
                    let suffix = if directory { "/" } else { "" };
                    let origin = format!(
                        "@external/{}/{}{suffix}",
                        indexed.len(),
                        name.to_string_lossy()
                    );
                    indexed.insert(key, origin.clone());
                    if jar_fragment && target.release() < 17 {
                        continue;
                    }
                    let Some((mut unit, dependency)) =
                        nested_paths
                            .archives
                            .open_local(file, directory, target, scanned.take())
                    else {
                        continue;
                    };
                    if class_path::extend(&mut pending, &candidate, &unit.manifest, target).is_err()
                    {
                        continue;
                    }
                    // Boot's jar handler treats a query as the end of the
                    // nested file path, hiding the !/ separator from openStream.
                    unit.malformed_jar_url = jar_fragment || (!directory && candidate.has_query());
                    unit.path = origin;
                    additions.push((priority, unit, dependency));
                }
                if let Some(origin) = indexed.get(&explicit) {
                    self.launch.external.push((priority, origin.clone()));
                }
            }
            // A relative archive on loader.path also exposes its embedded
            // libraries, following the explicit file URL.
            if prefix.is_none() && !Path::new(outer).is_absolute() && archive_name(outer) {
                nested_paths.expand(
                    &path,
                    "",
                    priority,
                    target,
                    &mut self.launch.external,
                    &mut additions,
                )?;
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

// Directory roots use the same parsed attributes as their container.
// Keep the original bytes too, for JarFile.getManifest() in the guest.
struct ContainerManifest {
    attributes: Arc<Manifest>,
    bytes: Option<Bytes>,
}

// One immutable backing store per external archive. Directory views retain
// physical entry names for signature checks and expose prefix-relative names
// to the application loader.
struct NestedPaths<'a> {
    archives: &'a mut class_path::Archives,
    containers: &'a mut BTreeMap<String, Arc<ContainerManifest>>,
    manifests: HashMap<PathBuf, Arc<ContainerManifest>>,
    views: HashMap<(PathBuf, Option<String>), NestedView>,
    next_member: usize,
}

// Distinct container URLs can share one ZIP and manifest. Each contributes
// its own members in ZIP order, even when the paths differ only by "/./".
#[derive(Default)]
struct NestedView {
    prefixes: HashSet<String>,
    members: HashSet<String>,
}

impl NestedPaths<'_> {
    fn expand(
        &mut self,
        path: &Path,
        prefix: &str,
        priority: usize,
        target: JavaVersion,
        urls: &mut Vec<(usize, String)>,
        additions: &mut Vec<(usize, Unit, Dependency)>,
    ) -> Result<()> {
        let prefix = if matches!(prefix, "." | "./") {
            ""
        } else {
            prefix
        };
        let view = self
            .views
            .entry((path.to_owned(), dot_spelling(path)))
            .or_default();
        // A full scan includes every archive but not loose directory roots.
        if (archive_name(prefix) && view.prefixes.contains(""))
            || !view.prefixes.insert(prefix.to_owned())
        {
            return Ok(());
        }
        let Some(snapshot) = self.archives.library(path)? else {
            return Ok(());
        };
        let mut archive = snapshot.archive;
        let container = if let Some(value) = self.manifests.get(path) {
            value.clone()
        } else {
            let bytes = manifest_bytes(&mut archive, target.release())?;
            let attributes = bytes
                .as_deref()
                .and_then(|raw| Manifest::parse(raw, target.release()).ok())
                .unwrap_or_default();
            let value = Arc::new(ContainerManifest {
                attributes: Arc::new(attributes),
                bytes,
            });
            self.manifests.insert(path.to_owned(), value.clone());
            value
        };
        for i in 0..archive.len() {
            let member = archive.by_index_data(i)?;
            let name = member.name()?.into_owned();
            let directory = name.ends_with('/') && name == prefix;
            if !(directory || archive_name(&name) && name.starts_with(prefix))
                || !view.members.insert(name.clone())
            {
                continue;
            }
            self.next_member += 1;
            let origin = format!("@external/nested/{}/{}", self.next_member, name);
            urls.push((priority, origin.clone()));
            let (mut unit, dependency) = if directory {
                let (entries, version_resources) =
                    index(&archive, u32::from(target.release()), false, |entry| {
                        entry.strip_prefix(&name)
                    })?;
                (
                    Unit {
                        path: String::new(),
                        index: Arc::new(UnitIndex {
                            boot_members: Default::default(),
                            entries,
                            version_resources,
                            manifest: Arc::clone(&container.attributes),
                        }),
                        scope: Scope::Dependency,
                        library: None,
                        malformed_jar_url: false,
                        archive_modified: 0,
                    },
                    Dependency::ExternalPrefix {
                        prefix: name,
                        archive: archive.clone(),
                    },
                )
            } else {
                if member.compression() != zip::CompressionMethod::Stored {
                    continue;
                }
                let bytes =
                    stored_member(&mut archive, i).with_context(|| format!("reading {origin}"))?;
                let Ok(library) = self.archives.open_bytes(bytes) else {
                    continue;
                };
                let Ok(inner) = library.into_loader_unit(target, true) else {
                    continue;
                };
                inner
            };
            unit.scope = Scope::Dependency;
            self.containers.insert(origin.clone(), container.clone());
            unit.path = origin;
            additions.push((priority, unit, dependency));
        }
        Ok(())
    }
}

// Boot only loads STORED members. Use the local-header offset from the ZIP
// reader, retaining the bounds and CRC checks of a complete entry read.
fn stored_member(archive: &mut Library, index: usize) -> Result<Bytes> {
    let data = archive.clone().into_inner().into_inner();
    let member = archive.by_index(index)?;
    ensure!(
        member.compression() == zip::CompressionMethod::Stored
            && member.size() == member.compressed_size(),
        "invalid stored ZIP member"
    );
    let start = usize::try_from(member.data_start().context("missing ZIP data offset")?)?;
    let length = usize::try_from(member.size())?;
    let end = start
        .checked_add(length)
        .filter(|end| *end <= data.len())
        .context("truncated stored ZIP member")?;
    let bytes = data.slice(start..end);
    ensure!(
        zlib_rs::crc32::crc32(0, &bytes) == member.crc32(),
        "invalid stored ZIP member checksum"
    );
    Ok(bytes)
}

impl<R: Read + Seek> BinaryArchive<R> {
    pub(crate) fn boot_container_versioned(&self, path: &str) -> bool {
        self.launch.containers.get(path).map_or_else(
            || multi_release(&self.units[0].manifest),
            |c| multi_release(&c.attributes),
        )
    }

    pub(crate) fn boot_directory_manifests(&mut self) -> Result<Vec<(String, Bytes)>> {
        let deployment = manifest_bytes(
            self.root.as_mut().context("missing root archive")?,
            self.release,
        )?;
        let mut result = Vec::new();
        for unit in &self.units {
            if !unit.path.ends_with('/') {
                continue;
            }
            let source = self
                .launch
                .containers
                .get(&unit.path)
                .map_or(&deployment, |c| &c.bytes);
            if let Some(bytes) = source {
                result.push((unit.path.clone(), bytes.clone()));
            }
        }
        Ok(result)
    }
}
