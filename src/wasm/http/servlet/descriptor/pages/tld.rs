//! Resolve local function descriptors during WAR translation. A library URI
//! is an identifier. Resolution never opens a host file or a network URL.
use super::super::super::java_identifier;
use super::super::{boolean_field, children, field, required};
use super::{Library, Page, Value};
use crate::java::compiler::emit::jsp::{ActionValue, CustomTag, Part};
use crate::{java::compiler::emit::jsp::TagFunction, wasm::deployment_xml::Document};
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Catalog {
    paths: BTreeMap<String, usize>,
    pub(super) validators: BTreeMap<usize, super::validation::Validator>,
    pub(super) tag_files: BTreeMap<usize, BTreeMap<String, String>>,
    pub(super) directories: BTreeMap<usize, String>,
    discovered: Option<BTreeMap<String, String>>,
    tags: Vec<BTreeMap<String, Handler>>,
    used: BTreeMap<String, (bool, bool)>,
    resolved: BTreeMap<String, (bool, bool)>,
    pub(super) classic: BTreeSet<String>,
    pub(super) id_consumers: BTreeSet<String>,
    functions: Vec<BTreeMap<String, Definition>>,
}

struct Handler {
    class: String,
    body: String,
    attributes: Vec<Attribute>,
    dynamic: bool,
}
struct Attribute {
    name: String,
    kind: String,
    required: bool,
    expressions: bool,
}

struct Definition {
    owner: String,
    signature: String,
}

impl Catalog {
    pub(super) fn accepts_script_attribute(&self, library: usize, kind: &str, name: &str) -> bool {
        let Some(tag) = self.tags.get(library).and_then(|tags| tags.get(kind)) else {
            // Tag files validate their own fragment and rtexprvalue directives
            // after the complete caller attribute has been parsed.
            return self.directories.contains_key(&library)
                || self.tag_files.get(&library).is_some_and(|files| files.contains_key(kind));
        };
        match tag.attributes.iter().find(|attr| attr.name == name) {
            Some(attr) => attr.expressions && attr.kind != super::tag_file::FRAGMENT,
            None => tag.dynamic,
        }
    }

    pub(super) fn raw_body(&self, library: usize, kind: &str) -> bool {
        self.tags.get(library).and_then(|tags| tags.get(kind))
            .is_some_and(|tag| tag.body.trim() == "tagdependent")
    }

    pub(super) fn accepts_script(&self, library: usize, kind: &str) -> bool {
        self.tags
            .get(library)
            .and_then(|tags| tags.get(kind))
            .is_some_and(|tag| matches!(tag.body.trim(), "JSP" | ""))
    }

    pub(super) fn directory(&mut self, dir: &str) -> Library {
        if let Some((&id, _)) = self
            .directories
            .iter()
            .find(|(_, path)| path.as_str() == dir)
        {
            return Library::Custom(id);
        }
        let id = self.functions.len();
        self.functions.push(Default::default());
        self.tags.push(Default::default());
        self.directories.insert(id, dir.into());
        Library::Custom(id)
    }

    pub(super) fn call(&self, id: usize, name: &str, args: Vec<Value>) -> Result<Value> {
        let def = self.functions[id]
            .get(name)
            .with_context(|| format!("unknown TLD function {name}"))?;
        let (head, params) = def
            .signature
            .strip_suffix(')')
            .and_then(|s| s.split_once('('))
            .with_context(|| format!("invalid TLD signature for {name}"))?;
        let (result, method) = head
            .trim()
            .rsplit_once(char::is_whitespace)
            .with_context(|| format!("invalid TLD signature for {name}"))?;
        ensure!(
            java_identifier(method) && def.owner.split('.').all(java_identifier),
            "invalid TLD function target for {name}"
        );
        TagFunction::new(&def.owner, method, params, result)?.call(args)
    }
}

