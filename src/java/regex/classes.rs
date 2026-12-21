//! Java character predicates over Unicode code points, including lone UTF-16 surrogates.

use crate::java::identifier::{CharacterProperty as Query, character_property};
use crate::wasm::archive_runtime::{regex as abi, string_case};

use crate::java::case_data::CaseData;

#[derive(Clone)]
pub enum Set {
    Range(u32, u32, i32),
    Property(Property),
    Union(Vec<Set>),
    Intersect(Vec<Set>),
    Not(Box<Set>),
}

#[derive(Clone)]
pub enum Property {
    WhiteSpace,
    Blank,
    Noncharacter,
    Word,
    Horizontal,
    Vertical,
    Character(Query),
    Category(u32),
    Case(u32),
    UnicodeWord,
    Script(u8, bool),
    Emoji(u8),
    Graphic(bool),
}

impl Set {
    pub fn literal(point: u32, flags: i32) -> Self {
        Self::Range(point, point, flags)
    }

    pub fn negate(self) -> Self {
        Self::Not(Box::new(self))
    }

    pub fn contains(&self, point: u32, case: &CaseData) -> bool {
        match self {
            Self::Range(start, end, flags) => {
                let inside = |p| (*start..=*end).contains(&p);
                if inside(point) || flags & abi::CASE_INSENSITIVE == 0 {
                    return inside(point);
                }
                if flags & abi::UNICODE_CASE == 0 {
                    return point < 128 && inside(ascii_opposite(point));
                }
                let upper = case.simple(point, string_case::UPPER);
                let lower = case.simple(upper, string_case::LOWER);
                if start == end {
                    return equivalent(*start, point, *flags, case);
                }
                inside(upper) || inside(lower)
            }
            Self::Property(property) => property.contains(point, case),
            Self::Union(sets) => sets.iter().any(|set| set.contains(point, case)),
            Self::Intersect(sets) => sets.iter().all(|set| set.contains(point, case)),
            Self::Not(set) => !set.contains(point, case),
        }
    }
}

fn ascii_opposite(point: u32) -> u32 {
    match point {
        65..=90 => point + 32,
        97..=122 => point - 32,
        _ => point,
    }
}

pub fn equivalent(left: u32, right: u32, flags: i32, case: &CaseData) -> bool {
    if left == right || flags & abi::CASE_INSENSITIVE == 0 {
        return left == right;
    }
    if flags & abi::UNICODE_CASE == 0 {
        return left < 128 && ascii_opposite(left) == right;
    }
    let fold = |point| case.simple(case.simple(point, string_case::UPPER), string_case::LOWER);
    fold(left) == fold(right)
}

pub fn query(point: u32, release: i32, kind: Query) -> i32 {
    character_property(point as i32, release, kind as i32, 0)
}

pub fn unicode_word(point: u32, release: i32) -> bool {
    matches!(point, 0x200c | 0x200d)
        || query(point, release, Query::IsAlphabetic) != 0
        || matches!(query(point, release, Query::Type), 6..=9 | 23)
}

impl Property {
    fn contains(&self, point: u32, case: &CaseData) -> bool {
        match self {
            // Unicode White_Space includes NEL and non-breaking spaces.
            // Character.isWhitespace alone has different semantics.
            Self::WhiteSpace => {
                matches!(point, 9..=13 | 0x85)
                    || query(point, case.release, Query::IsSpaceChar) != 0
            }
            Self::Blank => point == 9 || query(point, case.release, Query::Type) == 12,
            Self::Noncharacter => (0xfdd0..=0xfdef).contains(&point) || point & 0xfffe == 0xfffe,
            Self::Script(id, unknown) => {
                super::unicode::script_matches(point, case.release, *id, *unknown)
            }
            Self::Emoji(bit) => super::unicode::emoji(point, case.release) & *bit != 0,
            Self::Graphic(print) => match query(point, case.release, Query::Type) {
                12 => *print,
                0 | 13..=15 | 19 => false,
                _ => true,
            },
            Self::Word => ascii_word(point),
            Self::Horizontal => matches!(
                point,
                9 | 32 | 0xa0 | 0x1680 | 0x180e | 0x2000..=0x200a | 0x202f | 0x205f | 0x3000
            ),
            Self::Vertical => matches!(point, 10..=13 | 0x85 | 0x2028 | 0x2029),
            Self::Character(kind) => query(point, case.release, *kind) != 0,
            Self::Category(mask) => mask & (1 << query(point, case.release, Query::Type)) != 0,
            Self::Case(mask) => case.properties(point) & mask != 0,
            Self::UnicodeWord => unicode_word(point, case.release),
        }
    }
}

