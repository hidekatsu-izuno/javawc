use super::{
    Annotation, AnnotationArguments, AnnotationArgumentsKind, AnnotationPair, AnnotationValue,
    AnnotationValueKind, Keyword, ParseError, ParseErrorKind, Symbol, cursor::Parser, expression,
};
use crate::java::compiler::TokenKind;

impl Parser<'_> {
    pub(super) fn annotations(&mut self) -> Result<Vec<Annotation>, ParseError> {
        let mut annotations = Vec::new();
        while self.at(Symbol::At)
            && !self
                .lookahead(1)
                .is_some_and(|token| token.kind == TokenKind::Keyword(Keyword::Interface))
        {
            annotations.push(self.annotation()?);
        }
        Ok(annotations)
    }

    fn annotation(&mut self) -> Result<Annotation, ParseError> {
        self.annotation_nested(|parser| {
            let start = parser.expect(Symbol::At)?.start;
            let name = parser.qualified_name()?;
            let arguments = if parser.at(Symbol::OpenParen) {
                Some(parser.annotation_arguments()?)
            } else {
                None
            };
            Ok(Annotation {
                name,
                arguments,
                span: parser.spanned(start),
            })
        })
    }

    fn annotation_arguments(&mut self) -> Result<AnnotationArguments, ParseError> {
        let index = self.index();
        let start = self.expect(Symbol::OpenParen)?.start;
        let kind = if self.at(Symbol::CloseParen) {
            AnnotationArgumentsKind::Empty
        } else if (matches!(self.current().kind, TokenKind::Identifier(_))
            || (self.release() == 8 && self.current().kind == TokenKind::Underscore))
            && self
                .lookahead(1)
                .is_some_and(|token| token.kind == TokenKind::Symbol(Symbol::Assign))
        {
            let mut pairs = Vec::new();
            loop {
                let name = self.name()?;
                self.expect(Symbol::Assign)?;
                let value = self.annotation_value()?;
                pairs.push(AnnotationPair { name, value });
                if self.take(Symbol::Comma).is_none() {
                    break;
                }
            }
            AnnotationArgumentsKind::Pairs(pairs)
        } else {
            AnnotationArgumentsKind::Single(self.annotation_value()?)
        };
        self.expect(Symbol::CloseParen)?;
        Ok(AnnotationArguments {
            tokens: index..self.index(),
            span: self.spanned(start),
            kind,
        })
    }

    pub(super) fn annotation_value(&mut self) -> Result<AnnotationValue, ParseError> {
        let start = self.offset();
        let kind = if self.at(Symbol::At) {
            AnnotationValueKind::Annotation(Box::new(self.annotation()?))
        } else if self.at(Symbol::OpenBrace) {
            AnnotationValueKind::Array(self.annotation_nested(Self::annotation_array)?)
        } else {
            AnnotationValueKind::Expression(expression::parse_conditional(self)?)
        };
        Ok(AnnotationValue {
            span: self.spanned(start),
            kind,
        })
    }

    fn annotation_array(&mut self) -> Result<Vec<AnnotationValue>, ParseError> {
        self.expect(Symbol::OpenBrace)?;
        let mut values = Vec::new();
        if self.take(Symbol::Comma).is_none() {
            while !self.at(Symbol::CloseBrace) {
                values.push(self.annotation_value()?);
                if self.take(Symbol::Comma).is_none() {
                    break;
                }
            }
        }
        self.expect(Symbol::CloseBrace)?;
        Ok(values)
    }

    fn annotation_nested<T>(
        &mut self,
        parse: impl FnOnce(&mut Self) -> Result<T, ParseError>,
    ) -> Result<T, ParseError> {
        if self.nesting == super::MAX_SYNTAX_NESTING {
            return Err(self.error(ParseErrorKind::AnnotationNestingTooDeep));
        }
        self.nesting += 1;
        let result = parse(self);
        self.nesting -= 1;
        result
    }
}
