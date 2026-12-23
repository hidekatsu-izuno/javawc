//! Application-provided CompactNumberFormat patterns. Never intern guest input.
use super::*;
use regex::Regex;

impl Decimal {
    pub(in crate::runtime_cli::archive::message_format) fn custom_compact(
        release: i32,
        base: &str,
        inputs: &[String],
        rules: &str,
    ) -> Result<Self, Error> {
        let mut fallback = Decimal::compile(base)?;
        fallback.max_fraction = 0;
        fallback.min_fraction = 0;
        let patterns = inputs
            .iter()
            .enumerate()
            .map(|(index, input)| group(index, input))
            .collect::<Result<Vec<_>, _>>()?;
        let mut decimal = Decimal::compile("0")?;
        decimal.max_integer = 309;
        decimal.compact = Some(Arc::new(Compact {
            description: format!("{base}\", compact patterns: \"[{}]", inputs.join(", ")),
            release,
            fallback: Some(fallback),
            rules: Cow::Owned(normalize(rules)?),
            patterns,
        }));
        Ok(decimal)
    }
}

fn normalize(rules: &str) -> Result<String, Error> {
    if rules.encode_utf16().count() > 2048 {
        return Err(Error::invalid("plural rules is too long (> 2,048)"));
    }
    static RULE: LazyLock<Regex> = LazyLock::new(|| {
        let term = r"[niftvwe](?:\s*[%/]\s*[0-9]+)?\s*!?=\s*[0-9]+(?:\.\.[0-9]+)?(?:,[0-9]+(?:\.\.[0-9]+)?)*";
        Regex::new(&format!(
            r"^(?:zero|one|two|few|many):\s*{term}(?:\s*(?:and|or)\s*{term})*$"
        ))
        .unwrap()
    });
    static OP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!=|=|%|/|and|or").unwrap());
    let mut out = Vec::new();
    for rule in rules.split(';').map(str::trim) {
        if rule.is_empty() || rule == "other:" {
            continue;
        }
        if !RULE.is_match(rule) {
            return Err(Error::invalid(format!(
                "Invalid plural rules syntax: {rule}"
            )));
        }
        let compact: String = rule.chars().filter(|ch| !ch.is_whitespace()).collect();
        out.push(OP.replace_all(&compact, " $0 ").into_owned());
    }
    Ok(out.join(";"))
}

fn group(index: usize, input: &str) -> Result<Vec<Pattern>, Error> {
    static FORMS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(zero|one|two|few|many|other):((?:' '|[^ ])+)").unwrap());
    if input.is_empty() {
        return Ok(Vec::new());
    }
    if let Some(body) = input.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
        FORMS
            .captures_iter(body)
            .map(|c| parse(index, input, &c[1], &c[2]))
            .collect()
    } else {
        Ok(vec![parse(index, input, "other", input)?])
    }
}

pub(super) fn parse(
    index: usize,
    input: &str,
    category: &str,
    spec: &str,
) -> Result<Pattern, Error> {
    let tokens = tokens(spec)
        .map_err(|_| Error::invalid(format!("Invalid single quote in pattern \"{spec}\"")))?;
    let invalid = |ch: char| {
        Error::invalid(format!(
            "Unquoted special character '{ch}' in pattern \"{spec}\""
        ))
    };
    let mut divider = None;
    for (i, &(ch, quoted)) in tokens.iter().enumerate() {
        if quoted {
            continue;
        }
        match ch {
            ';' if divider.is_none() && tokens[..i].contains(&('0', false)) => divider = Some(i),
            ';' | '.' | ',' | '#' | '%' | '‰' | '¤' => return Err(invalid(ch)),
            _ => {}
        }
    }
    let parts = |start: usize, end: usize| {
        let sub = &tokens[start..end];
        let pos = sub
            .iter()
            .position(|t| *t == ('0', false))
            .unwrap_or(sub.len());
        let width = sub[pos..]
            .iter()
            .take_while(|&&t| t == ('0', false))
            .count();
        (&sub[..pos], width, &sub[pos + width..])
    };
    let (before, width, after) = parts(0, divider.unwrap_or(tokens.len()));
    let negative = divider.and_then(|i| {
        let (prefix, _, suffix) = parts(i + 1, tokens.len());
        (prefix != before || suffix != after).then(|| Affix {
            before: affix(prefix),
            after: affix(suffix),
        })
    });
    let power = if before.is_empty() && after.is_empty() {
        0
    } else {
        (index + 1).checked_sub(width.max(1)).ok_or_else(|| Error::invalid(format!(
            "Invalid Pattern [{input}]: min integer digits specified exceeds the limit for the index {index}"
        )))? as i32
    };
    Ok(Pattern {
        category: Cow::Owned(category.to_owned()),
        prefix: token_text(before),
        suffix: token_text(after),
        power,
        digits: width != 0,
        negative,
    })
}
