//! Stable multi-column sorting in the context of the original node list.
use super::*;

pub(super) struct Locale {
    pub release: i32,
    pub parts: [String; 4],
}

impl Locale {
    fn resolve(&self, tag: &str) -> [String; 4] {
        if tag.is_empty() {
            return self.parts.clone();
        }
        let mut fields = tag.splitn(3, '-');
        let language = fields.next().unwrap_or_default().to_ascii_lowercase();
        let country = fields.next().unwrap_or_default().to_ascii_uppercase();
        let variant = fields.next().unwrap_or_default().to_ascii_uppercase();
        [language, String::new(), country, variant]
    }
}

struct Sort {
    select: Select,
    kind: AttributeValue,
    order: AttributeValue,
    lang: AttributeValue,
}

enum Column {
    Numbers(Vec<f64>),
    Text(Vec<Vec<u16>>),
}

impl Column {
    fn compare(&self, a: usize, b: usize) -> std::cmp::Ordering {
        match self {
            Self::Text(keys) => keys[a].cmp(&keys[b]),
            Self::Numbers(keys) => {
                let (x, y) = (keys[a], keys[b]);
                // XSLT places NaNs before every number in ascending order.
                x.partial_cmp(&y)
                    .unwrap_or_else(|| y.is_nan().cmp(&x.is_nan()))
            }
        }
    }
}

pub(super) struct Selection {
    select: Select,
    sorts: Vec<Sort>,
}

impl Selection {
    pub(super) fn compile(tree: &Tree, id: Id, select: Select) -> Option<Self> {
        let mut sorts = Vec::new();
        for child in children(tree, id).take_while(|&i| instruction(tree, i) == Some("sort")) {
            if children(tree, child).next().is_some() || attr(tree, child, "case-order").is_some() {
                return None;
            }
            let option = |name, default: &str| {
                AttributeValue::parse(attr(tree, child, name).as_deref().unwrap_or(default))
            };
            sorts.push(Sort {
                select: Select::parse(&attr(tree, child, "select").unwrap_or_else(|| ".".into()))?,
                kind: option("data-type", "text")?,
                order: option("order", "ascending")?,
                lang: option("lang", "")?,
            });
        }
        Some(Self { select, sorts })
    }

    pub(super) fn nodes(&self, run: &Run, c: Context) -> Option<Vec<XmlNode>> {
        let XPathResult::Nodes(nodes) = self.select.evaluate(run, c)? else {
            return None;
        };
        if self.sorts.is_empty() || nodes.len() < 2 {
            return Some(nodes);
        }
        let mut columns = Vec::with_capacity(self.sorts.len());
        for sort in &self.sorts {
            // Attributes use the caller context. The select expression uses
            // the unsorted position and size even on secondary columns.
            let option = |v: &AttributeValue| String::from_utf16(&v.render(run, c)?).ok();
            let descending = match option(&sort.order)?.as_str() {
                "ascending" => false,
                "descending" => true,
                _ => return None,
            };
            let values = nodes.iter().enumerate().map(|(i, node)| {
                sort.select.evaluate(
                    run,
                    Context {
                        node,
                        position: i + 1,
                        size: nodes.len(),
                    },
                )
            });
            let column = match option(&sort.kind)?.as_str() {
                "number" => Column::Numbers(
                    values
                        .map(|v| Some(v?.to_number()))
                        .collect::<Option<_>>()?,
                ),
                "text" => {
                    let parts = run.locale.resolve(&option(&sort.lang)?);
                    let data =
                        crate::runtime_cli::archive::collator::data(run.locale.release).ok()?;
                    let profile = data.profile(&parts);
                    let table = &data.tables[profile.table as usize];
                    let mut text = Vec::new();
                    Column::Text(
                        values
                            .map(|v| {
                                text.clear();
                                text.extend(v?.to_string_value().encode_utf16());
                                Some(javawc::java::collation::key(
                                    table,
                                    &text,
                                    profile.strength,
                                    profile.decomposition,
                                ))
                            })
                            .collect::<Option<_>>()?,
                    )
                }
                _ => return None,
            };
            columns.push((column, descending));
        }
        let mut indexed: Vec<_> = nodes.into_iter().enumerate().collect();
        indexed.sort_by(|(a, _), (b, _)| {
            for (column, descending) in &columns {
                let order = column.compare(*a, *b);
                if !order.is_eq() {
                    return if *descending { order.reverse() } else { order };
                }
            }
            std::cmp::Ordering::Equal
        });
        Some(indexed.into_iter().map(|(_, node)| node).collect())
    }
}
