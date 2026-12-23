//! Build a tag tree while processing the translation unit in source order.
//! Static includes share the enclosing tag stack.
mod xml_tags;
use super::{Capture, Iteration, Library, Page, Part, Scope, Url, Value, variable};
use crate::java::compiler::emit::jsp::{
    ActionValue, BodyInvocation, Element, ElementAttribute, FormatKind, FormatSpec, Import,
    NumberOptions, XmlParse, XmlTransform,
};
use anyhow::{Context, Result, bail, ensure};
use std::{collections::BTreeMap, mem};

pub(super) struct Open {
    pub tag: String,
    pub path: String,
    pub line: usize,
    parent: Vec<Part>,
    action: Action,
}

impl Open {
    pub(super) fn raw_body(stack: &[Self]) -> Option<bool> {
        match &stack.last()?.action {
            Action::Custom(tag) if tag.raw => Some(false),
            Action::Body => match &stack.get(stack.len().checked_sub(2)?)?.action {
                Action::Custom(tag) if tag.raw => Some(true),
                _ => None,
            },
            _ => None,
        }
    }

    pub(super) fn custom_namespaces(&mut self) -> Option<&mut BTreeMap<String, String>> {
        match &mut self.action {
            Action::Custom(tag) => Some(&mut tag.namespaces),
            _ => None,
        }
    }

    pub(super) fn accepts_script(stack: &[Self], catalog: &super::tld::Catalog) -> bool {
        stack.iter().enumerate().all(|(i, tag)| {
            let child = stack.get(i + 1).map(|t| &t.action);
            match &tag.action {
                Action::If(..) | Action::When(_) | Action::Otherwise | Action::Choose { .. }
                | Action::UseBean(..) | Action::Element(_) | Action::Body | Action::Loop(_)
                | Action::Catch(_) | Action::Set(..) | Action::Out { .. } => true,
                Action::Custom(custom) => match child {
                    Some(Action::Attribute(name, ..)) => catalog.accepts_script_attribute(
                        custom.library, &custom.kind, name,
                    ),
                    _ => custom.scripting,
                },
                // Only the attribute's body may contain Java, never the
                // surrounding param list, a static name or a custom fragment.
                Action::Dispatch(_) => matches!(child, Some(Action::Attribute(..)
                    | Action::DispatchBody(_) | Action::DispatchParam(..))),
                Action::DispatchBody(_) => matches!(child, Some(Action::DispatchParam(..))),
                Action::DispatchParam(..) | Action::BeanProperty(..) =>
                    matches!(child, Some(Action::Attribute(name, ..)) if name == "value"),
                Action::Attribute(..) => i > 0 && matches!(stack[i - 1].action,
                    Action::Element(_) | Action::Dispatch(_) | Action::DispatchParam(..)
                    | Action::BeanProperty(..) | Action::Custom(_)),
                _ => false,
            }
        })
    }
}

struct Dispatch {
    page: Option<ActionValue>,
    params: Vec<(String, ActionValue)>,
    explicit_body: bool,
    forward: bool,
    flush: bool,
}

struct Custom {
    template: Option<super::tag_file::Template>,
    raw: bool,
    namespaces: BTreeMap<String, String>,
    scripting: bool,
    library: usize,
    kind: String,
    attrs: indexmap::IndexMap<String, ActionValue>,
    body: Option<Vec<Part>>,
}

enum Action {
    UseBean(String, Scope, Option<String>, String),
    Custom(Box<Custom>),
    DoBody(BodyInvocation),
    Transaction(Option<Value>, Option<Value>),
    SqlUpdate(Box<crate::java::compiler::emit::jsp::Update>),
    SqlParam(Option<Value>),
    XmlParse(Box<XmlParse>),
    XmlTransform(Box<XmlTransform>),
    XmlParam(Value, Option<Value>),
    Bundle(Value, Option<Value>),
    Message(Option<Value>, Option<Value>, Option<(String, Scope)>),
    MessageParam(Option<Value>),
    TimeZone(Value),
    Formatting(Box<FormatSpec>),
    BeanProperty(String, String, Option<Vec<Part>>),
    Dispatch(Dispatch),
    DispatchBody(Vec<(String, ActionValue)>),
    DispatchParam(Option<String>, Option<ActionValue>),
    Element(Box<Element>),
    Attribute(String, Option<Value>, bool, bool),
    Body,
    Catch(Option<String>),
    Property(Value, Value),
    Url(Box<Url>),
    Param(Value, Option<Value>),
    Loop(Box<Iteration>),
    Empty(Part, &'static str),
    Set(String, Option<Scope>),
    Out {
        value: Option<Value>,
        default: Option<Value>,
        escape: Value,
    },
    If(Value, Option<(String, Option<Scope>)>),
    Choose {
        branches: Vec<(Vec<Part>, Value, Vec<Part>)>,
        otherwise: Option<(Vec<Part>, Vec<Part>)>,
    },
    When(Value),
    Otherwise,
}

impl Page<'_> {
    pub(super) fn in_dispatch(&self) -> bool {
        matches!(
            self.open.last().map(|o| &o.action),
            Some(Action::Dispatch(_) | Action::DispatchBody(_) | Action::DispatchParam(..))
        )
    }