// Index only URI declarations. Parse the tag and function definitions
// when selected. Keep WAR precedence and the deployment's library order.
fn discover(
    web: &super::web::Resources,
    libraries: &super::super::Libraries,
) -> BTreeMap<String, String> {
    let mut result = BTreeMap::new();
    let mut record = |path: String, bytes: &[u8]| {
        let Ok(text) = std::str::from_utf8(bytes) else {
            return;
        };
        let Ok(doc) = Document::parse(text) else {
            return;
        };
        let root = doc.root_element();
        if root.has_tag_name("taglib")
            && let Ok(Some(uri)) = field(root, "uri")
            && !uri.trim().is_empty()
        {
            result.entry(uri.trim().to_owned()).or_insert(path);
        }
    };
    for (path, file) in &web.files {
        if path.starts_with("/WEB-INF/")
            && path.ends_with(".tld")
            && !["/WEB-INF/classes/", "/WEB-INF/lib/", "/WEB-INF/tags/"]
                .iter()
                .any(|dir| path.starts_with(dir))
        {
            record(path.clone(), &file.bytes);
        }
    }
    for library in libraries.included() {
        for resource in &library.archive.resources {
            if resource.path.starts_with("META-INF/")
                && resource.path.ends_with(".tld")
                && !resource.path.starts_with("META-INF/tags/")
                && super::super::fragments::web_resource_path(&resource.path)
            {
                record(
                    format!("/{}!/{}", library.path, resource.path),
                    &resource.bytes,
                );
            }
        }
    }
    result
}

impl Page<'_> {
    pub(super) fn library(&mut self, uri: &str) -> Result<Option<Library>> {
        if let Some(dir) = uri.strip_prefix("urn:jsptagdir:") {
            return self.directory(dir).map(Some);
        }
        if let Some(lib) = Library::from_uri(uri) {
            return Ok(Some(lib));
        }
        let path = if let Some((_, mapped)) = self.config.taglibs.iter().find(|(key, _)| key == uri)
        {
            if mapped.starts_with('/') {
                mapped.clone()
            } else {
                format!("/WEB-INF/{mapped}")
            }
        } else {
            let location = uri.strip_prefix("urn:jsptld:").unwrap_or(uri);
            if location.starts_with('/')
                && (location.ends_with(".tld") || location.ends_with(".jar"))
            {
                location.to_owned()
            } else {
                let discovered = self
                    .catalog
                    .discovered
                    .get_or_insert_with(|| discover(self.web, self.tag_libraries));
                let Some(path) = discovered.get(location) else {
                    return Ok(None);
                };
                path.clone()
            }
        };
        let path = if path.ends_with(".jar") {
            format!("{path}!/META-INF/taglib.tld")
        } else {
            path
        };
        if let Some(&id) = self.catalog.paths.get(&path) {
            return Ok(Some(Library::Custom(id)));
        }
        let bytes: &[u8] =
            if let Some((jar, member)) = path.trim_start_matches('/').split_once("!/") {
                ensure!(
                    member.starts_with("META-INF/")
                        && member.ends_with(".tld")
                        && super::super::fragments::web_resource_path(member),
                    "invalid JSP tag library {path}"
                );
                self.tag_libraries
                    .included()
                    .find(|lib| lib.path == jar)
                    .and_then(|lib| lib.archive.resources.iter().find(|res| res.path == member))
                    .map(|res| res.bytes.as_slice())
            } else {
                self.web.files.get(&path).map(|file| &file.bytes[..])
            }
            .with_context(|| format!("missing JSP tag library {path}"))?;
        let doc = Document::parse(std::str::from_utf8(bytes)?)
            .with_context(|| format!("invalid JSP tag library {path}"))?;
        let root = doc.root_element();
        ensure!(root.has_tag_name("taglib"), "expected taglib in {path}");
        let mut functions = BTreeMap::new();
        for node in children(root, "function") {
            let name = required(node, "name")?;
            let def = Definition {
                owner: required(node, "function-class")?,
                signature: required(node, "function-signature")?,
            };
            ensure!(
                functions.insert(name.clone(), def).is_none(),
                "duplicate TLD function {name} in {path}"
            );
        }
        let mut tags = BTreeMap::new();
        for node in children(root, "tag") {
            let name = required(node, "name")?;
            let mut attributes = Vec::new();
            for attr in children(node, "attribute") {
                let fragment = boolean_field(attr, "fragment")?.unwrap_or(false);
                attributes.push(Attribute {
                    name: required(attr, "name")?,
                    kind: if fragment {
                        super::tag_file::FRAGMENT.into()
                    } else {
                        field(attr, "type")?.unwrap_or_else(|| "java.lang.String".into())
                    },
                    required: boolean_field(attr, "required")?.unwrap_or(false),
                    expressions: fragment || boolean_field(attr, "rtexprvalue")?.unwrap_or(false),
                });
            }
            let definition = Handler {
                class: required(node, "tag-class")?,
                body: field(node, "body-content")?.unwrap_or_default(),
                attributes,
                dynamic: boolean_field(node, "dynamic-attributes")?.unwrap_or(false),
            };
            ensure!(
                tags.insert(name.clone(), definition).is_none(),
                "duplicate TLD tag {name} in {path}"
            );
        }
        let id = self.catalog.functions.len();
        let jar = path.split_once("!/").map(|(jar, _)| jar);
        for node in children(root, "tag-file") {
            let name = required(node, "name")?;
            let member = required(node, "path")?;
            let prefix = if jar.is_some() {
                "/META-INF/tags/"
            } else {
                "/WEB-INF/tags/"
            };
            ensure!(
                member.starts_with(prefix)
                    && (member.ends_with(".tag") || member.ends_with(".tagx"))
                    && super::super::fragments::web_resource_path(&member[1..]),
                "invalid tag file path {member}"
            );
            let location = if let Some(jar) = jar {
                format!("{jar}!{member}")
            } else {
                member
            };
            ensure!(
                !tags.contains_key(&name)
                    && self
                        .catalog
                        .tag_files
                        .entry(id)
                        .or_default()
                        .insert(name.clone(), location)
                        .is_none(),
                "duplicate TLD tag {name} in {path}"
            );
        }
        if let Some(validator) = super::validation::Validator::parse(root)
            .with_context(|| format!("invalid validator in {path}"))?
        {
            self.catalog.validators.insert(id, validator);
        }
        self.catalog.tags.push(tags);
        self.catalog.functions.push(functions);
        self.catalog.paths.insert(path, id);
        Ok(Some(Library::Custom(id)))
    }
}

