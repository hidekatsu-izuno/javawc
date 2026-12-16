//! Translate the effective WAR resource tree before servlet linkage.
use super::{BinaryArchive, Deployment, JspConfig, Registration, archive_runtime, web};
use crate::java::compiler::emit::jsp::{Part, Value, servlet};
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::BTreeMap,
    io::{Read, Seek},
};

mod conditional;

pub(super) fn translate<R: Read + Seek>(
    archive: &mut BinaryArchive<R>,
    deployment: &mut Deployment,
    web: &mut web::Resources,
    classes: &mut BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    let mut pages = BTreeMap::<String, Vec<usize>>::new();
    for (index, registration) in deployment.servlets.iter().enumerate() {
        if let Some(path) = registration.class.strip_prefix("jsp:") {
            pages.entry(path.to_owned()).or_default().push(index);
        }
    }
    for path in web.files.keys() {
        if path.starts_with("/WEB-INF/classes/")
            || path.starts_with("/WEB-INF/lib/")
            || path.starts_with("/META-INF/")
        {
            continue;
        }
        let suffix = web::extension(path);
        if !matches!(suffix, "jspf" | "tag" | "tagx")
            && (matches!(suffix, "jsp" | "jspx")
                || groups(&deployment.jsp_config, path).next().is_some())
            && !deployment.servlet_mappings.iter().any(|(_, pattern)| {
                pattern != "/" && archive_runtime::matches_servlet_path(pattern, path)
            })
        {
            let name = format!("jsp:{path}");
            ensure!(
                !deployment.servlets.iter().any(|s| s.name == name),
                "duplicate page registration {name}"
            );
            let index = deployment.servlets.len();
            deployment.servlets.push(Registration {
                name,
                class: String::new(),
                params: vec![],
                load_on_startup: None,
                async_supported: None,
                multipart: None,
                run_as: None,
                role_links: vec![],
            });
            deployment.servlet_mappings.push((index, path.clone()));
            pages.entry(path.clone()).or_default().push(index);
        }
    }
    for (id, (path, indices)) in pages.into_iter().enumerate() {
        web.files
            .get_mut(&path)
            .with_context(|| format!("missing jsp-file {path}"))?
            .static_file = false;
        let name = format!("javawc/pages/Page{id}");
        let mut page = Page {
            charsets: archive_runtime::charsets::registry(archive.target_release()),
            web,
            config: &deployment.jsp_config,
            libraries: BTreeMap::new(),
            open: vec![],
            parts: vec![],
            stack: vec![],
            content_type: None,
            encoding: None,
            session: true,
            ignore_el: false,
            trim: false,
            total: 0,
        };
        for group in groups(&deployment.jsp_config, &path) {
            page.ignore_el |= group.properties[0].as_deref() == Some("true");
            page.trim |= group.properties[6].as_deref() == Some("true");
            if page.content_type.is_none() {
                page.content_type = group.properties[7].clone();
            }
        }
        for group in groups(&deployment.jsp_config, &path) {
            for file in &group.preludes {
                page.include(file, false)?;
            }
        }
        page.include(&path, true)?;
        for group in groups(&deployment.jsp_config, &path) {
            for file in &group.codas {
                page.include(file, false)?;
            }
        }
        if let Some(open) = page.open.last() {
            bail!(
                "{}:{}: unclosed JSTL action {}",
                open.path,
                open.line,
                open.tag
            );
        }
        let mut content = page.content_type.unwrap_or_else(|| "text/html".into());
        if !content.to_ascii_lowercase().contains("charset=") {
            content.push_str(";charset=");
            content.push_str(page.encoding.as_deref().unwrap_or("ISO-8859-1"));
        }
        classes.insert(
            name.clone(),
            servlet(
                &name,
                archive.target_release(),
                &content,
                page.session,
                &page.parts,
            )
            .with_context(|| format!("generating {path}"))?,
        );
        for i in indices {
            deployment.servlets[i].class = name.replace('/', ".");
        }
    }
    Ok(())
}

