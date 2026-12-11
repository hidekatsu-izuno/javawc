//! Web library resources and fragment ordering for Servlet WARs.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    io::Cursor,
};

use roxmltree::{Document, Node};

use crate::wasm::{
    CompileError, Result,
    archive::{self, Archive, Resource},
};

use super::descriptor::{children, field, metadata_complete, single_element, text, web_document};

const FRAGMENT: &str = "META-INF/web-fragment.xml";
const LIB: &str = "WEB-INF/lib/";
pub(super) const WEB_RESOURCES: &str = "META-INF/resources/";

pub(super) fn web_resource_path(path: &str) -> bool {
    !path.split('/').any(|part| matches!(part, "" | "." | ".."))
        && !path.contains('\\')
        && !path.chars().any(char::is_control)
}

#[derive(Default)]
pub(super) struct Libraries {
    jars: Vec<Library>,
    included: Vec<usize>,
    ordered: bool,
}

pub(super) struct Library {
    pub(super) path: String,
    pub(super) archive: Archive,
    complete: bool,
}

impl Library {
    pub(super) fn fragment(&self) -> Option<&Resource> {
        self.archive
            .resources
            .iter()
            .find(|resource| resource.path == FRAGMENT)
    }
}

impl Libraries {
    pub(super) fn read(resources: &[Resource], release: u16) -> Result<Self> {
        let mut jars = Vec::new();
        for resource in resources {
            let Some(name) = resource.path.strip_prefix(LIB) else {
                continue;
            };
            if name.contains('/') || !name.ends_with(".jar") {
                continue;
            }
            let archive = archive::web_entries(Cursor::new(&resource.bytes), release)
                .map_err(|error| input(&resource.path, error))?;
            jars.push(Library {
                path: resource.path.clone(),
                archive,
                complete: false,
            });
        }

        let web = web_document(resources)?;
        let web = web.root_element();
        let absolute = single_element(web, "absolute-ordering")?;
        if absolute.is_some_and(|order| !order.children().any(|node| node.is_element())) {
            // No library can contribute pluggability metadata in this deployment.
            return Ok(Self {
                jars,
                included: Vec::new(),
                ordered: true,
            });
        }

        let mut names = Vec::new();
        let mut relative = Vec::new();
        for library in &mut jars {
            let Some(resource) = library.fragment() else {
                names.push(None);
                relative.push(None);
                continue;
            };
            let path = format!("{}!/{FRAGMENT}", library.path);
            let fragment = fragment_document(&path, &resource.bytes)?;
            let fragment = fragment.root_element();
            let fragment_complete =
                metadata_complete(fragment).map_err(|error| in_fragment(&path, error))?;
            names.push(
                field(fragment, "name")
                    .map_err(|error| in_fragment(&path, error))?
                    .map(|name| name.trim().to_owned()),
            );
            relative.push(if absolute.is_none() {
                ordering(fragment).map_err(|error| in_fragment(&path, error))?
            } else {
                None
            });
            library.complete = fragment_complete;
        }
        let included = if let Some(absolute) = absolute {
            absolute_order(absolute, &names)?
        } else {
            relative_order(&jars, &names, &relative)?
        };
        let ordered = absolute.is_some() || relative.iter().any(Option::is_some);
        Ok(Self {
            jars,
            included,
            ordered,
        })
    }

    pub(super) fn included(&self) -> impl Iterator<Item = &Library> {
        self.included.iter().map(|&index| &self.jars[index])
    }

    pub(super) fn ordered_names(&self) -> Option<Vec<String>> {
        self.ordered.then(|| {
            self.included()
                .map(|library| {
                    library
                        .path
                        .strip_prefix(LIB)
                        .expect("WEB-INF/lib archive")
                        .to_owned()
                })
                .collect()
        })
    }

    pub(super) fn annotation_libraries(&self) -> impl Iterator<Item = &str> {
        self.included()
            .filter(|library| !library.complete)
            .map(|library| library.path.as_str())
    }

    pub(super) fn classpath(&self) -> impl Iterator<Item = &Library> {
        self.included().chain(
            self.jars.iter().enumerate().filter_map(|(index, library)| {
                (!self.included.contains(&index)).then_some(library)
            }),
        )
    }
}

#[derive(Default)]
struct RelativeOrdering {
    before: Vec<String>,
    after: Vec<String>,
    group: i8,
}

fn ordering(fragment: Node<'_, '_>) -> Result<Option<RelativeOrdering>> {
    let Some(element) = single_element(fragment, "ordering")? else {
        return Ok(None);
    };
    let mut order = RelativeOrdering::default();
    for (tag, group, names) in [
        ("before", -1, &mut order.before),
        ("after", 1, &mut order.after),
    ] {
        if let Some(rule) = single_element(element, tag)? {
            for node in children(rule, "name") {
                names.push(text(node)?.trim().to_owned());
            }
            if single_element(rule, "others")?.is_some() {
                if order.group != 0 {
                    return Err(CompileError::Input(
                        "relative ordering puts the same fragment both before and after <others>"
                            .into(),
                    ));
                }
                order.group = group;
            }
        }
    }
    let has_dependencies = order.group != 0 || !order.before.is_empty() || !order.after.is_empty();
    Ok(has_dependencies.then_some(order))
}

