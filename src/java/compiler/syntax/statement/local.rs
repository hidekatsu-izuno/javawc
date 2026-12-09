use super::{LocalDeclaration, VariableDeclarator};
use crate::java::compiler::{
    TokenKind,
    syntax::{
        Name, ParseError, ParseErrorKind, Symbol,
        cursor::Parser,
        expression::{BindingType, BodyParser},
    },
};

impl Parser<'_> {
    pub(super) fn local_binding(&mut self) -> Result<Option<Name>, ParseError> {
        if self.current().kind == TokenKind::Underscore && self.release() != 8 {
            let span = self.bump();
            self.check_release(22, "unnamed variables", span)?;
            Ok(None)
        } else {
            self.name().map(Some)
        }
    }

    fn local_declarator(&mut self) -> Result<VariableDeclarator, ParseError> {
        let start = self.offset();
        let name = self.local_binding()?;
        let dimensions = if name.is_some() {
            self.trailing_dimensions()?
        } else {
            Vec::new()
        };
        Ok(VariableDeclarator {
            name,
            dimensions,
            initializer: None,
            span: self.spanned(start),
        })
    }
}

impl BodyParser<'_, '_> {
    pub(super) fn local_head(&mut self) -> Result<Option<LocalDeclaration>, ParseError> {
        let mut ahead = self.cursor.clone();
        let start = ahead.offset();
        let modifiers = ahead.variable_modifiers()?;
        let ty = if ahead.release() >= 10
            && ahead.at_word("var")
            && !ahead
                .lookahead(1)
                .is_some_and(|token| token.kind == TokenKind::Symbol(Symbol::Dot))
        {
            BindingType::Var(ahead.bump())
        } else {
            let Ok(ty) = ahead.ty() else {
                return Ok(None);
            };
            BindingType::Explicit(ty)
        };
        if !matches!(
            ahead.current().kind,
            TokenKind::Identifier(_) | TokenKind::Underscore
        ) {
            return Ok(None);
        }
        let variable = ahead.local_declarator()?;
        if !matches!(
            ahead.symbol(),
            Some(
                Symbol::Assign
                    | Symbol::Comma
                    | Symbol::Colon
                    | Symbol::Semicolon
                    | Symbol::CloseParen
            )
        ) {
            return Ok(None);
        }
        if matches!(ty, BindingType::Var(_)) && !variable.dimensions.is_empty() {
            return Err(ParseError {
                kind: ParseErrorKind::InvalidLocalVariable,
                span: variable.span,
            });
        }
        *self.cursor = ahead;
        Ok(Some(LocalDeclaration {
            modifiers,
            ty,
            declarators: vec![variable],
            span: self.cursor.spanned(start),
        }))
    }

    pub(super) fn local_declaration(
        &mut self,
        mut declaration: LocalDeclaration,
    ) -> Result<LocalDeclaration, ParseError> {
        let inferred = matches!(declaration.ty, BindingType::Var(_));
        self.local_initializer(&mut declaration.declarators[0], inferred)?;
        while let Some(comma) = self.cursor.take(Symbol::Comma) {
            if inferred {
                return Err(ParseError {
                    kind: ParseErrorKind::InvalidLocalVariable,
                    span: comma,
                });
            }
            let mut variable = self.cursor.local_declarator()?;
            self.local_initializer(&mut variable, false)?;
            declaration.declarators.push(variable);
        }
        declaration.span.end = self.cursor.end;
        Ok(declaration)
    }

    fn local_initializer(
        &mut self,
        variable: &mut VariableDeclarator,
        inferred: bool,
    ) -> Result<(), ParseError> {
        if self.cursor.take(Symbol::Assign).is_some() {
            let initializer = if self.cursor.at(Symbol::OpenBrace) {
                if inferred {
                    return Err(self.cursor.error(ParseErrorKind::InvalidLocalVariable));
                }
                self.array_initializer()?
            } else {
                self.expression()?
            };
            variable.initializer = Some(initializer);
            variable.span.end = self.cursor.end;
        } else if inferred || variable.name.is_none() {
            return Err(ParseError {
                kind: ParseErrorKind::InvalidLocalVariable,
                span: variable.span,
            });
        }
        Ok(())
    }

    pub(super) fn local_resource(
        &mut self,
        mut declaration: LocalDeclaration,
    ) -> Result<LocalDeclaration, ParseError> {
        let variable = &mut declaration.declarators[0];
        if !variable.dimensions.is_empty() || !self.cursor.at(Symbol::Assign) {
            return Err(self.cursor.error(ParseErrorKind::InvalidResource));
        }
        self.local_initializer(variable, matches!(declaration.ty, BindingType::Var(_)))?;
        declaration.span.end = self.cursor.end;
        Ok(declaration)
    }
}