fn groups<'a>(
    config: &'a JspConfig,
    path: &'a str,
) -> impl Iterator<Item = &'a super::JspPropertyGroup> {
    config.groups.iter().filter(move |g| {
        g.patterns
            .iter()
            .any(|p| archive_runtime::matches_servlet_path(p, path))
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Library {
    Core,
    Functions,
}

struct Page<'a> {
    libraries: BTreeMap<String, Library>,
    charsets: &'static archive_runtime::charsets::Registry,
    web: &'a web::Resources,
    config: &'a JspConfig,
    open: Vec<conditional::Open>,
    parts: Vec<Part>,
    stack: Vec<String>,
    content_type: Option<String>,
    encoding: Option<String>,
    session: bool,
    ignore_el: bool,
    trim: bool,
    total: usize,
}

impl Page<'_> {
    fn include(&mut self, file: &str, primary: bool) -> Result<()> {
        let mut path = Vec::new();
        if !file.starts_with('/')
            && let Some(parent) = self.stack.last()
        {
            path.extend(parent[1..].split('/'));
            path.pop();
        }
        for segment in file.split('/') {
            match segment {
                "" | "." => {}
                ".." => {
                    ensure!(
                        path.pop().is_some(),
                        "include escapes document root: {file}"
                    );
                }
                _ => path.push(segment),
            }
        }
        let path = format!("/{}", path.join("/"));
        ensure!(!self.stack.contains(&path), "cyclic JSP include {path}");
        ensure!(self.stack.len() < 64, "too many nested includes at {path}");
        let file = self
            .web
            .files
            .get(&path)
            .with_context(|| format!("missing JSP resource {path}"))?;
        self.total += file.bytes.len() + 1;
        ensure!(
            self.total <= 16 * 1024 * 1024,
            "expanded JSP exceeds 16 MiB: {path}"
        );
        let xml = path.ends_with(".jspx")
            || groups(self.config, &path).any(|g| g.properties[4].as_deref() == Some("true"));
        let default = groups(self.config, &path).find_map(|g| g.properties[2].as_deref());
        let raw = String::from_utf8_lossy(&file.bytes);
        let encoding = raw
            .split("<%@")
            .skip(1)
            .filter_map(|s| s.split_once("%>"))
            .filter_map(|(s, _)| s.trim().strip_prefix("page"))
            .filter_map(|s| attributes(s).ok())
            .find_map(|attrs| {
                attrs.get("pageEncoding").copied().or_else(|| {
                    attrs
                        .get("contentType")?
                        .split_once("charset=")
                        .map(|p| p.1)
                })
            })
            .or(default)
            .unwrap_or(if xml || file.bytes.starts_with(&[239, 187, 191]) {
                "UTF-8"
            } else {
                "ISO-8859-1"
            });
        let invalid = || format!("{path}: invalid {encoding} input");
        let text = if let Some(codec) = self.charsets.double_byte(encoding) {
            std::borrow::Cow::Owned(
                codec
                    .decoder()
                    .decode_text(&file.bytes, true)
                    .with_context(invalid)?,
            )
        } else if let Some(codec) = self.charsets.single_byte(encoding) {
            let table = codec.mapping();
            std::borrow::Cow::Owned(
                file.bytes
                    .iter()
                    .map(|&b| table.decode(b).and_then(|u| char::from_u32(u as u32)))
                    .collect::<Option<String>>()
                    .with_context(invalid)?,
            )
        } else if self.charsets.canonical(encoding) == Some("ISO-8859-1") {
            std::borrow::Cow::Owned(file.bytes.iter().copied().map(char::from).collect())
        } else if self.charsets.canonical(encoding) == Some("US-ASCII") {
            ensure!(file.bytes.is_ascii(), "{}", invalid());
            std::str::from_utf8(&file.bytes)?.into()
        } else {
            let charset = encoding_rs::Encoding::for_label(encoding.as_bytes())
                .with_context(|| format!("{path}: unknown page encoding {encoding}"))?;
            let (text, _, errors) = charset.decode(&file.bytes);
            ensure!(!errors, "{}", invalid());
            text
        };
        // A prelude may use a different encoding from the requested page.
        if primary {
            self.encoding = Some(encoding.to_owned());
        }
        self.stack.push(path.clone());
        if xml {
            self.xml(&text, &path)?;
        } else {
            self.parse(&text, &path)?;
        }
        self.stack.pop();
        Ok(())
    }

    fn parse(&mut self, source: &str, path: &str) -> Result<()> {
        let mut rest = source;
        let mut line = 1;
        while !rest.is_empty() {
            let original = rest;
            let parsed = (|| -> Result<&str> {
                if let Some(body) = rest.strip_prefix("<%--") {
                    return Ok(body.split_once("--%>").context("unclosed JSP comment")?.1);
                }
                if let Some(body) = rest.strip_prefix("<%@") {
                    let (directive, tail) = body.split_once("%>").context("unclosed directive")?;
                    let (kind, attrs) = directive
                        .trim()
                        .split_once(char::is_whitespace)
                        .context("missing directive attributes")?;
                    self.directive(kind, attributes(attrs)?)?;
                    return Ok(tail);
                }
                if let Some(body) = rest.strip_prefix("<jsp:") {
                    let (tag, tail) = body
                        .split_once("/>")
                        .context("expected a self-closing JSP action")?;
                    let (kind, attrs) = tag
                        .trim()
                        .split_once(char::is_whitespace)
                        .context("missing JSP action attributes")?;
                    self.action(kind, attributes(attrs)?)?;
                    return Ok(tail);
                }
                if let Some((prefix, body)) = self.tag(rest) {
                    return self.core_tag(prefix, body, rest.starts_with("</"), path, line);
                }
                if rest.starts_with("<%") {
                    bail!("unsupported JSP scripting or action");
                }
                let end = rest
                    .match_indices('<')
                    .find(|(at, _)| {
                        rest[*at..].starts_with("<%")
                            || rest[*at..].starts_with("<jsp:")
                            || self.tag(&rest[*at..]).is_some()
                    })
                    .map_or(rest.len(), |(at, _)| at);
                self.text(&rest[..end], &mut line)?;
                Ok(&rest[end..])
            })()
            .with_context(|| format!("{path}:{line}"))?;
            rest = parsed;
            line += original[..original.len() - rest.len()]
                .matches('\n')
                .count();
        }
        Ok(())
    }

    fn xml(&mut self, text: &str, path: &str) -> Result<()> {
        let doc = crate::wasm::deployment_xml::Document::parse(text)
            .with_context(|| format!("{path}: invalid JSP document"))?;
        let root = doc.root_element();
        ensure!(
            root.view().get_name() == "root"
                && matches!(
                    root.view().get_namespace_uri().as_deref(),
                    Some(
                        "http://java.sun.com/JSP/Page"
                            | "jakarta.tags.jsp"
                            | "https://jakarta.ee/xml/ns/jakartaee"
                    )
                ),
            "{path}:1: expected jsp:root"
        );
        for node in root
            .children()
            .filter(|n| n.view().get_type() != fastxml::NodeType::Comment)
        {
            if node.is_text()
                && node
                    .view()
                    .get_content()
                    .unwrap_or_default()
                    .trim()
                    .is_empty()
            {
                continue;
            }
            let line = node.view().line().unwrap_or(1);
            let name = node.view().get_name();
            let name = name.as_str();
            let attributes = node.view().get_attributes();
            ensure!(
                node.view().get_namespace_uri() == root.view().get_namespace_uri(),
                "{path}:{line}: unsupported JSP element"
            );
            if let Some(kind) = name.strip_prefix("directive.") {
                self.directive(
                    kind,
                    attributes
                        .iter()
                        .map(|(k, v)| (k.as_str(), v.as_str()))
                        .collect(),
                )
                .with_context(|| format!("{path}:{line}"))?;
            } else if matches!(name, "include" | "forward") && node.view().first_child().is_none() {
                self.action(
                    name,
                    attributes
                        .iter()
                        .map(|(k, v)| (k.as_str(), v.as_str()))
                        .collect(),
                )
                .with_context(|| format!("{path}:{line}"))?;
            } else if name == "text" && node.children().all(|n| n.is_text()) {
                for child in node.children() {
                    let mut line = child.view().line().unwrap_or(line);
                    self.text(&child.view().get_content().unwrap_or_default(), &mut line)
                        .with_context(|| format!("{path}:{line}"))?;
                }
            } else {
                bail!("{path}:{line}: unsupported JSP element {name}");
            }
        }
        Ok(())
    }

    fn action(&mut self, kind: &str, mut attrs: BTreeMap<&str, &str>) -> Result<()> {
        ensure!(
            matches!(kind, "include" | "forward"),
            "unsupported JSP action {kind}"
        );
        let page = attrs.remove("page").context("missing JSP action page")?;
        let forward = kind == "forward";
        let flush = if forward {
            false
        } else {
            attrs.remove("flush").unwrap_or("false").parse()?
        };
        ensure!(attrs.is_empty(), "unsupported jsp:{kind} attribute");
        let page = self.attribute(page)?;
        self.parts.push(Part::Dispatch {
            page,
            forward,
            flush,
        });
        Ok(())
    }

    fn taglib(&mut self, attrs: BTreeMap<&str, &str>) -> Result<()> {
        let prefix = *attrs.get("prefix").context("missing taglib prefix")?;
        let uri = *attrs.get("uri").context("missing taglib URI")?;
        ensure!(
            attrs.len() == 2
                && super::super::java_identifier(prefix)
                && !matches!(
                    prefix,
                    "jsp" | "jspx" | "java" | "javax" | "jakarta" | "servlet" | "sun" | "sunw"
                ),
            "invalid taglib prefix or attributes"
        );
        let library = match uri {
            "jakarta.tags.core" | "http://java.sun.com/jsp/jstl/core" => Library::Core,
            "jakarta.tags.functions" | "http://java.sun.com/jsp/jstl/functions" => {
                Library::Functions
            }
            _ => bail!("unsupported taglib URI {uri}"),
        };
        ensure!(
            self.libraries
                .insert(prefix.into(), library)
                .is_none_or(|old| old == library),
            "conflicting taglib prefix {prefix}"
        );
        Ok(())
    }

    fn tag<'s>(&self, source: &'s str) -> Option<(&'s str, &'s str)> {
        if self.libraries.is_empty() {
            return None;
        }
        let name = source
            .strip_prefix("</")
            .or_else(|| source.strip_prefix('<'))?;
        let end = name.find([':', '<', '>', ' ', '\t', '\r', '\n'])?;
        let prefix = &name[..end];
        let rest = name[end..].strip_prefix(':')?;
        self.libraries
            .contains_key(prefix)
            .then_some((prefix, rest))
    }

    fn expression(&self, text: &str) -> Result<Value> {
        if let Some((left, right, negate)) = equality(text) {
            let operand = |arg: &str| -> Result<Option<Box<Value>>> {
                let arg = arg.trim();
                if arg == "null" {
                    return Ok(None);
                }
                ensure!(
                    arg.parse::<i64>().is_err() && !matches!(arg, "true" | "false"),
                    "unsupported non-string EL comparison"
                );
                let value = self.argument(arg, 0)?;
                ensure!(!value.tokens(), "JSTL split requires join or length");
                Ok(Some(Box::new(value)))
            };
            return Ok(Value::Equal {
                left: operand(left)?,
                right: operand(right)?,
                negate,
            });
        }
        let value = self.argument(text, 0)?;
        ensure!(!value.tokens(), "JSTL split requires join or length");
        Ok(value)
    }

    fn argument(&self, text: &str, depth: usize) -> Result<Value> {
        ensure!(depth < 64, "JSTL function nesting limit exceeded");
        let expr = text.trim();
        if let Some((prefix, call)) = expr.split_once(':')
            && self.libraries.get(prefix) == Some(&Library::Functions)
        {
            let (name, body) = call
                .strip_suffix(')')
                .and_then(|s| s.split_once('('))
                .context("invalid JSTL function call")?;
            let args = arguments(body)?
                .into_iter()
                .map(|arg| self.argument(arg, depth + 1))
                .collect::<Result<Vec<_>>>()?;
            return Value::function(name.trim_end(), args);
        }
        expression(expr)
    }

    fn attribute(&self, text: &str) -> Result<Value> {
        if self.ignore_el || !text.contains("${") {
            return Ok(Value::Literal(text.into()));
        }
        let (expr, tail) = text
            .strip_prefix("${")
            .and_then(split_expression)
            .context("expected a single EL expression")?;
        ensure!(tail.is_empty(), "expected a single EL expression");
        self.expression(expr)
    }

    fn core_tag<'s>(
        &mut self,
        prefix: &str,
        body: &'s str,
        closing: bool,
        path: &str,
        line: usize,
    ) -> Result<&'s str> {
        let (tag, rest) = split_tag(body).context("unclosed JSTL action")?;
        let tag = tag.trim_end();
        let (kind, attrs) = tag
            .strip_suffix('/')
            .unwrap_or(tag)
            .split_once(char::is_whitespace)
            .unwrap_or((tag.trim_end_matches('/'), ""));
        let name = format!("{prefix}:{kind}");
        ensure!(
            self.libraries[prefix] == Library::Core,
            "unsupported JSTL action {name}"
        );
        if closing {
            ensure!(
                attrs.is_empty() && !tag.ends_with('/'),
                "invalid closing tag {name}"
            );
            self.close_tag(&name)?;
            return Ok(rest);
        }
        let mut attrs = attributes(attrs)?;
        if kind != "out" {
            self.conditional(name.clone(), kind, attrs, path, line)?;
            if tag.ends_with('/') {
                self.close_tag(&name)?;
            }
            return Ok(rest);
        }
        ensure!(!attrs.is_empty(), "missing JSTL action attributes");
        let value = attrs.remove("value").context("missing JSTL out value")?;
        let escape = attrs
            .remove("escapeXml")
            .unwrap_or("true")
            .to_ascii_lowercase()
            .parse()?;
        let mut default = attrs
            .remove("default")
            .map(|s| self.attribute(s))
            .transpose()?;
        ensure!(attrs.is_empty(), "unsupported JSTL out attribute");
        let tail = if tag.ends_with('/') {
            rest
        } else {
            let (fallback, tail) = rest
                .split_once(&format!("</{prefix}:out>"))
                .context("missing JSTL out closing tag")?;
            let fallback = fallback.trim();
            if !fallback.is_empty() {
                ensure!(
                    default.is_none() && !fallback.contains('<'),
                    "unsupported JSTL out body"
                );
                default = Some(self.attribute(fallback)?);
            }
            tail
        };
        // EL null differs from both an empty string and the literal "null".
        let value = if !self.ignore_el
            && value
                .strip_prefix("${")
                .and_then(|s| s.strip_suffix('}'))
                .is_some_and(|s| s.trim() == "null")
        {
            default
                .take()
                .unwrap_or_else(|| Value::Literal(String::new()))
        } else {
            self.attribute(value)?
        };
        self.parts.push(Part::Expression(Value::Output {
            value: Box::new(value),
            default: default.map(Box::new),
            escape,
        }));
        Ok(tail)
    }

    fn directive(&mut self, kind: &str, attrs: BTreeMap<&str, &str>) -> Result<()> {
        if kind == "taglib" {
            return self.taglib(attrs);
        }
        if kind == "include" {
            ensure!(attrs.len() == 1, "invalid include directive");
            return self.include(attrs.get("file").context("missing include file")?, false);
        }
        ensure!(kind == "page", "unsupported JSP directive {kind}");
        for (name, value) in attrs {
            match name {
                "session" => self.session = value.parse()?,
                "contentType" => self.content_type = Some(value.into()),
                "pageEncoding" => {}
                "isELIgnored" => self.ignore_el = value.parse()?,
                "trimDirectiveWhitespaces" => self.trim = value.parse()?,
                _ => bail!("unsupported page attribute {name}"),
            }
        }
        Ok(())
    }

    // Static includes and constant EL can share a writer call. Never
    // coalesce across a dispatch or a request-dependent expression.
    fn literal(&mut self, text: &str) {
        // Repeated includes should still share constant-pool entries.
        // Leave long source literals intact for the classfile writer.
        const MERGE_LIMIT: usize = 512;
        if let Some(Part::Text(previous)) = self.parts.last_mut()
            && previous.len() + text.len() <= MERGE_LIMIT
        {
            previous.push_str(text);
        } else if !text.is_empty() {
            self.parts.push(Part::Text(text.into()));
        }
    }

    fn text(&mut self, mut text: &str, line: &mut usize) -> Result<()> {
        let source = text;
        if self.trim && text.trim().is_empty() {
            return Ok(());
        }
        while !self.ignore_el
            && let Some((before, tail)) = text.split_once("${")
        {
            if let Some(literal) = before.strip_suffix('\\') {
                self.literal(literal);
                self.literal("${");
                text = tail;
                continue;
            }
            self.literal(before);
            let (value, rest) = split_expression(tail)
                .context("unclosed EL expression")
                .and_then(|(expr, rest)| Ok((self.expression(expr)?, rest)))
                .inspect_err(|_| {
                    *line += source[..source.len() - tail.len()].matches('\n').count();
                })?;
            match value {
                Value::Literal(text) => self.literal(&text),
                other => self.parts.push(Part::Expression(other)),
            }
            text = rest;
        }
        self.literal(text);
        Ok(())
    }
}