impl Page<'_> {
    pub(super) fn custom_tag(
        &mut self,
        id: usize,
        kind: &str,
        attrs: indexmap::IndexMap<String, ActionValue>,
        mut namespaces: BTreeMap<String, String>,
    ) -> Result<(CustomTag, bool)> {
        let def = self.catalog.tags[id]
            .get(kind)
            .with_context(|| format!("unknown TLD tag {kind}"))?;
        ensure!(
            matches!(def.body.trim(), "empty" | "scriptless" | "tagdependent" | "JSP" | ""),
            "unsupported body-content for {kind}"
        );
        ensure!(
            def.class.split('.').all(java_identifier),
            "invalid tag class for {kind}"
        );
        for attr in &def.attributes {
            ensure!(
                !attr.required || attrs.contains_key(attr.name.as_str()),
                "missing {kind} attribute {}",
                attr.name
            );
        }
        // Evaluate attribute expressions in page order, including side effects.
        let mut values = vec![];
        for (name, value) in attrs {
            let attr = def.attributes.iter().find(|attr| attr.name == name);
            let fragment = attr.is_some_and(|a| a.kind == super::tag_file::FRAGMENT);
            ensure!(
                !fragment || matches!(&value, ActionValue::Body(_)),
                "fragment {name} requires jsp:attribute"
            );
            let value = match value {
                ActionValue::Body(parts)
                    if !fragment && parts.iter().all(|p| matches!(p, Part::Text(_))) =>
                {
                    let mut text = String::new();
                    for part in parts {
                        if let Part::Text(s) = part {
                            text.push_str(&s);
                        }
                    }
                    if text.len() <= 30000 {
                        ActionValue::Direct(Value::Literal(text))
                    } else {
                        ActionValue::Body(vec![Part::Text(text)])
                    }
                }
                other => other,
            };
            let Some(attr) = attr else {
                ensure!(def.dynamic, "unsupported {kind} attribute {name}");
                let uri = namespaces.remove(&name);
                let local = match name.split_once(':') {
                    Some((_, local)) => local.to_owned(),
                    None => name,
                };
                values.push((local, None, uri, value));
                continue;
            };
            ensure!(
                java_identifier(&attr.name),
                "invalid {kind} attribute {}",
                attr.name
            );
            ensure!(
                attr.expressions || matches!(value, ActionValue::Direct(Value::Literal(_))),
                "expected static {kind} attribute {}",
                attr.name
            );
            values.push((attr.name.clone(), Some(attr.kind.clone()), None, value));
        }
        self.custom_tags = true;
        let requirements = self
            .catalog
            .used
            .entry(def.class.replace('.', "/"))
            .or_default();
        requirements.0 |= def.dynamic;
        requirements.1 |= matches!(def.body.trim(), "JSP" | "");
        Ok((
            CustomTag::new(&def.class, values)?,
            def.body.trim() == "empty",
        ))
    }
}

