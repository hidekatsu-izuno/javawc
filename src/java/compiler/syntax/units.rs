use super::{
    Annotation, CompilationUnit, Directive, Import, ImportKind, Keyword, Modifier, Module,
    ModuleDirective, Package, ParseError, ParseErrorKind, RecordComponent, Span, Symbol,
    TypeDeclaration, TypeDeclarationKind, UnitDeclaration,
    cursor::Parser,
    members::{BodyKind, MemberKind},
};
use crate::java::compiler::TokenKind;

impl Parser<'_> {
    pub(super) fn unit(mut self) -> Result<CompilationUnit, ParseError> {
        let mut leading = self.annotations()?;
        let package = if let Some(keyword) = self.take_keyword(Keyword::Package) {
            let start = leading
                .first()
                .map_or(keyword.start, |annotation| annotation.span.start);
            let name = self.qualified_name()?;
            self.expect(Symbol::Semicolon)?;
            Some(Package {
                annotations: std::mem::take(&mut leading),
                name,
                span: self.spanned(start),
            })
        } else {
            None
        };

        let mut imports = Vec::new();
        if leading.is_empty() {
            while let Some(keyword) = self.take_keyword(Keyword::Import) {
                imports.push(self.import(keyword.start)?);
            }
            leading = self.annotations()?;
        }

        let declaration = if package.is_none() && self.at_module_declaration() {
            UnitDeclaration::Modular(self.module(leading)?)
        } else {
            self.unit_declarations(package, leading)?
        };
        self.end_of_input()?;
        Ok(CompilationUnit {
            imports,
            declaration,
            span: Span {
                start: 0,
                end: self.offset(),
            },
        })
    }

    fn at_module_declaration(&self) -> bool {
        let mut ahead = self.clone();
        ahead.take_word("open");
        ahead.take_word("module").is_some()
            && ahead.qualified_name().is_ok()
            && (ahead.at(Symbol::OpenBrace) || ahead.at_end())
    }

    fn unit_declarations(
        &mut self,
        package: Option<Package>,
        mut leading: Vec<Annotation>,
    ) -> Result<UnitDeclaration, ParseError> {
        let mut members = Vec::new();
        let mut compact = false;
        while !self.at_end() || !leading.is_empty() {
            let start = leading
                .first()
                .map_or_else(|| self.offset(), |annotation| annotation.span.start);
            let modifiers = self.modifiers(std::mem::take(&mut leading))?;
            if !self.at_type_declaration() && !(modifiers.is_empty() && self.at(Symbol::Semicolon))
            {
                if package.is_some() || !self.parse_members {
                    return Err(self.error(ParseErrorKind::ExpectedTypeDeclaration));
                }
                if !compact {
                    self.check_release(25, "compact source files", self.span())?;
                    compact = true;
                }
            }
            members.push(self.member(start, modifiers, BodyKind::Compact)?);
            leading = self.annotations()?;
        }
        if compact {
            if !members
                .iter()
                .any(|member| matches!(member.kind, MemberKind::Method(_)))
            {
                return Err(self.error(ParseErrorKind::CompactUnitRequiresMethod));
            }
            Ok(UnitDeclaration::Compact { members })
        } else {
            let types = members
                .into_iter()
                .filter_map(|member| match member.kind {
                    MemberKind::NestedType(declaration) => Some(declaration),
                    _ => None,
                })
                .collect();
            Ok(UnitDeclaration::Ordinary { package, types })
        }
    }

    fn import(&mut self, start: usize) -> Result<Import, ParseError> {
        let is_static = self.take_keyword(Keyword::Static).is_some();
        let is_module = !is_static
            && self.at_word("module")
            && self
                .lookahead(1)
                .is_some_and(|token| matches!(token.kind, TokenKind::Identifier(_)));
        if is_module {
            let keyword = self.bump();
            self.check_release(25, "module imports", keyword)?;
        }

        let name = self.qualified_name()?;
        let on_demand = !is_module && self.take(Symbol::Dot).is_some();
        if on_demand {
            self.expect(Symbol::Multiply)?;
        } else if is_static && name.len() == 1 {
            return Err(self.error(ParseErrorKind::ExpectedSymbol(Symbol::Dot)));
        }
        let kind = match (is_module, is_static, on_demand) {
            (true, _, _) => ImportKind::Module,
            (_, true, true) => ImportKind::StaticOnDemand,
            (_, true, false) => ImportKind::Static,
            (_, false, true) => ImportKind::TypeOnDemand,
            _ => ImportKind::Type,
        };
        self.expect(Symbol::Semicolon)?;
        Ok(Import {
            name,
            kind,
            span: self.spanned(start),
        })
    }

    pub(super) fn type_declaration(
        &mut self,
        annotations: Vec<Annotation>,
    ) -> Result<TypeDeclaration, ParseError> {
        let start = annotations
            .first()
            .map_or_else(|| self.offset(), |annotation| annotation.span.start);
        let modifiers = self.modifiers(annotations)?;
        self.type_declaration_with_modifiers(start, modifiers)
    }

    pub(super) fn type_declaration_with_modifiers(
        &mut self,
        start: usize,
        modifiers: Vec<Modifier>,
    ) -> Result<TypeDeclaration, ParseError> {
        enum Declaration {
            Class,
            Interface,
            Enum,
            Record,
            AnnotationInterface,
        }
        let keyword_span = self.span();
        let declaration = if self.take_keyword(Keyword::Class).is_some() {
            Declaration::Class
        } else if self.take_keyword(Keyword::Interface).is_some() {
            Declaration::Interface
        } else if self.take_keyword(Keyword::Enum).is_some() {
            Declaration::Enum
        } else if let Some(keyword) = self.take_word("record") {
            self.check_release(16, "records", keyword)?;
            Declaration::Record
        } else if self.take(Symbol::At).is_some() {
            self.expect_keyword(Keyword::Interface)?;
            Declaration::AnnotationInterface
        } else {
            return Err(self.error(ParseErrorKind::ExpectedTypeDeclaration));
        };

        let name = self.type_name()?;
        let parameters = match declaration {
            Declaration::Class | Declaration::Interface | Declaration::Record => {
                self.type_parameters()?
            }
            _ => Vec::new(),
        };
        let kind = match declaration {
            Declaration::Class => {
                let superclass = if self.take_keyword(Keyword::Extends).is_some() {
                    Some(self.named_type()?)
                } else {
                    None
                };
                TypeDeclarationKind::Class {
                    superclass,
                    interfaces: self.implemented_interfaces()?,
                }
            }
            Declaration::Interface => {
                let interfaces = if self.take_keyword(Keyword::Extends).is_some() {
                    self.comma_list(Self::named_type)?
                } else {
                    Vec::new()
                };
                TypeDeclarationKind::Interface { interfaces }
            }
            Declaration::Enum => TypeDeclarationKind::Enum {
                interfaces: self.implemented_interfaces()?,
            },
            Declaration::Record => TypeDeclarationKind::Record {
                components: self.record_components()?,
                interfaces: self.implemented_interfaces()?,
            },
            Declaration::AnnotationInterface => TypeDeclarationKind::AnnotationInterface,
        };
        let permits = if matches!(declaration, Declaration::Class | Declaration::Interface) {
            if let Some(keyword) = self.take_word("permits") {
                self.check_release(17, "permits clauses", keyword)?;
                self.comma_list(Self::qualified_name)?
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

        let body_kind = match &kind {
            TypeDeclarationKind::Class { .. } => BodyKind::Class(&name),
            TypeDeclarationKind::Interface { .. } => BodyKind::Interface,
            TypeDeclarationKind::Enum { .. } => BodyKind::Enum(&name),
            TypeDeclarationKind::Record { .. } => BodyKind::Record(&name),
            TypeDeclarationKind::AnnotationInterface => BodyKind::Annotation,
        };
        let body = self.type_body(body_kind)?;
        Ok(TypeDeclaration {
            kind,
            keyword_span,
            name,
            modifiers,
            parameters,
            permits,
            body,
            span: self.spanned(start),
        })
    }

    pub(super) fn at_local_type(&self) -> bool {
        let mut ahead = self.clone();
        if ahead.modifiers(Vec::new()).is_err() {
            return false;
        }
        ahead.at_type_declaration()
    }

    pub(super) fn at_type_declaration(&self) -> bool {
        matches!(
            self.current().kind,
            TokenKind::Keyword(Keyword::Class | Keyword::Interface | Keyword::Enum)
        ) || (self.at_word("record")
            && self
                .lookahead(1)
                .is_some_and(|token| matches!(token.kind, TokenKind::Identifier(_)))
            && self.lookahead(2).is_some_and(|token| {
                matches!(
                    token.kind,
                    TokenKind::Symbol(Symbol::OpenParen | Symbol::Less)
                )
            }))
            || (self.at(Symbol::At)
                && self
                    .lookahead(1)
                    .is_some_and(|token| token.kind == TokenKind::Keyword(Keyword::Interface)))
    }

    pub(super) fn modifiers(
        &mut self,
        leading: Vec<Annotation>,
    ) -> Result<Vec<Modifier>, ParseError> {
        let mut modifiers: Vec<_> = leading.into_iter().map(Modifier::Annotation).collect();
        loop {
            match self.current().kind {
                TokenKind::Keyword(
                    keyword @ (Keyword::Public
                    | Keyword::Protected
                    | Keyword::Private
                    | Keyword::Abstract
                    | Keyword::Static
                    | Keyword::Final
                    | Keyword::Strictfp
                    | Keyword::Default
                    | Keyword::Native
                    | Keyword::Synchronized
                    | Keyword::Transient
                    | Keyword::Volatile),
                ) => {
                    modifiers.push(Modifier::Keyword(keyword, self.bump()));
                    continue;
                }
                _ => {}
            }
            if self.at_word("sealed") && self.lookahead(1).is_some_and(|token| {
                matches!(
                    token.kind,
                    TokenKind::Keyword(Keyword::Class | Keyword::Interface | Keyword::Enum
                        | Keyword::Public | Keyword::Protected | Keyword::Private | Keyword::Abstract
                        | Keyword::Static | Keyword::Final | Keyword::Strictfp)
                    | TokenKind::Symbol(Symbol::At)
                ) || matches!(&token.kind, TokenKind::Identifier(word) if matches!(word.as_str(), "sealed" | "non" | "record"))
            }) {
                let span = self.bump();
                self.check_release(17, "sealed declarations", span)?;
                modifiers.push(Modifier::Sealed(span));
            } else if let Some(span) = self.take_non_sealed() {
                self.check_release(17, "sealed declarations", span)?;
                modifiers.push(Modifier::NonSealed(span));
            } else {
                let annotations = self.annotations()?;
                if annotations.is_empty() {
                    break;
                }
                modifiers.extend(annotations.into_iter().map(Modifier::Annotation));
            }
        }
        Ok(modifiers)
    }

    fn take_non_sealed(&mut self) -> Option<Span> {
        if !self.at_word("non") {
            return None;
        }
        let start = self.span();
        let minus = self.lookahead(1)?;
        let sealed = self.lookahead(2)?;
        if start.end != minus.span.start
            || minus.span.end != sealed.span.start
            || minus.kind != TokenKind::Symbol(Symbol::Minus)
            || !matches!(&sealed.kind, TokenKind::Identifier(word) if word == "sealed")
        {
            return None;
        }
        self.bump();
        self.bump();
        self.bump();
        Some(self.spanned(start.start))
    }

    fn implemented_interfaces(&mut self) -> Result<Vec<super::Type>, ParseError> {
        if self.take_keyword(Keyword::Implements).is_some() {
            self.comma_list(Self::named_type)
        } else {
            Ok(Vec::new())
        }
    }

    fn record_components(&mut self) -> Result<Vec<RecordComponent>, ParseError> {
        self.expect(Symbol::OpenParen)?;
        let mut components = Vec::new();
        if self.take(Symbol::CloseParen).is_some() {
            return Ok(components);
        }
        loop {
            let start = self.offset();
            let annotations = self.annotations()?;
            let (ty, varargs) = self.component_type()?;
            let name = self.name()?;
            let variable_arity = varargs.is_some();
            components.push(RecordComponent {
                annotations,
                ty,
                varargs,
                name,
                span: self.spanned(start),
            });
            if !self.at(Symbol::Comma) {
                break;
            }
            if variable_arity {
                return Err(self.error(ParseErrorKind::VarargsComponentMustBeLast));
            }
            self.bump();
        }
        self.expect(Symbol::CloseParen)?;
        Ok(components)
    }

    fn module(&mut self, annotations: Vec<Annotation>) -> Result<Module, ParseError> {
        let start = annotations
            .first()
            .map_or_else(|| self.offset(), |annotation| annotation.span.start);
        let open = self.take_word("open").is_some();
        let keyword = self.expect_word("module")?;
        self.check_release(9, "module declarations", keyword)?;
        let name = self.qualified_name()?;
        self.expect(Symbol::OpenBrace)?;
        let mut directives = Vec::new();
        while !self.at(Symbol::CloseBrace) {
            if self.at_end() {
                return Err(self.error(ParseErrorKind::ExpectedSymbol(Symbol::CloseBrace)));
            }
            directives.push(self.module_directive()?);
        }
        self.bump();
        Ok(Module {
            annotations,
            open,
            name,
            directives,
            span: self.spanned(start),
        })
    }

    fn module_directive(&mut self) -> Result<ModuleDirective, ParseError> {
        let start = self.offset();
        let directive = if self.take_word("requires").is_some() {
            self.requires()?
        } else if self.at_word("exports") || self.at_word("opens") {
            let opens = self.at_word("opens");
            self.bump();
            let package = self.qualified_name()?;
            let targets = if self.take_word("to").is_some() {
                self.comma_list(Self::qualified_name)?
            } else {
                Vec::new()
            };
            if opens {
                Directive::Opens { package, targets }
            } else {
                Directive::Exports { package, targets }
            }
        } else if self.take_word("uses").is_some() {
            Directive::Uses(self.qualified_name()?)
        } else if self.take_word("provides").is_some() {
            let service = self.qualified_name()?;
            self.expect_word("with")?;
            let implementations = self.comma_list(Self::qualified_name)?;
            Directive::Provides {
                service,
                implementations,
            }
        } else {
            return Err(self.error(ParseErrorKind::ExpectedModuleDirective));
        };
        self.expect(Symbol::Semicolon)?;
        Ok(ModuleDirective {
            directive,
            span: self.spanned(start),
        })
    }

    fn requires(&mut self) -> Result<Directive, ParseError> {
        let mut static_phase = false;
        let mut transitive = false;
        loop {
            let flag = if self.at_keyword(Keyword::Static) {
                &mut static_phase
            } else if self.at_word("transitive")
                && !self.lookahead(1).is_some_and(|token| {
                    matches!(
                        token.kind,
                        TokenKind::Symbol(Symbol::Dot | Symbol::Semicolon)
                    )
                })
            {
                &mut transitive
            } else {
                break;
            };
            if *flag {
                return Err(self.error(ParseErrorKind::DuplicateRequiresModifier));
            }
            *flag = true;
            self.bump();
        }
        let module = self.qualified_name()?;
        Ok(Directive::Requires {
            module,
            static_phase,
            transitive,
        })
    }

    pub(super) fn comma_list<T>(
        &mut self,
        mut item: impl FnMut(&mut Self) -> Result<T, ParseError>,
    ) -> Result<Vec<T>, ParseError> {
        let mut items = vec![item(self)?];
        while self.take(Symbol::Comma).is_some() {
            items.push(item(self)?);
        }
        Ok(items)
    }
}