    pub(super) fn open_action(
        &mut self,
        tag: String,
        kind: &str,
        mut attrs: indexmap::IndexMap<&str, &str>,
        path: &str,
        line: usize,
        xml: bool,
    ) -> Result<()> {
        ensure!(self.open.len() < 64, "JSP tag nesting limit exceeded");
        if !xml {
            self.validation.attributes(attrs.values().copied(), false, path, line);
        }
        let parent = self.open.last().map(|o| &o.action);
        let action = if kind == "useBean" {
            let id = attrs.shift_remove("id").context("missing jsp:useBean id")?;
            ensure!(
                super::super::super::java_identifier(id),
                "invalid jsp:useBean id"
            );
            let scope = super::scope(attrs.shift_remove("scope"))?.unwrap_or(Scope::Page);
            ensure!(
                self.session || scope != Scope::Session,
                "session bean on a sessionless JSP"
            );
            let class = attrs.shift_remove("class");
            let ty = attrs
                .shift_remove("type")
                .or(class)
                .context("missing jsp:useBean class or type")?;
            ensure!(
                attrs.is_empty()
                    && class
                        .into_iter()
                        .chain([ty])
                        .all(|n| n.split('.').all(super::super::super::java_identifier)),
                "invalid jsp:useBean attributes"
            );
            ensure!(
                self.bean_types
                    .insert(id.into(), class.unwrap_or(ty).replace('.', "/"))
                    .is_none(),
                "duplicate jsp:useBean id {id}"
            );
            self.page_map.set(true);
            Action::UseBean(
                id.into(),
                scope,
                class.map(|c| c.replace('.', "/")),
                ty.replace('.', "/"),
            )
        } else if matches!(kind, "getProperty" | "setProperty") {
            let id = attrs.shift_remove("name").context("missing bean name")?;
            let key = attrs
                .shift_remove("property")
                .context("missing bean property")?;
            ensure!(
                super::super::super::java_identifier(id)
                    && (super::super::super::java_identifier(key)
                        || (kind == "setProperty" && key == "*")),
                "invalid jsp:{kind} name or property"
            );
            let empty = |part| Action::Empty(part, "unexpected JSP property body");
            let action = if kind == "getProperty" {
                empty(Part::GetProperty(id.into(), key.into()))
            } else if key == "*" {
                let owner = self
                    .bean_types
                    .get(id)
                    .context("jsp:setProperty * requires jsp:useBean")?;
                empty(Part::AllProperties(id.into(), owner.clone()))
            } else if let Some(value) = attrs.shift_remove("value") {
                empty(Part::SetProperty(
                    id.into(),
                    key.into(),
                    self.request_value(value, xml)?,
                ))
            } else if let Some(param) = attrs.shift_remove("param") {
                ensure!(
                    !param.contains("${"),
                    "expected static jsp:setProperty param"
                );
                empty(Part::ParameterProperty(id.into(), key.into(), param.into()))
            } else {
                // Only default to the same-named request parameter once we
                // know there is no nested value (even an empty one).
                Action::BeanProperty(id.into(), key.into(), None)
            };
            ensure!(attrs.is_empty(), "unsupported jsp:{kind} attribute");
            action
        } else if matches!(kind, "doBody" | "invoke")
            && let Some(decl) = &self.tag_file
        {
            let fragment = if kind == "invoke" {
                let name = attrs
                    .shift_remove("fragment")
                    .context("missing jsp:invoke fragment")?;
                ensure!(
                    decl.is_fragment(name),
                    "undeclared jsp:invoke fragment {name}"
                );
                Some(name.into())
            } else {
                None
            };
            let reader = attrs.contains_key("varReader");
            let var = attrs.shift_remove(if reader { "varReader" } else { "var" });
            let scope = attrs.shift_remove("scope");
            ensure!(
                attrs.is_empty() && (scope.is_none() || var.is_some()),
                "unsupported jsp:{kind} attribute"
            );
            let var = if let Some(key) = var {
                ensure!(
                    !key.is_empty() && !key.contains("${"),
                    "expected static jsp:{kind} var"
                );
                Some((key.into(), super::scope(scope)?.unwrap_or(Scope::Page)))
            } else {
                None
            };
            Action::DoBody(BodyInvocation {
                fragment,
                reader,
                var,
            })
        } else if matches!(kind, "include" | "forward") {
            let forward = kind == "forward";
            let flush = !forward
                && attrs
                    .shift_remove("flush")
                    .unwrap_or("false")
                    .parse::<bool>()?;
            let page = attrs
                .shift_remove("page")
                .map(|s| self.request_value(s, xml).map(ActionValue::Direct))
                .transpose()?;
            ensure!(attrs.is_empty(), "unsupported jsp:{kind} attribute");
            Action::Dispatch(Dispatch {
                page,
                params: vec![],
                explicit_body: false,
                forward,
                flush,
            })
        } else if kind == "param" {
            match parent {
                Some(Action::Dispatch(d)) => ensure!(
                    !d.explicit_body && !matches!(d.page, Some(ActionValue::Body(_))),
                    "expected jsp:body around jsp:param"
                ),
                Some(Action::DispatchBody(_)) => (),
                _ => bail!("unsupported JSP action param"),
            }
            let name = attrs.shift_remove("name");
            ensure!(
                name.is_none_or(|name| !name.contains("${") && !name.contains("#{")),
                "expected static jsp:param name"
            );
            let value = attrs
                .shift_remove("value")
                .map(|s| self.request_value(s, xml).map(ActionValue::Direct))
                .transpose()?;
            ensure!(attrs.is_empty(), "unsupported jsp:param attribute");
            Action::DispatchParam(name.map(str::to_owned), value)
        } else if kind == "body"
            && let Some(Action::Dispatch(d)) = parent
        {
            ensure!(
                !d.explicit_body && d.params.is_empty(),
                "unexpected jsp:body in {tag}"
            );
            ensure!(attrs.is_empty(), "unexpected jsp:body attribute");
            Action::DispatchBody(vec![])
        } else if kind == "attribute"
            && let Some(Action::Empty(Part::SetProperty(..) | Part::ParameterProperty(..), _)) =
                parent
        {
            bail!("jsp:setProperty cannot combine jsp:attribute with value or param");
        } else if kind == "attribute"
            && let Some(Action::BeanProperty(..) | Action::Dispatch(_) | Action::DispatchParam(..)) = parent
        {
            let (expected, supplied) = match parent {
                Some(Action::Dispatch(d)) => {
                    ensure!(
                        d.params.is_empty() && !d.explicit_body,
                        "jsp:attribute must precede jsp:body"
                    );
                    ("page", d.page.is_some())
                }
                Some(Action::DispatchParam(name, value)) => match attrs.get("name").copied() {
                    Some("name") => ("name", name.is_some()),
                    Some("value") => ("value", value.is_some()),
                    _ => bail!("expected jsp:attribute name or value for jsp:param"),
                },
                Some(Action::BeanProperty(_, _, value)) => ("value", value.is_some()),
                _ => unreachable!(),
            };
            ensure!(
                attrs.shift_remove("name") == Some(expected),
                "expected jsp:attribute name {expected}"
            );
            ensure!(!supplied, "duplicate jsp:attribute {expected}");
            let trim = attrs
                .shift_remove("trim")
                .unwrap_or("true")
                .parse::<bool>()?;
            ensure!(attrs.is_empty(), "unsupported jsp:attribute attribute");
            Action::Attribute(expected.into(), None, trim, xml)
        } else if kind == "element" {
            let name = self.request_value(
                attrs
                    .shift_remove("name")
                    .context("missing jsp:element name")?,
                xml,
            )?;
            let mut direct = vec![];
            for (key, text) in attrs {
                direct.push(ElementAttribute {
                    name: key.into(),
                    value: Some(self.request_value(text, xml)?),
                    body: vec![],
                    omit: None,
                });
            }
            Action::Element(Box::new(Element {
                name,
                attrs: direct,
                body: None,
            }))
        } else {
            ensure!(
                matches!(kind, "attribute" | "body"),
                "unsupported JSP action {kind}"
            );
            let has_body = match parent {
                Some(Action::Element(element)) => element.body.is_some(),
                Some(Action::Custom(custom)) => custom.body.is_some(),
                _ => bail!("{tag} requires an enclosing jsp:element or custom tag"),
            };
            ensure!(!has_body, "unexpected {tag} after jsp:body");
            self.check_element_spacing()?;
            self.parts.clear();
            if kind == "body" {
                ensure!(attrs.is_empty(), "unexpected jsp:body attribute");
                Action::Body
            } else {
                let name = attrs
                    .shift_remove("name")
                    .context("missing jsp:attribute name")?;
                ensure!(
                    !name.is_empty() && !name.contains("${") && !name.contains("#{"),
                    "expected static jsp:attribute name"
                );
                ensure!(
                    match parent {
                        Some(Action::Element(element)) =>
                            !element.attrs.iter().any(|a| a.name == name),
                        Some(Action::Custom(custom)) => !custom.attrs.contains_key(name),
                        _ => unreachable!(),
                    },
                    "duplicate jsp:attribute {name}"
                );
                ensure!(
                    !matches!(parent, Some(Action::Custom(_))) || !attrs.contains_key("omit"),
                    "omit requires jsp:element"
                );
                let omit = attrs
                    .shift_remove("omit")
                    .map(|s| self.request_value(s, xml))
                    .transpose()?;
                let trim = attrs
                    .shift_remove("trim")
                    .unwrap_or("true")
                    .parse::<bool>()?;
                ensure!(attrs.is_empty(), "unsupported jsp:attribute attribute");
                Action::Attribute(name.into(), omit, trim, xml)
            }
        };
        self.open.push(Open {
            tag,
            path: path.into(),
            line,
            action,
            parent: mem::take(&mut self.parts),
        });
        Ok(())
    }

