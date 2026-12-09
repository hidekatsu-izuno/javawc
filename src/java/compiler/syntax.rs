//! Syntax trees for types and source-file declarations.

mod annotations;
mod cursor;
pub mod expression;
pub mod members;
pub mod statement;
mod types;
mod units;

use std::ops::Range;

use super::{DiagnosticKind, Keyword, Span, Symbol, Tokenization};
use cursor::Parser;

const MAX_SYNTAX_NESTING: usize = 256;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Name {
    pub text: String,
    pub span: Span,
}

pub type QualifiedName = Vec<Name>;

/// A delimited sequence in the original tokenization. Both delimiters are included.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TokenGroup {
    pub tokens: Range<usize>,
    pub span: Span,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Annotation {
    pub name: QualifiedName,
    pub arguments: Option<AnnotationArguments>,
    pub span: Span,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnnotationArguments {
    pub tokens: Range<usize>,
    pub span: Span,
    pub kind: AnnotationArgumentsKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AnnotationArgumentsKind {
    Empty,
    Single(AnnotationValue),
    Pairs(Vec<AnnotationPair>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnnotationPair {
    pub name: Name,
    pub value: AnnotationValue,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnnotationValue {
    pub span: Span,
    pub kind: AnnotationValueKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AnnotationValueKind {
    Expression(expression::ExpressionTree),
    Annotation(Box<Annotation>),
    Array(Vec<AnnotationValue>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Type {
    pub kind: TypeKind,
    pub dimensions: Vec<ArrayDimension>,
    pub span: Span,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TypeKind {
    Primitive {
        keyword: Keyword,
        annotations: Vec<Annotation>,
    },
    Named(Vec<TypeSegment>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TypeSegment {
    pub name: Name,
    pub annotations: Vec<Annotation>,
    pub arguments: Vec<TypeArgument>,
    pub diamond: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TypeArgument {
    Reference(Type),
    Wildcard {
        annotations: Vec<Annotation>,
        bound: Option<WildcardBound>,
        span: Span,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WildcardBound {
    Extends(Type),
    Super(Type),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArrayDimension {
    pub annotations: Vec<Annotation>,
    pub span: Span,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TypeParameter {
    pub name: Name,
    pub annotations: Vec<Annotation>,
    pub bounds: Vec<Type>,
    pub span: Span,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompilationUnit {
    pub imports: Vec<Import>,
    pub declaration: UnitDeclaration,
    pub span: Span,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UnitDeclaration {
    Ordinary {
        package: Option<Package>,
        types: Vec<TypeDeclaration>,
    },
    Compact {
        members: Vec<members::Member>,
    },
    Modular(Module),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Package {
    pub annotations: Vec<Annotation>,
    pub name: QualifiedName,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ImportKind {
    Type,
    TypeOnDemand,
    Static,
    StaticOnDemand,
    Module,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Import {
    pub kind: ImportKind,
    pub name: QualifiedName,
    pub span: Span,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TypeDeclaration {
    pub kind: TypeDeclarationKind,
    pub keyword_span: Span,
    pub modifiers: Vec<Modifier>,
    pub name: Name,
    pub parameters: Vec<TypeParameter>,
    pub permits: Vec<QualifiedName>,
    pub body: members::TypeBody,
    pub span: Span,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TypeDeclarationKind {
    Class {
        superclass: Option<Type>,
        interfaces: Vec<Type>,
    },
    Interface {
        interfaces: Vec<Type>,
    },
    Enum {
        interfaces: Vec<Type>,
    },
    Record {
        components: Vec<RecordComponent>,
        interfaces: Vec<Type>,
    },
    AnnotationInterface,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Modifier {
    Annotation(Annotation),
    Keyword(Keyword, Span),
    Sealed(Span),
    NonSealed(Span),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecordComponent {
    pub annotations: Vec<Annotation>,
    pub ty: Type,
    pub varargs: Option<Varargs>,
    pub name: Name,
    pub span: Span,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Varargs {
    pub annotations: Vec<Annotation>,
    pub span: Span,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Module {
    pub annotations: Vec<Annotation>,
    pub open: bool,
    pub name: QualifiedName,
    pub directives: Vec<ModuleDirective>,
    pub span: Span,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModuleDirective {
    pub directive: Directive,
    pub span: Span,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Directive {
    Requires {
        module: QualifiedName,
        static_phase: bool,
        transitive: bool,
    },
    Exports {
        package: QualifiedName,
        targets: Vec<QualifiedName>,
    },
    Opens {
        package: QualifiedName,
        targets: Vec<QualifiedName>,
    },
    Uses(QualifiedName),
    Provides {
        service: QualifiedName,
        implementations: Vec<QualifiedName>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParseError {
    pub kind: ParseErrorKind,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParseErrorKind {
    Lexical(DiagnosticKind),
    EndOfInputExpected,
    ExpectedSymbol(Symbol),
    ExpectedKeyword(Keyword),
    ExpectedWord(&'static str),
    ExpectedIdentifier,
    RestrictedTypeIdentifier,
    ExpectedReferenceType,
    ExpectedTypeDeclaration,
    ExpectedModuleDirective,
    DuplicateRequiresModifier,
    VarargsComponentMustBeLast,
    FeatureRequiresRelease { feature: &'static str, since: u16 },
    TypeNestingTooDeep,
    ExpressionNestingTooDeep,
    AnnotationNestingTooDeep,
    ExpectedExpression,
    InvalidAssignmentTarget,
    InvalidInvocationTarget,
    InvalidMethodReference,
    InvalidClassLiteral,
    InvalidArrayCreation,
    InvalidDiamondPlacement,
    InconsistentLambdaParameters,
    InvalidPattern,
    RecordPatternAnnotation,
    InvalidSwitchLabel,
    MixedSwitchCaseKinds,
    StatementNestingTooDeep,
    ExpectedStatement,
    StatementExpressionRequired,
    InvalidLocalVariable,
    InvalidLocalAnnotationInterface,
    InvalidResource,
    MissingCatchOrFinally,
    MemberNestingTooDeep,
    ExpectedMemberDeclaration,
    InvalidConstructorDeclaration,
    InvalidConstructorInvocation,
    InvalidReceiverParameter,
    VarargsParameterMustBeLast,
    InvalidAnnotationElement,
    CompactUnitRequiresMethod,
}

/// Parse a Java type such as a field or parameter type.
pub fn parse_type(tokens: &Tokenization) -> Result<Type, ParseError> {
    let mut parser = Parser::new(tokens)?;
    let ty = parser.ty()?;
    parser.end_of_input()?;
    Ok(ty)
}

/// Parse package, import, module and explicit type declarations. Declaration
/// bodies are retained as balanced token groups.
pub fn parse_unit_headers(tokens: &Tokenization) -> Result<CompilationUnit, ParseError> {
    let mut parser = Parser::new(tokens)?;
    parser.parse_members = false;
    parser.unit()
}

/// Parse a Java source file, including member declarations and executable bodies.
pub fn parse_compilation_unit(tokens: &Tokenization) -> Result<CompilationUnit, ParseError> {
    Parser::new(tokens)?.unit()
}

/// Parse a Java expression into a syntax tree over the tokenization's source spans.
pub fn parse_expression(tokens: &Tokenization) -> Result<expression::ExpressionTree, ParseError> {
    let mut parser = Parser::new(tokens)?;
    let expression = expression::parse(&mut parser)?;
    parser.end_of_input()?;
    Ok(expression)
}

/// Parse an executable Java block using the same expression arena as its statements.
pub fn parse_block(tokens: &Tokenization) -> Result<statement::StatementTree, ParseError> {
    let mut parser = Parser::new(tokens)?;
    let block = statement::parse(&mut parser)?;
    parser.end_of_input()?;
    Ok(block)
}

#[cfg(test)]
mod tests;