// Recognize equality only at the outer expression level, outside quoted keys.
fn equality(text: &str) -> Option<(&str, &str, bool)> {
    let mut quote = None;
    let mut nesting = 0usize;
    let mut chars = text.char_indices();
    while let Some((i, ch)) = chars.next() {
        match quote {
            Some(_) if ch == '\\' => {
                chars.next()?;
            }
            Some(q) if q == ch => quote = None,
            None if matches!(ch, '\'' | '"') => quote = Some(ch),
            None if ch == '(' => nesting += 1,
            None if ch == ')' => nesting = nesting.checked_sub(1)?,
            None if nesting == 0 && matches!(ch, '=' | '!' | 'e' | 'n') => {
                let (left, rest) = text.split_at(i);
                let op = rest.get(..2)?;
                if matches!(op, "==" | "!=")
                    || (matches!(op, "eq" | "ne")
                        && left.ends_with(char::is_whitespace)
                        && rest[2..].starts_with(char::is_whitespace))
                {
                    return Some((left, &rest[2..], matches!(op, "!=" | "ne")));
                }
            }
            _ => {}
        }
    }
    None
}

// Commas inside quoted keys, literals and nested calls are part of the argument.
fn arguments(body: &str) -> Result<Vec<&str>> {
    let mut result = Vec::new();
    let mut start = 0;
    let mut nesting = 0usize;
    let mut quote = None;
    let mut chars = body.char_indices();
    while let Some((offset, ch)) = chars.next() {
        match quote {
            Some(_) if ch == '\\' => {
                chars.next().context("invalid EL escape")?;
            }
            Some(end) if end == ch => quote = None,
            None if matches!(ch, '\'' | '"') => quote = Some(ch),
            None if ch == '(' => nesting += 1,
            None if ch == ')' => {
                nesting = nesting
                    .checked_sub(1)
                    .context("unexpected ')' in JSTL call")?
            }
            None if ch == ',' && nesting == 0 => {
                ensure!(result.len() < 2, "too many JSTL function arguments");
                result.push(&body[start..offset]);
                start = offset + 1;
            }
            _ => {}
        }
    }
    ensure!(nesting == 0 && quote.is_none(), "unclosed JSTL argument");
    if start != 0 || !body.trim().is_empty() {
        result.push(&body[start..]);
    }
    Ok(result)
}

