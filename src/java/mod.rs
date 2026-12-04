//! Java source parsing for the javawc compiler.

mod lexer;
mod parser;

use std::fmt;
use std::ops::Range;
use std::str::FromStr;

/// The Java source language release accepted by the parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum JavaVersion {
    Java8,
    Java11,
    Java17,
    Java21,
    #[default]
    Java25,
}

impl FromStr for JavaVersion {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "8" => Ok(Self::Java8),
            "11" => Ok(Self::Java11),
            "17" => Ok(Self::Java17),
            "21" => Ok(Self::Java21),
            "25" => Ok(Self::Java25),
            _ => Err("expected a Java version of 8, 11, 17, 21, or 25"),
        }
    }
}

/// Parser configuration. Java 25 with preview syntax disabled is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ParseOptions {
    pub version: JavaVersion,
    /// Enables Java 25's preview grammar for primitive patterns and tests.
    pub enable_preview: bool,
}

/// A classified token with a byte range in the original UTF-8 source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Range<usize>,
    // Spelling after Java's initial Unicode escape translation.
    text: Box<str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Word,
    Integer,
    FloatingPoint,
    Character,
    String,
    TextBlock,
    Punctuation,
}

/// A syntax node. Its token range indexes [`SyntaxTree::tokens`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxNode {
    pub kind: SyntaxKind,
    pub tokens: Range<usize>,
    pub children: Vec<SyntaxNode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntaxKind {
    OrdinaryUnit,
    ModularUnit,
    CompactUnit,
    Package,
    Import,
    ModuleImport,
    Module,
    ModuleDirective,
    Class,
    Interface,
    AnnotationInterface,
    Enum,
    EnumConstant,
    Record,
    RecordComponent,
    Field,
    Method,
    Constructor,
    CompactConstructor,
    ConstructorInvocation,
    Initializer,
    Parameter,
    Type,
    InferredType,
    TypeParameter,
    Annotation,
    Variable,
    LocalDeclaration,
    ArrayInitializer,
    Block,
    Empty,
    Label,
    If,
    While,
    Do,
    For,
    EnhancedFor,
    SwitchStatement,
    SwitchExpression,
    SwitchArm,
    CaseLabel,
    Break,
    Continue,
    Return,
    Throw,
    Yield,
    Assert,
    Synchronized,
    Try,
    Catch,
    Finally,
    ExpressionStatement,
    Literal,
    Name,
    This,
    Super,
    ClassLiteral,
    Parenthesized,
    ArrayAccess,
    MemberAccess,
    Call,
    NewObject,
    NewArray,
    MethodReference,
    Lambda,
    Cast,
    Unary,
    Increment,
    Binary,
    Instanceof,
    Conditional,
    Assignment,
    TypePattern,
    RecordPattern,
    UnnamedPattern,
}

impl SyntaxNode {
    fn new(kind: SyntaxKind, tokens: Range<usize>, children: Vec<Self>) -> Self {
        Self {
            kind,
            tokens,
            children,
        }
    }
}

/// The parsed compilation unit and its tokens. Keep the original input to recover
/// whitespace, comments, and the original spelling of Unicode escapes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxTree {
    pub root: SyntaxNode,
    pub tokens: Vec<Token>,
}

impl SyntaxTree {
    /// Returns the original UTF-8 byte range of a node with at least one token.
    pub fn span(&self, node: &SyntaxNode) -> Option<Range<usize>> {
        let tokens = self.tokens.get(node.tokens.clone())?;
        Some(tokens.first()?.span.start..tokens.last()?.span.end)
    }
}

/// A source error with a zero-based byte offset and one-based line and column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub offset: usize,
    pub line: usize,
    pub column: usize,
    pub expected: String,
}

impl ParseError {
    fn new(source: &str, offset: usize, expected: impl Into<String>) -> Self {
        let mut line = 1;
        let mut column = 1;
        let mut characters = source[..offset].chars().peekable();
        while let Some(character) = characters.next() {
            match character {
                '\r' => {
                    characters.next_if_eq(&'\n');
                    line += 1;
                    column = 1;
                }
                '\n' => {
                    line += 1;
                    column = 1;
                }
                _ => column += 1,
            }
        }
        Self {
            offset,
            line,
            column,
            expected: expected.into(),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: expected {}",
            self.line, self.column, self.expected
        )
    }
}

impl std::error::Error for ParseError {}

/// Parses one Java compilation unit with the selected source language rules.
///
/// Names, types, and other context-dependent language constraints are resolved
/// in later compiler phases.
pub fn parse(source: &str, options: ParseOptions) -> Result<SyntaxTree, ParseError> {
    if options.enable_preview && options.version != JavaVersion::Java25 {
        return Err(ParseError::new(
            source,
            0,
            "Java 25 when preview syntax is enabled",
        ));
    }
    let tokens = lexer::lex(source, options.version)?;
    let root = parser::parse(&tokens, options).map_err(|error| {
        let offset = tokens
            .get(error.location)
            .map_or(source.len(), |token| token.span.start);
        ParseError::new(source, offset, error.expected.to_string())
    })?;
    Ok(SyntaxTree { root, tokens })
}