    fn check_element_spacing(&self) -> Result<()> {
        ensure!(
            self.parts
                .iter()
                .all(|p| matches!(p, Part::Text(s) if s.trim().is_empty())),
            "unexpected content alongside jsp:attribute or jsp:body"
        );
        Ok(())
    }

    pub(super) fn open_tag(
        &mut self,
        library: Library,
        tag: String,
        kind: &str,
        ordered: indexmap::IndexMap<&str, &str>,
        xml: bool,
        path: &str,
        line: usize,
    ) -> Result<()> {
        ensure!(self.open.len() < 64, "JSTL tag nesting limit exceeded");
        let mut attrs = BTreeMap::new();
        if !matches!(library, Library::Custom(_)) {
            attrs.extend(ordered.iter().map(|(&key, &value)| (key, value)));
        }
        let action = if let Library::Custom(id) = library {
            let mut values = indexmap::IndexMap::new();
            for (name, text) in ordered {
                values.insert(name.into(), ActionValue::Direct(self.request_value(text, xml)?));
            }
            // The declaration determines how to lex the caller's body.
            // Parse a tag file once and retain its template until the end tag.
            let location = if let Some(dir) = self.catalog.directories.get(&id) {
                Some(self.tag_file_path(dir, kind)?)
            } else {
                self.catalog.tag_files.get(&id).and_then(|files| files.get(kind)).cloned()
            };
            let template = location.as_deref().map(|path| self.prepare_tag(path)).transpose()?;
            let raw = template.as_ref().map_or_else(
                || self.catalog.raw_body(id, kind),
                super::tag_file::Template::raw,
            );
            Action::Custom(Box::new(Custom {
                raw,
                template,
                library: id,
                scripting: self.catalog.accepts_script(id, kind),
                kind: kind.into(),
                attrs: values,
                namespaces: BTreeMap::new(),
                body: None,
            }))
        } else if library == Library::Sql {
            match kind {
                "setDataSource" => {
                    let value = if let Some(source) = attrs.remove("dataSource") {
                        ensure!(
                            !["url", "driver", "user", "password"]
                                .iter()
                                .any(|key| attrs.contains_key(*key)),
                            "dataSource cannot be combined with JDBC connection attributes"
                        );
                        Value::SqlLookup(Box::new(self.attribute(source)?))
                    } else {
                        let url = self.attribute(
                            attrs.remove("url").context("expected url or dataSource")?,
                        )?;
                        let mut optional =
                            |name: &str| attrs.remove(name).map(|s| self.attribute(s)).transpose();
                        Value::SqlSource(Box::new([
                            Some(url),
                            optional("driver")?,
                            optional("user")?,
                            optional("password")?,
                        ]))
                    };
                    let (key, scope) = if attrs.contains_key("var") {
                        variable(&mut attrs)?
                    } else {
                        let scope = attrs.remove("scope");
                        (
                            format!(
                                "jakarta.servlet.jsp.jstl.sql.dataSource.{}",
                                scope.unwrap_or("page")
                            ),
                            super::scope(scope)?,
                        )
                    };
                    Action::Empty(
                        Part::Variable {
                            key,
                            scope: Some(scope.unwrap_or(Scope::Page)),
                            value: Some(value),
                        },
                        "unexpected setDataSource body",
                    )
                }
                "transaction" => {
                    let source = attrs
                        .remove("dataSource")
                        .map(|s| self.attribute(s))
                        .transpose()?;
                    let level = attrs
                        .remove("isolation")
                        .map(|s| self.attribute(s))
                        .transpose()?;
                    Action::Transaction(source, level)
                }
                "query" | "update" => {
                    ensure!(
                        !attrs.contains_key("dataSource")
                            || !self
                                .open
                                .iter()
                                .any(|o| matches!(o.action, Action::Transaction(..))),
                        "SQL statement inside transaction must use the enclosing connection"
                    );
                    let bounds = if kind == "query" {
                        ensure!(attrs.contains_key("var"), "missing sql:query var");
                        Some((
                            self.attribute(attrs.remove("startRow").unwrap_or("0"))?,
                            attrs
                                .remove("maxRows")
                                .map(|s| self.attribute(s))
                                .transpose()?,
                        ))
                    } else {
                        None
                    };
                    let var = if attrs.contains_key("var") {
                        let (key, scope) = variable(&mut attrs)?;
                        Some((key, scope.unwrap_or(Scope::Page)))
                    } else {
                        None
                    };
                    let source = attrs
                        .remove("dataSource")
                        .map(|v| self.attribute(v))
                        .transpose()?;
                    let sql = attrs.remove("sql").map(|v| self.attribute(v)).transpose()?;
                    Action::SqlUpdate(Box::new(crate::java::compiler::emit::jsp::Update {
                        bounds,
                        source,
                        sql,
                        var,
                    }))
                }
                "dateParam" => {
                    ensure!(
                        self.open
                            .iter()
                            .any(|o| matches!(o.action, Action::SqlUpdate(_))),
                        "sql:dateParam outside SQL statement"
                    );
                    let date = self.attribute(
                        attrs
                            .remove("value")
                            .context("missing sql:dateParam value")?,
                    )?;
                    let kind = self.attribute(attrs.remove("type").unwrap_or("timestamp"))?;
                    Action::Empty(Part::SqlDate(date, kind), "unexpected dateParam body")
                }
                "param" => {
                    ensure!(
                        self.open
                            .iter()
                            .any(|o| matches!(o.action, Action::SqlUpdate(_))),
                        "sql:param outside SQL statement"
                    );
                    Action::SqlParam(
                        attrs
                            .remove("value")
                            .map(|v| self.attribute(v))
                            .transpose()?,
                    )
                }
                _ => bail!("unsupported JSTL action {tag}"),
            }
        } else if library == Library::Xml {
            self.xml_action(&tag, kind, &mut attrs)?
        } else if library == Library::Formatting {
            match kind {
                "bundle" | "setBundle" => {
                    let base = self.attribute(
                        attrs
                            .remove("basename")
                            .context("missing bundle basename")?,
                    )?;
                    if kind == "bundle" {
                        let prefix = attrs
                            .remove("prefix")
                            .map(|s| self.attribute(s))
                            .transpose()?;
                        Action::Bundle(base, prefix)
                    } else {
                        let (key, scope) = if attrs.contains_key("var") {
                            variable(&mut attrs)?
                        } else {
                            let scope = attrs.remove("scope");
                            (
                                format!(
                                    "jakarta.servlet.jsp.jstl.fmt.localizationContext.{}",
                                    scope.unwrap_or("page")
                                ),
                                super::scope(scope)?,
                            )
                        };
                        Action::Empty(
                            Part::SetBundle(base, key, scope.unwrap_or(Scope::Page)),
                            "unexpected setBundle body",
                        )
                    }
                }
                "message" => {
                    let key = attrs.remove("key").map(|s| self.attribute(s)).transpose()?;
                    let bundle = attrs
                        .remove("bundle")
                        .map(|s| self.attribute(s))
                        .transpose()?;
                    let var = if attrs.contains_key("var") {
                        let (key, scope) = variable(&mut attrs)?;
                        Some((key, scope.unwrap_or(Scope::Page)))
                    } else {
                        None
                    };
                    Action::Message(key, bundle, var)
                }
                "param" => {
                    ensure!(
                        self.open
                            .iter()
                            .any(|o| matches!(o.action, Action::Message(..))),
                        "fmt:param outside fmt:message"
                    );
                    Action::MessageParam(
                        attrs
                            .remove("value")
                            .map(|s| self.attribute(s))
                            .transpose()?,
                    )
                }
                "requestEncoding" => {
                    let encoding = attrs
                        .remove("value")
                        .map(|text| self.attribute(text))
                        .transpose()?;
                    Action::Empty(
                        Part::RequestEncoding(encoding),
                        "unexpected requestEncoding body",
                    )
                }
                "setLocale" => {
                    let value =
                        self.attribute(attrs.remove("value").context("missing setLocale value")?)?;
                    let variant = attrs
                        .remove("variant")
                        .map(|s| self.attribute(s))
                        .transpose()?;
                    let scope = attrs.remove("scope");
                    let key = format!(
                        "jakarta.servlet.jsp.jstl.fmt.locale.{}",
                        scope.unwrap_or("page")
                    );
                    Action::Empty(
                        Part::SetLocale {
                            key,
                            scope: super::scope(scope)?.unwrap_or(Scope::Page),
                            value,
                            variant,
                        },
                        "unexpected setLocale body",
                    )
                }
                "timeZone" => Action::TimeZone(
                    self.attribute(attrs.remove("value").context("missing timeZone value")?)?,
                ),
                "formatDate" | "parseDate" | "formatNumber" | "parseNumber" => {
                    let parse = kind.starts_with("parse");
                    let value = attrs
                        .remove("value")
                        .map(|s| self.attribute(s))
                        .transpose()?;
                    ensure!(
                        kind != "formatDate" || value.is_some(),
                        "missing formatDate value"
                    );
                    let parse_locale = if parse {
                        attrs
                            .remove("parseLocale")
                            .map(|s| self.attribute(s))
                            .transpose()?
                    } else {
                        None
                    };
                    let pattern = attrs
                        .remove("pattern")
                        .map(|s| self.attribute(s))
                        .transpose()?;
                    let var = if attrs.contains_key("var") {
                        let (key, scope) = variable(&mut attrs)?;
                        Some((key, scope.unwrap_or(Scope::Page)))
                    } else {
                        None
                    };
                    let options = if kind.ends_with("Date") {
                        let ty = self.attribute(attrs.remove("type").unwrap_or("date"))?;
                        let mut date =
                            self.attribute(attrs.remove("dateStyle").unwrap_or("default"))?;
                        let mut time =
                            self.attribute(attrs.remove("timeStyle").unwrap_or("default"))?;
                        let zone = attrs
                            .remove("timeZone")
                            .map(|s| self.attribute(s))
                            .transpose()?;
                        if let Value::Literal(text) = &ty {
                            let (with_date, with_time) = match text.to_ascii_lowercase().as_str() {
                                "date" => (true, false),
                                "time" => (false, true),
                                "both" => (true, true),
                                _ => bail!("invalid {kind} type"),
                            };
                            if with_date {
                                date = style(date)?;
                            }
                            if with_time {
                                time = style(time)?;
                            }
                            FormatKind::Date {
                                ty: None,
                                date: with_date.then_some(date),
                                time: with_time.then_some(time),
                                zone,
                            }
                        } else {
                            FormatKind::Date {
                                ty: Some(ty),
                                date: Some(date),
                                time: Some(time),
                                zone,
                            }
                        }
                    } else {
                        let ty = self.attribute(attrs.remove("type").unwrap_or("number"))?;
                        let (factory, dynamic) = match ty {
                            Value::Literal(s) => (
                                match s.to_ascii_lowercase().as_str() {
                                    "number" => "getNumberInstance",
                                    "percent" => "getPercentInstance",
                                    "currency" => "getCurrencyInstance",
                                    _ => bail!("invalid {kind} type"),
                                },
                                None,
                            ),
                            value => ("", Some(value)),
                        };
                        let mut settings = vec![];
                        for (key, setter) in [
                            ("integerOnly", "setParseIntegerOnly"),
                            ("groupingUsed", "setGroupingUsed"),
                            ("maxIntegerDigits", "setMaximumIntegerDigits"),
                            ("minIntegerDigits", "setMinimumIntegerDigits"),
                            ("maxFractionDigits", "setMaximumFractionDigits"),
                            ("minFractionDigits", "setMinimumFractionDigits"),
                        ] {
                            if (key == "integerOnly") == parse
                                && let Some(text) = attrs.remove(key)
                            {
                                settings.push((setter, self.attribute(text)?));
                            }
                        }
                        let mut currency = |key: &str| -> Result<Option<Value>> {
                            if parse {
                                return Ok(None);
                            }
                            attrs.remove(key).map(|s| self.attribute(s)).transpose()
                        };
                        FormatKind::Number(Box::new(NumberOptions {
                            factory,
                            dynamic,
                            settings,
                            code: currency("currencyCode")?,
                            symbol: currency("currencySymbol")?,
                        }))
                    };
                    let spec = Box::new(FormatSpec {
                        parse,
                        parse_locale,
                        value,
                        pattern,
                        var,
                        options,
                    });
                    if kind == "formatDate" {
                        Action::Empty(Part::FormatSpec(spec, vec![]), "unexpected formatDate body")
                    } else if spec.value.is_some() {
                        Action::Empty(
                            Part::FormatSpec(spec, vec![]),
                            "unexpected formatting body with value",
                        )
                    } else {
                        Action::Formatting(spec)
                    }
                }
                "setTimeZone" => {
                    let value = self
                        .attribute(attrs.remove("value").context("missing setTimeZone value")?)?;
                    // Config.set appends the scope to the standard key. An
                    // explicit variable instead uses the supplied name as is.
                    let (key, scope) = if attrs.contains_key("var") {
                        variable(&mut attrs)?
                    } else {
                        let scope = attrs.get("scope").copied().unwrap_or("page");
                        let key = format!("jakarta.servlet.jsp.jstl.fmt.timeZone.{scope}");
                        (key, super::scope(attrs.remove("scope"))?)
                    };
                    Action::Empty(
                        Part::Variable {
                            key,
                            scope: Some(scope.unwrap_or(Scope::Page)),
                            value: Some(Value::TimeZone(Box::new(value))),
                        },
                        "unexpected setTimeZone body",
                    )
                }
                _ => bail!("unsupported JSTL action {tag}"),
            }
        } else {
            self.core_action(&tag, kind, &mut attrs)?
        };
        ensure!(attrs.is_empty(), "unsupported {tag} attribute");
        let branch = matches!(action, Action::When(_) | Action::Otherwise);
        if let Some(Open {
            action:
                Action::Choose {
                    branches,
                    otherwise,
                },
            ..
        }) = self.open.last()
        {
            ensure!(branch, "expected when or otherwise inside choose");
            ensure!(otherwise.is_none(), "otherwise must be last in choose");
            ensure!(
                kind != "otherwise" || !branches.is_empty(),
                "otherwise requires a preceding when"
            );
            self.check_spacing()?;
        } else {
            ensure!(!branch, "{tag} requires an enclosing choose");
        }
        self.open.push(Open {
            tag,
            path: path.into(),
            line,
            action,
            parent: mem::take(&mut self.parts),
        });
        Ok(())
    }

