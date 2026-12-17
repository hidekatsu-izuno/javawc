use super::{Page, Value};
use anyhow::{Result, ensure};

impl Page<'_> {
    // Sequence has the lowest precedence. Assignment associates to the
    // right, so split at the first assignment in each sequence element.
    pub(super) fn assignment(&self, text: &str, depth: usize) -> Result<Option<Value>> {
        if !text.contains([';', '=']) {
            return Ok(None);
        }
        let mut nesting = 0usize;
        let mut quote = None;
        let mut chars = text.char_indices();
        let mut assign = None;
        let mut arrow = false;
        let mut start = 0;
        let mut sequence = Vec::new();
        while let Some((i, ch)) = chars.next() {
            if let Some(end) = quote {
                if ch == '\\' {
                    chars.next();
                } else if ch == end {
                    quote = None;
                }
                continue;
            }
            match ch {
                '\'' | '"' => quote = Some(ch),
                '(' | '[' | '{' => nesting += 1,
                ')' | ']' | '}' => nesting = nesting.saturating_sub(1),
                _ if nesting != 0 => (),
                ';' => {
                    sequence.push(self.argument(&text[start..i], depth + 1)?);
                    start = i + 1;
                }
                '-' if text[i + 1..].starts_with('>') => arrow = true,
                '=' if !arrow
                    && !text[..i].ends_with(['=', '!', '<', '>', '+'])
                    && !text[i + 1..].starts_with('=') =>
                {
                    assign.get_or_insert(i);
                }
                _ => (),
            }
        }
        if !sequence.is_empty() {
            sequence.push(self.argument(&text[start..], depth + 1)?);
            return Ok(Some(Value::Sequence(sequence)));
        }
        let Some(i) = assign else { return Ok(None) };
        // A formal shadows attribute reads. A bare assignment still writes
        // through the scoped attribute resolver, leaving that formal intact.
        let target = if self.parameter(text[..i].trim()).is_some() {
            Value::Lookup(text[..i].trim().into())
        } else {
            self.argument(&text[..i], depth + 1)?
        };
        ensure!(
            matches!(
                target,
                Value::Lookup(_)
                    | Value::Member(..)
                    | Value::ScopedMember(..)
                    | Value::Index(..)
                    | Value::PageAttribute(_)
                    | Value::Attribute(_)
                    | Value::SessionAttribute(_)
                    | Value::ApplicationAttribute(_)
            ),
            "unsupported EL assignment target"
        );
        if matches!(target, Value::Lookup(_) | Value::PageAttribute(_)) {
            self.page_map.set(true);
        }
        let value = self.argument(&text[i + 1..], depth + 1)?;
        Ok(Some(Value::Assign(Box::new(target), Box::new(value))))
    }
}