fn absolute_order(element: Node<'_, '_>, names: &[Option<String>]) -> Result<Vec<usize>> {
    let mut explicit = HashSet::new();
    let mut entries = Vec::new();
    let mut others = false;
    for entry in element.children().filter(Node::is_element) {
        match entry.tag_name().name() {
            "name" => {
                let name = text(entry)?.trim().to_owned();
                if explicit.insert(name.clone()) {
                    entries.push(Some(name));
                }
            }
            "others" if !others => {
                others = true;
                entries.push(None);
            }
            _ => {
                return Err(input(
                    "WEB-INF/web.xml",
                    "invalid absolute-ordering element",
                ));
            }
        }
    }
    let mut order = Vec::new();
    for entry in entries {
        if let Some(name) = entry {
            if let Some(index) = names
                .iter()
                .position(|known| known.as_deref() == Some(name.as_str()))
            {
                order.push(index);
            }
        } else {
            order.extend(names.iter().enumerate().filter_map(|(index, name)| {
                (!name.as_ref().is_some_and(|name| explicit.contains(name))).then_some(index)
            }));
        }
    }
    Ok(order)
}

fn relative_order(
    jars: &[Library],
    names: &[Option<String>],
    rules: &[Option<RelativeOrdering>],
) -> Result<Vec<usize>> {
    let mut indices = HashMap::new();
    for (index, name) in names.iter().enumerate() {
        if let Some(name) = name
            && let Some(previous) = indices.insert(name, index)
        {
            return Err(input(
                &jars[index].path,
                format!(
                    "duplicate web fragment name {name:?} also declared by {}",
                    jars[previous].path
                ),
            ));
        }
    }
    let mut edges = vec![BTreeSet::new(); names.len()];
    let mut incoming = vec![0; names.len()];
    let mut groups: Vec<_> = rules
        .iter()
        .map(|rule| rule.as_ref().map_or(0, |order| order.group))
        .collect();
    for (i, rule) in rules
        .iter()
        .enumerate()
        .filter_map(|(i, rule)| rule.as_ref().map(|rule| (i, rule)))
    {
        for before in &rule.before {
            if let Some(&other) = indices.get(before)
                && edges[i].insert(other)
            {
                incoming[other] += 1;
            }
        }
        for after in &rule.after {
            if let Some(&other) = indices.get(after)
                && edges[other].insert(i)
            {
                incoming[i] += 1;
            }
        }
    }
    // Prerequisites of early libraries are early, and dependents of late libraries are late.
    let mut changed = true;
    while changed {
        changed = false;
        for (before, next) in edges.iter().enumerate() {
            for &after in next {
                if groups[before] > groups[after] {
                    if groups[before] == 1 && groups[after] == -1 {
                        return Err(input(
                            &jars[before].path,
                            format!(
                                "conflicting relative web fragment order with {}",
                                jars[after].path
                            ),
                        ));
                    }
                    if groups[before] == 1 {
                        groups[after] = 1;
                    } else {
                        groups[before] = -1;
                    }
                    changed = true;
                }
            }
        }
    }
    let mut ready: BTreeSet<_> = incoming
        .iter()
        .enumerate()
        .filter_map(|(i, &count)| (count == 0).then_some((groups[i], i)))
        .collect();
    let mut order = Vec::new();
    while let Some((_, current)) = ready.pop_first() {
        order.push(current);
        for &next in &edges[current] {
            incoming[next] -= 1;
            if incoming[next] == 0 {
                ready.insert((groups[next], next));
            }
        }
    }
    if order.len() != jars.len() {
        let remaining = jars
            .iter()
            .zip(incoming)
            .filter_map(|(jar, count)| (count != 0).then_some(jar.path.as_str()))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(input(
            "web-fragment.xml",
            format!("circular relative ordering involving {remaining}"),
        ));
    }
    Ok(order)
}

pub(super) fn fragment_document<'a>(path: &str, bytes: &'a [u8]) -> Result<Document<'a>> {
    let xml = std::str::from_utf8(bytes).map_err(|error| input(path, error))?;
    let document = Document::parse(xml).map_err(|error| input(path, error))?;
    if !document.root_element().has_tag_name("web-fragment") {
        return Err(input(path, "expected a web-fragment element"));
    }
    Ok(document)
}

pub(super) fn input(path: &str, error: impl std::fmt::Display) -> CompileError {
    CompileError::Input(format!("{path}: {error}"))
}

pub(super) fn in_fragment(path: &str, error: CompileError) -> CompileError {
    match error {
        CompileError::Input(message) => input(
            path,
            message
                .strip_prefix("WEB-INF/web.xml: ")
                .unwrap_or(&message),
        ),
    }
}
