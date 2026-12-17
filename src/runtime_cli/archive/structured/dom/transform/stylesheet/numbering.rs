//! Number siblings in source order even when xsl:sort changes processing order.
use super::*;
use std::collections::HashSet;

// Simple unions can be tested while counting. Only paths and predicates
// require a snapshot-local XPath result. Scope those by instruction and
// attribute, since the same prefix can have different local bindings.
#[derive(Clone, PartialEq, Eq, Hash)]
enum PatternKey {
    Names(Arc<[String]>),
    Path(Id, bool),
}
struct Pattern {
    key: PatternKey,
    filters: Vec<pattern::Filter>,
}
type Results = HashMap<PatternKey, HashSet<usize>>;
impl Pattern {
    fn parse(tree: &Tree, id: Id, source: &str, from: bool) -> Option<Self> {
        let branches = pattern::branches(source)?;
        if let Some(names) = branches
            .iter()
            .map(|key| pattern::step(tree, id, key).map(|(name, _)| name))
            .collect::<Option<Vec<_>>>()
        {
            return Some(Self {
                key: PatternKey::Names(names.into()),
                filters: vec![],
            });
        }
        let mut filters = vec![];
        for (i, branch) in branches.into_iter().enumerate() {
            filters.push(pattern::Filter::compile(tree, id, branch, i)?.1);
        }
        Some(Self {
            key: PatternKey::Path(id, from),
            filters,
        })
    }

    fn prepare(&self, doc: &fastxml::XmlDocument, results: &mut Results) -> Option<()> {
        if self.filters.is_empty() || results.contains_key(&self.key) {
            return Some(());
        }
        let mut ids = HashSet::new();
        for filter in &self.filters {
            ids.extend(filter.nodes(doc)?.iter().map(XmlNode::id));
        }
        results.insert(self.key.clone(), ids);
        Some(())
    }

    fn matches(&self, node: &XmlNode, results: &Results) -> bool {
        match &self.key {
            PatternKey::Names(keys) => {
                let mut found = false;
                pattern::candidates(node, |s| found |= keys.iter().any(|name| name == s));
                found
            }
            PatternKey::Path(..) => results[&self.key].contains(&node.id()),
        }
    }
}

pub(super) struct Number {
    value: Option<Select>,
    count: Option<Pattern>,
    from: Option<Pattern>,
    level: Level,
    format: AttributeValue,
    grouping: Option<(AttributeValue, AttributeValue)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Level {
    Single,
    Multiple,
    Any,
}

// Snapshot-local positions. For the default pattern index all expanded
// names in one pass, including when every sibling has a different name.
#[derive(Default)]
pub(super) struct Index {
    defaults: HashMap<usize, usize>,
    results: Results,
    document: HashMap<(Option<PatternKey>, Option<PatternKey>), HashMap<usize, usize>>,
    patterns: HashMap<PatternKey, HashMap<usize, usize>>,
}

fn default_key(node: &XmlNode) -> Option<String> {
    let mut key = None;
    // The last candidate is the most specific (expanded name or PI target).
    pattern::candidates(node, |s| key = Some(s.to_owned()));
    key
}

fn matches(node: &XmlNode, key: &str) -> bool {
    let mut found = false;
    pattern::candidates(node, |s| found |= s == key);
    found
}

impl Index {
    // Walk once per distinct count/from combination. A default count
    // tracks each expanded name separately in the same traversal.
    fn document_position(&mut self, node: &XmlNode, number: &Number) -> Option<usize> {
        if matches!(node.get_type(), NodeType::Attribute | NodeType::Namespace) {
            return None;
        }
        let positions = self
            .document
            .entry((
                number.count.as_ref().map(|p| p.key.clone()),
                number.from.as_ref().map(|p| p.key.clone()),
            ))
            .or_insert_with(|| {
                let mut root = node.clone();
                while let Some(parent) = root.get_parent() {
                    root = parent;
                }
                let mut stack = vec![root];
                let mut positions = HashMap::new();
                let mut totals = HashMap::new();
                let mut current = 0;
                while let Some(next) = stack.pop() {
                    if number
                        .from
                        .as_ref()
                        .is_some_and(|key| key.matches(&next, &self.results))
                    {
                        totals.clear();
                        current = 0;
                    } else if let Some(key) = &number.count {
                        current += usize::from(key.matches(&next, &self.results));
                    } else if let Some(key) = default_key(&next) {
                        let total = totals.entry(key).or_insert(0);
                        *total += 1;
                        current = *total;
                    }
                    positions.insert(next.id(), current);
                    stack.extend(next.get_child_nodes().into_iter().rev());
                }
                positions
            });
        positions.get(&node.id()).copied()
    }