impl Catalog {
    // Resolve the handler hierarchy only if a page actually selected a tag.
    pub(super) fn validate<R: std::io::Read + std::io::Seek>(
        &mut self,
        archive: &mut super::BinaryArchive<R>,
    ) -> Result<()> {
        use crate::java::classfile::{ABSTRACT, ClassFile, PUBLIC};
        if self.used.is_empty() {
            return Ok(());
        }
        let index = archive.class_index();
        for (handler, (needs_dynamic, jsp)) in std::mem::take(&mut self.used) {
            let (classic, dynamic) = if let Some(&cached) = self.resolved.get(&handler) {
                cached
            } else {
                let mut todo = vec![handler.clone()];
                let mut seen = BTreeSet::new();
                let mut simple = false;
                let mut classic = false;
                let mut dynamic = false;
                while let Some(name) = todo.pop() {
                    if !seen.insert(name.clone()) {
                        continue;
                    }
                    if matches!(
                        name.as_str(),
                        "jakarta/servlet/jsp/jstl/core/LoopTagSupport"
                            | "javax/servlet/jsp/jstl/core/LoopTagSupport"
                            | "jakarta/servlet/jsp/jstl/core/ConditionalTagSupport"
                            | "javax/servlet/jsp/jstl/core/ConditionalTagSupport"
                            | "jakarta/servlet/jsp/jstl/core/LoopTag"
                            | "javax/servlet/jsp/jstl/core/LoopTag"
                    ) {
                        classic = true;
                        continue;
                    }
                    match name
                        .strip_prefix("jakarta/servlet/jsp/tagext/")
                        .or_else(|| name.strip_prefix("javax/servlet/jsp/tagext/"))
                    {
                        Some("JspIdConsumer") => {
                            self.id_consumers.insert(handler.clone());
                            continue;
                        }
                        Some("SimpleTag" | "SimpleTagSupport") => {
                            simple = true;
                            continue;
                        }
                        Some(
                            "Tag" | "TagSupport" | "BodyTag" | "BodyTagSupport" | "IterationTag",
                        ) => {
                            classic = true;
                            continue;
                        }
                        Some("DynamicAttributes") => {
                            dynamic = true;
                            continue;
                        }
                        _ => (),
                    }
                    let Some(&(unit, entry)) = index.candidates(&name).first() else {
                        continue;
                    };
                    let bytes = archive.read_entry(unit, entry)?;
                    let (class, _) = ClassFile::read_model(&bytes)?;
                    if name == handler {
                        ensure!(
                            class.access & (PUBLIC | ABSTRACT) == PUBLIC,
                            "expected public concrete tag {handler}"
                        );
                    }
                    todo.extend(class.interfaces);
                    todo.extend(class.super_class);
                }
                ensure!(
                    simple ^ classic,
                    "expected a SimpleTag or classic Tag handler {handler}"
                );
                self.resolved.insert(handler.clone(), (classic, dynamic));
                (classic, dynamic)
            };
            ensure!(
                !jsp || classic,
                "SimpleTag cannot use JSP body-content for {handler}"
            );
            ensure!(
                !needs_dynamic || dynamic,
                "expected DynamicAttributes handler {handler}"
            );
            if classic {
                self.classic.insert(handler);
            }
        }
        Ok(())
    }
}
