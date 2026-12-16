//! Attach XML Schema information to an already decoded, resolver-expanded DOM.
mod types;
mod values;
use super::super::validation::{Diagnostic, locations::Span};
use super::*;
use fastxml::schema::{
    Schema,
    types::{ContentModel, ElementDef, NsName, TypeDef},
};
pub(super) use types::Info;

const XSD: &str = "http://www.w3.org/2001/XMLSchema";

impl Xml {
    pub(in super::super) fn schema_source(&self) -> Option<Vec<u8>> {
        self.with_tree(|at, tree| {
            let root = if tree.nodes[at.id].code() == doc::ELEMENT {
                at.id
            } else {
                tree.root(at.id)?
            };
            transform::schema_input(tree, root).map(String::into_bytes)
        })
    }

    pub(in super::super) fn apply_schema(&self, schema: &Arc<Schema>) -> Option<Vec<Diagnostic>> {
        self.with_tree(|at, tree| {
            // In-place DOM validation may start at a nested element.
            let (root, original) = if tree.nodes[at.id].code() == doc::ELEMENT {
                (at.id, Vec::new())
            } else {
                (tree.root(at.id)?, std::mem::take(&mut tree.schema_locations))
            };
            let input = transform::schema_input(tree, root)?;
            let mut errors =
                super::super::validation::diagnostics(input.as_bytes(), schema, &original)?;
            // A recoverable validation error still leaves a usable document.
            tree.annotate(root, schema, &mut errors, &original);
            Some(errors)
        })
    }
}

fn matches_name(name: &Name, local: &str, namespace: Option<&str>) -> bool {
    name.local().unwrap_or(&name.qualified) == local
        && name.namespace.as_deref().unwrap_or("") == namespace.unwrap_or("")
}

fn children(ty: &TypeDef) -> &[ElementDef] {
    let TypeDef::Complex(ty) = ty else { return &[] };
    match &ty.content {
        ContentModel::Sequence(v)
        | ContentModel::All(v)
        | ContentModel::Choice(v)
        | ContentModel::ComplexExtension { elements: v, .. } => v,
        _ => &[],
    }
}

impl Tree {
    fn xsi_type(&self, id: Id) -> Option<NsName> {
        let attr = self.nodes[id].attributes().iter().copied().find(|&a| {
            matches_name(
                &self.attribute(a).name,
                "type",
                Some("http://www.w3.org/2001/XMLSchema-instance"),
            )
        })?;
        let value = String::from_utf16(&self.attribute_value(attr)).ok()?;
        let (prefix, local) = split_name(value.trim());
        let ns = match self.namespace_for(id, prefix) {
            Some(v) => String::from_utf16(&v).ok()?,
            None if prefix.is_none() => String::new(),
            None => return None,
        };
        Some(NsName::new(ns, local))
    }

