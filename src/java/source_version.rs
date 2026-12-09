//! Java language name checks exposed by the compiler API.

use super::{compiler::Keyword, identifier::identifier_flags};

#[derive(Clone, Copy)]
#[repr(i32)]
pub enum NameQuery {
    Identifier,
    Qualified,
    Keyword,
}

impl NameQuery {
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Identifier),
            1 => Some(Self::Qualified),
            2 => Some(Self::Keyword),
            _ => None,
        }
    }

    /// A missing language version matters when a keyword was introduced after Java 1.0.
    pub fn check(self, units: &[u16], runtime: i32, language: i32) -> Option<bool> {
        match self {
            Self::Identifier => Some(is_identifier(units, runtime)),
            Self::Qualified => {
                for segment in units.split(|&unit| unit == u16::from(b'.')) {
                    if !is_identifier(segment, runtime) || is_keyword(segment, language)? {
                        return Some(false);
                    }
                }
                Some(true)
            }
            Self::Keyword => is_keyword(units, language),
        }
    }
}

fn is_identifier(units: &[u16], release: i32) -> bool {
    let mut points = char::decode_utf16(units.iter().copied());
    let Some(Ok(first)) = points.next() else {
        return false;
    };
    identifier_flags(first as i32, release) & 1 != 0
        && points
            .all(|point| point.is_ok_and(|point| identifier_flags(point as i32, release) & 2 != 0))
}

fn is_keyword(units: &[u16], release: i32) -> Option<bool> {
    let mut ascii = [0; "synchronized".len()];
    let Some(word) = ascii.get_mut(..units.len()) else {
        return Some(false);
    };
    for (character, &unit) in word.iter_mut().zip(units) {
        if unit > 0x7f {
            return Some(false);
        }
        *character = unit as u8;
    }
    let word = std::str::from_utf8(word).expect("ASCII keyword");
    let Some(keyword) = Keyword::from_word(word) else {
        return Some(false);
    };
    let since = keyword.since();
    if since == 0 {
        return Some(true);
    }
    (release >= 0).then_some(release >= since)
}
