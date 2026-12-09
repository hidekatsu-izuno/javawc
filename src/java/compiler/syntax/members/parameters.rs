use crate::java::compiler::{
    TokenKind,
    syntax::{
        Annotation, ArrayDimension, Keyword, Name, ParseError, ParseErrorKind, Span, Symbol, Type,
        Varargs, cursor::Parser, expression::VariableModifier,
    },
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Parameters {
    pub receiver: Option<ReceiverParameter>,
    pub formals: Vec<Parameter>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReceiverParameter {
    pub annotations: Vec<Annotation>,
    pub ty: Type,
    pub qualifier: Option<Name>,
    pub span: Span,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Parameter {
    pub modifiers: Vec<VariableModifier>,
    pub ty: Type,
    pub name: Name,
    pub dimensions: Vec<ArrayDimension>,
    pub varargs: Option<Varargs>,
    pub span: Span,
}

impl Parser<'_> {
    pub(super) fn parameters(&mut self) -> Result<Parameters, ParseError> {
        self.expect(Symbol::OpenParen)?;
        let mut parameters = Parameters {
            receiver: None,
            formals: Vec::new(),
        };
        if self.take(Symbol::CloseParen).is_some() {
            return Ok(parameters);
        }
        loop {
            let start = self.offset();
            let modifiers = self.variable_modifiers()?;
            let (ty, varargs) = self.component_type()?;
            if self.at_receiver_parameter() {
                if parameters.receiver.is_some()
                    || !parameters.formals.is_empty()
                    || varargs.is_some()
                    || modifiers
                        .iter()
                        .any(|modifier| matches!(modifier, VariableModifier::Final(_)))
                {
                    return Err(self.error(ParseErrorKind::InvalidReceiverParameter));
                }
                let qualifier = if self.at_keyword(Keyword::This) {
                    None
                } else {
                    let qualifier = self.name()?;
                    self.expect(Symbol::Dot)?;
                    Some(qualifier)
                };
                self.expect_keyword(Keyword::This)?;
                parameters.receiver = Some(ReceiverParameter {
                    annotations: modifiers
                        .into_iter()
                        .filter_map(|modifier| match modifier {
                            VariableModifier::Annotation(annotation) => Some(annotation),
                            VariableModifier::Final(_) => None,
                        })
                        .collect(),
                    ty,
                    qualifier,
                    span: self.spanned(start),
                });
            } else {
                let name = self.name()?;
                let dimensions = if varargs.is_none() {
                    self.trailing_dimensions()?
                } else {
                    Vec::new()
                };
                let is_varargs = varargs.is_some();
                parameters.formals.push(Parameter {
                    modifiers,
                    ty,
                    name,
                    dimensions,
                    varargs,
                    span: self.spanned(start),
                });
                if is_varargs && self.at(Symbol::Comma) {
                    return Err(self.error(ParseErrorKind::VarargsParameterMustBeLast));
                }
            }
            if self.take(Symbol::Comma).is_none() {
                break;
            }
        }
        self.expect(Symbol::CloseParen)?;
        Ok(parameters)
    }

    fn at_receiver_parameter(&self) -> bool {
        self.at_keyword(Keyword::This)
            || (matches!(
                self.current().kind,
                TokenKind::Identifier(_) | TokenKind::Underscore
            ) && self
                .lookahead(1)
                .is_some_and(|token| token.kind == TokenKind::Symbol(Symbol::Dot))
                && self
                    .lookahead(2)
                    .is_some_and(|token| token.kind == TokenKind::Keyword(Keyword::This)))
    }
}