    fn core_action(
        &self,
        tag: &str,
        kind: &str,
        attrs: &mut BTreeMap<&str, &str>,
    ) -> Result<Action> {
        Ok(match kind {
            "catch" => {
                let var = attrs.remove("var");
                if let Some(name) = var {
                    ensure!(
                        !name.is_empty() && !name.contains("${") && !name.contains("#{"),
                        "expected static JSTL var"
                    );
                }
                Action::Catch(var.map(str::to_owned))
            }
            "set" if attrs.contains_key("target") || attrs.contains_key("property") => {
                ensure!(
                    !attrs.contains_key("var") && !attrs.contains_key("scope"),
                    "unexpected var or scope with target"
                );
                let target =
                    self.attribute(attrs.remove("target").context("missing JSTL set target")?)?;
                let key = self.attribute(
                    attrs
                        .remove("property")
                        .context("missing JSTL set property")?,
                )?;
                if let Some(text) = attrs.remove("value") {
                    let value = self.nullable_attribute(text)?;
                    Action::Empty(
                        Part::Property {
                            target,
                            key,
                            value,
                            body: vec![],
                        },
                        "unexpected set body with value",
                    )
                } else {
                    Action::Property(target, key)
                }
            }
            "url" | "redirect" | "import" => {
                let redirect = kind == "redirect";
                let attr = if kind == "url" { "value" } else { "url" };
                let value = self.attribute(
                    attrs
                        .remove(attr)
                        .with_context(|| format!("missing {tag} {attr}"))?,
                )?;
                let context = attrs
                    .remove("context")
                    .map(|s| self.attribute(s))
                    .transpose()?;
                let import = if kind == "import" {
                    let encoding = attrs
                        .remove("charEncoding")
                        .map(|s| self.attribute(s))
                        .transpose()?;
                    Some(Import {
                        encoding,
                        reader: attrs.contains_key("varReader"),
                    })
                } else {
                    None
                };
                let var = if import.as_ref().is_some_and(|i| i.reader) {
                    ensure!(
                        !attrs.contains_key("scope") && !attrs.contains_key("var"),
                        "varReader cannot be combined with var or scope"
                    );
                    let name = attrs.remove("varReader").unwrap();
                    ensure!(
                        !name.is_empty() && !name.contains("${") && !name.contains("#{"),
                        "expected static varReader"
                    );
                    Some((name.into(), Some(Scope::Page)))
                } else if !redirect && attrs.contains_key("var") {
                    Some(variable(attrs)?)
                } else {
                    None
                };
                Action::Url(Box::new(Url {
                    value,
                    context,
                    var,
                    redirect,
                    import,
                }))
            }
            "param" => {
                let parent = self
                    .open
                    .iter()
                    .rev()
                    .find_map(|o| match &o.action {
                        Action::Url(url) => Some(url),
                        _ => None,
                    })
                    .with_context(|| format!("{tag} requires a URL or redirect or import"))?;
                ensure!(
                    !parent.import.as_ref().is_some_and(|i| i.reader),
                    "param inside varReader import"
                );
                let name =
                    self.attribute(attrs.remove("name").context("missing JSTL param name")?)?;
                let value = attrs
                    .remove("value")
                    .map(|s| self.attribute(s))
                    .transpose()?;
                Action::Param(name, value)
            }
            "forEach" | "forTokens" => {
                let mut deferred = None;
                let items = attrs
                    .remove("items")
                    .map(|text| {
                        if !self.ignore_el && !self.deferred_literal
                            && let Some(tail) = text.strip_prefix("#{")
                        {
                            let (expr, rest) = super::split_expression(tail)
                                .context("unclosed deferred loop expression")?;
                            if rest.is_empty() {
                                deferred = Some(text.to_owned());
                                return self.expression(expr);
                            }
                        }
                        self.attribute(text)
                    })
                    .transpose()?;
                let mut action = self.iteration(kind, attrs, items)?;
                if let Action::Loop(spec) = &mut action {
                    spec.deferred = deferred;
                }
                action
            }
            "set" | "remove" => {
                let (key, scope) = variable(attrs)?;
                if kind == "remove" {
                    Action::Empty(
                        Part::Variable {
                            key,
                            scope,
                            value: None,
                        },
                        "unexpected remove body",
                    )
                } else if let Some(text) = attrs.remove("value") {
                    let value = self.nullable_attribute(text)?;
                    Action::Empty(
                        Part::Variable { key, scope, value },
                        "unexpected set body with value",
                    )
                } else {
                    Action::Set(key, scope)
                }
            }
            "out" => {
                ensure!(!attrs.is_empty(), "missing JSTL action attributes");
                let value = self
                    .nullable_attribute(attrs.remove("value").context("missing JSTL out value")?)?;
                let escape = match attrs.remove("escapeXml") {
                    None => Value::Boolean(true),
                    Some(text) => match self.attribute(text)? {
                        Value::Literal(s) => Value::Boolean(s.eq_ignore_ascii_case("true")),
                        value => value,
                    },
                };
                let default = attrs
                    .remove("default")
                    .map(|s| self.attribute(s))
                    .transpose()?;
                ensure!(attrs.is_empty(), "unsupported JSTL out attribute");
                Action::Out {
                    value,
                    default,
                    escape,
                }
            }
            "if" | "when" => {
                let test = attrs
                    .remove("test")
                    .with_context(|| format!("missing {tag} test"))?;
                let test = self.attribute(test)?;
                if kind == "if" {
                    let var = if attrs.contains_key("var") {
                        Some(variable(attrs)?)
                    } else {
                        None
                    };
                    Action::If(test, var)
                } else {
                    Action::When(test)
                }
            }
            "choose" => Action::Choose {
                branches: Vec::new(),
                otherwise: None,
            },
            "otherwise" => Action::Otherwise,
            _ => bail!("unsupported JSTL action {tag}"),
        })
    }

