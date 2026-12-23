//! Deployment-scoped environment declarations, separate from public context parameters.
use super::*;
use crate::java::classfile::AnnotationValue;
use std::collections::BTreeMap;
type Settings = BTreeMap<String, String>;

#[derive(Default)]
pub(in crate::wasm) struct Environment {
    pub sources: BTreeMap<String, Settings>,
    pub entries: HashMap<String, Entry>,
    // Required references remain injection points even when they cannot
    // be exposed as bindings in the local naming context.
    pub unresolved: HashSet<String>,
    pub targets: HashMap<String, HashMap<String, String>>,
}

#[derive(Default, PartialEq)]
pub(in crate::wasm) struct Entry {
    pub ty: Option<String>,
    pub value: Option<String>,
    pub lookup: Option<String>,
    pub annotation_only: bool,
}

impl Environment {
    pub fn property(method: &str) -> Option<String> {
        let suffix = method.strip_prefix("set")?;
        let mut chars = suffix.chars();
        let first = chars.next()?;
        if first.is_uppercase() && chars.clone().next().is_some_and(char::is_uppercase) {
            return Some(suffix.into());
        }
        Some(first.to_lowercase().chain(chars).collect())
    }

    pub fn relative(name: &str) -> &str {
        name.strip_prefix("java:comp/env/").unwrap_or(name)
    }

