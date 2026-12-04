use std::borrow::Cow;
use std::ops::Range;

use unicode_general_category::{GeneralCategory, get_general_category};

use super::{JavaVersion, ParseError, Token, TokenKind};

struct Translated<'a> {
    text: Cow<'a, str>,
    offsets: Vec<usize>,
}

impl Translated<'_> {
    fn original_offset(&self, offset: usize) -> usize {
        self.offsets.get(offset).copied().unwrap_or(offset)
    }
}

pub(crate) fn lex(source: &str, version: JavaVersion) -> Result<Vec<Token>, ParseError> {
    let translated = translate(source)?;
    let lexemes = java_tokens::tokens(
        translated
            .text
            .strip_suffix('\u{1a}')
            .unwrap_or(&translated.text),
        version,
    )
    .map_err(|error| {
        ParseError::new(
            source,
            translated.original_offset(error.location.offset),
            error.expected.to_string(),
        )
    })?;

    Ok(lexemes
        .into_iter()
        .map(|(kind, range)| Token {
            kind,
            span: translated.original_offset(range.start)..translated.original_offset(range.end),
            text: translated.text[range.clone()].into(),
        })
        .collect())
}

// Unicode escapes are processed before comments, line terminators, and literals.
fn translate(source: &str) -> Result<Translated<'_>, ParseError> {
    if !source.as_bytes().windows(2).any(|pair| pair == b"\\u") {
        return Ok(Translated {
            text: Cow::Borrowed(source),
            offsets: Vec::new(),
        });
    }

    let mut text = String::with_capacity(source.len());
    let mut offsets = Vec::with_capacity(source.len() + 1);
    let mut input = source.char_indices().peekable();
    let mut backslashes = 0;
    let mut previous_was_escape = false;
    let mut high_surrogate: Option<(u32, usize)> = None;

    while let Some((start, raw)) = input.next() {
        let eligible = previous_was_escape || backslashes % 2 == 0;
        let (value, escaped) =
            if raw == '\\' && eligible && input.next_if(|&(_, c)| c == 'u').is_some() {
                while input.next_if(|&(_, c)| c == 'u').is_some() {}
                let mut value = 0;
                for _ in 0..4 {
                    let digit = input.next().and_then(|(_, c)| c.to_digit(16));
                    let digit = digit.ok_or_else(|| {
                        ParseError::new(source, start, "four hexadecimal digits in Unicode escape")
                    })?;
                    value = value * 16 + digit;
                }
                (value, true)
            } else {
                (u32::from(raw), false)
            };

        backslashes = if value == u32::from('\\') {
            backslashes + 1
        } else {
            0
        };
        previous_was_escape = escaped;

        if let Some((high, high_start)) = high_surrogate.take() {
            if (0xdc00..=0xdfff).contains(&value) {
                let combined = 0x10000 + ((high - 0xd800) << 10) + (value - 0xdc00);
                append(
                    &mut text,
                    &mut offsets,
                    char::from_u32(combined).unwrap(),
                    high_start,
                );
                continue;
            }
            append(
                &mut text,
                &mut offsets,
                char::REPLACEMENT_CHARACTER,
                high_start,
            );
        }

        if (0xd800..=0xdbff).contains(&value) {
            high_surrogate = Some((value, start));
        } else {
            // An unpaired UTF-16 surrogate can appear inside a Java literal. Its
            // original escape remains available through the token's source span.
            let character = char::from_u32(value).unwrap_or(char::REPLACEMENT_CHARACTER);
            append(&mut text, &mut offsets, character, start);
        }
    }

    if let Some((_, start)) = high_surrogate {
        append(&mut text, &mut offsets, char::REPLACEMENT_CHARACTER, start);
    }
    offsets.push(source.len());
    Ok(Translated {
        text: Cow::Owned(text),
        offsets,
    })
}

fn append(text: &mut String, offsets: &mut Vec<usize>, character: char, start: usize) {
    text.push(character);
    offsets.extend(std::iter::repeat_n(start, character.len_utf8()));
}

fn identifier_start(c: char) -> bool {
    c.is_ascii_alphabetic()
        || matches!(c, '_' | '$')
        || matches!(
            get_general_category(c),
            GeneralCategory::UppercaseLetter
                | GeneralCategory::LowercaseLetter
                | GeneralCategory::TitlecaseLetter
                | GeneralCategory::ModifierLetter
                | GeneralCategory::OtherLetter
                | GeneralCategory::LetterNumber
                | GeneralCategory::CurrencySymbol
                | GeneralCategory::ConnectorPunctuation
        )
}