    fn iteration(
        &self,
        kind: &str,
        attrs: &mut BTreeMap<&str, &str>,
        items: Option<Value>,
    ) -> Result<Action> {
        let var = attrs.remove("var").map(str::to_owned);
        let status = attrs.remove("varStatus").map(str::to_owned);
        for name in var.iter().chain(&status) {
            ensure!(
                !name.is_empty() && !name.contains("${") && !name.contains("#{"),
                "expected static loop variable"
            );
        }
        let delimiters = if kind == "forTokens" {
            ensure!(items.is_some(), "missing forTokens items");
            Some(self.attribute(attrs.remove("delims").context("missing forTokens delims")?)?)
        } else {
            None
        };
        let mut bound = |key: &str| -> Result<Option<Value>> {
            let Some(text) = attrs.remove(key) else {
                return Ok(None);
            };
            let value = match self.attribute(text)? {
                Value::Integer(n) => Value::Literal((n as i32).to_string()),
                other => other,
            };
            if let Value::Literal(n) = &value {
                ensure!(
                    n.parse::<i32>()
                        .is_ok_and(|n| n >= i32::from(key == "step")),
                    "invalid {kind} {key}"
                );
            }
            Ok(Some(value))
        };
        let begin = bound("begin")?;
        let end = bound("end")?;
        let step = bound("step")?;
        ensure!(
            items.is_some() || (begin.is_some() && end.is_some()),
            "numeric forEach requires begin and end"
        );
        Ok(Action::Loop(Box::new(Iteration {
            deferred: None,
            var,
            status,
            items,
            delimiters,
            begin,
            end,
            step,
        })))
    }
    fn check_spacing(&self) -> Result<()> {
        ensure!(
            self.parts
                .iter()
                .all(|p| matches!(p, Part::Text(s) if s.trim().is_empty())),
            "unexpected content inside choose"
        );
        Ok(())
    }

