use super::{BodyParser, Dimension, ExprId, ExprKind};
use crate::java::compiler::syntax::{ParseError, ParseErrorKind, Symbol, Type, TypeKind};

impl BodyParser<'_, '_> {
    pub(super) fn creation(
        &mut self,
        start: usize,
        enclosing: Option<ExprId>,
    ) -> Result<ExprId, ParseError> {
        let constructor_type_arguments = if self.cursor.at(Symbol::Less) {
            self.cursor.explicit_type_arguments()?
        } else {
            Vec::new()
        };
        let ty = self.cursor.creation_type()?;
        let diamond = matches!(&ty.kind, TypeKind::Named(segments) if segments.last().is_some_and(|segment| segment.diamond));
        if self.cursor.at(Symbol::OpenBracket) || self.cursor.at(Symbol::At) {
            if enclosing.is_some() || !constructor_type_arguments.is_empty() || diamond {
                return Err(self.cursor.error(ParseErrorKind::InvalidArrayCreation));
            }
            return self.new_array(start, ty);
        }
        let TypeKind::Named(segments) = &ty.kind else {
            return Err(self.cursor.error(ParseErrorKind::InvalidArrayCreation));
        };
        if enclosing.is_some() && segments.len() != 1 {
            return Err(self
                .cursor
                .error(ParseErrorKind::ExpectedSymbol(Symbol::OpenParen)));
        }
        let arguments = self.arguments()?;
        let anonymous_body = if self.cursor.at(Symbol::OpenBrace) {
            if diamond {
                self.cursor.check_release(
                    9,
                    "diamond with anonymous classes",
                    self.cursor.span(),
                )?;
            }
            Some(self.cursor.anonymous_type()?)
        } else {
            None
        };
        Ok(self.add(
            start,
            ExprKind::NewObject {
                enclosing,
                constructor_type_arguments,
                ty,
                arguments,
                anonymous_body,
            },
        ))
    }

    fn new_array(&mut self, start: usize, element: Type) -> Result<ExprId, ParseError> {
        let mut dimensions = Vec::new();
        let mut empty_dimension_seen = false;
        while self.cursor.at(Symbol::OpenBracket) || self.cursor.at(Symbol::At) {
            let start = self.cursor.offset();
            let annotations = self.cursor.annotations()?;
            self.cursor.expect(Symbol::OpenBracket)?;
            let size = if self.cursor.at(Symbol::CloseBracket) {
                empty_dimension_seen = true;
                None
            } else {
                if empty_dimension_seen {
                    return Err(self
                        .cursor
                        .error(ParseErrorKind::ExpectedSymbol(Symbol::CloseBracket)));
                }
                Some(self.expression()?)
            };
            self.cursor.expect(Symbol::CloseBracket)?;
            dimensions.push(Dimension {
                annotations,
                size,
                span: self.cursor.spanned(start),
            });
        }
        let sized = dimensions
            .first()
            .is_some_and(|dimension| dimension.size.is_some());
        let has_initializer = self.cursor.at(Symbol::OpenBrace);
        let initializer = match (sized, has_initializer) {
            (false, true) => Some(self.array_initializer()?),
            (true, false) => None,
            _ => return Err(self.cursor.error(ParseErrorKind::InvalidArrayCreation)),
        };
        Ok(self.add(
            start,
            ExprKind::NewArray {
                element,
                dimensions,
                initializer,
            },
        ))
    }

    pub(in crate::java::compiler::syntax) fn array_initializer(
        &mut self,
    ) -> Result<ExprId, ParseError> {
        let start = self.cursor.expect(Symbol::OpenBrace)?.start;
        let mut values = Vec::new();
        if self.cursor.take(Symbol::Comma).is_some() {
            self.cursor.expect(Symbol::CloseBrace)?;
            return Ok(self.add(start, ExprKind::ArrayInitializer(values)));
        }
        while !self.cursor.at(Symbol::CloseBrace) {
            let value = if self.cursor.at(Symbol::OpenBrace) {
                self.nested(Self::array_initializer)?
            } else {
                self.expression()?
            };
            values.push(value);
            if self.cursor.take(Symbol::Comma).is_none() {
                break;
            }
        }
        self.cursor.expect(Symbol::CloseBrace)?;
        Ok(self.add(start, ExprKind::ArrayInitializer(values)))
    }
}
