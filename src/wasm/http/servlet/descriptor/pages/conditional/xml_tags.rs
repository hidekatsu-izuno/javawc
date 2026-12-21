//! Resolve XPath scope prefixes at translation time. Quoted XPath strings
//! never introduce variables, and no request data becomes expression text.
use super::*;
use crate::java::compiler::emit::jsp::{XPath, XmlParse};

fn binding(name: &str) -> Result<Value> {
    let Some((prefix, key)) = name.split_once(':') else {
        return Ok(Value::Lookup(name.into()));
    };
    ensure!(
        !key.is_empty() && !key.contains(':'),
        "invalid XPath variable {name}"
    );
    let key = Box::new(Value::Literal(key.into()));
    Ok(match prefix {
        "pageScope" => Value::PageAttribute(key),
        "requestScope" => Value::Attribute(key),
        "sessionScope" => Value::SessionAttribute(key),
        "applicationScope" => Value::ApplicationAttribute(key),
        "param" => Value::Parameter(key),
        "header" => Value::Header(key),
        "initParam" => Value::InitParameter(key),
        "cookie" => Value::ScopedMember(Box::new(Value::Cookie(key)), "value".into()),
        _ => bail!("unsupported XPath variable prefix {prefix}"),
    })
}

fn select(text: &str, mode: u8) -> Result<Value> {
    ensure!(!text.trim().is_empty(), "empty XPath select");
    let mut expression = String::new();
    let mut variables = vec![];
    let mut indices = BTreeMap::new();
    let mut quote = None;
    let mut rest = text;
    while let Some(ch) = rest.chars().next() {
        rest = &rest[ch.len_utf8()..];
        if let Some(delim) = quote {
            if ch == delim {
                quote = None;
            }
        } else if matches!(ch, '\'' | '"') {
            quote = Some(ch);
        } else if ch == '$' {
            let end = rest
                .find(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '-' | ':' | '.'))
                .unwrap_or(rest.len());
            let name = &rest[..end];
            ensure!(!name.is_empty(), "expected XPath variable after $");
            let index = if let Some(i) = indices.get(name) {
                *i
            } else {
                let i = variables.len();
                variables.push(binding(name)?);
                indices.insert(name, i);
                i
            };
            expression.push_str(&format!("$v{index}"));
            rest = &rest[end..];
            continue;
        }
        expression.push(ch);
    }
    ensure!(quote.is_none(), "unclosed XPath string");
    Ok(Value::XPath(Box::new(XPath {
        expression,
        variables,
        mode,
    })))
}

fn output(
    attrs: &mut BTreeMap<&str, &str>,
    key: &str,
    scope: &str,
) -> Result<Option<(String, Scope)>> {
    let Some(var) = attrs.remove(key) else {
        return Ok(None);
    };
    ensure!(
        !var.is_empty() && !var.contains("${") && !var.contains("#{"),
        "expected static XML variable"
    );
    Ok(Some((
        var.into(),
        super::super::scope(attrs.remove(scope))?.unwrap_or(Scope::Page),
    )))
}

impl Page<'_> {
    pub(super) fn xml_action(
        &self,
        tag: &str,
        kind: &str,
        attrs: &mut BTreeMap<&str, &str>,
    ) -> Result<Action> {
        if matches!(kind, "choose" | "otherwise") {
            return self.core_action(tag, kind, attrs);
        }
        if kind == "param" {
            ensure!(
                self.open
                    .iter()
                    .any(|o| matches!(o.action, Action::XmlTransform(_))),
                "x:param outside x:transform"
            );
            let name = self.attribute(attrs.remove("name").context("missing x:param name")?)?;
            let value = attrs
                .remove("value")
                .map(|v| self.attribute(v))
                .transpose()?;
            return Ok(Action::XmlParam(name, value));
        }
        if kind == "transform" {
            let var = output(attrs, "var", "scope")?;
            let result = attrs
                .remove("result")
                .map(|v| self.attribute(v))
                .transpose()?;
            ensure!(
                var.is_none() || result.is_none(),
                "x:transform cannot combine var and result"
            );
            let sheet =
                self.attribute(attrs.remove("xslt").context("missing x:transform xslt")?)?;
            let sheet_id = attrs
                .remove("xsltSystemId")
                .map(|v| self.attribute(v))
                .transpose()?;
            let doc = attrs
                .remove("doc")
                .or_else(|| attrs.remove("xml"))
                .map(|v| self.attribute(v))
                .transpose()?;
            let doc_id = attrs
                .remove("docSystemId")
                .or_else(|| attrs.remove("xmlSystemId"))
                .map(|v| self.attribute(v))
                .transpose()?;
            return Ok(Action::XmlTransform(Box::new(XmlTransform {
                var,
                result,
                sheet,
                sheet_id,
                doc,
                doc_id,
            })));
        }
        if kind == "parse" {
            let var = output(attrs, "var", "scope")?;
            let dom = output(attrs, "varDom", "scopeDom")?;
            ensure!(
                var.is_some() || dom.is_some(),
                "parse requires var or varDom"
            );
            ensure!(
                var.is_none() || dom.is_none(),
                "parse cannot combine var and varDom"
            );
            let doc = attrs
                .remove("doc")
                .or_else(|| attrs.remove("xml"))
                .map(|s| self.attribute(s))
                .transpose()?;
            let system_id = attrs
                .remove("systemId")
                .map(|s| self.attribute(s))
                .transpose()?;
            let spec = Box::new(XmlParse {
                var,
                dom,
                doc,
                system_id,
                filter: attrs
                    .remove("filter")
                    .map(|s| self.attribute(s))
                    .transpose()?,
            });
            return Ok(if spec.doc.is_some() {
                Action::Empty(Part::XmlParse(spec, vec![]), "unexpected parse body with doc or xml")
            } else {
                Action::XmlParse(spec)
            });
        }
        let mode = match kind {
            "out" => 0,
            "if" | "when" => 2,
            "forEach" => 3,
            "set" => 5,
            _ => bail!("unsupported JSTL action {tag}"),
        };
        let path = select(
            attrs
                .remove("select")
                .with_context(|| format!("missing {tag} select"))?,
            mode,
        )?;
        Ok(match kind {
            "out" => {
                let escape = match attrs
                    .remove("escapeXml")
                    .map(|v| self.attribute(v))
                    .transpose()?
                {
                    None => Value::Boolean(true),
                    Some(Value::Literal(text)) => Value::Boolean(text.eq_ignore_ascii_case("true")),
                    Some(value) => value,
                };
                Action::Empty(
                    Part::Expression(Value::Output {
                        value: Box::new(path),
                        default: None,
                        escape: Box::new(escape),
                    }),
                    "unexpected XML out body",
                )
            }
            "set" => {
                let (key, scope) = variable(attrs)?;
                Action::Empty(
                    Part::Variable {
                        key,
                        scope: Some(scope.unwrap_or(Scope::Page)),
                        value: Some(path),
                    },
                    "unexpected XML set body",
                )
            }
            "if" => Action::If(
                path,
                attrs
                    .contains_key("var")
                    .then(|| variable(attrs))
                    .transpose()?,
            ),
            "when" => Action::When(path),
            "forEach" => self.iteration(kind, attrs, Some(path))?,
            _ => unreachable!(),
        })
    }
}
