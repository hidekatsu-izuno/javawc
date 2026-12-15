//! Short fixed-width application patterns. The v1 import carries three
//! little-endian words, so indexing never depends on the calling module.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Plan {
    Preset(i32),
    Layout([i64; 3]),
}

const YEAR: u8 = 128;
const ERA_YEAR: u8 = 129;
const MONTH: u8 = 130;
const DAY: u8 = 131;
const HOUR: u8 = 132;
const MINUTE: u8 = 133;
const SECOND: u8 = 134;
const FRACTION: u8 = 135;
const WIDE: u8 = 255;

impl Plan {
    pub fn compile(source: &[u16]) -> Option<Self> {
        if let Some(id) = Preset::id(source) {
            return Some(Self::Preset(id));
        }
        if source.len() > 96 {
            return None;
        }
        let mut bytes = Vec::with_capacity(24);
        let mut previous_literal = false;
        let mut fields = 0;
        for part in Pattern::compile(source).ok()?.parts {
            let opcode = match part {
                Part::Field(Field::Year(false), 4) => YEAR,
                Part::Field(Field::Year(true), 4) => ERA_YEAR,
                Part::Field(Field::Month(false), 2) => MONTH,
                Part::Field(Field::Day, 2) => DAY,
                Part::Field(Field::Hour, 2) => HOUR,
                Part::Field(Field::Minute, 2) => MINUTE,
                Part::Field(Field::Second, 2) => SECOND,
                Part::Field(Field::Fraction, width) => FRACTION + width as u8 - 1,
                // Keep separate literal boundaries for parser diagnostics.
                Part::Literal(text) if !previous_literal => {
                    for unit in text {
                        if (1..=127).contains(&unit) {
                            bytes.push(unit as u8);
                        } else {
                            bytes.push(WIDE);
                            bytes.extend(unit.to_le_bytes());
                        }
                    }
                    previous_literal = true;
                    continue;
                }
                _ => return None,
            };
            previous_literal = false;
            fields += 1;
            bytes.push(opcode);
        }
        if bytes.len() > 24 || fields < 2 {
            return None;
        }
        bytes.resize(24, 0);
        Some(Self::Layout(std::array::from_fn(|i| {
            i64::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into().unwrap())
        })))
    }
}

pub struct Layout {
    pub pattern: Pattern,
    len: usize,
    required: i32,
    parse_date: bool,
}

impl Layout {
    pub fn decode(words: [i64; 3]) -> Option<Self> {
        let mut input = words.into_iter().flat_map(i64::to_le_bytes);
        let mut pattern = Pattern::default();
        let mut literal = Vec::new();
        let mut len = 0;
        let mut required = 0;
        let mut mask = 0u8;
        let mut unique = true;
        while let Some(op) = input.next() {
            let (field, width) = match op {
                0 if input.all(|b| b == 0) => break,
                YEAR | ERA_YEAR => (Field::Year(op == ERA_YEAR), 4),
                MONTH => (Field::Month(false), 2),
                DAY => (Field::Day, 2),
                HOUR => (Field::Hour, 2),
                MINUTE => (Field::Minute, 2),
                SECOND => (Field::Second, 2),
                FRACTION..=143 => (Field::Fraction, usize::from(op - FRACTION + 1)),
                1..=127 | WIDE => {
                    let value = if op == WIDE {
                        u16::from_le_bytes([input.next()?, input.next()?])
                    } else {
                        u16::from(op)
                    };
                    literal.push(value);
                    len += 1;
                    continue;
                }
                _ => return None,
            };
            required |= if op <= DAY { DATE } else { TIME };
            let bit = 1 << (op.clamp(ERA_YEAR, FRACTION) - ERA_YEAR);
            unique &= mask & bit == 0;
            mask |= bit;
            pattern.append_literal(std::mem::take(&mut literal));
            pattern.parts.push(Part::Field(field, width));
            len += width;
        }
        if required == 0 {
            return None;
        }
        pattern.append_literal(literal);
        // Only complete dates, optionally with HH:mm[:ss[.fraction]].
        // Let the ordinary parser handle adjacent variable-width years.
        let parse_date = unique
            && matches!(mask, 7 | 31 | 63 | 127)
            && pattern.parts.windows(2).all(|pair| match pair {
                [Part::Field(Field::Year(_), _), Part::Literal(s)] => !(48..=57).contains(&s[0]),
                [Part::Field(Field::Year(_), _), _] => false,
                _ => true,
            });
        Some(Self {
            pattern,
            len,
            required,
            parse_date,
        })
    }