fn split_tag(text: &str) -> Option<(&str, &str)> {
    let mut quote = None;
    for (i, ch) in text.char_indices() {
        match quote {
            Some(end) if end == ch => quote = None,
            None if matches!(ch, '\'' | '"') => quote = Some(ch),
            None if ch == '>' => return Some((&text[..i], &text[i + 1..])),
            _ => {}
        }
    }
    None
}

// A closing brace inside a quoted EL literal or map key belongs to the
// string. Keep the common unquoted path allocation free.
fn split_expression(tail: &str) -> Option<(&str, &str)> {
    let mut quote = None;
    let mut chars = tail.char_indices();
    while let Some((offset, ch)) = chars.next() {
        match quote {
            Some(_) if ch == '\\' => {
                chars.next()?;
            }
            Some(delimiter) if ch == delimiter => quote = None,
            None if matches!(ch, '\'' | '"') => quote = Some(ch),
            None if ch == '}' => return Some((&tail[..offset], &tail[offset + 1..])),
            _ => {}
        }
    }
    None
}

fn quoted(text: &str) -> Result<String> {
    let delimiter = text.chars().next().context("expected a quoted EL string")?;
    ensure!(
        matches!(delimiter, '\'' | '"'),
        "expected a quoted EL string"
    );
    let inner = text[1..]
        .strip_suffix(delimiter)
        .context("unclosed EL string")?;
    let mut result = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(mut ch) = chars.next() {
        ensure!(ch != delimiter, "unsupported EL string {text}");
        if ch == '\\' {
            ch = chars.next().context("incomplete EL escape")?;
            ensure!(ch == delimiter || ch == '\\', "invalid EL escape in {text}");
        }
        result.push(ch);
    }
    Ok(result)
}

