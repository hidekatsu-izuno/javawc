use super::{
    BodyParser, ClassLiteralType, ExprId, ExprKind, Literal, ReferenceMember, ReferenceQualifier,
    primitive_scalar,
};
use crate::java::compiler::{
    TokenKind,
    syntax::{Keyword, ParseError, ParseErrorKind, Symbol, Type, TypeKind, cursor::Parser},
};

impl BodyParser<'_, '_> {
    pub(super) fn primary(&mut self) -> Result<ExprId, ParseError> {
        let start = self.cursor.offset();
        if let Some(typed) = self.typed_primary()? {
            return Ok(typed);
        }
        if let Some(creation) = self.cursor.take_keyword(Keyword::New) {
            return self.creation(creation.start, None);
        }
        let kind = match &self.cursor.current().kind {
            TokenKind::Number(number) => ExprKind::Literal(Literal::Number(number.clone())),
            TokenKind::Character(character) => ExprKind::Literal(Literal::Character(*character)),
            TokenKind::String(text) => ExprKind::Literal(Literal::String(text.clone())),
            TokenKind::TextBlock(text) => ExprKind::Literal(Literal::TextBlock(text.clone())),
            TokenKind::Boolean(value) => ExprKind::Literal(Literal::Boolean(*value)),
            TokenKind::Null => ExprKind::Literal(Literal::Null),
            TokenKind::Keyword(Keyword::This) => ExprKind::This(None),
            TokenKind::Keyword(Keyword::Super) => ExprKind::Super(None),
            TokenKind::Symbol(Symbol::OpenParen) => {
                self.cursor.bump();
                let expression = self.expression()?;
                self.cursor.expect(Symbol::CloseParen)?;
                return Ok(self.add(start, ExprKind::Parenthesized(expression)));
            }
            TokenKind::Symbol(Symbol::Less) => {
                let type_arguments = self.cursor.explicit_type_arguments()?;
                let name = self.cursor.name()?;
                let target = self.add(name.span.start, ExprKind::Name(name));
                let arguments = self.arguments()?;
                return Ok(self.add(
                    start,
                    ExprKind::Call {
                        target,
                        type_arguments,
                        arguments,
                    },
                ));
            }
            kind if super::lambda::name_token(kind) => {
                let name = self.cursor.name()?;
                return Ok(self.add(start, ExprKind::Name(name)));
            }
            _ => return Err(self.cursor.error(ParseErrorKind::ExpectedExpression)),
        };
        self.cursor.bump();
        Ok(self.add(start, kind))
    }

    fn typed_primary(&mut self) -> Result<Option<ExprId>, ParseError> {
        let start = self.cursor.offset();
        if let Some(void) = self.cursor.take_keyword(Keyword::Void) {
            self.cursor.expect(Symbol::Dot)?;
            self.cursor.expect_keyword(Keyword::Class)?;
            return Ok(Some(
                self.add(start, ExprKind::ClassLiteral(ClassLiteralType::Void(void))),
            ));
        }
        let candidate = match self.cursor.current().kind {
            TokenKind::Symbol(Symbol::At)
            | TokenKind::Keyword(
                Keyword::Int
                | Keyword::Byte
                | Keyword::Short
                | Keyword::Char
                | Keyword::Long
                | Keyword::Float
                | Keyword::Double
                | Keyword::Boolean,
            ) => true,
            TokenKind::Identifier(_) | TokenKind::Underscore => {
                self.cursor.lookahead(1).is_some_and(|token| {
                    matches!(
                        token.kind,
                        TokenKind::Symbol(
                            Symbol::Dot
                                | Symbol::Less
                                | Symbol::At
                                | Symbol::OpenBracket
                                | Symbol::MethodReference
                        )
                    )
                })
            }
            _ => false,
        };
        if !candidate {
            return Ok(None);
        }
        let mut ahead = self.cursor.clone();
        let Ok(ty) = ahead.ty() else {
            return Ok(None);
        };
        if ahead.at(Symbol::Dot)
            && ahead
                .lookahead(1)
                .is_some_and(|token| token.kind == TokenKind::Keyword(Keyword::Class))
        {
            if super::patterns::type_annotation(&ty).is_some() || has_type_arguments(&ty) {
                return Err(ParseError {
                    kind: ParseErrorKind::InvalidClassLiteral,
                    span: ty.span,
                });
            }
            ahead.bump();
            ahead.bump();
            *self.cursor = ahead;
            return Ok(Some(
                self.add(start, ExprKind::ClassLiteral(ClassLiteralType::Type(ty))),
            ));
        }
        if !ahead.at(Symbol::MethodReference) {
            return Ok(None);
        }
        if !has_type_syntax(&ty) && matches!(ty.kind, TypeKind::Named(_)) {
            let mut tail = ahead.clone();
            tail.bump();
            if tail.at(Symbol::Less) && tail.explicit_type_arguments().is_err() {
                return Ok(None);
            }
            if !tail.at_keyword(Keyword::New) {
                return Ok(None);
            }
        }
        if primitive_scalar(&ty) {
            return Err(ParseError {
                kind: ParseErrorKind::InvalidMethodReference,
                span: ty.span,
            });
        }
        *self.cursor = ahead;
        let (type_arguments, member) = self.reference_tail()?;
        if !ty.dimensions.is_empty()
            && !type_arguments.is_empty()
            && matches!(member, ReferenceMember::Constructor(_))
        {
            return Err(ParseError {
                kind: ParseErrorKind::InvalidMethodReference,
                span: ty.span,
            });
        }
        Ok(Some(self.add(
            start,
            ExprKind::MethodReference {
                qualifier: ReferenceQualifier::Type(ty),
                type_arguments,
                member,
            },
        )))
    }

