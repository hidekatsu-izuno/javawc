//! The two standard JSTL translation validators only need the source
//! scripting elements, request-time attributes and imported namespaces.
//! Collect these before lowering turns tags into synthetic scriptlets.
use super::super::{children, field, required, single_element};
use super::{Library, Page};
use crate::wasm::deployment_xml::Node;
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};

const OPTIONS: [&str; 4] = [
    "allowDeclarations",
    "allowScriptlets",
    "allowExpressions",
    "allowRTExpressions",
];

pub(super) enum Validator {
    ScriptFree([bool; 4]),
    Permitted(BTreeSet<String>),
}

impl Validator {
    pub(super) fn parse(root: Node<'_>) -> Result<Option<Self>> {
        let Some(node) = single_element(root, "validator")? else {
            return Ok(None);
        };
        let class = required(node, "validator-class")?;
        let Some(name) = class
            .strip_prefix("jakarta.servlet.jsp.jstl.tlv.")
            .or_else(|| class.strip_prefix("javax.servlet.jsp.jstl.tlv."))
        else {
            return Ok(None);
        };
        let mut params = BTreeMap::new();
        for param in children(node, "init-param") {
            let key = required(param, "param-name")?;
            let value = field(param, "param-value")?.context("missing validator param-value")?;
            params.insert(key, value);
        }
        Ok(match name {
            "ScriptFreeTLV" => Some(Self::ScriptFree(OPTIONS.map(|key| {
                params
                    .get(key)
                    .is_some_and(|value| value.trim().eq_ignore_ascii_case("true"))
            }))),
            "PermittedTaglibsTLV" => Some(Self::Permitted(
                params
                    .get("permittedTaglibs")
                    .context("PermittedTaglibsTLV requires permittedTaglibs")?
                    .split_ascii_whitespace()
                    .map(str::to_owned)
                    .collect(),
            )),
            _ => None,
        })
    }
}

#[derive(Default)]
pub(super) struct Source {
    imports: BTreeSet<String>,
    validators: BTreeMap<String, usize>,
    scripts: [Option<(String, usize)>; 4],
}

impl Source {
    // Classic taglib directives are represented on the synthetic jsp:root.
    pub(super) fn import(&mut self, uri: &str, library: Library) {
        let uri = if uri.starts_with('/') {
            format!("urn:jsptld:{uri}")
        } else {
            uri.to_owned()
        };
        self.bind(&uri, library);
        self.namespace(&uri);
    }

    pub(super) fn namespace(&mut self, uri: &str) {
        self.imports.insert(uri.to_owned());
    }

    pub(super) fn bind(&mut self, uri: &str, library: Library) {
        if let Library::Custom(id) = library {
            self.validators.insert(uri.to_owned(), id);
        }
    }

    pub(super) fn script(&mut self, kind: &str, path: &str, line: usize) {
        let index = match kind {
            "declaration" => 0,
            "scriptlet" => 1,
            "expression" => 2,
            _ => unreachable!(),
        };
        self.scripts[index].get_or_insert_with(|| (path.to_owned(), line));
    }

    pub(super) fn attributes<'a>(
        &mut self,
        values: impl Iterator<Item = &'a str>,
        xml: bool,
        path: &str,
        line: usize,
    ) {
        let (start, end) = if xml { ("%=", "%") } else { ("<%=", "%>") };
        if self.scripts[3].is_none()
            && values
                .into_iter()
                .any(|v| v.starts_with(start) && v.ends_with(end))
        {
            self.scripts[3] = Some((path.to_owned(), line));
        }
    }
}

impl Page<'_> {
    pub(super) fn validate_imports(&self, path: &str) -> Result<()> {
        for (uri, id) in &self.validation.validators {
            match self.catalog.validators.get(id) {
                Some(Validator::ScriptFree(allowed)) => {
                    for (i, location) in self.validation.scripts.iter().enumerate() {
                        if let Some((source, line)) = location {
                            ensure!(
                                allowed[i],
                                "{source}:{line}: ScriptFreeTLV ({uri}) requires {}=true",
                                OPTIONS[i]
                            );
                        }
                    }
                }
                Some(Validator::Permitted(allowed)) => {
                    for imported in &self.validation.imports {
                        ensure!(
                            imported == uri || allowed.contains(imported),
                            "{path}: PermittedTaglibsTLV ({uri}) disallows {imported}"
                        );
                    }
                }
                None => {}
            }
        }
        Ok(())
    }
}
