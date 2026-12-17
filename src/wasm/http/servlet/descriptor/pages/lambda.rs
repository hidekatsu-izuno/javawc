use super::{Page, Value};
use crate::java::compiler::emit::jsp::LambdaBody;
use anyhow::{Context, Result, ensure};

// Return the end of the first parenthesized expression. Parentheses
// inside string literals are data, including in nested function calls.
fn group(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix('(')?;
    let mut chars = rest.char_indices();
    let mut quote = None;
    let mut depth = 0usize;
    while let Some((i, ch)) = chars.next() {
        match quote {
            Some(_) if ch == '\\' => {
                chars.next()?;
            }
            Some(q) if q == ch => quote = None,
            None if matches!(ch, '\'' | '"') => quote = Some(ch),
            None if ch == '(' => depth += 1,
            None if ch == ')' && depth == 0 => {
                return Some((rest[..i].trim(), rest[i + 1..].trim_start()));
            }
            None if ch == ')' => depth -= 1,
            _ => (),
        }
    }
    None
}

impl Page<'_> {
    pub(super) fn parameter(&self, name: &str) -> Option<Value> {
        self.parameters
            .borrow()
            .iter()
            .rposition(|n| n == name)
            .map(Value::LambdaArgument)
    }

    fn arguments(&self, text: &str, depth: usize) -> Result<Vec<Value>> {
        self.fields(text, false)?
            .into_iter()
            .map(|(_, arg)| self.argument(arg, depth + 1))
            .collect()
    }

    // Consume only an arrow following a complete formal parameter list.
    // Arrows nested in arguments and quoted strings belong to that argument.
    fn formals(text: &str) -> Result<Option<(Vec<&str>, &str)>> {
        let (names, body) = if let Some((inner, tail)) = group(text) {
            let Some(body) = tail.strip_prefix("->") else {
                return Ok(None);
            };
            let names = if inner.is_empty() {
                vec![]
            } else {
                inner.split(',').map(str::trim).collect()
            };
            (names, body)
        } else if let Some((name, body)) = text.split_once("->")
            && super::super::super::java_identifier(name.trim())
        {
            (vec![name.trim()], body)
        } else {
            return Ok(None);
        };
        ensure!(
            names
                .iter()
                .all(|name| super::super::super::java_identifier(name)),
            "invalid EL lambda parameter"
        );
        Ok(Some((names, body)))
    }

    fn lambda_body(&self, names: &[&str], body: &str, depth: usize) -> Result<(usize, Box<Value>)> {
        let base = self.parameters.borrow().len();
        self.parameters
            .borrow_mut()
            .extend(names.iter().map(|s| s.to_string()));
        let parsed = self.argument(body, depth + 1);
        self.parameters.borrow_mut().truncate(base);
        Ok((base, Box::new(parsed?)))
    }

    pub(super) fn stored_lambda(&self, text: &str, depth: usize) -> Result<Option<Value>> {
        if !text.contains("->") {
            return Ok(None);
        }
        let Some((names, body)) = Self::formals(text)? else {
            return Ok(None);
        };
        let (base, expr) = self.lambda_body(&names, body, depth)?;
        // A parameterless expression alone evaluates immediately. It still
        // represents a function when part of a chain with formal parameters.
        if names.is_empty() && base == 0 && !matches!(*expr, Value::Closure(..)) {
            return Ok(Some(Value::LambdaCall(
                base,
                vec![],
                LambdaBody::Expression(expr),
            )));
        }
        self.invocation.set(true);
        self.page_map.set(true);
        Ok(Some(Value::Closure(base, names.len(), expr)))
    }

    pub(super) fn lambda_call(&self, text: &str, depth: usize) -> Result<Option<Value>> {
        if !text.ends_with(')') {
            return Ok(None);
        }
        let (mut function, mut remaining) = if let Some((lambda, tail)) = group(text) {
            let Some((actual, rest)) = group(tail) else {
                return Ok(None);
            };
            let Some((names, body)) = Self::formals(lambda)? else {
                return Ok(None);
            };
            // Only the body sees the new names. Direct calls bypass allocation.
            let args = self.arguments(actual, depth)?;
            let (base, expr) = self.lambda_body(&names, body, depth)?;
            let body = match names.get(args.len()) {
                Some(name) => LambdaBody::MissingArgument(name.to_string()),
                None => LambdaBody::Expression(expr),
            };
            (Value::LambdaCall(base, args, body), rest)
        } else if let Some(i) = text.find('(') {
            let name = text[..i].trim_end();
            if !super::super::super::java_identifier(name) || matches!(name, "empty" | "not") {
                return Ok(None);
            }
            (self.argument(name, depth + 1)?, &text[i..])
        } else {
            return Ok(None);
        };
        let mut calls = 0;
        while !remaining.is_empty() {
            ensure!(depth + calls < 64, "EL call nesting limit exceeded");
            let (actual, rest) = group(remaining).context("invalid EL lambda call")?;
            self.invocation.set(true);
            self.page_map.set(true);
            function = Value::Invoke(Box::new(function), self.arguments(actual, depth)?);
            remaining = rest;
            calls += 1;
        }
        Ok(Some(function))
    }
}
