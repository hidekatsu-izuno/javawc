//! Reserved words shared by the Java tokenizer and SourceVersion.

macro_rules! keywords {
    ($($variant:ident => $spelling:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub enum Keyword {
            $($variant),+
        }

        impl Keyword {
            pub fn spelling(self) -> &'static str {
                match self {
                    $(Self::$variant => $spelling),+
                }
            }

            pub(crate) fn from_word(word: &str) -> Option<Self> {
                Some(match word {
                    $($spelling => Self::$variant,)+
                    _ => return None,
                })
            }
        }
    };
}

keywords! {
    Abstract => "abstract",
    Assert => "assert",
    Boolean => "boolean",
    Break => "break",
    Byte => "byte",
    Case => "case",
    Catch => "catch",
    Char => "char",
    Class => "class",
    Const => "const",
    Continue => "continue",
    Default => "default",
    Do => "do",
    Double => "double",
    Else => "else",
    Enum => "enum",
    Extends => "extends",
    False => "false",
    Final => "final",
    Finally => "finally",
    Float => "float",
    For => "for",
    Goto => "goto",
    If => "if",
    Implements => "implements",
    Import => "import",
    Instanceof => "instanceof",
    Int => "int",
    Interface => "interface",
    Long => "long",
    Native => "native",
    New => "new",
    Null => "null",
    Package => "package",
    Private => "private",
    Protected => "protected",
    Public => "public",
    Return => "return",
    Short => "short",
    Static => "static",
    Strictfp => "strictfp",
    Super => "super",
    Switch => "switch",
    Synchronized => "synchronized",
    This => "this",
    Throw => "throw",
    Throws => "throws",
    Transient => "transient",
    True => "true",
    Try => "try",
    Underscore => "_",
    Void => "void",
    Volatile => "volatile",
    While => "while",
}

impl Keyword {
    pub(crate) fn since(self) -> i32 {
        match self {
            Self::Strictfp => 2,
            Self::Assert => 4,
            Self::Enum => 5,
            Self::Underscore => 9,
            _ => 0,
        }
    }
}
