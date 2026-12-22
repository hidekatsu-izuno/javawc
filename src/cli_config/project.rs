//! Project settings shared by init, dependency resolution and CLI defaults.
mod builder;
mod incremental;
mod resolver;
pub(crate) use builder::{aot, build, compile_sources};

use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, Visitor},
};
use std::{
    collections::HashSet,
    env,
    ffi::OsString,
    fmt,
    fs::OpenOptions,
    io::Write,
    path::{Path, PathBuf},
    process::ExitCode,
};

const FILE: &str = "jwc.config.json";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Project {
    pub name: String,
    pub main_class: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Build {
    pub output_dir: Option<PathBuf>,
    pub targets: Option<Vec<Target>>,
    pub repositories: Option<Vec<String>>,
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Target {
    Compile,
    Jar,
    Wasm,
    #[serde(alias = "aot-cache")]
    Aot,
    Native,
}

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Scope {
    #[default]
    Compile,
    Provided,
    Runtime,
    Test,
}

#[derive(Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Dependency {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub scope: Scope,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub classifier: Option<String>,
    #[serde(default)]
    pub exclusions: Vec<String>,
    #[serde(default)]
    pub processors: Vec<String>,
}

// MapAccess preserves declaration order, including duplicate keys which a
// round trip through serde_json::Value would otherwise silently overwrite.
#[derive(Default)]
pub(super) struct Dependencies(pub Vec<(String, Dependency)>);

fn component(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
}

fn class_name(s: &str) -> bool {
    s.split('.').all(|part| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '$'))
    })
}

fn coordinate(s: &str) -> bool {
    s.split_once(':')
        .is_some_and(|(group, name)| group.split('.').all(component) && component(name))
}

fn exclusion(s: &str) -> bool {
    s.split_once(':').is_some_and(|(group, name)| {
        (group == "*" || group.split('.').all(component)) && (name == "*" || component(name))
    })
}

impl<'de> Deserialize<'de> for Dependencies {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Entries;
        impl<'de> Visitor<'de> for Entries {
            type Value = Dependencies;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object keyed by groupId:artifactId")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                use de::Error;
                #[derive(Deserialize)]
                #[serde(untagged)]
                enum Spec {
                    Version(String),
                    Detailed(Dependency),
                    Variants(Vec<Dependency>),
                }
                let mut keys = HashSet::new();
                let mut result = Dependencies::default();
                while let Some(key) = map.next_key::<String>()? {
                    if !coordinate(&key) || !keys.insert(key.clone()) {
                        return Err(M::Error::custom(format!(
                            "invalid or duplicate dependency {key}"
                        )));
                    }
                    let specs = match map.next_value::<Spec>()? {
                        Spec::Version(version) => vec![Dependency {
                            version,
                            ..Default::default()
                        }],
                        Spec::Detailed(d) => vec![d],
                        Spec::Variants(v) if !v.is_empty() => v,
                        _ => return Err(M::Error::custom(format!("empty dependency {key}"))),
                    };
                    let mut variants = HashSet::new();
                    for dep in specs {
                        let kind = dep.kind.as_deref().unwrap_or("jar");
                        if (!dep.version.is_empty() && dep.version.trim().is_empty())
                            || !dep.processors.iter().all(|name| class_name(name))
                            || !component(kind)
                            || dep.classifier.as_deref().is_some_and(|v| !component(v))
                            || !dep.exclusions.iter().all(|v| exclusion(v))
                            || !variants.insert((kind.to_owned(), dep.classifier.clone()))
                        {
                            return Err(M::Error::custom(format!(
                                "invalid or duplicate variant of {key}"
                            )));
                        }
                        result.0.push((key.clone(), dep));
                    }
                }
                Ok(result)
            }
        }
        deserializer.deserialize_map(Entries)
    }
}

fn create(dir: &Path) -> Result<(), String> {
    let name = dir
        .file_name()
        .and_then(|v| v.to_str())
        .filter(|v| component(v))
        .unwrap_or("app");
    let template = serde_json::json!({
        "project": { "name": name, "mainClass": "example.Main" },
        "dependencies": {},
        "devDependencies": {},
        "test": [],
        "compile": ["--release", "25", "-encoding", "UTF-8"],
        "jar": [],
        "wasm": [],
        "aot": [],
        "native": [],
        "build": { "outputDir": "build", "targets": ["aot"] }
    });
    let path = dir.join(FILE);
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    writeln!(output, "{template:#}").map_err(|e| format!("{}: {e}", path.display()))
}