    fn annotate(&mut self, root: Id, schema: &Schema, errors: &mut Vec<Diagnostic>, original: &[Span]) {
        let mut starts = original.iter();
        let mut pending: Vec<(Id, Option<&TypeDef>)> = vec![(root, None)];
        while let Some((id, parent)) = pending.pop() {
            let Kind::Element(name, _) = &self.nodes[id].kind else {
                continue;
            };
            let source = starts.next();
            let position = source.map(|span| span.start).unwrap_or((-1, -1));
            let local = name.local().unwrap_or(&name.qualified);
            let uri = name.namespace.as_deref().unwrap_or("");
            let Some(rule) = parent
                .into_iter()
                .flat_map(children)
                .find(|child| matches_name(name, &child.name, child.namespace.as_deref()))
                .or_else(|| schema.element_ns(uri, local))
            else {
                // Untyped subtrees still occupy source positions.
                for child in self.descendants(id) {
                    if matches!(self.nodes[child].kind, Kind::Element(..)) {
                        starts.next();
                    }
                }
                continue;
            };
            let rule = rule
                .ref_ns
                .as_ref()
                .and_then(|n| schema.element_ns(&n.namespace_uri, &n.local_name))
                .unwrap_or(rule);
            let target = schema.target_namespace.as_deref().unwrap_or("");
            let dynamic = self.xsi_type(id).filter(|n| {
                n.namespace_uri.as_ref() == XSD
                    || schema.type_ns(&n.namespace_uri, &n.local_name).is_some()
            });
            if let Some(n) = &dynamic {
                let ty = schema.type_ns(&n.namespace_uri, &n.local_name);
                if Info::new(schema, n.clone(), ty, None).blocked(schema, rule) {
                    errors.push(Diagnostic {
                        ids:source.and_then(|span|span.ids(false)),
                        position,
                        message: Arc::from(format!(
                            "Element {local} blocks substitution by {}",
                            n.local_name
                        )),
                    });
                }
            }
            let inline = dynamic.is_none() && rule.inline_type.is_some();
            let name = dynamic.or_else(|| rule.type_ns.clone()).unwrap_or_else(|| {
                if !inline {
                    return NsName::new(XSD, "anyType");
                }
                let mut generated = format!("#AnonType_{local}");
                if let Some(parent) = self.nodes[id]
                    .parent
                    .and_then(|p| self.nodes[p].schema_type.as_ref())
                    && let Some(path) = parent.name.local_name.strip_prefix("#AnonType_")
                {
                    generated.push_str(path);
                }
                NsName::new(target, generated)
            });
            let ty = if inline {
                rule.inline_type.as_ref()
            } else {
                schema.type_ns(&name.namespace_uri, &name.local_name)
            };

            if self.nodes[id].first.is_none()
                && let Some(value) = rule.default.as_ref().or(rule.fixed.as_ref())
            {
                let text = self.add(Kind::Characters(
                    doc::XML_TEXT_NODE,
                    value.encode_utf16().collect(),
                ));
                self.insert(id, text, None);
            }
            self.typed_content(schema, id, name, ty);
            let mut current = ty;
            let mut seen = std::collections::HashSet::new();
            let mut declared = std::collections::HashSet::new();
            while let Some(TypeDef::Complex(complex)) = current {
                if !seen.insert(std::ptr::from_ref(complex)) {
                    break;
                }
                current = complex
                    .base_ns
                    .as_ref()
                    .and_then(|n| schema.type_ns(&n.namespace_uri, &n.local_name));
                for attr in &complex.attributes {
                    if !declared.insert((&attr.namespace, &attr.name)) || attr.prohibited {
                        continue;
                    }
                    let attr = attr
                        .ref_ns
                        .as_ref()
                        .and_then(|n| schema.attribute_ns(&n.namespace_uri, &n.local_name))
                        .unwrap_or(attr);
                    let Kind::Element(_, attrs) = &self.nodes[id].kind else {
                        unreachable!()
                    };
                    let found = attrs.iter().copied().find(|&a| {
                        matches_name(
                            &self.attribute(a).name,
                            &attr.name,
                            attr.namespace.as_deref(),
                        )
                    });
                    let a = if let Some(a) = found {
                        a
                    } else if let Some(value) = attr.default.as_ref().or(attr.fixed.as_ref()) {
                        let name = Name::namespaced(
                            Arc::from(attr.name.as_str()),
                            attr.namespace.as_deref().map(Arc::from),
                        );
                        let mut data =
                            Attribute::new(name, Some(value.encode_utf16().collect()), Some(id));
                        data.specified = false;
                        let a = self.add(Kind::Attribute(data));
                        self.insert_sorted(id, a);
                        a
                    } else {
                        continue;
                    };
                    let n = attr.type_ns.clone().unwrap_or_else(|| {
                        if attr.inline_type.is_some() {
                            NsName::new(target, "")
                        } else {
                            NsName::new(XSD, "anySimpleType")
                        }
                    });
                    let definition = schema.type_ns(&n.namespace_uri, &n.local_name);
                    let raw = String::from_utf16_lossy(&self.attribute_value(a));
                    let (info, normalized) =
                        values::typed(schema, n, definition, attr.inline_type.as_deref(), &raw);
                    if raw != normalized {
                        let specified = self.attribute(a).specified;
                        self.set_attribute_value(a, Some(normalized.encode_utf16().collect()));
                        self.attribute_mut(a).specified = specified;
                    }
                    if info.derived(XSD, Some("ID"), 0) {
                        let data = self.attribute_mut(a);
                        data.is_id = true;
                        data.id_registered = true;
                    }
                    self.nodes[a].schema_type = Some(info);
                }
            }
            let mut child = self.nodes[id].last;
            while let Some(at) = child {
                pending.push((at, ty));
                child = self.nodes[at].previous;
            }
        }
    }
}
