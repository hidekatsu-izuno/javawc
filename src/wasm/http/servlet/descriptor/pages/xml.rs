//! JSP documents carry tag library bindings on XML elements. Use the same
//! tag tree and bytecode generation as classic JSP, with lexical bindings.
use super::{Library, Page};
use crate::wasm::deployment_xml::{Document, Node};
use anyhow::{Context, Result, bail, ensure};
use std::collections::BTreeMap;

fn ignorable(node: Node<'_>) -> bool {
    node.view().get_type() == fastxml::NodeType::Comment
        || (node.is_text()
            && node
                .view()
                .get_content()
                .unwrap_or_default()
                .trim()
                .is_empty())
}

fn jsp_namespace(uri: &str) -> bool {
    matches!(
        uri,
        "http://java.sun.com/JSP/Page" | "jakarta.tags.jsp" | "https://jakarta.ee/xml/ns/jakartaee"
    )
}

#[derive(Default)]
pub(super) struct Output {
    implicit_declaration: bool,
    omit: Option<bool>,
    doctype: Option<String>,
}

impl Output {
    fn configure(&mut self, mut attrs: BTreeMap<&str, &str>) -> Result<()> {
        if let Some(value) = attrs.remove("omit-xml-declaration") {
            let omit = match value {
                "yes" | "true" => true,
                "no" | "false" => false,
                _ => bail!("invalid omit-xml-declaration"),
            };
            ensure!(
                self.omit.is_none_or(|old| old == omit),
                "conflicting omit-xml-declaration"
            );
            self.omit = Some(omit);
        }
        if !attrs.is_empty() {
            let root = attrs
                .remove("doctype-root-element")
                .context("missing doctype-root-element")?;
            let system = attrs
                .remove("doctype-system")
                .context("missing doctype-system")?;
            let kind = match attrs.remove("doctype-public") {
                Some(id) => format!(r#"PUBLIC "{id}""#),
                None => "SYSTEM".into(),
            };
            ensure!(attrs.is_empty(), "unsupported jsp:output attribute");
            let decl = format!("<!DOCTYPE {root} {kind} \"{system}\">\n");
            ensure!(
                self.doctype.as_ref().is_none_or(|old| *old == decl),
                "conflicting jsp:output doctype"
            );
            self.doctype = Some(decl);
        }
        Ok(())
    }

    pub(super) fn header(self, content: &str) -> Option<String> {
        if self.omit.unwrap_or(!self.implicit_declaration) {
            return self.doctype;
        }
        let encoding = content
            .split(';')
            .skip(1)
            .filter_map(|p| p.split_once('='))
            .find(|(key, _)| key.trim().eq_ignore_ascii_case("charset"))
            .map(|(_, v)| v.trim().trim_matches('"'))
            .unwrap_or("UTF-8");
        Some(format!(
            "<?xml version=\"1.0\" encoding=\"{encoding}\"?>\n{}",
            self.doctype.unwrap_or_default()
        ))
    }
}

impl Page<'_> {
    pub(super) fn xml(&mut self, text: &str, path: &str, primary: bool) -> Result<()> {
        let doc = Document::parse(text).with_context(|| format!("{path}: invalid JSP document"))?;
        let root = doc.root_element();
        let wrapped = root.has_tag_name("root")
            && jsp_namespace(&root.view().get_namespace_uri().unwrap_or_default());
        if primary {
            self.content_type.get_or_insert_with(|| "text/xml".into());
            self.xml_output.implicit_declaration = !wrapped;
        }
        self.with_namespaces(root, |page| {
            if wrapped {
                page.xml_children(root, path, 0)
            } else {
                page.xml_element(root, path, root.view().line().unwrap_or(1), 0)
            }
        })
    }

    // Only save prefixes redeclared on this element. An unrelated namespace
    // may also shadow an inherited Functions prefix.
    fn with_namespaces<T>(
        &mut self,
        node: Node<'_>,
        apply: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let mut saved = vec![];
        for ns in node.view().get_namespace_declarations() {
            let prefix = ns.get_prefix();
            let old = match self.library(ns.get_href())? {
                Some(lib) => self.libraries.insert(prefix.to_owned(), lib),
                None => self.libraries.remove(prefix),
            };
            saved.push((prefix.to_owned(), old));
        }
        let result = apply(self);
        for (prefix, old) in saved.into_iter().rev() {
            if let Some(old) = old {
                self.libraries.insert(prefix, old);
            } else {
                self.libraries.remove(&prefix);
            }
        }
        result
    }

    fn xml_children(&mut self, parent: Node<'_>, path: &str, depth: usize) -> Result<()> {
        for node in parent.children() {
            if ignorable(node) {
                continue;
            }
            let mut line = node.view().line().unwrap_or(1);
            if node.is_text() {
                self.text(&node.view().get_content().unwrap_or_default(), &mut line)
                    .with_context(|| format!("{path}:{line}"))?;
                continue;
            }
            self.with_namespaces(node, |page| page.xml_element(node, path, line, depth + 1))
                .with_context(|| format!("{path}:{line}"))?;
        }
        Ok(())
    }