fn attributes(mut text: &str) -> Result<BTreeMap<&str, &str>> {
    let mut result = BTreeMap::new();
    while !text.trim().is_empty() {
        let (name, value) = text
            .trim_start()
            .split_once('=')
            .context("expected attribute value")?;
        let value = value.trim_start();
        let quote = value.chars().next().context("missing attribute value")?;
        ensure!(matches!(quote, '\'' | '"'), "expected quoted attribute");
        let (value, tail) = value[1..].split_once(quote).context("unclosed attribute")?;
        ensure!(
            result.insert(name.trim(), value).is_none(),
            "duplicate attribute {name}"
        );
        text = tail;
    }
    Ok(result)
}

fn expression(text: &str) -> Result<Value> {
    let expr = text.trim();
    match expr {
        "null" => return Ok(Value::Literal(String::new())),
        "true" | "false" => return Ok(Value::Literal(expr.into())),
        _ => {}
    }
    if expr.starts_with(['\'', '"']) {
        return quoted(expr).map(Value::Literal);
    }
    if let Ok(number) = expr.parse::<i64>()
        && !expr.starts_with('+')
    {
        return Ok(Value::Literal(number.to_string()));
    }
    let negated = expr
        .strip_prefix('!')
        .or_else(|| expr.strip_prefix("not")?.strip_prefix(char::is_whitespace));
    let negate = negated.is_some();
    if let Some(operand) = negated
        .unwrap_or(expr)
        .trim_start()
        .strip_prefix("empty")
        .and_then(|s| s.strip_prefix(char::is_whitespace))
    {
        let operand = operand.trim();
        if matches!(operand, "null" | "true" | "false")
            || operand.starts_with(['\'', '"'])
            || operand.parse::<i64>().is_ok()
        {
            let Value::Literal(text) = expression(operand)? else {
                bail!("unsupported EL empty operand {operand}");
            };
            return Ok(Value::Literal((text.is_empty() ^ negate).to_string()));
        }
        let value = property(operand)?;
        return Ok(Value::Empty {
            value: Box::new(value),
            negate,
        });
    }
    property(expr)
}

