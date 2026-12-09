use super::expression::VariableModifier;
use super::{Keyword, Name, ParseError, ParseErrorKind, QualifiedName, Span, Symbol, TokenGroup};
use crate::java::compiler::{Token, TokenKind, Tokenization};

#[derive(Clone)]
pub(super) struct Parser<'a> {
    input: &'a Tokenization,
    index: usize,
    // Number of logical '>' characters consumed from the current shift/operator token.
    split: usize,
    pub(super) end: usize,
    pub(super) nesting: usize,
    pub(super) parse_members: bool,
}

impl<'a> Parser<'a> {
    pub(super) fn new(input: &'a Tokenization) -> Result<Self, ParseError> {
        if let Some(diagnostic) = input.diagnostics.first() {
            return Err(ParseError {
                kind: ParseErrorKind::Lexical(diagnostic.kind),
                span: diagnostic.span,
            });
        }
        Ok(Self {
            input,
            index: 0,
            split: 0,
            end: 0,
            nesting: 0,
            parse_members: true,
        })
    }

    pub(super) fn release(&self) -> u16 {
        self.input.release.release()
    }

    pub(super) fn index(&self) -> usize {
        self.index
    }

    pub(super) fn offset(&self) -> usize {
        self.span().start
    }

    pub(super) fn spanned(&self, start: usize) -> Span {
        Span {
            start,
            end: self.end,
        }
    }

    pub(super) fn span(&self) -> Span {
        let token = self.current();
        let start = if self.split == 0 {
            token.span.start
        } else {
            self.input
                .raw_offset(token, self.split)
                .expect("operator split")
        };
        Span {
            start,
            end: token.span.end,
        }
    }

    pub(super) fn current(&self) -> &Token {
        &self.input.tokens[self.index]
    }

    pub(super) fn lookahead(&self, distance: usize) -> Option<&Token> {
        self.input.tokens.get(self.index + distance)
    }

    pub(super) fn bump(&mut self) -> Span {
        let span = self.span();
        self.end = span.end;
        if !self.at_end() {
            self.index += 1;
        }
        self.split = 0;
        span
    }

    pub(super) fn symbol(&self) -> Option<Symbol> {
        let TokenKind::Symbol(symbol) = self.current().kind else {
            return None;
        };
        if self.split == 0 {
            Some(symbol)
        } else {
            Symbol::from_ascii(&symbol.spelling().as_bytes()[self.split..])
        }
    }

    pub(super) fn at(&self, symbol: Symbol) -> bool {
        self.symbol() == Some(symbol)
    }

    pub(super) fn take(&mut self, symbol: Symbol) -> Option<Span> {
        self.at(symbol).then(|| self.bump())
    }

    pub(super) fn expect(&mut self, symbol: Symbol) -> Result<Span, ParseError> {
        self.take(symbol)
            .ok_or_else(|| self.error(ParseErrorKind::ExpectedSymbol(symbol)))
    }

    pub(super) fn type_close(&mut self) -> Result<(), ParseError> {
        let token = &self.input.tokens[self.index];
        if let TokenKind::Symbol(symbol) = token.kind {
            let spelling = symbol.spelling().as_bytes();
            if spelling.get(self.split) == Some(&b'>') {
                self.split += 1;
                self.end = self
                    .input
                    .raw_offset(token, self.split)
                    .expect("type close offset");
                if self.split == spelling.len() {
                    self.index += 1;
                    self.split = 0;
                }
                return Ok(());
            }
        }
        Err(self.error(ParseErrorKind::ExpectedSymbol(Symbol::Greater)))
    }

    pub(super) fn at_keyword(&self, keyword: Keyword) -> bool {
        self.current().kind == TokenKind::Keyword(keyword)
    }

    pub(super) fn take_keyword(&mut self, keyword: Keyword) -> Option<Span> {
        self.at_keyword(keyword).then(|| self.bump())
    }

