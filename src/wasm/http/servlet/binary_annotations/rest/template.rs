//! Keep the literal servlet prefix separate from REST template syntax.
use super::*;
use crate::java::compiler::emit::rest::{Capture, Tail};

pub(super) struct Pattern {
    pub mapping: String,
    pub tail: Tail,
    pub variables: BTreeMap<String, Capture>,
}

fn literal_path(text: &str) -> bool {
    !text.contains(['*', '?', '#', '\\', '{', '}'])
        && !text.split('/').any(|part| matches!(part, "." | ".."))
}

// A repetition such as {2,4} is part of the expression. Ignore escaped braces
// and braces in character classes, including classes that contain slashes.
fn end_of_variable(text: &str) -> Option<usize> {
    let mut depth = 0;
    let mut class = false;
    let mut iter = text.char_indices();
    while let Some((i, ch)) = iter.next() {
        match ch {
            '\\' => {
                iter.next()?;
            }
            '[' => class = true,
            ']' => class = false,
            '{' if !class => depth += 1,
            '}' if !class && depth == 0 => return Some(i),
            '}' if !class => depth -= 1,
            _ => {}
        }
    }
    None
}

pub(super) fn pattern(parts: [&str; 3]) -> Result<Pattern> {
    let mut path = String::new();
    for part in parts {
        let part = part.trim_matches('/');
        if !part.is_empty() {
            path.push('/');
            path.push_str(part);
        }
    }
    let mut variables = BTreeMap::new();
    let Some(first) = path.find('{') else {
        ensure!(
            literal_path(&path) && valid_pattern(&path),
            "invalid REST path {path}"
        );
        return Ok(Pattern {
            mapping: path,
            tail: Tail::Segments(vec![]),
            variables,
        });
    };
    let prefix = path[..first].rfind('/').context("missing REST prefix")?;
    let mapping = format!("{}/*", &path[..prefix]);
    ensure!(
        literal_path(&path[..prefix]) && valid_pattern(&mapping),
        "invalid REST path {path}"
    );
    let suffix = &path[prefix..];
    let mut remaining = suffix;
    let mut expression = String::new();
    let mut explicit = 0;
    let mut literals = 0;
    let mut simple = true;
    while let Some((before, body)) = remaining.split_once('{') {
        ensure!(literal_path(before), "invalid REST path {path}");
        literals += before.encode_utf16().count();
        expression.push_str(&regex::escape(before));
        let end =
            end_of_variable(body).with_context(|| format!("unterminated REST template {path}"))?;
        remaining = &body[end + 1..];
        let (key, re) = match body[..end].split_once(':') {
            Some((key, re)) => {
                explicit += 1;
                let re = re.trim();
                ensure!(!re.is_empty(), "empty REST expression on {path}");
                regex::Regex::new(re)
                    .with_context(|| format!("invalid REST expression on {path}"))?;
                (key, re)
            }
            None => (&body[..end], "[^/]+"),
        };
        let key = key.trim();
        ensure!(
            !key.is_empty() && !key.contains(['{', '}', '/']),
            "unsupported REST template {path}"
        );
        simple &= before.ends_with('/') && (remaining.is_empty() || remaining.starts_with('/'));
        let group = variables.len() + 1;
        ensure!(
            variables
                .insert(key.to_owned(), Capture::Group(group))
                .is_none(),
            "duplicate REST path variable {key} on {path}"
        );
        // Named groups keep argument positions stable when user expressions
        // contain capturing parentheses or variable names contain punctuation.
        expression.push_str(&format!("(?<rest{group}>{re})"));
    }
    ensure!(literal_path(remaining), "invalid REST path {path}");
    let tail = if simple && explicit == 0 {
        let mut parts = Vec::new();
        for (i, segment) in suffix[1..].split('/').enumerate() {
            ensure!(!segment.is_empty(), "unsupported REST template {path}");
            if let Some(key) = segment.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
                variables.insert(
                    key.trim().to_owned(),
                    Capture::Segment(i32::try_from(i + 1)?),
                );
                parts.push(None);
            } else {
                parts.push(Some(segment.to_owned()));
            }
        }
        Tail::Segments(parts)
    } else {
        literals += remaining.encode_utf16().count();
        expression.push_str(&regex::escape(remaining));
        regex::Regex::new(&expression).with_context(|| format!("invalid REST template {path}"))?;
        Tail::Regex {
            expression,
            literals,
            captures: variables.len(),
            explicit,
        }
    };
    Ok(Pattern {
        mapping,
        tail,
        variables,
    })
}