pub fn ascii_word(point: u32) -> bool {
    matches!(point, 48..=57 | 65..=90 | 95 | 97..=122)
}

pub fn predefined(code: u32, flags: i32) -> Option<Set> {
    let mut invert = false;
    let family = match code {
        68 | 72 | 83 | 86 | 87 => {
            invert = true;
            code + 32
        }
        _ => code,
    };
    let unicode_class = flags & abi::UNICODE_CHARACTER_CLASS != 0;
    let set = match family {
        100 if unicode_class => Set::Property(Property::Character(Query::IsDigit)),
        100 => Set::Range(48, 57, 0),
        104 => Set::Property(Property::Horizontal),
        115 if unicode_class => Set::Property(Property::WhiteSpace),
        115 => Set::Union(vec![Set::Range(9, 13, 0), Set::literal(32, 0)]),
        118 => Set::Property(Property::Vertical),
        119 if unicode_class => Set::Property(Property::UnicodeWord),
        119 => Set::Property(Property::Word),
        _ => return None,
    };
    Some(if invert { set.negate() } else { set })
}

// Indices are the constants returned by Java Character.getType, including
// the unused slot at 17. Match lone surrogate units as category Cs.
fn category(name: &str, insensitive: bool) -> Option<Set> {
    const TYPES: [&str; 31] = [
        "Cn", "Lu", "Ll", "Lt", "Lm", "Lo", "Mn", "Me", "Mc", "Nd", "Nl", "No", "Zs", "Zl", "Zp",
        "Cc", "Cf", "", "Co", "Cs", "Pd", "Ps", "Pe", "Pc", "Po", "Sm", "Sc", "Sk", "So", "Pi",
        "Pf",
    ];
    let name = match name {
        "Lu" | "Ll" | "Lt" if insensitive => "LC",
        other => other,
    };
    let mut mask = 0;
    for (i, ty) in TYPES.iter().enumerate() {
        if !ty.is_empty()
            && match name {
                "LC" => matches!(i, 1..=3),
                "LD" => matches!(i, 1..=5 | 9),
                _ => *ty == name || name.len() == 1 && ty.starts_with(name),
            }
        {
            mask |= 1 << i;
        }
    }
    (mask != 0).then_some(Set::Property(Property::Category(mask)))
}