    pub(super) fn close_tag(&mut self, tag: &str) -> Result<()> {
        let open = self
            .open
            .pop()
            .with_context(|| format!("unexpected closing tag {tag}"))?;
        ensure!(
            open.tag == tag,
            "expected closing tag {}, found {tag}",
            open.tag
        );
        if let Action::Element(element) = &open.action
            && (element.body.is_some() || element.attrs.iter().any(|a| a.value.is_none()))
        {
            self.check_element_spacing()?;
            self.parts.clear();
        }
        if matches!(open.action, Action::Choose { .. }) {
            self.check_spacing()?;
        }
        let body = mem::replace(&mut self.parts, open.parent);
        match open.action {
            Action::UseBean(id, scope, class, ty) => {
                self.push_bean(id, scope, class, ty, body)?
            }
            Action::DoBody(var) => {
                ensure!(body.is_empty(), "expected empty jsp:doBody");
                self.parts.push(Part::DoBody(var));
            }
            Action::Custom(custom) => {
                let Custom {
                    template,
                    namespaces,
                    library,
                    kind,
                    attrs,
                    body: explicit,
                    ..
                } = *custom;
                // Aliases may refer to the same expanded XML attribute name.
                let mut expanded = std::collections::BTreeSet::new();
                for key in attrs.keys() {
                    if let Some((_, local)) = key.split_once(':') {
                        let uri = namespaces
                            .get(key)
                            .with_context(|| format!("unbound {kind} attribute {key}"))?;
                        ensure!(
                            !local.is_empty() && !local.contains(':') && expanded.insert((uri, local)),
                            "invalid or duplicate {kind} attribute {key}"
                        );
                    }
                }
                let named = attrs
                    .values()
                    .any(|value| matches!(value, ActionValue::Body(_)));
                let body = if named || explicit.is_some() {
                    ensure!(
                        spacing(&body),
                        "unexpected content alongside jsp:attribute or jsp:body"
                    );
                    explicit.unwrap_or_default()
                } else {
                    body
                };
                if let Some(template) = template {
                    return self.expand_tag(template, &kind, attrs, body);
                }
                let (mut handler, empty) = self.custom_tag(library, &kind, attrs, namespaces)?;
                if empty {
                    ensure!(body.is_empty(), "expected empty custom tag {tag}");
                } else {
                    handler.body = body;
                }
                self.push_custom(Box::new(handler))?;
            }
            Action::BeanProperty(id, key, value) => {
                ensure!(spacing(&body), "unexpected JSP property body");
                match value {
                    Some(parts) => self.push_setter_body(id, key, parts)?,
                    None => self.parts.push(Part::ParameterProperty(id, key.clone(), key)),
                }
            }
            Action::Dispatch(d) => {
                ensure!(spacing(&body), "expected jsp:param or closing tag {tag}");
                self.push_dispatch(Part::Dispatch {
                    page: d.page.context("missing JSP action page")?,
                    params: d.params,
                    forward: d.forward,
                    flush: d.flush,
                })?;
            }
            Action::DispatchBody(params) => {
                ensure!(spacing(&body), "expected jsp:param in jsp:body");
                let Some(Action::Dispatch(d)) = self.open.last_mut().map(|o| &mut o.action) else {
                    bail!("missing parent dispatch action");
                };
                d.explicit_body = true;
                d.params = params;
            }
            Action::DispatchParam(name, value) => {
                ensure!(spacing(&body), "expected empty jsp:param");
                let params = match self.open.last_mut().map(|o| &mut o.action) {
                    Some(Action::Dispatch(d)) => &mut d.params,
                    Some(Action::DispatchBody(params)) => params,
                    _ => bail!("missing parent dispatch action"),
                };
                params.push((
                    name.context("missing jsp:param name")?,
                    value.context("missing jsp:param value")?,
                ));
            }
            Action::Element(mut element) => {
                if !body.is_empty() {
                    element.body = Some(body);
                }
                if let Value::Literal(name) = &element.name
                    && let Some(attrs) = element.static_attributes()
                {
                    if let Some(body) = element.body {
                        self.literal(&format!("<{name}{attrs}>"));
                        self.push_element_body(body)?;
                        self.literal(&format!("</{name}>"));
                    } else {
                        self.literal(&format!("<{name}{attrs}/>"));
                    }
                } else {
                    self.push_element(element)?;
                }
            }
            Action::Attribute(name, omit, trim, xml) => {
                let mut body = body;
                if trim {
                    if let Some(Part::Text(text)) = body.first_mut() {
                        *text = text.trim_start().into();
                    }
                    if (!xml || body.len() > 1)
                        && let Some(Part::Text(text)) = body.last_mut()
                    {
                        text.truncate(text.trim_end().len());
                    }
                }
                if let Some(Action::BeanProperty(_, _, value)) =
                    self.open.last_mut().map(|o| &mut o.action)
                {
                    *value = Some(body);
                    return Ok(());
                }
                if let Some(Action::DispatchParam(key, value)) =
                    self.open.last_mut().map(|o| &mut o.action)
                {
                    if name == "name" {
                        let mut text = String::new();
                        for part in body {
                            let Part::Text(s) = part else {
                                bail!("expected static jsp:param name");
                            };
                            text.push_str(&s);
                        }
                        *key = Some(text);
                    } else {
                        *value = Some(match body.as_slice() {
                            [] => ActionValue::Direct(Value::Literal(String::new())),
                            [Part::Text(text)] if text.len() <= 30000 => {
                                ActionValue::Direct(Value::Literal(text.clone()))
                            }
                            _ => ActionValue::Body(body),
                        });
                    }
                    return Ok(());
                }
                if let Some(Action::Dispatch(d)) = self.open.last_mut().map(|o| &mut o.action) {
                    d.page = Some(ActionValue::Body(body));
                    return Ok(());
                }
                if let Some(Action::Custom(parent)) = self.open.last_mut().map(|o| &mut o.action) {
                    parent.attrs.insert(name, ActionValue::Body(body));
                    return Ok(());
                }
                let Some(Action::Element(parent)) = self.open.last_mut().map(|o| &mut o.action)
                else {
                    bail!("missing parent jsp:element");
                };
                parent.attrs.push(ElementAttribute {
                    name,
                    value: None,
                    body,
                    omit,
                });
            }
            Action::Body => {
                if let Some(Action::Custom(parent)) = self.open.last_mut().map(|o| &mut o.action) {
                    parent.body = Some(body);
                    return Ok(());
                }
                let Some(Action::Element(parent)) = self.open.last_mut().map(|o| &mut o.action)
                else {
                    bail!("missing parent jsp:element");
                };
                parent.body = Some(body);
            }
            Action::Transaction(source, level) => {
                self.parts.push(Part::Transaction(source, level, body))
            }
            Action::SqlUpdate(mut spec) => {
                let (sql, body) = fold_input(spec.sql.take(), body);
                spec.sql = sql;
                self.parts.push(Part::SqlUpdate(spec, body));
            }
            Action::SqlParam(value) => {
                self.parts.push(Part::SqlParam(value, body));
            }
            Action::XmlTransform(mut spec) => {
                let (doc, body) = fold_input(spec.doc.take(), body);
                spec.doc = doc;
                self.parts.push(Part::XmlTransform(spec, body));
            }
            Action::XmlParam(name, value) => {
                let (value, body) = fold_input(value, body);
                self.parts.push(Part::XmlParam(name, value, body));
            }
            Action::XmlParse(mut spec) => {
                let (doc, body) = fold_input(spec.doc.take(), body);
                spec.doc = doc;
                self.parts.push(Part::XmlParse(spec, body));
            }
            Action::Bundle(base, prefix) => self.parts.push(Part::Bundle(base, prefix, body)),
            Action::Message(key, bundle, var) => {
                let (key, body) = fold_input(key, body);
                self.parts.push(Part::Message(key, bundle, var, body))
            }
            Action::MessageParam(value) => {
                let (value, body) = fold_input(value, body);
                self.parts.push(Part::MessageParam(value, body));
            }
            Action::Formatting(mut spec) => {
                let (value, body) = fold_input(spec.value.take(), body);
                spec.value = value;
                self.parts.push(Part::FormatSpec(spec, body));
            }
            Action::TimeZone(zone) => self.parts.push(Part::TimeZone(zone, body)),
            Action::Catch(var) => self.push_catch(var, body)?,
            Action::Property(target, key) => {
                let value = constant_body(&body);
                self.parts.push(Part::Property {
                    target,
                    key,
                    value,
                    body,
                });
            }
            Action::Url(url) => {
                if url.import.as_ref().is_some_and(|import| !import.reader) {
                    ensure!(
                        body.iter().all(|part| matches!(part, Part::Param { .. })
                            || matches!(part,Part::Text(text) if text.trim().is_empty())),
                        "only c:param is allowed inside c:import without varReader"
                    );
                }
                self.parts.push(Part::Url(url, body));
            }
            Action::Param(name, value) => {
                ensure!(
                    value.is_none()
                        || body
                            .iter()
                            .all(|p| matches!(p, Part::Text(s) if s.trim().is_empty())),
                    "unexpected param body with value"
                );
                let value = value.or_else(|| constant_body(&body));
                self.parts.push(Part::Param { name, value, body });
            }
            Action::Loop(spec) => self.push_loop(spec, body)?,
            Action::Empty(part, reason) => {
                ensure!(
                    body.iter()
                        .all(|p| matches!(p, Part::Text(s) if s.trim().is_empty())),
                    "{reason}"
                );
                if let Part::SetProperty(id, key, Value::JavaExpression(expr)) = part {
                    self.script_setter(&id, key, expr)?;
                } else {
                    self.parts.push(part);
                }
            }
            Action::Set(key, scope) => {
                if let Some(value) = constant_body(&body) {
                    self.parts.push(Part::Variable {
                        key,
                        scope,
                        value: Some(value),
                    });
                } else {
                    self.push_capture(Capture::Set(key, scope), body)?;
                }
            }
            Action::Out {
                value,
                default,
                escape,
            } => {
                ensure!(
                    default.is_none()
                        || body
                            .iter()
                            .all(|p| matches!(p, Part::Text(s) if s.trim().is_empty())),
                    "unexpected out body with default"
                );
                if !body.is_empty() && default.is_none() && constant_body(&body).is_none() {
                    self.push_capture(Capture::Output(value, escape), body)?;
                } else {
                    let mut default = default.or_else(|| {
                        if body.is_empty() {
                            None
                        } else {
                            constant_body(&body)
                        }
                    });
                    let value = value.unwrap_or_else(|| {
                        default
                            .take()
                            .unwrap_or_else(|| Value::Literal(String::new()))
                    });
                    self.write_expression(Value::Output {
                        value: Box::new(value),
                        default: default.map(Box::new),
                        escape: Box::new(escape),
                    });
                }
            }
            Action::If(test, var) => {
                let mut body = body;
                // Bind before rendering the body and evaluate the test only once.
                let otherwise = var.map(|(key, scope)| {
                    let bind = |flag| Part::Variable {
                        key: key.clone(),
                        scope,
                        value: Some(Value::Boolean(flag)),
                    };
                    body.insert(0, bind(true));
                    (vec![], vec![bind(false)])
                });
                self.push_choice(Part::Choose {
                    branches: vec![(vec![], test, body)],
                    otherwise,
                })?;
            }
            Action::Choose {
                branches,
                otherwise,
            } => {
                ensure!(!branches.is_empty(), "choose requires at least one when");
                self.push_choice(Part::Choose {
                    branches,
                    otherwise,
                })?;
                self.parts.extend(body);
            }
            branch => {
                let Some(Open {
                    action:
                        Action::Choose {
                            branches,
                            otherwise,
                        },
                    ..
                }) = self.open.last_mut()
                else {
                    bail!("missing parent choose");
                };
                if let Action::When(test) = branch {
                    branches.push((mem::take(&mut self.parts), test, body));
                } else {
                    *otherwise = Some((mem::take(&mut self.parts), body));
                }
            }
        }
        Ok(())
    }
}

