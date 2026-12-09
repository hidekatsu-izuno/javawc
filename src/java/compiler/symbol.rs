macro_rules! symbols {
    ($($variant:ident => $spelling:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub enum Symbol {
            $($variant),+
        }

        impl Symbol {
            pub fn spelling(self) -> &'static str {
                match self {
                    $(Self::$variant => std::str::from_utf8($spelling).unwrap()),+
                }
            }

            pub(super) fn from_ascii(text: &[u8]) -> Option<Self> {
                Some(match text {
                    $($spelling => Self::$variant,)+
                    _ => return None,
                })
            }
        }
    };
}

symbols! {
    OpenParen => b"(",
    CloseParen => b")",
    OpenBrace => b"{",
    CloseBrace => b"}",
    OpenBracket => b"[",
    CloseBracket => b"]",
    Semicolon => b";",
    Comma => b",",
    Dot => b".",
    Ellipsis => b"...",
    At => b"@",
    MethodReference => b"::",
    Arrow => b"->",
    Assign => b"=",
    Less => b"<",
    Greater => b">",
    Not => b"!",
    Complement => b"~",
    Question => b"?",
    Colon => b":",
    Equal => b"==",
    LessOrEqual => b"<=",
    GreaterOrEqual => b">=",
    NotEqual => b"!=",
    AndThen => b"&&",
    OrElse => b"||",
    Increment => b"++",
    Decrement => b"--",
    Plus => b"+",
    Minus => b"-",
    Multiply => b"*",
    Divide => b"/",
    And => b"&",
    Or => b"|",
    Xor => b"^",
    Remainder => b"%",
    ShiftLeft => b"<<",
    ShiftRight => b">>",
    UnsignedShiftRight => b">>>",
    AddAssign => b"+=",
    SubtractAssign => b"-=",
    MultiplyAssign => b"*=",
    DivideAssign => b"/=",
    AndAssign => b"&=",
    OrAssign => b"|=",
    XorAssign => b"^=",
    RemainderAssign => b"%=",
    ShiftLeftAssign => b"<<=",
    ShiftRightAssign => b">>=",
    UnsignedShiftRightAssign => b">>>=",
}