    fn position(&mut self, node: &XmlNode, count: Option<&Pattern>) -> Option<usize> {
        if matches!(node.get_type(), NodeType::Document | NodeType::Attribute) {
            return Some(1);
        }
        let positions = match count {
            Some(key) => self.patterns.entry(key.key.clone()).or_default(),
            None => &mut self.defaults,
        };
        if let Some(&n) = positions.get(&node.id()) {
            return Some(n);
        }
        let mut totals = HashMap::new();
        let mut n = 0;
        for child in node.get_parent()?.get_child_nodes() {
            let pos = if let Some(key) = count {
                if !key.matches(&child, &self.results) {
                    continue;
                }
                n += 1;
                n
            } else {
                let Some(key) = default_key(&child) else {
                    continue;
                };
                let total = totals.entry(key).or_insert(0);
                *total += 1;
                *total
            };
            positions.insert(child.id(), pos);
        }
        positions.get(&node.id()).copied()
    }
}

impl Number {
    pub(super) fn compile(tree: &Tree, id: Id) -> Option<Self> {
        if children(tree, id).next().is_some()
            || ["lang", "letter-value"]
                .iter()
                .any(|key| attr(tree, id, key).is_some())
        {
            return None;
        }
        let level = match attr(tree, id, "level").as_deref() {
            None | Some("single") => Level::Single,
            Some("multiple") => Level::Multiple,
            Some("any") => Level::Any,
            _ => return None,
        };
        let from = match attr(tree, id, "from") {
            Some(key) => Some(Pattern::parse(tree, id, &key, true)?),
            None => None,
        };
        let value = match attr(tree, id, "value") {
            Some(expr) => Some(Select::parse(&expr)?),
            None => None,
        };
        let count = match attr(tree, id, "count") {
            Some(key) => Some(Pattern::parse(tree, id, &key, false)?),
            None => None,
        };
        let grouping = match (
            attr(tree, id, "grouping-size"),
            attr(tree, id, "grouping-separator"),
        ) {
            (Some(size), Some(separator)) => Some((
                AttributeValue::parse(&size)?,
                AttributeValue::parse(&separator)?,
            )),
            _ => None,
        };
        let format = AttributeValue::parse(attr(tree, id, "format").as_deref().unwrap_or("1"))?;
        Some(Self {
            value,
            count,
            from,
            level,
            grouping,
            format,
        })
    }

