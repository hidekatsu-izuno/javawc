//! Single-pass expansion used by security paths and domain keystores.
use std::borrow::Cow;

pub(in crate::runtime_cli::archive) fn expand<'a>(
    input: &'a str,
    lookup: impl Fn(&str) -> Option<String>,
) -> Result<Cow<'a, str>, String> {
    if !input.contains("${") {
        return Ok(Cow::Borrowed(input));
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some((prefix, expr)) = rest.split_once("${") {
        out.push_str(prefix);
        rest = &rest[prefix.len()..];
        if expr.starts_with('{') {
            let Some(end) = expr.find("}}") else { break };
            let (literal, tail) = rest.split_at(end + 4);
            out.push_str(literal);
            rest = tail;
        } else {
            let Some((key, tail)) = expr.split_once('}') else {
                break;
            };
            if key == "/" {
                out.push('/');
            } else {
                let value =
                    lookup(key).ok_or_else(|| format!("unable to expand property {key}"))?;
                out.push_str(&value);
            }
            rest = tail;
        }
    }
    out.push_str(rest);
    Ok(Cow::Owned(out))
}
