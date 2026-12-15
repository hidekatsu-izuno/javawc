//! FULL patterns extracted by tools/MessageListPatterns.java on JDK 25.
use super::*;
use std::{collections::HashMap, fmt::Write, sync::LazyLock};

static PATTERNS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    let mut tags = HashMap::new();
    for line in include_str!("lists.tsv").lines() {
        let (locales, patterns) = line.split_once('\t').unwrap();
        for tag in locales.split_ascii_whitespace() {
            tags.insert(tag, patterns);
        }
    }
    tags
});

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Standard,
    Or,
    Unit,
}

pub(super) struct List {
    pub kind: Kind,
    patterns: [&'static str; 5],
}

impl List {
    pub fn new(location: &[String; 4], kind: Kind) -> Self {
        let [language, script, country, variant] = location.each_ref().map(String::as_str);
        let language = match language {
            "iw" => "he",
            "in" => "id",
            "ji" => "yi",
            "" => "und",
            other => other,
        };
        let tag = |parts: &[&str]| {
            parts
                .iter()
                .copied()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("-")
        };
        let tags = [
            tag(&[language, script, country, variant]),
            tag(&[language, script, country]),
            tag(&[language, script]),
            tag(&[language, country]),
        ];
        let row = tags
            .iter()
            .map(String::as_str)
            .chain([language, "und"])
            .find_map(|key| PATTERNS.get(key))
            .expect("JDK list root");
        let mut fields = row.split('\t');
        let groups: [[&str; 5]; 3] =
            std::array::from_fn(|_| std::array::from_fn(|_| fields.next().unwrap()));
        let patterns = groups[kind as usize];
        // toPattern chooses the first equal ListFormat in enum order.
        let kind = if patterns == groups[0] {
            Kind::Standard
        } else if patterns == groups[1] {
            Kind::Or
        } else {
            Kind::Unit
        };
        Self { kind, patterns }
    }

    fn pattern(&self, count: usize) -> String {
        let [start, middle, end, two, three] = self.patterns;
        match count {
            1 => "{0}".into(),
            2 => two.into(),
            3 => three.into(),
            _ => {
                let mut text = start.to_owned();
                let between = &middle[3..middle.len() - 3];
                for i in 2..count - 1 {
                    write!(text, "{between}{{{i}}}").unwrap();
                }
                text.push_str(&end[3..].replacen("{1}", &format!("{{{}}}", count - 1), 1));
                text
            }
        }
    }

    pub fn parse(&self, text: &[u16]) -> (Vec<Vec<u16>>, usize) {
        let [start, middle, end, two, three] = self.patterns;
        let separator = |pattern: &str| {
            pattern[3..]
                .split_once("{1}")
                .unwrap()
                .0
                // ListFormat uses the separators as regexes when estimating
                // arity. In the JDK 25 data the only metacharacters here are
                // grouping parentheses. The actual split below stays literal.
                .encode_utf16()
                .filter(|&unit| unit != u16::from(b'(') && unit != u16::from(b')'))
                .collect::<Vec<_>>()
        };
        let first = separator(start);
        let last = separator(end);
        let middle = separator(middle);
        let left = text
            .windows(first.len())
            .enumerate()
            .find(|(i, s)| *i > 0 && *s == first)
            .map(|(i, _)| i + first.len());
        let right = text.windows(last.len()).rposition(|s| s == last);
        if let (Some(a), Some(b)) = (left, right)
            && a <= b
        {
            let mut count = 3;
            let mut rest = &text[a..b];
            while let Some(i) = rest.windows(middle.len()).position(|s| s == middle) {
                count += 1;
                rest = &rest[i + middle.len()..];
            }
            if let Some(values) = split(&self.pattern(count), text) {
                return values;
            }
        }
        split(two, text)
            .or_else(|| split(three, text))
            .unwrap_or_else(|| (vec![text.to_vec()], text.len()))
    }
}

// Match the literal separators in a generated pattern at UTF-16 offsets,
// retaining lone surrogates in list elements.
fn split(mut pattern: &str, text: &[u16]) -> Option<(Vec<Vec<u16>>, usize)> {
    let mut cursor = 0;
    let mut values = Vec::new();
    while let Some((_, tail)) = pattern.split_once('}') {
        let end = tail.find('{').unwrap_or(tail.len());
        let separator = tail[..end].encode_utf16().collect::<Vec<_>>();
        let next = if separator.is_empty() {
            text.len()
        } else {
            cursor
                + text[cursor..]
                    .windows(separator.len())
                    .position(|s| s == separator)?
        };
        values.push(text[cursor..next].to_vec());
        cursor = next + separator.len();
        pattern = &tail[end..];
    }
    Some((values, cursor))
}

pub(super) fn pattern<T>(
    mut caller: Caller<'_, T>,
    handle: Handle,
    template: GuestArray,
    index: i32,
    count: i32,
) -> Result<GuestArray> {
    let Some(Part::Argument {
        format: Format::List(list),
        ..
    }) = program(&caller, &handle)?.parts.get(index as usize)
    else {
        wasmtime::bail!("invalid list format position");
    };
    // A nested MessageFormat reports the first argument over the JDK limit.
    let text = list.pattern(count.clamp(1, 10001) as usize);
    char_array(&mut caller, &template, text.encode_utf16())
}