    pub(super) fn postfix(&mut self, receiver: ExprId) -> Result<ExprId, ParseError> {
        self.postfix_inner(receiver, false)
            .map(|(expression, _)| expression)
    }

    pub(in crate::java::compiler::syntax) fn constructor_qualifier(
        &mut self,
    ) -> Result<(ExprId, Vec<Type>), ParseError> {
        let primary = self.primary()?;
        let (qualifier, arguments) = self.postfix_inner(primary, true)?;
        arguments
            .map(|arguments| (qualifier, arguments))
            .ok_or_else(|| {
                self.cursor
                    .error(ParseErrorKind::InvalidConstructorInvocation)
            })
    }

    fn postfix_inner(
        &mut self,
        mut receiver: ExprId,
        constructor: bool,
    ) -> Result<(ExprId, Option<Vec<Type>>), ParseError> {
        loop {
            let start = self.node(receiver).span.start;
            if self.cursor.take(Symbol::Dot).is_some() {
                if constructor && let Some(arguments) = self.cursor.qualified_super() {
                    return Ok((receiver, Some(arguments)));
                }
                if self.cursor.take_keyword(Keyword::New).is_some() {
                    receiver = self.creation(start, Some(receiver))?;
                    continue;
                }
                if matches!(
                    self.cursor.current().kind,
                    TokenKind::Keyword(Keyword::This | Keyword::Super)
                ) {
                    if !self.is_name(receiver) {
                        return Err(self.cursor.error(ParseErrorKind::ExpectedIdentifier));
                    }
                    let kind = if self.cursor.take_keyword(Keyword::This).is_some() {
                        ExprKind::This(Some(receiver))
                    } else {
                        self.cursor.bump();
                        ExprKind::Super(Some(receiver))
                    };
                    receiver = self.add(start, kind);
                    continue;
                }
                let type_arguments = if self.cursor.at(Symbol::Less) {
                    self.cursor.explicit_type_arguments()?
                } else {
                    Vec::new()
                };
                let field = self.cursor.name()?;
                receiver = self.add(start, ExprKind::Select { receiver, field });
                if !type_arguments.is_empty() {
                    let arguments = self.arguments()?;
                    receiver = self.add(
                        start,
                        ExprKind::Call {
                            target: receiver,
                            type_arguments,
                            arguments,
                        },
                    );
                }
                continue;
            }
            if self.cursor.at(Symbol::OpenParen) {
                if !matches!(
                    self.node(receiver).kind,
                    ExprKind::Name(_) | ExprKind::Select { .. }
                ) {
                    return Err(self.cursor.error(ParseErrorKind::InvalidInvocationTarget));
                }
                let arguments = self.arguments()?;
                receiver = self.add(
                    start,
                    ExprKind::Call {
                        target: receiver,
                        type_arguments: Vec::new(),
                        arguments,
                    },
                );
                continue;
            }
            if self.cursor.at(Symbol::OpenBracket)
                && !matches!(self.node(receiver).kind, ExprKind::NewArray { .. })
            {
                self.cursor.bump();
                let index = self.expression()?;
                self.cursor.expect(Symbol::CloseBracket)?;
                receiver = self.add(
                    start,
                    ExprKind::Index {
                        array: receiver,
                        index,
                    },
                );
                continue;
            }
            if self.cursor.at(Symbol::MethodReference) {
                let (type_arguments, member) = self.reference_tail()?;
                if let ReferenceMember::Constructor(span) = member {
                    return Err(ParseError {
                        kind: ParseErrorKind::InvalidMethodReference,
                        span,
                    });
                }
                receiver = self.add(
                    start,
                    ExprKind::MethodReference {
                        qualifier: ReferenceQualifier::Expression(receiver),
                        type_arguments,
                        member,
                    },
                );
                break;
            }
            break;
        }

        if matches!(self.node(receiver).kind, ExprKind::Super(_)) {
            return Err(self
                .cursor
                .error(ParseErrorKind::ExpectedSymbol(Symbol::Dot)));
        }
        while let Some(operator @ (Symbol::Increment | Symbol::Decrement)) = self.cursor.symbol() {
            self.cursor.bump();
            let start = self.node(receiver).span.start;
            receiver = self.add(
                start,
                ExprKind::Postfix {
                    operator,
                    operand: receiver,
                },
            );
        }
        Ok((receiver, None))
    }

