//! Split EL collection entries and function arguments at their own nesting
//! level. A colon can belong to a function prefix or a conditional expression.
use super::{Collection, Library, Page, Value};
use anyhow::{Context, Result, ensure};

impl Page<'_> {
    pub(super) fn function_colon(&self, text: &str, i: usize) -> bool {
        let prefix = text[..i]
            .rsplit(|c: char| !c.is_alphanumeric() && c != '_')
            .next()
            .unwrap();
        matches!(
            self.libraries.get(prefix),
            Some(Library::Functions | Library::Custom(_))
        ) && text[i + 1..]
            .split_once('(')
            .is_some_and(|(name, _)| super::super::super::java_identifier(name.trim_end()))
    }

    pub(super) fn collection(&self, body: &str, list: bool, depth: usize) -> Result<Value> {
        let mut values = Vec::new();
        let mut pairs = Vec::new();
        for (key, value) in self.fields(body, !list)? {
            if let Some(key) = key {
                ensure!(values.is_empty(), "mixed EL set and map entries");
                pairs.push((self.argument(key, depth)?, self.argument(value, depth)?));
            } else {
                ensure!(pairs.is_empty(), "mixed EL set and map entries");
                values.push(self.argument(value, depth)?);
            }
        }
        Ok(Value::Collection(if list {
            Collection::List(values)
        } else if !pairs.is_empty() {
            Collection::Map(pairs)
        } else {
            Collection::Set(values)
        }))
    }

    pub(super) fn fields<'s>(
        &self,
        body: &'s str,
        allow_keys: bool,
    ) -> Result<Vec<(Option<&'s str>, &'s str)>> {
        let mut result = Vec::new();
        if body.trim().is_empty() {
            return Ok(result);
        }
        let mut start = 0;
        let mut key = None;
        let mut nested = Vec::new();
        let mut quote = None;
        let mut questions = 0usize;
        let mut chars = body.char_indices();
        while let Some((i, ch)) = chars.next() {
            if let Some(end) = quote {
                if ch == '\\' {
                    chars.next().context("invalid EL escape")?;
                } else if ch == end {
                    quote = None;
                }
                continue;
            }
            match ch {
                '\'' | '"' => quote = Some(ch),
                '(' => nested.push(')'),
                '[' => nested.push(']'),
                '{' => nested.push('}'),
                ')' | ']' | '}' => ensure!(nested.pop() == Some(ch), "unbalanced EL expression"),
                _ if !nested.is_empty() => (),
                '?' if allow_keys => questions += 1,
                ':' if allow_keys && !self.function_colon(body, i) => {
                    if questions > 0 {
                        questions -= 1;
                    } else {
                        ensure!(key.is_none(), "multiple separators in EL map entry");
                        key = Some(&body[start..i]);
                        start = i + 1;
                    }
                }
                ',' => {
                    result.push((key.take(), &body[start..i]));
                    start = i + 1;
                    questions = 0;
                }
                _ => (),
            }
        }
        ensure!(nested.is_empty() && quote.is_none(), "unclosed EL argument");
        result.push((key, &body[start..]));
        Ok(result)
    }
}
