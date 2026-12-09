use crate::java::identifier::{CharacterProperty, character_property};

use super::{DiagnosticKind, Scanner, TokenKind};

impl Scanner<'_> {
    pub(super) fn quoted(&mut self) -> TokenKind {
        let start = self.position;
        let errors = self.diagnostics.len();
        self.position += 1;
        let content = self.position;
        let Some(end) = self.quoted_body(b"\"", None) else {
            self.report(DiagnosticKind::UnclosedString, start, self.position);
            return TokenKind::Invalid;
        };
        if self.diagnostics.len() != errors {
            return TokenKind::Invalid;
        }
        TokenKind::String(decode(self.input.units[content..end].iter().copied()).collect())
    }

    pub(super) fn character(&mut self) -> TokenKind {
        let start = self.position;
        let errors = self.diagnostics.len();
        self.position += 1;
        let content = self.position;
        match self.ascii(0) {
            Some(b'\'') => {
                self.position += 1;
                self.report(DiagnosticKind::EmptyCharacter, start, self.position);
                return TokenKind::Invalid;
            }
            Some(b'\n') => {
                self.report(DiagnosticKind::LineEndInCharacter, start, self.position);
                return TokenKind::Invalid;
            }
            Some(b'\\') => self.validate_escape(false),
            _ => {
                if let Some((_, width)) = self.point(0) {
                    self.position += width;
                    if width == 2 {
                        self.report(DiagnosticKind::InvalidCharacterLength, start, self.position);
                    }
                }
            }
        }
        let end = self.position;
        if self.diagnostics.len() != errors {
            self.quoted_body(b"'", None);
            return TokenKind::Invalid;
        }
        if self.ascii(0) != Some(b'\'') {
            self.report(DiagnosticKind::UnclosedCharacter, start, self.position);
            return TokenKind::Invalid;
        }
        self.position += 1;
        let mut value = decode(self.input.units[content..end].iter().copied());
        TokenKind::Character(value.next().expect("one character literal unit"))
    }

    pub(super) fn text_block(&mut self) -> TokenKind {
        let start = self.position;
        let errors = self.diagnostics.len();
        self.position += 3;
        if self.release < 15 {
            self.report(DiagnosticKind::TextBlocksUnavailable, start, self.position);
        }
        while matches!(self.ascii(0), Some(b' ' | b'\t' | b'\x0c')) {
            self.position += 1;
        }
        if self.ascii(0) != Some(b'\n') {
            self.report(
                DiagnosticKind::InvalidTextBlockOpening,
                self.position,
                self.position,
            );
            return TokenKind::Invalid;
        }
        self.position += 1;
        let content = self.position;
        let mut recovery = None;
        let Some(end) = self.quoted_body(b"\"\"\"", Some(&mut recovery)) else {
            self.report(DiagnosticKind::UnclosedTextBlock, start, self.position);
            if let Some(recovery) = recovery {
                self.position = recovery;
            }
            return TokenKind::Invalid;
        };
        if self.diagnostics.len() != errors {
            return TokenKind::Invalid;
        }

        let units = &self.input.units[content..end];
        let is_whitespace = |&unit: &u16| {
            if unit < 128 {
                matches!(unit as u8, b' ' | b'\t' | b'\x0b' | b'\x0c' | 0x1c..=0x1f)
            } else {
                character_property(
                    i32::from(unit),
                    self.release,
                    CharacterProperty::IsWhitespace as i32,
                    0,
                ) != 0
            }
        };
        let lines = units.split(|&unit| unit == u16::from(b'\n'));
        let mut indentation = usize::MAX;
        let mut trailing_blank = None;
        for line in lines.clone() {
            if let Some(first) = line.iter().position(|unit| !is_whitespace(unit)) {
                indentation = indentation.min(first);
                trailing_blank = None;
            } else {
                trailing_blank = Some(line.len());
            }
        }
        if let Some(blank) = trailing_blank {
            indentation = indentation.min(blank);
        }

        let mut stripped = Vec::with_capacity(units.len());
        for (index, line) in lines.enumerate() {
            if index > 0 {
                stripped.push(u16::from(b'\n'));
            }
            let end = line
                .iter()
                .rposition(|unit| !is_whitespace(unit))
                .map_or(0, |index| index + 1);
            stripped.extend_from_slice(&line[indentation.min(end)..end]);
        }
        TokenKind::TextBlock(decode(stripped).collect())
    }

    fn quoted_body(
        &mut self,
        delimiter: &[u8],
        mut recoverable: Option<&mut Option<usize>>,
    ) -> Option<usize> {
        while !self.at_end() && !self.starts_with(delimiter) {
            match self.ascii(0) {
                Some(b'\\') => self.validate_escape(recoverable.is_some()),
                Some(b'\n') => {
                    if let Some(recovery) = recoverable.as_deref_mut() {
                        self.position += 1;
                        recovery.get_or_insert(self.position);
                    } else {
                        return None;
                    }
                }
                _ => self.position += 1,
            }
        }
        if self.at_end() {
            None
        } else {
            let end = self.position;
            self.position += delimiter.len();
            Some(end)
        }
    }

    fn validate_escape(&mut self, text_block: bool) {
        self.position += 1;
        let position = self.position;
        let next = self.ascii(0);
        match next {
            Some(digit @ b'0'..=b'7') => {
                self.position += 1;
                for _ in 0..octal_tail(digit) {
                    if !matches!(self.ascii(0), Some(b'0'..=b'7')) {
                        break;
                    }
                    self.position += 1;
                }
                return;
            }
            Some(b'b' | b't' | b'n' | b'f' | b'r' | b'\'' | b'"' | b'\\') => {}
            Some(b's') if self.release >= 15 => {}
            Some(b's') => self.report(
                DiagnosticKind::SpaceEscapeUnavailable,
                position,
                position + 1,
            ),
            Some(b'\n') if text_block => {}
            _ => {
                let end = if self.at_end() {
                    position
                } else {
                    position + 1
                };
                self.report(DiagnosticKind::IllegalEscape, position, end);
            }
        }
        if !self.at_end() && (text_block || next != Some(b'\n')) {
            self.position += 1;
        }
    }
}

fn octal_tail(first: u8) -> usize {
    if first <= b'3' { 2 } else { 1 }
}

fn decode(units: impl IntoIterator<Item = u16>) -> impl Iterator<Item = u16> {
    let mut iterator = units.into_iter().peekable();
    std::iter::from_fn(move || {
        loop {
            let unit = iterator.next()?;
            if unit != u16::from(b'\\') {
                return Some(unit);
            }
            let escaped = iterator.next()?;
            let unit = match u8::try_from(escaped) {
                Ok(b'\n') => continue,
                Ok(b'b') => 0x08,
                Ok(b't') => 0x09,
                Ok(b'n') => 0x0a,
                Ok(b'f') => 0x0c,
                Ok(b'r') => 0x0d,
                Ok(b's') => 0x20,
                Ok(digit @ b'0'..=b'7') => {
                    let mut code = u16::from(digit - b'0');
                    for _ in 0..octal_tail(digit) {
                        let Some(&next @ 0x30..=0x37) = iterator.peek() else {
                            break;
                        };
                        iterator.next();
                        code = (code << 3) | (next - u16::from(b'0'));
                    }
                    code
                }
                _ => escaped,
            };
            return Some(unit);
        }
    })
}