// Match String.trim(), preserving non-ASCII spaces and avoiding a runtime buffer.
fn spacing(body: &[Part]) -> bool {
    body.iter()
        .all(|p| matches!(p, Part::Text(text) if text.trim().is_empty()))
}

// Only erase a body when it has no expressions, actions or side effects.
// Explicit attributes always take precedence over the rendered text.
fn fold_input(value: Option<Value>, body: Vec<Part>) -> (Option<Value>, Vec<Part>) {
    match constant_body(&body) {
        Some(text) => (value.or(Some(text)), vec![]),
        None => (value, body),
    }
}

fn constant_body(parts: &[Part]) -> Option<Value> {
    match parts {
        [] => Some(Value::Literal(String::new())),
        [Part::Text(text)] if text.len() <= 30000 => {
            Some(Value::Literal(text.trim_matches(|c: char| c <= ' ').into()))
        }
        _ => None,
    }
}

// java.text.DateFormat style constants are stable across target releases.
fn style(value: Value) -> Result<Value> {
    let Value::Literal(text) = value else {
        return Ok(value);
    };
    Ok(Value::Integer(match text.to_ascii_lowercase().as_str() {
        "full" => 0,
        "long" => 1,
        "default" | "medium" => 2,
        "short" => 3,
        _ => bail!("invalid formatDate style"),
    }))
}