pub fn property(name: &str, flags: i32, binary: bool) -> Option<Set> {
    let unicode_class = flags & abi::UNICODE_CHARACTER_CLASS != 0 || binary;
    let insensitive = flags & abi::CASE_INSENSITIVE != 0;
    if let Some(set) = category(name, insensitive) {
        return Some(set);
    }
    let character = |kind| Some(Set::Property(Property::Character(kind)));
    let case = |mask| {
        Some(Set::Property(Property::Case(if insensitive {
            7
        } else {
            mask
        })))
    };
    let name = if unicode_class {
        match name.to_ascii_uppercase().as_str() {
            "ALPHA" => "Alpha",
            "LOWER" => "Lower",
            "UPPER" => "Upper",
            "SPACE" => "Space",
            "PUNCT" => "Punct",
            "XDIGIT" => "XDigit",
            "ALNUM" => "Alnum",
            "CNTRL" => "Cntrl",
            "DIGIT" => "Digit",
            "BLANK" => "Blank",
            "GRAPH" => "Graph",
            "PRINT" => "Print",
            "ALPHABETIC" if binary => "javaAlphabetic",
            "ASSIGNED" if binary => "javaDefined",
            "CONTROL" if binary => "Cntrl",
            "HEXDIGIT" | "HEX_DIGIT" if binary => "XDigit",
            "IDEOGRAPHIC" if binary => "javaIdeographic",
            "JOINCONTROL" | "JOIN_CONTROL" if binary => return Some(Set::Range(0x200c, 0x200d, 0)),
            "LETTER" if binary => "javaLetter",
            "LOWERCASE" if binary => "javaLowerCase",
            "NONCHARACTERCODEPOINT" | "NONCHARACTER_CODE_POINT" if binary => {
                return Some(Set::Property(Property::Noncharacter));
            }
            "TITLECASE" if binary => "javaTitleCase",
            "PUNCTUATION" if binary => "Punct",
            "UPPERCASE" if binary => "javaUpperCase",
            "WHITESPACE" | "WHITE_SPACE" if binary => "Space",
            "WORD" if binary => return Some(Set::Property(Property::UnicodeWord)),
            _ => name,
        }
    } else {
        name
    };
    let range = |a: u8, b: u8| Set::Range(a.into(), b.into(), 0);
    let alpha = || vec![range(b'A', b'Z'), range(b'a', b'z')];
    Some(match name {
        "Lower" | "Upper" if !unicode_class && insensitive => Set::Union(alpha()),
        "Lower" if !unicode_class => range(b'a', b'z'),
        "Upper" if !unicode_class => range(b'A', b'Z'),
        "Alpha" if !unicode_class => Set::Union(alpha()),
        "Digit" if !unicode_class => range(b'0', b'9'),
        "Alnum" if !unicode_class => {
            let mut sets = alpha();
            sets.push(range(b'0', b'9'));
            Set::Union(sets)
        }
        "Punct" if !unicode_class => Set::Union(vec![
            range(b'!', b'/'),
            range(b':', b'@'),
            range(b'[', b'`'),
            range(b'{', b'~'),
        ]),
        "Graph" if !unicode_class => range(b'!', b'~'),
        "Print" if !unicode_class => range(b' ', b'~'),
        "Blank" if !unicode_class => Set::Union(vec![Set::literal(9, 0), Set::literal(32, 0)]),
        "Cntrl" if !unicode_class => Set::Union(vec![range(0, 31), Set::literal(127, 0)]),
        "XDigit" if !unicode_class => Set::Union(vec![
            range(b'0', b'9'),
            range(b'a', b'f'),
            range(b'A', b'F'),
        ]),
        "Space" if !unicode_class => return predefined(115, 0),
        "ASCII" => range(0, 127),
        "L1" => return Some(Set::Range(0, 255, 0)),
        "all" => return Some(Set::Range(0, 0x10ffff, 0)),
        "Alpha" | "javaAlphabetic" => return character(Query::IsAlphabetic),
        "Lower" | "javaLowerCase" => return case(1),
        "Upper" | "javaUpperCase" => return case(2),
        "javaTitleCase" => return case(4),
        "Digit" | "javaDigit" => return character(Query::IsDigit),
        "javaLetter" => return character(Query::IsLetter),
        "javaLetterOrDigit" => return character(Query::IsLetterOrDigit),
        "javaDefined" => return character(Query::IsDefined),
        "javaIdeographic" => return character(Query::IsIdeographic),
        "javaMirrored" => return character(Query::IsMirrored),
        "javaJavaIdentifierStart" => return character(Query::IsJavaIdentifierStart),
        "javaJavaIdentifierPart" => return character(Query::IsJavaIdentifierPart),
        "javaIdentifierIgnorable" => return character(Query::IsIdentifierIgnorable),
        "javaUnicodeIdentifierStart" => return character(Query::IsUnicodeIdentifierStart),
        "javaUnicodeIdentifierPart" => return character(Query::IsUnicodeIdentifierPart),
        "javaSpaceChar" => return character(Query::IsSpaceChar),
        "javaWhitespace" => return character(Query::IsWhitespace),
        "javaISOControl" => return character(Query::IsIsoControl),
        "Alnum" => {
            return Some(Set::Union(vec![
                character(Query::IsAlphabetic)?,
                character(Query::IsDigit)?,
            ]));
        }
        "Space" => Set::Property(Property::WhiteSpace),
        "Punct" => return category("P", false),
        "Graph" | "Print" => return Some(Set::Property(Property::Graphic(name == "Print"))),
        "Blank" => Set::Property(Property::Blank),
        "Cntrl" => return category("Cc", false),
        "XDigit" => {
            return Some(Set::Union(vec![
                character(Query::IsDigit)?,
                Set::Range(65, 70, 0),
                Set::Range(97, 102, 0),
                Set::Range(0xff21, 0xff26, 0),
                Set::Range(0xff41, 0xff46, 0),
            ]));
        }
        _ => return None,
    })
}