    fn reference_tail(&mut self) -> Result<(Vec<Type>, ReferenceMember), ParseError> {
        self.cursor.expect(Symbol::MethodReference)?;
        let type_arguments = if self.cursor.at(Symbol::Less) {
            self.cursor.explicit_type_arguments()?
        } else {
            Vec::new()
        };
        let member = if let Some(span) = self.cursor.take_keyword(Keyword::New) {
            ReferenceMember::Constructor(span)
        } else {
            ReferenceMember::Method(self.cursor.name()?)
        };
        Ok((type_arguments, member))
    }

    pub(in crate::java::compiler::syntax) fn arguments(
        &mut self,
    ) -> Result<Vec<ExprId>, ParseError> {
        self.cursor.expect(Symbol::OpenParen)?;
        let mut arguments = Vec::new();
        if !self.cursor.at(Symbol::CloseParen) {
            arguments.push(self.expression()?);
            while self.cursor.take(Symbol::Comma).is_some() {
                arguments.push(self.expression()?);
            }
        }
        self.cursor.expect(Symbol::CloseParen)?;
        Ok(arguments)
    }

    fn is_name(&self, mut id: ExprId) -> bool {
        loop {
            match self.node(id).kind {
                ExprKind::Name(_) => return true,
                ExprKind::Select { receiver, .. } => id = receiver,
                _ => return false,
            }
        }
    }
}

impl Parser<'_> {
    fn qualified_super(&mut self) -> Option<Vec<Type>> {
        if !self.at_keyword(Keyword::Super) && !self.at(Symbol::Less) {
            return None;
        }
        let mut ahead = self.clone();
        let arguments = if ahead.at(Symbol::Less) {
            ahead.explicit_type_arguments().ok()?
        } else {
            Vec::new()
        };
        ahead.take_keyword(Keyword::Super)?;
        if !ahead.at(Symbol::OpenParen) {
            return None;
        }
        *self = ahead;
        Some(arguments)
    }
}

fn has_type_syntax(ty: &Type) -> bool {
    matches!(ty.kind, TypeKind::Primitive { .. })
        || !ty.dimensions.is_empty()
        || super::patterns::type_annotation(ty).is_some()
        || has_type_arguments(ty)
}

fn has_type_arguments(ty: &Type) -> bool {
    matches!(&ty.kind, TypeKind::Named(segments) if segments.iter().any(|segment| !segment.arguments.is_empty()))
}