    pub(super) fn read(layers: &[Layer<'_>], annotations: &DeploymentAnnotations) -> Result<Self> {
        let mut result = Self::default();
        let mut primary = HashSet::new();
        let mut direct_refs = Vec::new();
        for &(path, root) in layers {
            let mut seen = HashSet::new();
            for node in children(root, "data-source") {
                let name = Self::relative(&required(node, "name")?).to_owned();
                if name.is_empty() || !seen.insert(name.clone()) {
                    return Err(invalid(format!("invalid or duplicate data-source {name}")));
                }
                if path == DESCRIPTOR {
                    primary.insert(name.clone());
                }
                let mut settings = Settings::new();
                for child in node.children().filter(|c| c.is_element()) {
                    let key = child.view().get_name().to_owned();
                    match key.as_str() {
                        "name" | "description" => continue,
                        "property" => insert(
                            &mut settings,
                            &required(child, "name")?,
                            field(child, "value")?
                                .ok_or_else(|| invalid("missing property value"))?,
                            true,
                        )?,
                        _ => {
                            let mut camel = String::new();
                            let mut upper = false;
                            for ch in key.chars() {
                                if ch == '-' {
                                    upper = true;
                                } else if upper {
                                    camel.push(ch.to_ascii_uppercase());
                                    upper = false;
                                } else {
                                    camel.push(ch);
                                }
                            }
                            insert(&mut settings, &camel, text(child)?, false)?;
                        }
                    }
                }
                if let Some(previous) = result.sources.get(&name) {
                    if !primary.contains(&name) && previous != &settings {
                        return Err(invalid(format!("conflicting data-source {name}")));
                    }
                } else {
                    result.sources.insert(name, settings);
                }
            }
            let mut references = HashSet::new();
            for node in children(root, "env-entry").chain(children(root, "resource-ref")) {
                let resource = node.has_tag_name("resource-ref");
                let (key, ty) = if resource {
                    ("res-ref-name", "res-type")
                } else {
                    ("env-entry-name", "env-entry-type")
                };
                let name = Self::relative(&required(node, key)?).to_owned();
                if resource && (name.is_empty() || !references.insert(name.clone())) {
                    return Err(invalid(format!(
                        "invalid or duplicate resource-ref {name} in {path}"
                    )));
                }
                let lookup =
                    field(node, "lookup-name")?.map(|v| Self::relative(v.trim()).to_owned());
                if resource && (lookup.is_none() || lookup.as_ref() == Some(&name)) {
                    // The definition may come from a later fragment or annotation.
                    // A local reference to that definition is not a second binding.
                    direct_refs.push((name, node, lookup.is_some()));
                    continue;
                }
                if name.is_empty() || !seen.insert(name.clone()) {
                    return Err(invalid(format!(
                        "invalid or duplicate env-entry {name} in {path}"
                    )));
                }
                let entry = Entry {
                    annotation_only: false,
                    ty: field(node, ty)?.map(|v| v.trim().replace('.', "/")),
                    value: field(node, "env-entry-value")?,
                    lookup,
                };
                if entry.lookup.is_some() && entry.value.is_some() {
                    return Err(invalid(format!(
                        "env-entry {name} has both value and lookup-name"
                    )));
                }
                if path == DESCRIPTOR {
                    primary.insert(name.clone());
                }
                if let Some(previous) = result.entries.get(&name) {
                    if !primary.contains(&name) && previous != &entry {
                        return Err(invalid(format!("conflicting env-entry {name} in {path}")));
                    }
                } else {
                    result.entries.insert(name.clone(), entry);
                }
                result.add_targets(node, &name)?;
            }
        }
        let xml: HashSet<_> = result.sources.keys().cloned().collect();
        for annotation in &annotations.data_sources {
            let Some(AnnotationValue::String(units)) = annotation.elements.get("name") else {
                return Err(invalid("missing data-source name"));
            };
            let name = Self::relative(&decode(units)?).to_owned();
            if name.is_empty() {
                return Err(invalid("empty data-source name"));
            }
            if xml.contains(&name) {
                continue;
            }
            let mut settings = Settings::new();
            for (key, value) in &annotation.elements {
                match key.as_str() {
                    "name" | "description" => continue,
                    "properties" => {
                        let AnnotationValue::Array(properties) = value else {
                            return Err(invalid("invalid data-source properties"));
                        };
                        for property in properties {
                            let AnnotationValue::String(units) = property else {
                                return Err(invalid("invalid data-source property"));
                            };
                            let pair = decode(units)?;
                            let (k, v) = pair
                                .split_once('=')
                                .ok_or_else(|| invalid("invalid data-source property"))?;
                            insert(&mut settings, k, v.into(), true)?;
                        }
                    }
                    _ => insert(
                        &mut settings,
                        key,
                        match value {
                            AnnotationValue::String(s) => decode(s)?,
                            AnnotationValue::Integer(n) => n.to_string(),
                            AnnotationValue::Boolean(b) => b.to_string(),
                            _ => return Err(invalid("invalid data-source setting")),
                        },
                        false,
                    )?,
                }
            }
            if let Some(previous) = result.sources.insert(name.clone(), settings.clone())
                && previous != settings
            {
                return Err(invalid(format!("conflicting data-source {name}")));
            }
        }
        for (name, settings) in &result.sources {
            if !settings.contains_key("className") {
                return Err(invalid(format!(
                    "missing data-source class-name for {name}"
                )));
            }
            if result
                .entries
                .insert(
                    name.clone(),
                    Entry {
                        ty: Some("javax/sql/DataSource".into()),
                        ..Default::default()
                    },
                )
                .is_some()
            {
                return Err(invalid(format!("duplicate data-source binding {name}")));
            }
        }
        for (name, node, self_lookup) in direct_refs {
            if !result.sources.contains_key(&name) {
                if self_lookup {
                    return Err(invalid(format!("cyclic env-entry lookup for {name}")));
                }
                result.add_targets(node, &name)?;
                result.unresolved.insert(name);
                continue;
            }
            if let Some(ty) = field(node, "res-type")?
                && ty.trim().replace('.', "/") != "javax/sql/DataSource"
            {
                return Err(invalid(format!("incompatible resource-ref {name}")));
            }
            result.add_targets(node, &name)?;
        }
        // A configured descriptor entry takes precedence over @Resource.lookup.
        // An XML entry that only declares the type still needs the lookup.
        let mut aliases = BTreeMap::new();
        for (local, destination, ty) in &annotations.resource_lookups {
            let name = Self::relative(local);
            let target = Self::relative(destination);
            if name == target
                || result.sources.contains_key(name)
                || result
                    .entries
                    .get(name)
                    .is_some_and(|e| e.value.is_some() || e.lookup.is_some())
            {
                continue;
            }
            let entry = aliases.entry(name).or_insert_with(Entry::default);
            if let Some(previous) = entry.lookup.as_deref()
                && previous != target
            {
                return Err(invalid(format!("conflicting @Resource lookup for {name}")));
            }
            entry.lookup = Some(target.to_owned());
            if let Some(ty) = ty {
                if entry.ty.as_ref().is_some_and(|prior| prior != ty) {
                    return Err(invalid(format!("conflicting @Resource type for {name}")));
                }
                entry.ty = Some(ty.clone());
            }
        }
        for (name, alias) in aliases {
            let entry = result
                .entries
                .entry(name.to_owned())
                .or_insert_with(|| Entry {
                    annotation_only: true,
                    ..Default::default()
                });
            entry.lookup = alias.lookup;
            if entry.ty.is_none() {
                entry.ty = alias.ty;
            }
        }
        Ok(result)
    }

    fn add_targets(&mut self, node: Node<'_>, name: &str) -> Result<()> {
        for target in children(node, "injection-target") {
            let class = required(target, "injection-target-class")?.replace('.', "/");
            let property = required(target, "injection-target-name")?;
            let targets = self.targets.entry(class.clone()).or_default();
            if let Some(other) = targets.insert(property.clone(), name.to_owned())
                && other != name
            {
                return Err(invalid(format!(
                    "conflicting injection-target {class}.{property}"
                )));
            }
        }
        Ok(())
    }
}

fn decode(units: &[u16]) -> Result<String> {
    String::from_utf16(units).map_err(|_| invalid("invalid Unicode in data-source"))
}

fn insert(settings: &mut Settings, key: &str, value: String, custom: bool) -> Result<()> {
    // "Transactional" and "transactional" both select setTransactional.
    // Apply the same restrictions before generating any vendor setter calls.
    let key = key.trim();
    let canonical;
    let key = if custom && key.starts_with(|c: char| c.is_ascii_uppercase()) {
        canonical = Environment::property(&format!("set{key}"));
        canonical.as_deref().unwrap_or(key)
    } else {
        key
    };
    if key.is_empty() || custom && key == "className" {
        return Err(invalid("invalid data-source property name"));
    }
    match key {
        "className" if value.trim().replace('.', "/") == "javax/sql/XADataSource" => {
            return Err(invalid("XA data-source is unsupported"));
        }
        "transactional" if matches!(value.trim(), "false" | "0") => return Ok(()),
        "transactional" | "isolationLevel" | "initialPoolSize" | "minPoolSize" | "maxPoolSize"
        | "maxIdleTime" | "maxStatements" => {
            return Err(invalid(format!("unsupported data-source setting {key}")));
        }
        _ => {}
    }
    if settings.insert(key.into(), value).is_some() {
        return Err(invalid(format!("duplicate data-source setting {key}")));
    }
    Ok(())
}
