use super::{ConstructorTarget, StmtKind};
use crate::java::compiler::{
    TokenKind,
    syntax::{Keyword, ParseError, Symbol, Type, cursor::Parser, expression::BodyParser},
};

impl BodyParser<'_, '_> {
    pub(super) fn constructor_invocation(&mut self) -> Result<Option<StmtKind>, ParseError> {
        let (target, qualifier, type_arguments) =
            if let Some((target, arguments)) = self.cursor.unqualified_constructor() {
                (target, None, arguments)
            } else if self.cursor.has_qualified_super_call() {
                let (qualifier, arguments) = self.constructor_qualifier()?;
                (ConstructorTarget::Super, Some(qualifier), arguments)
            } else {
                return Ok(None);
            };
        let arguments = self.arguments()?;
        self.cursor.expect(Symbol::Semicolon)?;
        Ok(Some(StmtKind::ConstructorInvocation {
            target,
            qualifier,
            type_arguments,
            arguments,
        }))
    }
}

impl Parser<'_> {
    fn unqualified_constructor(&mut self) -> Option<(ConstructorTarget, Vec<Type>)> {
        if !self.at_keyword(Keyword::This)
            && !self.at_keyword(Keyword::Super)
            && !self.at(Symbol::Less)
        {
            return None;
        }
        let mut ahead = self.clone();
        let type_arguments = if ahead.at(Symbol::Less) {
            ahead.explicit_type_arguments().ok()?
        } else {
            Vec::new()
        };
        let target = if ahead.take_keyword(Keyword::This).is_some() {
            ConstructorTarget::This
        } else {
            ahead.take_keyword(Keyword::Super)?;
            ConstructorTarget::Super
        };
        if !ahead.at(Symbol::OpenParen) {
            return None;
        }
        *self = ahead;
        Some((target, type_arguments))
    }

    fn has_qualified_super_call(&self) -> bool {
        let mut depth = 0;
        for distance in 0.. {
            let Some(token) = self.lookahead(distance) else {
                return false;
            };
            match token.kind {
                TokenKind::End => return false,
                TokenKind::Symbol(Symbol::OpenParen | Symbol::OpenBracket | Symbol::OpenBrace) => {
                    depth += 1
                }
                TokenKind::Symbol(
                    Symbol::CloseParen | Symbol::CloseBracket | Symbol::CloseBrace,
                ) => {
                    if depth == 0 {
                        return false;
                    }
                    depth -= 1;
                    if depth == 0
                        && token.kind == TokenKind::Symbol(Symbol::CloseBrace)
                        && !self
                            .lookahead(distance + 1)
                            .is_some_and(|next| next.kind == TokenKind::Symbol(Symbol::Dot))
                    {
                        return false;
                    }
                }
                TokenKind::Symbol(Symbol::Semicolon) if depth == 0 => return false,
                TokenKind::Keyword(Keyword::Super)
                    if depth == 0
                        && distance > 0
                        && self.lookahead(distance + 1).is_some_and(|next| {
                            next.kind == TokenKind::Symbol(Symbol::OpenParen)
                        }) =>
                {
                    return true;
                }
                _ => {}
            }
        }
        unreachable!("the tokenization ends with an EOF token")
    }
}
