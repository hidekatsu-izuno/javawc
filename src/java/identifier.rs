//! Release-specific Unicode properties from OpenJDK's Character tables.

#[derive(Clone, Copy)]
#[repr(i32)]
pub(crate) enum CharacterProperty {
    IsDigit = 2,
    IsDefined,
    IsLetter,
    IsLetterOrDigit,
    IsAlphabetic,
    IsIdeographic,
    IsSpaceChar,
    IsWhitespace,
    IsIsoControl,
    IsIdentifierIgnorable,
    IsUnicodeIdentifierStart,
    IsUnicodeIdentifierPart,
    IsMirrored,
    Type,
    Directionality,
    NumericValue,
    DigitValue,
}

/// Returns a bit mask for identifier start (1) and part (2).
pub fn identifier_flags(code_point: i32, release: i32) -> i32 {
    character_data(code_point, release).0 as i32 & 3
}

pub fn digit_value(code_point: i32, release: i32, radix: i32) -> Option<u32> {
    let property = CharacterProperty::DigitValue as i32;
    u32::try_from(character_property(code_point, release, property, radix)).ok()
}

/// Queries a property from the OpenJDK table. The radix applies to digit values.
pub fn character_property(code_point: i32, release: i32, property: i32, radix: i32) -> i32 {
    let (flags, numeric) = character_data(code_point, release);
    match property {
        0..=14 => ((flags >> property) & 1) as i32,
        p if p == CharacterProperty::Type as i32 => ((flags >> 15) & 31) as i32,
        p if p == CharacterProperty::Directionality as i32 => ((flags >> 20) & 31) as i32 - 1,
        p if p == CharacterProperty::NumericValue as i32 => numeric,
        p if p == CharacterProperty::DigitValue as i32 => {
            let digit = ((flags >> 25) & 63) as i32 - 1;
            if (2..=36).contains(&radix) && digit < radix {
                digit
            } else {
                -1
            }
        }
        _ => 0,
    }
}

fn character_data(code_point: i32, release: i32) -> (u32, i32) {
    if !(0..=0x10ffff).contains(&code_point) {
        return (0, -1);
    }
    let table: &[u8] = match release {
        8 => include_bytes!("../runtime_data/identifier-8.bin"),
        11 => include_bytes!("../runtime_data/identifier-11.bin"),
        17 => include_bytes!("../runtime_data/identifier-17.bin"),
        21 => include_bytes!("../runtime_data/identifier-21.bin"),
        25 => include_bytes!("../runtime_data/identifier-25.bin"),
        _ => return (0, -1),
    };
    let (entries, []) = table.as_chunks::<12>() else {
        unreachable!("Character table alignment")
    };
    let end = entries
        .partition_point(|bytes| i32::from_le_bytes(bytes[..4].try_into().unwrap()) <= code_point);
    let [_, flags, numeric] = entries[end - 1].as_chunks::<4>().0 else {
        unreachable!("Character table entry")
    };
    (u32::from_le_bytes(*flags), i32::from_le_bytes(*numeric))
}
