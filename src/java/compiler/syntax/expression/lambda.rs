use super::{BindingType, BodyParser, ExprId, ExprKind, LambdaBody, LambdaParameter};
use crate::java::compiler::{
    TokenKind,
    syntax::{Name, ParseError, ParseErrorKind, Symbol},
};

impl BodyParser<'_, '_> {
    pub(super) fn lambda_head(&self) -> bool {
        if name_token(&self.cursor.current().kind) {
            return self
                .cursor
                .lookahead(1)
                .is_some_and(|token| token.kind == TokenKind::Symbol(Symbol::Arrow));
        }
        if !self.cursor.at(Symbol::OpenParen) {
            return false;
        }
        let mut depth = 1;
        let mut distance = 1;
        while let Some(token) = self.cursor.lookahead(distance) {
            match token.kind {
                TokenKind::Symbol(Symbol::OpenParen) => depth += 1,
                TokenKind::Symbol(Symbol::CloseParen) => {
                    depth -= 1;
                    if depth == 0 {
                        return self
                            .cursor
                            .lookahead(distance + 1)
                            .is_some_and(|token| token.kind == TokenKind::Symbol(Symbol::Arrow));
                    }
                }
                TokenKind::End => break,
                _ => {}
            }
            distance += 1;
        }
        false
    }

    pub(super) fn lambda(&mut self) -> Result<ExprId, ParseError> {
        let start = self.cursor.offset();
        let mut parameters = Vec::new();
        if self.cursor.take(Symbol::OpenParen).is_some() {
            if !self.cursor.at(Symbol::CloseParen) {
                parameters.push(self.lambda_parameter()?);
                let style = parameter_style(&parameters[0]);
                while self.cursor.at(Symbol::Comma) {
                    if parameters
                        .last()
                        .is_some_and(|parameter| parameter.varargs.is_some())
                    {
                        return Err(self
                            .cursor
                            .error(ParseErrorKind::ExpectedSymbol(Symbol::CloseParen)));
                    }
                    self.cursor.bump();
                    let parameter = self.lambda_parameter()?;
                    if parameter_style(&parameter) != style {
                        return Err(ParseError {
                            kind: ParseErrorKind::InconsistentLambdaParameters,
                            span: parameter.span,
                        });
                    }
                    parameters.push(parameter);
                }
            }
            self.cursor.expect(Symbol::CloseParen)?;
        } else {
            let name = self.binding_name()?;
            parameters.push(LambdaParameter {
                name,
                modifiers: Vec::new(),
                ty: None,
                varargs: None,
                trailing_dimensions: Vec::new(),
                span: self.cursor.spanned(start),
            });
        }
        self.cursor.expect(Symbol::Arrow)?;
        let body = if self.cursor.at(Symbol::OpenBrace) {
            LambdaBody::Block(self.block()?)
        } else {
            LambdaBody::Expression(self.expression()?)
        };
        Ok(self.add(start, ExprKind::Lambda { parameters, body }))
    }

    fn lambda_parameter(&mut self) -> Result<LambdaParameter, ParseError> {
        let start = self.cursor.offset();
        if name_token(&self.cursor.current().kind)
            && self.cursor.lookahead(1).is_some_and(|token| {
                matches!(
                    token.kind,
                    TokenKind::Symbol(Symbol::Comma | Symbol::CloseParen)
                )
            })
        {
            let name = self.binding_name()?;
            return Ok(LambdaParameter {
                name,
                modifiers: Vec::new(),
                ty: None,
                varargs: None,
                trailing_dimensions: Vec::new(),
                span: self.cursor.spanned(start),
            });
        }
        let modifiers = self.cursor.variable_modifiers()?;
        let (ty, varargs) = if self.cursor.release() >= 10
            && self.cursor.at_word("var")
            && !self
                .cursor
                .lookahead(1)
                .is_some_and(|token| token.kind == TokenKind::Symbol(Symbol::Dot))
        {
            let span = self.cursor.bump();
            self.cursor
                .check_release(11, "var in lambda parameters", span)?;
            (BindingType::Var(span), None)
        } else {
            let (ty, varargs) = self.cursor.component_type()?;
            (BindingType::Explicit(ty), varargs)
        };
        let name = self.binding_name()?;
        let trailing_dimensions =
            if name.is_some() && varargs.is_none() && matches!(ty, BindingType::Explicit(_)) {
                self.cursor.trailing_dimensions()?
            } else {
                Vec::new()
            };
        Ok(LambdaParameter {
            modifiers,
            ty: Some(ty),
            varargs,
            name,
            trailing_dimensions,
            span: self.cursor.spanned(start),
        })
    }

    pub(super) fn binding_name(&mut self) -> Result<Option<Name>, ParseError> {
        if self.cursor.current().kind == TokenKind::Underscore {
            let span = self.cursor.bump();
            self.cursor
                .check_release(22, "unnamed variables and patterns", span)?;
            Ok(None)
        } else {
            self.cursor.name().map(Some)
        }
    }
}

pub(super) fn name_token(kind: &TokenKind) -> bool {
    matches!(kind, TokenKind::Identifier(_) | TokenKind::Underscore)
}

#[derive(PartialEq)]
enum Style {
    Inferred,
    Var,
    Explicit,
}

fn parameter_style(parameter: &LambdaParameter) -> Style {
    match parameter.ty {
        None => Style::Inferred,
        Some(BindingType::Var(_)) => Style::Var,
        Some(BindingType::Explicit(_)) => Style::Explicit,
    }
}
