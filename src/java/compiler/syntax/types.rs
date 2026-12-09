use super::{
    Annotation, ArrayDimension, Keyword, Name, ParseError, ParseErrorKind, Symbol, Type,
    TypeArgument, TypeKind, TypeParameter, TypeSegment, Varargs, WildcardBound, cursor::Parser,
};
use crate::java::compiler::TokenKind;

impl Parser<'_> {
    pub(super) fn ty(&mut self) -> Result<Type, ParseError> {
        self.type_with_tail(false).map(|(ty, _)| ty)
    }

    pub(super) fn component_type(&mut self) -> Result<(Type, Option<Varargs>), ParseError> {
        self.type_with_tail(true)
    }

    fn type_with_tail(
        &mut self,
        allow_varargs: bool,
    ) -> Result<(Type, Option<Varargs>), ParseError> {
        let start = self.offset();
        let annotations = self.annotations()?;
        self.type_after_annotations(start, annotations, allow_varargs)
    }

    fn type_after_annotations(
        &mut self,
        start: usize,
        annotations: Vec<Annotation>,
        allow_varargs: bool,
    ) -> Result<(Type, Option<Varargs>), ParseError> {
        let mut ty = self.type_base(start, annotations, false)?;
        let (dimensions, varargs) = self.type_tail(allow_varargs)?;
        if let Some(last) = dimensions.last() {
            ty.span.end = last.span.end;
        }
        ty.dimensions = dimensions;
        Ok((ty, varargs))
    }

    pub(super) fn creation_type(&mut self) -> Result<Type, ParseError> {
        let start = self.offset();
        let annotations = self.annotations()?;
        self.type_base(start, annotations, true)
    }

    fn type_base(
        &mut self,
        start: usize,
        annotations: Vec<Annotation>,
        allow_diamond: bool,
    ) -> Result<Type, ParseError> {
        let kind = match self.current().kind {
            TokenKind::Keyword(
                keyword @ (Keyword::Byte
                | Keyword::Short
                | Keyword::Int
                | Keyword::Long
                | Keyword::Char
                | Keyword::Float
                | Keyword::Double
                | Keyword::Boolean),
            ) => {
                self.bump();
                TypeKind::Primitive {
                    keyword,
                    annotations,
                }
            }
            _ => TypeKind::Named(self.type_segments(annotations, allow_diamond)?),
        };
        Ok(Type {
            kind,
            dimensions: Vec::new(),
            span: self.spanned(start),
        })
    }

    pub(super) fn trailing_dimensions(&mut self) -> Result<Vec<ArrayDimension>, ParseError> {
        self.type_tail(false).map(|(dimensions, _)| dimensions)
    }

    fn type_tail(
        &mut self,
        allow_varargs: bool,
    ) -> Result<(Vec<ArrayDimension>, Option<Varargs>), ParseError> {
        let mut dimensions = Vec::new();
        while self.at(Symbol::At)
            || self.at(Symbol::OpenBracket)
            || (allow_varargs && self.at(Symbol::Ellipsis))
        {
            let start = self.offset();
            let annotations = self.annotations()?;
            if allow_varargs && self.take(Symbol::Ellipsis).is_some() {
                return Ok((
                    dimensions,
                    Some(Varargs {
                        annotations,
                        span: self.spanned(start),
                    }),
                ));
            }
            self.expect(Symbol::OpenBracket)?;
            self.expect(Symbol::CloseBracket)?;
            dimensions.push(ArrayDimension {
                annotations,
                span: self.spanned(start),
            });
        }
        Ok((dimensions, None))
    }

    pub(super) fn named_type(&mut self) -> Result<Type, ParseError> {
        let start = self.offset();
        let annotations = self.annotations()?;
        let kind = TypeKind::Named(self.type_segments(annotations, false)?);
        Ok(Type {
            kind,
            dimensions: Vec::new(),
            span: self.spanned(start),
        })
    }

    fn type_segments(
        &mut self,
        mut annotations: Vec<Annotation>,
        allow_diamond: bool,
    ) -> Result<Vec<TypeSegment>, ParseError> {
        let mut segments = Vec::new();
        loop {
            let name = self.name()?;
            let mut diamond = false;
            let arguments = if self.take(Symbol::Less).is_some() {
                if allow_diamond && self.take(Symbol::Greater).is_some() {
                    diamond = true;
                    Vec::new()
                } else {
                    self.type_arguments()?
                }
            } else {
                Vec::new()
            };
            segments.push(TypeSegment {
                name,
                annotations,
                arguments,
                diamond,
            });
            if !self.at(Symbol::Dot)
                || !self.lookahead(1).is_some_and(|token| {
                    matches!(
                        token.kind,
                        TokenKind::Identifier(_) | TokenKind::Symbol(Symbol::At)
                    ) || (self.release() == 8 && token.kind == TokenKind::Underscore)
                })
            {
                break;
            }
            if diamond {
                return Err(self.error(ParseErrorKind::InvalidDiamondPlacement));
            }
            self.bump();
            annotations = self.annotations()?;
        }
        let mut type_path = false;
        let last = segments.len() - 1;
        for (index, segment) in segments.iter().enumerate() {
            type_path |= index == last
                || segment.diamond
                || !segment.arguments.is_empty()
                || !segment.annotations.is_empty();
            if type_path {
                self.check_type_name(&segment.name)?;
            }
        }
        Ok(segments)
    }

    fn type_arguments(&mut self) -> Result<Vec<TypeArgument>, ParseError> {
        // Bound recursive descent on source received through the compiler API.
        if self.nesting == super::MAX_SYNTAX_NESTING {
            return Err(self.error(ParseErrorKind::TypeNestingTooDeep));
        }
        self.nesting += 1;

        let mut arguments = Vec::new();
        loop {
            let start = self.offset();
            let annotations = self.annotations()?;
            if self.take(Symbol::Question).is_some() {
                let bound = if self.take_keyword(Keyword::Extends).is_some() {
                    Some(WildcardBound::Extends(self.reference_type()?))
                } else if self.take_keyword(Keyword::Super).is_some() {
                    Some(WildcardBound::Super(self.reference_type()?))
                } else {
                    None
                };
                arguments.push(TypeArgument::Wildcard {
                    annotations,
                    bound,
                    span: self.spanned(start),
                });
            } else {
                let (ty, _) = self.type_after_annotations(start, annotations, false)?;
                arguments.push(TypeArgument::Reference(require_reference(ty)?));
            }
            if self.take(Symbol::Comma).is_none() {
                break;
            }
        }
        self.type_close()?;
        self.nesting -= 1;
        Ok(arguments)
    }

    pub(super) fn explicit_type_arguments(&mut self) -> Result<Vec<Type>, ParseError> {
        self.expect(Symbol::Less)?;
        let mut arguments = vec![self.reference_type()?];
        while self.take(Symbol::Comma).is_some() {
            arguments.push(self.reference_type()?);
        }
        self.type_close()?;
        Ok(arguments)
    }

    pub(super) fn reference_type(&mut self) -> Result<Type, ParseError> {
        require_reference(self.ty()?)
    }

    pub(super) fn type_parameters(&mut self) -> Result<Vec<TypeParameter>, ParseError> {
        if self.take(Symbol::Less).is_none() {
            return Ok(Vec::new());
        }
        let mut parameters = Vec::new();
        loop {
            let start = self.offset();
            let annotations = self.annotations()?;
            let name = self.type_name()?;
            let mut bounds = Vec::new();
            if self.take_keyword(Keyword::Extends).is_some() {
                bounds.push(self.named_type()?);
                while self.take(Symbol::And).is_some() {
                    bounds.push(self.named_type()?);
                }
            }
            parameters.push(TypeParameter {
                name,
                annotations,
                bounds,
                span: self.spanned(start),
            });
            if self.take(Symbol::Comma).is_none() {
                break;
            }
        }
        self.type_close()?;
        Ok(parameters)
    }

    pub(super) fn type_name(&mut self) -> Result<Name, ParseError> {
        let name = self.name()?;
        self.check_type_name(&name)?;
        Ok(name)
    }

    fn check_type_name(&self, name: &Name) -> Result<(), ParseError> {
        let since = match name.text.as_str() {
            "var" => 10,
            "yield" => 14,
            "record" => 16,
            "sealed" | "permits" => 17,
            _ => return Ok(()),
        };
        if self.release() < since {
            Ok(())
        } else {
            Err(ParseError {
                kind: ParseErrorKind::RestrictedTypeIdentifier,
                span: name.span,
            })
        }
    }
}

fn require_reference(ty: Type) -> Result<Type, ParseError> {
    if matches!(ty.kind, TypeKind::Primitive { .. }) && ty.dimensions.is_empty() {
        Err(ParseError {
            kind: ParseErrorKind::ExpectedReferenceType,
            span: ty.span,
        })
    } else {
        Ok(ty)
    }
}
