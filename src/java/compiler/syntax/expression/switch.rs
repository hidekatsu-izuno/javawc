use super::{BodyParser, CaseLabel, ExprId, ExprKind, SwitchArm, SwitchBody};
use crate::java::compiler::{
    TokenKind,
    syntax::{Keyword, ParseError, ParseErrorKind, Symbol, statement::StmtId},
};

impl BodyParser<'_, '_> {
    pub(super) fn switch_expression(&mut self, start: usize) -> Result<ExprId, ParseError> {
        let (selector, arms) = self.switch_parts(true)?;
        Ok(self.add(start, ExprKind::Switch { selector, arms }))
    }

    pub(in crate::java::compiler::syntax) fn switch_parts(
        &mut self,
        expression: bool,
    ) -> Result<(ExprId, Vec<SwitchArm>), ParseError> {
        let selector = self.parenthesized_expression()?;
        self.cursor.expect(Symbol::OpenBrace)?;
        let arms = self.switch_arms(expression)?;
        Ok((selector, arms))
    }

    fn switch_arms(&mut self, expression: bool) -> Result<Vec<SwitchArm>, ParseError> {
        let mut arms = Vec::new();
        let mut rule_kind = None;
        while !self.cursor.at(Symbol::CloseBrace) {
            if self.cursor.at_end() {
                return Err(self
                    .cursor
                    .error(ParseErrorKind::ExpectedSymbol(Symbol::CloseBrace)));
            }
            let arm = self.switch_arm(expression)?;
            let rule = !matches!(arm.body, SwitchBody::Statements(_));
            if let Some(previous) = rule_kind
                && previous != rule
            {
                return Err(ParseError {
                    kind: ParseErrorKind::MixedSwitchCaseKinds,
                    span: arm.span,
                });
            }
            rule_kind = Some(rule);
            arms.push(arm);
        }
        self.cursor.bump();
        Ok(arms)
    }

    fn switch_arm(&mut self, expression: bool) -> Result<SwitchArm, ParseError> {
        let start = self.cursor.offset();
        let mut labels = Vec::new();
        if let Some(default) = self.cursor.take_keyword(Keyword::Default) {
            labels.push(CaseLabel::Default(default));
        } else {
            self.cursor.expect_keyword(Keyword::Case)?;
            if self.cursor.current().kind == TokenKind::Null {
                let span = self.cursor.bump();
                self.cursor.check_release(21, "null switch labels", span)?;
                labels.push(CaseLabel::Null(span));
                if self.cursor.take(Symbol::Comma).is_some() {
                    labels.push(CaseLabel::Default(
                        self.cursor.expect_keyword(Keyword::Default)?,
                    ));
                }
            } else {
                labels.push(self.case_label()?);
                let patterns = matches!(labels[0], CaseLabel::Pattern(_));
                while let Some(comma) = self.cursor.take(Symbol::Comma) {
                    self.cursor
                        .check_release(14, "multiple switch labels", comma)?;
                    let start = self.cursor.offset();
                    let label = self.case_label()?;
                    if matches!(label, CaseLabel::Pattern(_)) != patterns {
                        return Err(ParseError {
                            kind: ParseErrorKind::InvalidSwitchLabel,
                            span: self.cursor.spanned(start),
                        });
                    }
                    labels.push(label);
                }
            }
        }
        let guard = if let Some(when) = self.cursor.take_word("when") {
            if !matches!(labels.first(), Some(CaseLabel::Pattern(_))) {
                return Err(ParseError {
                    kind: ParseErrorKind::InvalidSwitchLabel,
                    span: when,
                });
            }
            // The following arrow ends the rule label, even after a single identifier.
            Some(self.nested(|parser| parser.assignment(false))?)
        } else {
            None
        };
        let body = if let Some(arrow) = self.cursor.take(Symbol::Arrow) {
            self.cursor.check_release(14, "switch rules", arrow)?;
            if self.cursor.at(Symbol::OpenBrace) {
                SwitchBody::Block(self.block()?)
            } else {
                let throws = self.cursor.take_keyword(Keyword::Throw).is_some();
                let value = if throws || expression {
                    self.expression()?
                } else {
                    self.statement_expression()?
                };
                self.cursor.expect(Symbol::Semicolon)?;
                if throws {
                    SwitchBody::Throw(value)
                } else {
                    SwitchBody::Expression(value)
                }
            }
        } else {
            self.cursor.expect(Symbol::Colon)?;
            SwitchBody::Statements(self.switch_statements()?)
        };
        Ok(SwitchArm {
            labels,
            guard,
            body,
            span: self.cursor.spanned(start),
        })
    }

    fn case_label(&mut self) -> Result<CaseLabel, ParseError> {
        let mut ahead = self.cursor.clone();
        let mut candidate = BodyParser::new(&mut ahead);
        match candidate.case_pattern() {
            Ok(pattern)
                if ahead.at_word("when")
                    || matches!(
                        ahead.symbol(),
                        Some(Symbol::Comma | Symbol::Arrow | Symbol::Colon)
                    ) =>
            {
                *self.cursor = ahead;
                return Ok(CaseLabel::Pattern(pattern));
            }
            Err(error) if error.kind == ParseErrorKind::RecordPatternAnnotation => {
                return Err(error);
            }
            _ => {}
        }

        if self.cursor.current().kind == TokenKind::Null {
            return Err(self.cursor.error(ParseErrorKind::InvalidSwitchLabel));
        }
        self.conditional(false).map(CaseLabel::Constant)
    }

    fn switch_statements(&mut self) -> Result<Vec<StmtId>, ParseError> {
        let mut statements = Vec::new();
        while !self.cursor.at(Symbol::CloseBrace)
            && !self.cursor.at_keyword(Keyword::Case)
            && !self.cursor.at_keyword(Keyword::Default)
        {
            if self.cursor.at_end() {
                return Err(self
                    .cursor
                    .error(ParseErrorKind::ExpectedSymbol(Symbol::CloseBrace)));
            }
            statements.push(self.block_statement()?);
        }
        Ok(statements)
    }
}