    pub(super) fn expect_keyword(&mut self, keyword: Keyword) -> Result<Span, ParseError> {
        self.take_keyword(keyword)
            .ok_or_else(|| self.error(ParseErrorKind::ExpectedKeyword(keyword)))
    }

    pub(super) fn at_word(&self, word: &str) -> bool {
        matches!(&self.current().kind, TokenKind::Identifier(text) if text == word)
    }

    pub(super) fn take_word(&mut self, word: &str) -> Option<Span> {
        self.at_word(word).then(|| self.bump())
    }

    pub(super) fn expect_word(&mut self, word: &'static str) -> Result<Span, ParseError> {
        self.take_word(word)
            .ok_or_else(|| self.error(ParseErrorKind::ExpectedWord(word)))
    }

    pub(super) fn name(&mut self) -> Result<Name, ParseError> {
        let text = match &self.current().kind {
            TokenKind::Identifier(text) => text.clone(),
            TokenKind::Underscore if self.release() == 8 => "_".into(),
            _ => return Err(self.error(ParseErrorKind::ExpectedIdentifier)),
        };
        Ok(Name {
            text,
            span: self.bump(),
        })
    }

    pub(super) fn variable_modifiers(&mut self) -> Result<Vec<VariableModifier>, ParseError> {
        let mut modifiers = Vec::new();
        loop {
            if let Some(span) = self.take_keyword(Keyword::Final) {
                modifiers.push(VariableModifier::Final(span));
            } else {
                let annotations = self.annotations()?;
                if annotations.is_empty() {
                    break;
                }
                modifiers.extend(annotations.into_iter().map(VariableModifier::Annotation));
            }
        }
        Ok(modifiers)
    }

    pub(super) fn qualified_name(&mut self) -> Result<QualifiedName, ParseError> {
        let mut parts = vec![self.name()?];
        while self.at(Symbol::Dot)
            && !self
                .lookahead(1)
                .is_some_and(|token| token.kind == TokenKind::Symbol(Symbol::Multiply))
        {
            self.bump();
            parts.push(self.name()?);
        }
        Ok(parts)
    }

    pub(super) fn group(&mut self, open: Symbol, close: Symbol) -> Result<TokenGroup, ParseError> {
        let index = self.index;
        let start = self.expect(open)?.start;
        let mut remaining = vec![close];
        while let Some(&expected) = remaining.last() {
            match self.symbol() {
                Some(Symbol::OpenBrace) => remaining.push(Symbol::CloseBrace),
                Some(Symbol::OpenParen) => remaining.push(Symbol::CloseParen),
                Some(Symbol::OpenBracket) => remaining.push(Symbol::CloseBracket),
                Some(symbol) if symbol == expected => {
                    remaining.pop();
                }
                Some(Symbol::CloseBrace | Symbol::CloseParen | Symbol::CloseBracket) => {
                    return Err(self.error(ParseErrorKind::ExpectedSymbol(expected)));
                }
                _ if self.at_end() => {
                    return Err(self.error(ParseErrorKind::ExpectedSymbol(expected)));
                }
                _ => {}
            }
            self.bump();
        }
        Ok(TokenGroup {
            tokens: index..self.index,
            span: self.spanned(start),
        })
    }

    pub(super) fn at_end(&self) -> bool {
        self.current().kind == TokenKind::End
    }

    pub(super) fn end_of_input(&self) -> Result<(), ParseError> {
        if self.at_end() {
            Ok(())
        } else {
            Err(self.error(ParseErrorKind::EndOfInputExpected))
        }
    }

    pub(super) fn check_release(
        &self,
        since: u16,
        feature: &'static str,
        span: Span,
    ) -> Result<(), ParseError> {
        if self.release() >= since {
            Ok(())
        } else {
            Err(ParseError {
                kind: ParseErrorKind::FeatureRequiresRelease { feature, since },
                span,
            })
        }
    }

    pub(super) fn error(&self, kind: ParseErrorKind) -> ParseError {
        ParseError {
            kind,
            span: self.span(),
        }
    }
}