    fn xml_element(&mut self, node: Node<'_>, path: &str, line: usize, depth: usize) -> Result<()> {
        ensure!(depth <= 128, "too many nested JSP XML elements");
        ensure!(node.is_element(), "unexpected JSP XML node");
        let view = node.view();
        let uri = view.get_namespace_uri().unwrap_or_default();
        if !jsp_namespace(&uri) && self.library(&uri)?.is_none() {
            ensure!(
                !uri.starts_with("urn:jsptagdir:")
                    && !uri.starts_with("urn:jsptld:")
                    && !uri.starts_with("jakarta.tags.")
                    && !uri.starts_with("http://java.sun.com/jsp/jstl/"),
                "unsupported tag library {uri}"
            );
            return self.markup(node, path, line, depth);
        }
        let name = view.get_name();
        let attributes = view.get_attributes();
        let attrs: BTreeMap<&str, &str> = attributes
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        if let Some(
            lib @ (Library::Core
            | Library::Formatting
            | Library::Xml
            | Library::Sql
            | Library::Custom(_)),
        ) = self.library(&uri)?
        {
            let tag = view.qname();
            let ordered = attributes
                .iter()
                .rev()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            self.open_tag(lib, tag.clone(), &name, ordered, path, line)?;
            self.xml_children(node, path, depth)?;
            return self.close_tag(&tag);
        }
        ensure!(
            jsp_namespace(&uri),
            "unsupported JSP element {}",
            view.qname()
        );
        if matches!(
            name.as_str(),
            "element"
                | "attribute"
                | "body"
                | "doBody"
                | "invoke"
                | "useBean"
                | "getProperty"
                | "setProperty"
                | "include"
                | "forward"
                | "param"
        ) {
            let tag = view.qname();
            let ordered = attributes
                .iter()
                .rev()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            self.open_action(tag.clone(), &name, ordered, path, line, true)?;
            self.xml_children(node, path, depth)?;
            return self.close_tag(&tag);
        }
        if matches!(name.as_str(), "declaration" | "scriptlet" | "expression") {
            ensure!(
                attrs.is_empty() && node.children().all(|n| n.is_text() || ignorable(n)),
                "invalid JSP scripting element"
            );
            self.script(&name, &view.get_content().unwrap_or_default())?;
        } else if let Some(kind) = name.strip_prefix("directive.") {
            self.directive(kind, attrs)?;
        } else if name == "output" {
            ensure!(node.children().all(ignorable), "unexpected jsp:output body");
            self.xml_output.configure(attrs)?;
        } else if name == "text" {
            for child in node.children() {
                if child.view().get_type() == fastxml::NodeType::Comment {
                    continue;
                }
                ensure!(child.is_text(), "unexpected element inside jsp:text");
                let mut line = child.view().line().unwrap_or(line);
                let text = child.view().get_content().unwrap_or_default();
                if text.trim().is_empty() {
                    self.literal(&text);
                } else {
                    self.text(&text, &mut line)?;
                }
            }
        } else {
            bail!("unsupported JSP element {name}");
        }
        Ok(())
    }

    // Jasper emits local namespace declarations first, then ordinary
    // attributes, each in reverse source order. Only static fragments
    // are XML-quoted. EL results have the same semantics as in body text.
    fn markup(&mut self, node: Node<'_>, path: &str, mut line: usize, depth: usize) -> Result<()> {
        let view = node.view().into_node();
        let tag = view.qname();
        self.literal("<");
        self.literal(&tag);
        for ns in view.get_namespace_declarations().into_iter().rev() {
            if jsp_namespace(ns.get_href()) || self.library(ns.get_href())?.is_some() {
                continue;
            }
            self.literal(" xmlns");
            if !ns.get_prefix().is_empty() {
                self.literal(":");
                self.literal(ns.get_prefix());
            }
            self.literal("=\"");
            self.quoted_fragment(ns.get_href());
            self.literal("\"");
        }
        for (key, value) in view.get_attributes().into_iter().rev() {
            self.literal(" ");
            if !key.contains(':')
                && let Some((prefix, _)) = view.get_attribute_ns_info(&key)
            {
                self.literal(&prefix);
                self.literal(":");
            }
            self.literal(&key);
            self.literal("=\"");
            self.template(&value, &mut line, Self::quoted_fragment)?;
            self.literal("\"");
        }
        if node
            .children()
            .all(|child| child.is_text() && ignorable(child))
        {
            self.literal("/>");
        } else {
            self.literal(">");
            self.xml_children(node, path, depth)?;
            self.literal("</");
            self.literal(&tag);
            self.literal(">");
        }
        Ok(())
    }

    fn quoted_fragment(&mut self, text: &str) {
        let mut quoted = String::with_capacity(text.len());
        for ch in text.chars() {
            match ch {
                '&' => quoted.push_str("&amp;"),
                '<' => quoted.push_str("&lt;"),
                '>' => quoted.push_str("&gt;"),
                '"' => quoted.push_str("&quot;"),
                '\'' => quoted.push_str("&apos;"),
                _ => quoted.push(ch),
            }
        }
        self.literal(&quoted);
    }
}