    pub fn format(&self, value: DateTime, available: i32) -> Option<Vec<u16>> {
        if available & self.required != self.required {
            return None;
        }
        let (days, seconds) = value.local();
        let (year, month, day) = civil_date(days);
        let mut out = Vec::with_capacity(self.len);
        for part in &self.pattern.parts {
            match part {
                Part::Literal(text) => out.extend_from_slice(text),
                Part::Field(field, width) => {
                    let mut n = match field {
                        Field::Year(true) if year <= 0 => 1 - year,
                        Field::Year(_) => year,
                        Field::Month(_) => i64::from(month),
                        Field::Day => i64::from(day),
                        Field::Hour => seconds / 3600,
                        Field::Minute => seconds / 60 % 60,
                        Field::Second => seconds % 60,
                        Field::Fraction => i64::from(value.nanos / 10_i32.pow((9 - width) as u32)),
                        _ => return None,
                    };
                    if n < 0 {
                        return None;
                    }
                    let start = out.len();
                    out.resize(start + width, 0);
                    for digit in out[start..].iter_mut().rev() {
                        *digit = 48 + (n % 10) as u16;
                        n /= 10;
                    }
                    if n != 0 {
                        return None;
                    }
                }
                _ => return None,
            }
        }
        Some(out)
    }

    pub fn parse_local(&self, input: &[u16], resolver: Resolver) -> Option<Resolved> {
        if !self.parse_date || input.len() != self.len {
            return None;
        }
        let (mut year, mut month, mut day) = (0, 0, 0);
        let mut nanos = 0i64;
        let mut text = input;
        for part in &self.pattern.parts {
            match part {
                Part::Literal(literal) => text = text.strip_prefix(literal.as_slice())?,
                Part::Field(field, width) => {
                    let mut n = 0u32;
                    for &unit in text.get(..*width)? {
                        let digit = unit.wrapping_sub(48);
                        if digit > 9 {
                            return None;
                        }
                        n = n * 10 + u32::from(digit);
                    }
                    text = &text[*width..];
                    match field {
                        Field::Year(true) if n == 0 || resolver == Resolver::Strict => return None,
                        Field::Year(_) => year = i64::from(n),
                        Field::Month(_) if (1..=12).contains(&n) => month = n,
                        Field::Day => day = n,
                        Field::Hour if n < 24 => nanos += i64::from(n) * 3_600_000_000_000,
                        Field::Minute if n < 60 => nanos += i64::from(n) * 60_000_000_000,
                        Field::Second if n < 60 => nanos += i64::from(n) * 1_000_000_000,
                        Field::Fraction => nanos += i64::from(n) * 10_i64.pow((9 - width) as u32),
                        _ => return None,
                    }
                }
                _ => return None,
            }
        }
        if day == 0 || day > month_length(year, month) {
            return None;
        }
        Some(Resolved::fixed_local(
            epoch_day(year, month, day),
            (self.required & TIME != 0).then_some(nanos),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn application_layout_validates_widths_and_words() {
        let plan = |text: &str| Plan::compile(&text.encode_utf16().collect::<Vec<_>>());
        assert!(plan("dd/MM/uuuu[ HH:mm]").is_none());
        assert!(plan("dd/MM/uuuu'").is_none());
        assert!(plan("MMMM d, uuuu").is_none());
        assert!(Layout::decode([0, 0, 0]).is_none());
        assert!(Layout::decode([144, 0, 0]).is_none());
        assert!(Layout::decode([128, 0, 1]).is_none());
        assert!(Layout::decode([-1; 3]).is_none());
        let Some(Plan::Layout(words)) = plan("dd/MM/uuuu HH:mm:ss.SSSSSS") else {
            panic!()
        };
        let layout = Layout::decode(words).unwrap();
        let mut heap = layout.pattern.parts.capacity() * size_of::<Part>();
        for part in &layout.pattern.parts {
            if let Part::Literal(text) = part {
                heap += text.capacity() * size_of::<u16>();
            }
        }
        println!(
            "date layout bytes including Vec capacities: {}",
            size_of::<Layout>() + heap
        );
        let text = "29/02/2024 12:34:56.123456"
            .encode_utf16()
            .collect::<Vec<_>>();
        assert!(layout.parse_local(&text, Resolver::Strict).is_some());
        let invalid = "29/02/2023 12:34:56.123456"
            .encode_utf16()
            .collect::<Vec<_>>();
        assert!(layout.parse_local(&invalid, Resolver::Smart).is_none());
    }
}
