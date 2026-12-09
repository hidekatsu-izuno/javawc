use super::{Catch, ForInitializer, Resource, StmtKind};
use crate::java::compiler::syntax::{
    Keyword, ParseError, ParseErrorKind, Symbol,
    expression::{BodyParser, ExprId, ExprKind},
};

impl BodyParser<'_, '_> {
    pub(super) fn for_statement(&mut self) -> Result<StmtKind, ParseError> {
        self.cursor.expect(Symbol::OpenParen)?;
        let initializer = if self.cursor.at(Symbol::Semicolon) {
            ForInitializer::Empty
        } else if let Some(variable) = self.local_head()? {
            if self.cursor.at(Symbol::Colon) {
                self.cursor.bump();
                let iterable = self.expression()?;
                self.cursor.expect(Symbol::CloseParen)?;
                let body = self.statement()?;
                return Ok(StmtKind::ForEach {
                    variable,
                    iterable,
                    body,
                });
            }
            ForInitializer::Declaration(self.local_declaration(variable)?)
        } else {
            ForInitializer::Expressions(self.expression_list()?)
        };
        self.cursor.expect(Symbol::Semicolon)?;
        let condition = if self.cursor.at(Symbol::Semicolon) {
            None
        } else {
            Some(self.expression()?)
        };
        self.cursor.expect(Symbol::Semicolon)?;
        let update = if self.cursor.at(Symbol::CloseParen) {
            Vec::new()
        } else {
            self.expression_list()?
        };
        self.cursor.expect(Symbol::CloseParen)?;
        let body = self.statement()?;
        Ok(StmtKind::For {
            initializer,
            condition,
            update,
            body,
        })
    }

    fn expression_list(&mut self) -> Result<Vec<ExprId>, ParseError> {
        let mut expressions = vec![self.statement_expression()?];
        while self.cursor.take(Symbol::Comma).is_some() {
            expressions.push(self.statement_expression()?);
        }
        Ok(expressions)
    }

    pub(super) fn try_statement(&mut self) -> Result<StmtKind, ParseError> {
        let resources = if self.cursor.take(Symbol::OpenParen).is_some() {
            let mut resources = vec![self.resource()?];
            while self.cursor.take(Symbol::Semicolon).is_some()
                && !self.cursor.at(Symbol::CloseParen)
            {
                resources.push(self.resource()?);
            }
            self.cursor.expect(Symbol::CloseParen)?;
            resources
        } else {
            Vec::new()
        };
        let body = self.block()?;
        let mut catches = Vec::new();
        while let Some(start) = self.cursor.take_keyword(Keyword::Catch) {
            self.cursor.expect(Symbol::OpenParen)?;
            let modifiers = self.cursor.variable_modifiers()?;
            let mut types = vec![self.cursor.named_type()?];
            while self.cursor.take(Symbol::Or).is_some() {
                types.push(self.cursor.named_type()?);
            }
            let name = self.cursor.local_binding()?;
            self.cursor.expect(Symbol::CloseParen)?;
            let body = self.block()?;
            catches.push(Catch {
                modifiers,
                types,
                name,
                body,
                span: self.cursor.spanned(start.start),
            });
        }
        let finally = if self.cursor.take_keyword(Keyword::Finally).is_some() {
            Some(self.block()?)
        } else {
            None
        };
        if resources.is_empty() && catches.is_empty() && finally.is_none() {
            return Err(self.cursor.error(ParseErrorKind::MissingCatchOrFinally));
        }
        Ok(StmtKind::Try {
            resources,
            body,
            catches,
            finally,
        })
    }

    fn resource(&mut self) -> Result<Resource, ParseError> {
        if let Some(variable) = self.local_head()? {
            return self.local_resource(variable).map(Resource::Declaration);
        }
        let id = self.expression()?;
        let expression = self.node(id);
        if !matches!(expression.kind, ExprKind::Name(_) | ExprKind::Select { .. }) {
            return Err(ParseError {
                kind: ParseErrorKind::InvalidResource,
                span: expression.span,
            });
        }
        self.cursor.check_release(
            9,
            "existing variables in try-with-resources",
            expression.span,
        )?;
        Ok(Resource::Access(id))
    }
}
