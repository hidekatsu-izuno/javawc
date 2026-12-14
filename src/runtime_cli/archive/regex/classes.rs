//! Java character predicates over Unicode code points, including lone UTF-16 surrogates.

use javawc::wasm::archive_runtime::{regex as abi, string_case};
use regex::Regex;

use super::super::string_case::CaseData;

#[derive(Clone)]
pub(super) enum Set {
    Range(u32, u32, i32),
    Property(Property),
    Union(Vec<Set>),
    Intersect(Vec<Set>),
    Not(Box<Set>),
}

#[derive(Clone)]
pub(super) enum Property {
    Unicode(Regex),
    Word,
    Horizontal,
    Vertical,
    JavaWhitespace,
    Surrogate,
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
            Self::Property(property) => property.contains(point),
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

pub(super) fn equivalent(left: u32, right: u32, flags: i32, case: &CaseData) -> bool {
    if left == right || flags & abi::CASE_INSENSITIVE == 0 {
        return left == right;
    }
    if flags & abi::UNICODE_CASE == 0 {
        return left < 128 && ascii_opposite(left) == right;
    }
    let fold = |point| case.simple(case.simple(point, string_case::UPPER), string_case::LOWER);
    fold(left) == fold(right)
}

impl Property {
    pub(super) fn contains(&self, point: u32) -> bool {
        match self {
            Self::Unicode(expression) => char::from_u32(point)
                .is_some_and(|ch| expression.is_match(ch.encode_utf8(&mut [0; 4]))),
            Self::Word => ascii_word(point),
            Self::Horizontal => matches!(
                point,
                9 | 32 | 0xa0 | 0x1680 | 0x180e | 0x2000..=0x200a | 0x202f | 0x205f | 0x3000
            ),
            Self::Vertical => matches!(point, 10..=13 | 0x85 | 0x2028 | 0x2029),
            Self::JavaWhitespace => {
                matches!(point, 9..=13 | 28..=32 | 0x1680 | 0x2000..=0x2006 | 0x2008..=0x200a | 0x2028 | 0x2029 | 0x205f | 0x3000)
            }
            Self::Surrogate => (0xd800..=0xdfff).contains(&point),
        }
    }
}

pub(super) fn ascii_word(point: u32) -> bool {
    matches!(point, 48..=57 | 65..=90 | 95 | 97..=122)
}

fn unicode(expression: &str) -> Option<Set> {
    Regex::new(expression)
        .ok()
        .map(|regex| Set::Property(Property::Unicode(regex)))
}

pub(super) fn predefined(code: u32, flags: i32) -> Option<Set> {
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
        100 if unicode_class => unicode(r"\p{Nd}")?,
        100 => Set::Range(48, 57, 0),
        104 => Set::Property(Property::Horizontal),
        115 if unicode_class => unicode(r"\p{White_Space}")?,
        115 => Set::Union(vec![Set::Range(9, 13, 0), Set::literal(32, 0)]),
        118 => Set::Property(Property::Vertical),
        119 if unicode_class => unicode(r"[\p{Alphabetic}\p{M}\p{Nd}\p{Pc}\p{Join_Control}]")?,
        119 => Set::Property(Property::Word),
        _ => return None,
    };
    Some(if invert { set.negate() } else { set })
}

pub(super) fn property(name: &str, flags: i32) -> Option<Set> {
    let unicode_class = flags & abi::UNICODE_CHARACTER_CLASS != 0;
    let insensitive = flags & abi::CASE_INSENSITIVE != 0;
    let expression = match name {
        "Lower" if !unicode_class && insensitive => "[a-zA-Z]",
        "Upper" if !unicode_class && insensitive => "[a-zA-Z]",
        "Lower" if !unicode_class => "[a-z]",
        "Upper" if !unicode_class => "[A-Z]",
        "Alpha" if !unicode_class => "[A-Za-z]",
        "Digit" if !unicode_class => "[0-9]",
        "Alnum" if !unicode_class => "[A-Za-z0-9]",
        "Punct" if !unicode_class => r"[!-/:-@\x5b-\x60{-~]",
        "Graph" if !unicode_class => "[!-~]",
        "Print" if !unicode_class => "[ -~]",
        "Blank" if !unicode_class => "[\t ]",
        "Cntrl" if !unicode_class => r"[\x00-\x1f\x7f]",
        "XDigit" if !unicode_class => "[0-9a-fA-F]",
        "Space" if !unicode_class => return predefined(115, 0),
        "ASCII" => r"[\x00-\x7f]",
        "Lower" | "Upper" | "Lu" | "Ll" | "Lt" if insensitive => r"[\p{Lu}\p{Ll}\p{Lt}]",
        "Alpha" | "javaAlphabetic" => r"\p{Alphabetic}",
        "Lower" | "javaLowerCase" => r"\p{Lowercase}",
        "Upper" | "javaUpperCase" => r"\p{Uppercase}",
        "javaTitleCase" => r"\p{Lt}",
        "Digit" | "javaDigit" => r"\p{Nd}",
        "javaLetter" => r"\p{L}",
        "javaLetterOrDigit" => r"[\p{L}\p{Nd}]",
        "javaDefined" => return unicode(r"\p{Cn}").map(Set::negate),
        "javaIdentifierStart" => r"[\p{L}\p{Nl}\p{Sc}\p{Pc}]",
        "javaIdentifierPart" => {
            r"[\p{L}\p{Nl}\p{Sc}\p{Pc}\p{Mn}\p{Mc}\p{Nd}\p{Cf}\x00-\x08\x0e-\x1b\x7f-\x9f]"
        }
        "javaIdentifierIgnorable" => r"[\p{Cf}\x00-\x08\x0e-\x1b\x7f-\x9f]",
        "javaUnicodeIdentifierStart" => r"\p{ID_Start}",
        "javaUnicodeIdentifierPart" => r"[\p{ID_Continue}\p{Cf}\x00-\x08\x0e-\x1b\x7f-\x9f]",
        "javaSpaceChar" => r"[\p{Zs}\p{Zl}\p{Zp}]",
        "javaWhitespace" => return Some(Set::Property(Property::JavaWhitespace)),
        "javaISOControl" => r"[\x00-\x1f\x7f-\x9f]",
        "Alnum" => r"[\p{Alphabetic}\p{Nd}]",
        "Space" => r"\p{White_Space}",
        "Punct" => r"\p{P}",
        "Graph" => r"[^\p{White_Space}\p{Cc}\p{Cn}]",
        "Print" => r"[[^\p{White_Space}\p{Cc}\p{Cn}]\p{Zs}]",
        "Blank" => r"[\p{Zs}\t]",
        "Cntrl" => r"\p{Cc}",
        "XDigit" => r"[\p{Nd}\p{Hex_Digit}]",
        "Cs" | "gc=Cs" | "general_category=Surrogate" => {
            return Some(Set::Property(Property::Surrogate));
        }
        _ => {
            let name = name.strip_prefix("Is").unwrap_or(name);
            // The regex crate supplies scalar properties. Keep Java's UTF-16
            // surrogate category separate from its Unicode scalar classes.
            return unicode(&format!("\\p{{{name}}}"));
        }
    };
    unicode(expression)
}