pub(crate) fn init(mut args: impl Iterator<Item = OsString>) -> Result<ExitCode, String> {
    if let Some(arg) = args.next() {
        if arg == "--help" || arg == "-h" {
            return crate::show_help("Usage: javawc-cli init");
        }
        return Err("init does not accept arguments".into());
    }
    create(&env::current_dir().map_err(|e| e.to_string())?)?;
    println!("Created {FILE}. Set project.mainClass and dependencies before building.");
    Ok(ExitCode::SUCCESS)
}

pub(crate) struct TestLibraries {
    root: PathBuf,
    dependencies: Dependencies,
    management: Dependencies,
    repositories: Option<Vec<String>>,
    compile: Vec<OsString>,
    pub(crate) has_dev: bool,
}

impl TestLibraries {
    pub(super) fn new(
        file: &Path,
        mut dependencies: Dependencies,
        mut dev: Dependencies,
        management: Dependencies,
        repositories: Option<Vec<String>>,
        compile: Vec<OsString>,
    ) -> Result<Self, String> {
        let config = env::current_dir().map_err(|e| e.to_string())?.join(file);
        let root = config
            .parent()
            .ok_or("missing project directory")?
            .to_path_buf();
        // Annotation processors and compile-only annotations never participate
        // in Java execution, including a regenerated test module.
        dev.0
            .retain(|(_, d)| d.processors.is_empty() && d.scope != Scope::Provided);
        let has_dev = !dev.0.is_empty();
        for (_, dep) in &mut dev.0 {
            dep.scope = Scope::Runtime;
        }
        dependencies.0.extend(dev.0);
        Ok(Self {
            root,
            dependencies,
            management,
            repositories,
            compile,
            has_dev,
        })
    }

    pub(crate) fn resolve(self) -> anyhow::Result<Vec<PathBuf>> {
        Ok(resolver::resolve(
            &self.root,
            self.repositories,
            self.dependencies,
            &self.management,
            "jwc.test.lock",
            false,
            false,
        )?
        .runtime)
    }

    /// A prelinked module cannot gain new Java classes at run time. Regenerate
    /// in a private directory, including any split modules, for this run only.
    pub(crate) fn regenerate(
        mut self,
        module: &Path,
        keep_assertions: bool,
    ) -> Result<(tempfile::TempDir, PathBuf), String> {
        let jar = module.with_extension("jar");
        if !jar.is_file() {
            return Err(format!(
                "test with devDependencies requires {}. Build the project first",
                jar.display()
            ));
        }
        let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
        let output = temp
            .path()
            .join(module.file_name().ok_or("missing Wasm filename")?);
        let mut options = std::mem::take(&mut self.compile);
        if keep_assertions && !options.iter().any(|s| s == "--keep-assertions") {
            options.push("--keep-assertions".into());
        }
        options.extend([
            OsString::from("-o"),
            output.clone().into_os_string(),
            OsString::from("--"),
            jar.into_os_string(),
        ]);
        let libs = self.resolve().map_err(|e| format!("{e:#}"))?;
        let status = crate::compile_archive("compile", options.into_iter(), &libs)?;
        if status != ExitCode::SUCCESS {
            return Err("test Wasm compilation failed".into());
        }
        Ok((temp, output))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_creates_one_valid_project_and_never_truncates() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("sample");
        std::fs::create_dir(&root).unwrap();
        create(&root).unwrap();
        let file = root.join(FILE);
        let cfg: super::super::Config =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(cfg.project.unwrap().name, "sample");
        assert!(cfg.dependencies.0.is_empty());
        assert!(cfg.build.targets.unwrap() == [Target::Aot]);
        std::fs::write(&file, "keep").unwrap();
        assert!(create(&root).is_err());
        assert_eq!(std::fs::read_to_string(file).unwrap(), "keep");
    }

    #[test]
    fn preserves_declaration_order_and_classifier_variants() {
        let deps: Dependencies = serde_json::from_str(
            r#"{
            "z:a":"1",
            "a:b":[{"version":"2"},{"version":"3","classifier":"tests","scope":"test"}]
        }"#,
        )
        .unwrap();
        assert_eq!(deps.0.len(), 3);
        assert_eq!(deps.0[0].0, "z:a");
        assert_eq!(deps.0[2].1.classifier.as_deref(), Some("tests"));
        assert!(deps.0[2].1.scope == Scope::Test);
    }

    #[test]
    fn rejects_invalid_and_duplicate_coordinates() {
        for text in [
            r#"{"a:b":"1","a:b":"2"}"#,
            r#"{"a:b":[{"version":"1"},{"version":"2","type":"jar"}]}"#,
            r#"{"a:../b":"1"}"#,
            r#"{"a:b":{"version":"1","unknown":"foo"}}"#,
            r#"{"a:b":{"version":"1","scope":"invalid"}}"#,
            r#"{"a:b":[]}"#,
        ] {
            assert!(
                serde_json::from_str::<Dependencies>(text).is_err(),
                "{text}"
            );
        }
    }
}
