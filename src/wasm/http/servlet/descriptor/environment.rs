//! Deployment-scoped environment declarations, separate from public context parameters.
use super::*;

#[derive(Default)]
pub(in crate::wasm) struct Environment {
    pub entries: HashMap<String, Entry>,
    pub targets: HashMap<String, HashMap<String, String>>,
}

#[derive(Default, PartialEq)]
pub(in crate::wasm) struct Entry {
    pub ty: Option<String>,
    pub value: Option<String>,
    pub lookup: Option<String>,
}

impl Environment {
    pub fn relative(name: &str) -> &str {
        name.strip_prefix("java:comp/env/").unwrap_or(name)
    }

    pub(super) fn read(layers: &[Layer<'_>]) -> Result<Self> {
        let mut result = Self::default();
        let mut primary = HashSet::new();
        for &(path, root) in layers {
            let mut seen = HashSet::new();
            for node in children(root, "env-entry") {
                let name = Self::relative(&required(node, "env-entry-name")?).to_owned();
                if name.is_empty() || !seen.insert(name.clone()) {
                    return Err(invalid(format!(
                        "invalid or duplicate env-entry {name} in {path}"
                    )));
                }
                let entry = Entry {
                    ty: field(node, "env-entry-type")?.map(|v| v.trim().replace('.', "/")),
                    value: field(node, "env-entry-value")?,
                    lookup: field(node, "lookup-name")?
                        .map(|v| Self::relative(v.trim()).to_owned()),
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
                for target in children(node, "injection-target") {
                    let class = required(target, "injection-target-class")?.replace('.', "/");
                    let property = required(target, "injection-target-name")?;
                    let targets = result.targets.entry(class.clone()).or_default();
                    if let Some(other) = targets.insert(property.clone(), name.clone())
                        && other != name
                    {
                        return Err(invalid(format!(
                            "conflicting injection-target {class}.{property}"
                        )));
                    }
                }
            }
        }
        Ok(result)
    }
}