fn property(expr: &str) -> Result<Value> {
    if let Some(property) = expr.strip_prefix("pageContext.request.") {
        let getter = match property {
            "method" => "getMethod",
            "contextPath" => "getContextPath",
            "requestURI" => "getRequestURI",
            "servletPath" => "getServletPath",
            "pathInfo" => "getPathInfo",
            "queryString" => "getQueryString",
            _ => bail!("unsupported EL expression {expr}"),
        };
        return Ok(Value::RequestProperty(getter));
    }
    let (scope, key) = if let Some((scope, key)) = expr.split_once('[') {
        let key = key.strip_suffix(']').context("invalid EL index")?.trim();
        (scope.trim(), quoted(key)?)
    } else {
        let (scope, key) = expr
            .split_once('.')
            .context("expected a scoped EL property")?;
        ensure!(
            super::super::java_identifier(key),
            "unsupported EL property {key}"
        );
        (scope, key.to_owned())
    };
    Ok(match scope {
        "param" => Value::Parameter(key),
        "paramValues" => Value::ParameterValues(key),
        "header" => Value::Header(key),
        "requestScope" => Value::Attribute(key),
        "applicationScope" => Value::ApplicationAttribute(key),
        "initParam" => Value::InitParameter(key),
        _ => bail!("unsupported EL expression {expr}"),
    })
}