fn identifier_part(c: char) -> bool {
    identifier_start(c)
        || matches!(c, '\u{0000}'..='\u{0008}' | '\u{000e}'..='\u{001b}' | '\u{007f}'..='\u{009f}')
        || matches!(
            get_general_category(c),
            GeneralCategory::DecimalNumber
                | GeneralCategory::NonspacingMark
                | GeneralCategory::SpacingMark
                | GeneralCategory::Format
        )
}

peg::parser! {
    grammar java_tokens(version: JavaVersion) for str {
        pub rule tokens() -> Vec<(TokenKind, Range<usize>)>
            = trivia() values:(value:token() trivia() { value })* eof() { values }

        rule eof() = ![_] / expected!("Java token")
        rule trivia() = ([' ' | '\t' | '\x0c' | '\r' | '\n'] / line_comment() / block_comment())*
        rule line_comment() = "//" (!['\r' | '\n'] [_])*
        rule block_comment() = "/*" (!"*/" [_])* "*/"

        rule token() -> (TokenKind, Range<usize>)
            = start:position!() kind:token_kind() end:position!() { (kind, start..end) }

        rule token_kind() -> TokenKind
            = text_block() { TokenKind::TextBlock }
            / string() { TokenKind::String }
            / character() { TokenKind::Character }
            / floating() { TokenKind::FloatingPoint }
            / integer() { TokenKind::Integer }
            / word() { TokenKind::Word }
            / punctuation() { TokenKind::Punctuation }

        rule word() = [c if identifier_start(c)] [c if identifier_part(c)]*
        rule punctuation()
            // Right angle brackets are kept separate for generic type arguments.
            = "..." / "<<=" / "<<" / "==" / "!=" / "<=" / "&&" / "||" / "++" / "--"
            / "+=" / "-=" / "*=" / "/=" / "&=" / "|=" / "^=" / "%=" / "::" / "->"
            / !("/*" / "//")
              ['(' | ')' | '{' | '}' | '[' | ']' | ';' | ',' | '.' | '@' | '=' | '>'
              | '<' | '!' | '~' | '?' | ':' | '+' | '-' | '*' | '/' | '&' | '|' | '^' | '%']

        rule decimal_digit() -> () = ['0'..='9'] {}
        rule hex_digit() -> () = ['0'..='9' | 'a'..='f' | 'A'..='F'] {}
        rule octal_digit() -> () = ['0'..='7'] {}
        rule binary_digit() -> () = ['0' | '1'] {}
        rule digits(digit: rule<()>) = digit() ("_"* digit())*
        rule signed_exponent() = ['e' | 'E'] ['+' | '-']? digits(<decimal_digit()>)
        rule binary_exponent() = ['p' | 'P'] ['+' | '-']? digits(<decimal_digit()>)
        rule float_suffix() = ['f' | 'F' | 'd' | 'D']
        rule integer()
            = ("0" ['x' | 'X'] digits(<hex_digit()>)
                / "0" ['b' | 'B'] digits(<binary_digit()>)
                / "0" "_"* digits(<octal_digit()>)
                / ['1'..='9'] ("_"* decimal_digit())*
                / "0") ['l' | 'L']?
        rule floating()
            = "0" ['x' | 'X'] (digits(<hex_digit()>)? "." digits(<hex_digit()>) / digits(<hex_digit()>) "."?)
              binary_exponent() float_suffix()?
            / digits(<decimal_digit()>) "." digits(<decimal_digit()>)? signed_exponent()? float_suffix()?
            / "." digits(<decimal_digit()>) signed_exponent()? float_suffix()?
            / digits(<decimal_digit()>) (signed_exponent() float_suffix()? / float_suffix())

        rule newline() = "\r\n" / "\r" / "\n"
        rule modern_escape() = {? if version >= JavaVersion::Java17 { Ok(()) } else { Err("Java 17 or later") } }
        rule escape() = "\\" (['b' | 't' | 'n' | 'f' | 'r' | '"' | '\'' | '\\']
            / ['0'..='3'] octal_digit() octal_digit()
            / octal_digit() octal_digit()?
            / modern_escape() "s")
        rule character() = "'" (escape() / [c if !matches!(c, '\'' | '\\' | '\r' | '\n') && c.len_utf16() == 1]) "'"
        rule string() = !"\"\"\"" "\"" (escape() / [c if !matches!(c, '"' | '\\' | '\r' | '\n')])* "\""
        rule text_block()
            = "\"\"\"" modern_escape() [' ' | '\t' | '\x0c']* newline()
              (!"\"\"\"" (escape() / "\\" newline() / [c if c != '\\']))* "\"\"\""
    }
}