    pub(super) fn render(&self, run: &mut Run, c: Context) -> Option<String> {
        let format = String::from_utf16(&self.format.render(run, c)?).ok()?;
        let grouping = if let Some((size, separator)) = &self.grouping {
            let size = String::from_utf16(&size.render(run, c)?)
                .ok()?
                .trim()
                .parse::<usize>()
                .ok()?;
            let separator = String::from_utf16(&separator.render(run, c)?)
                .ok()?
                .parse::<char>()
                .ok()?;
            (size != 0).then_some((size, separator))
        } else {
            None
        };
        // XSLTC shares a NodeCounter per level for default patterns.
        // setStartNode does not clear a previous setValue.
        let shared = self.count.is_none() && self.from.is_none();
        let slot = self.level as usize;
        let explicit = if let Some(expr) = &self.value {
            let value = expr.evaluate(run, c)?.to_number();
            if shared {
                run.counters[slot] = Some(value);
            }
            Some(value)
        } else if shared {
            run.counters[slot]
        } else {
            None
        };
        if let Some(value) = explicit {
            if !value.is_finite() || value < 0.5 {
                return Some(XPathResult::Number(value).to_string_value());
            }
            return format_list(&[value.round()], &format, grouping);
        }
        for pattern in self.count.iter().chain(self.from.iter()) {
            pattern.prepare(run.doc, &mut run.numbers.results)?;
        }
        if self.level == Level::Any {
            let n = run.numbers.document_position(c.node, self)?;
            return if n == 0 {
                Some(String::new())
            } else {
                format_list(&[n as f64], &format, grouping)
            };
        }
        if self.level == Level::Single && self.count.is_none() && self.from.is_none() {
            return format_list(
                &[run.numbers.position(c.node, None)? as f64],
                &format,
                grouping,
            );
        }
        let mut values = Vec::new();
        let default = self.count.is_none().then(|| default_key(c.node)).flatten();

        for node in std::iter::successors(Some(c.node.clone()), |node| node.get_parent()) {
            if self
                .from
                .as_ref()
                .is_some_and(|from| from.matches(&node, &run.numbers.results))
            {
                break;
            }
            let selected = match &self.count {
                Some(pattern) => pattern.matches(&node, &run.numbers.results),
                None => matches(&node, default.as_deref()?),
            };
            if selected {
                values.push(run.numbers.position(&node, self.count.as_ref())? as f64);
                if self.level == Level::Single {
                    break;
                }
            }
        }
        values.reverse();
        format_list(&values, &format, grouping)
    }
}

// Reuse the final formatting token and separator for deeper levels.
fn format_list(values: &[f64], format: &str, grouping: Option<(usize, char)>) -> Option<String> {
    if values.is_empty() {
        return Some(String::new());
    }
    let punctuation = |c: char| !c.is_alphanumeric();
    let mut rest = format.trim_start_matches(punctuation);
    let mut result = format[..format.len() - rest.len()].to_owned();
    let mut token = "1";
    let mut separator = ".";
    for (i, &value) in values.iter().enumerate() {
        if rest.starts_with(char::is_alphanumeric) {
            let end = rest.find(punctuation).unwrap_or(rest.len());
            token = &rest[..end];
            rest = &rest[end..];
        }
        let digits = format_number(value, token)?;
        if let Some((size, separator)) = grouping
            && token.ends_with('1')
        {
            for (index, digit) in digits.bytes().enumerate() {
                if index > 0 && (digits.len() - index) % size == 0 {
                    result.push(separator);
                }
                result.push(digit as char);
            }
        } else {
            result.push_str(&digits);
        }
        if i + 1 < values.len() {
            if let Some(start) = rest.find(char::is_alphanumeric) {
                separator = &rest[..start];
                rest = &rest[start..];
            }
            result.push_str(separator);
        }
    }
    result.push_str(&rest[rest.trim_end_matches(punctuation).len()..]);
    Some(result)
}

fn format_number(n: f64, token: &str) -> Option<String> {
    let text = match token {
        "A" | "a" if n < u64::MAX as f64 => {
            let mut value = n as u64;
            let mut digits = Vec::new();
            while value > 0 {
                value -= 1;
                digits.push((token.as_bytes()[0] + (value % 26) as u8) as char);
                value /= 26;
            }
            digits.into_iter().rev().collect()
        }
        "I" | "i" if n < 4000.0 => {
            let mut value = n as u32;
            let mut result = String::new();
            for (unit, letters) in [
                (1000, "M"),
                (900, "CM"),
                (500, "D"),
                (400, "CD"),
                (100, "C"),
                (90, "XC"),
                (50, "L"),
                (40, "XL"),
                (10, "X"),
                (9, "IX"),
                (5, "V"),
                (4, "IV"),
                (1, "I"),
            ] {
                while value >= unit {
                    value -= unit;
                    result.push_str(letters);
                }
            }
            if token == "i" {
                result.make_ascii_lowercase();
            }
            result
        }
        _ if token.strip_suffix('1')?.bytes().all(|b| b == b'0') => {
            let digits = format!("{n:.0}");
            "0".repeat(token.len().saturating_sub(digits.len())) + &digits
        }
        _ => return None,
    };
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_levels_with_last_token_repeated() {
        assert_eq!(
            format_list(&[1234567.], "1", Some((3, ','))).as_deref(),
            Some("1,234,567")
        );
        assert_eq!(
            format_list(&[2., 4., 27., 3.], "(I.01-a)", None).as_deref(),
            Some("(II.04-aa-c)")
        );
        assert_eq!(
            format_list(&[1., 2., 3.], "[1]", None).as_deref(),
            Some("[1.2.3]")
        );
        assert_eq!(format_list(&[], "(1)", None).as_deref(), Some(""));
    }
}
