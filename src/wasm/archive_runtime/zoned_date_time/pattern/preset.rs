//! Append-only IDs in compiled applications. A preset describes both the
//! output layout and the fields consumed by the ordinary Java resolver.
use super::*;
use std::sync::OnceLock;

pub struct Preset {
    template: &'static str,
    era: bool,
    separator: Option<u8>,
    millis: bool,
    pattern: OnceLock<Pattern>,
}

static FORMATS: [Preset; 10] = [
    Preset::new("uuuu-MM-dd", false, None, false),
    Preset::new("yyyy-MM-dd", true, None, false),
    Preset::new("uuuu-MM-dd'T'HH:mm:ss", false, Some(b'T'), false),
    Preset::new("yyyy-MM-dd'T'HH:mm:ss", true, Some(b'T'), false),
    Preset::new("uuuu-MM-dd'T'HH:mm:ss.SSS", false, Some(b'T'), true),
    Preset::new("yyyy-MM-dd'T'HH:mm:ss.SSS", true, Some(b'T'), true),
    Preset::new("uuuu-MM-dd HH:mm:ss", false, Some(b' '), false),
    Preset::new("yyyy-MM-dd HH:mm:ss", true, Some(b' '), false),
    Preset::new("uuuu-MM-dd HH:mm:ss.SSS", false, Some(b' '), true),
    Preset::new("yyyy-MM-dd HH:mm:ss.SSS", true, Some(b' '), true),
];

impl Preset {
    const fn new(template: &'static str, era: bool, separator: Option<u8>, millis: bool) -> Self {
        Self {
            template,
            era,
            separator,
            millis,
            pattern: OnceLock::new(),
        }
    }

    pub fn id(units: &[u16]) -> Option<i32> {
        FORMATS
            .iter()
            .position(|f| {
                f.template.len() == units.len()
                    && f.template.encode_utf16().eq(units.iter().copied())
            })
            .map(|i| i as i32)
    }

    pub fn get(id: i32) -> Option<&'static Self> {
        FORMATS.get(id as usize)
    }

    // Preserve normal parsing, builder composition and missing-field errors,
    // without parsing the template on the deployment host.
    pub fn pattern(&self) -> &Pattern {
        self.pattern.get_or_init(|| {
            let literal = |c: u8| Part::Literal(vec![u16::from(c)]);
            let mut parts = vec![
                Part::Field(Field::Year(self.era), 4),
                literal(b'-'),
                Part::Field(Field::Month(false), 2),
                literal(b'-'),
                Part::Field(Field::Day, 2),
            ];
            if let Some(sep) = self.separator {
                parts.extend([
                    literal(sep),
                    Part::Field(Field::Hour, 2),
                    literal(b':'),
                    Part::Field(Field::Minute, 2),
                    literal(b':'),
                    Part::Field(Field::Second, 2),
                ]);
                if self.millis {
                    parts.extend([literal(b'.'), Part::Field(Field::Fraction, 3)]);
                }
            }
            Pattern {
                parts,
                ..Pattern::default()
            }
        })
    }

    fn len(&self) -> usize {
        if self.millis {
            23
        } else if self.separator.is_some() {
            19
        } else {
            10
        }
    }

    /// Only complete, canonical local fields can bypass resolution. Return
    /// None for all other inputs so the normal parser owns error positions,
    /// year-of-era resolution, leniency, leap days and 24:00 rollover.
    pub fn parse_local(&self, input: &[u16], resolver: Resolver) -> Option<Resolved> {
        if input.len() != self.len() || input[4] != u16::from(b'-') || input[7] != u16::from(b'-') {
            return None;
        }
        let digit = |i: usize| {
            let d = input[i].wrapping_sub(u16::from(b'0'));
            (d <= 9).then_some(u32::from(d))
        };
        let pair = |i: usize| Some(digit(i)? * 10 + digit(i + 1)?);
        let year = i64::from(pair(0)? * 100 + pair(2)?);
        if self.era && (year == 0 || resolver == Resolver::Strict) {
            return None;
        }
        let month = pair(5)?;
        let day = pair(8)?;
        if !(1..=12).contains(&month) || day == 0 || day > month_length(year, month) {
            return None;
        }
        let time = if let Some(sep) = self.separator {
            if input[10] != u16::from(sep)
                || input[13] != u16::from(b':')
                || input[16] != u16::from(b':')
            {
                return None;
            }
            let (hour, minute, second) = (pair(11)?, pair(14)?, pair(17)?);
            if hour >= 24 || minute >= 60 || second >= 60 {
                return None;
            }
            let millis = if self.millis {
                if input[19] != u16::from(b'.') {
                    return None;
                }
                digit(20)? * 100 + pair(21)?
            } else {
                0
            };
            Some(
                i64::from(hour * 3600 + minute * 60 + second) * 1_000_000_000
                    + i64::from(millis) * 1_000_000,
            )
        } else {
            None
        };
        Some(Resolved::fixed_local(epoch_day(year, month, day), time))
    }

    pub fn format(&self, value: DateTime, available: i32) -> Option<Vec<u16>> {
        if available & DATE == 0 || (self.separator.is_some() && available & TIME == 0) {
            return None;
        }
        let (day, time) = value.local();
        let (year, month, day) = civil_date(day);
        let year = if self.era && year <= 0 {
            1 - year
        } else {
            year
        };
        if !(0..=9999).contains(&year) {
            return None;
        }
        let mut result = vec![0; self.len()];
        let pair = |dst: &mut [u16], n: u16| {
            dst[0] = u16::from(b'0') + n / 10;
            dst[1] = u16::from(b'0') + n % 10;
        };
        pair(&mut result[0..], year as u16 / 100);
        pair(&mut result[2..], year as u16 % 100);
        result[4] = u16::from(b'-');
        pair(&mut result[5..], month as u16);
        result[7] = u16::from(b'-');
        pair(&mut result[8..], day as u16);
        if let Some(sep) = self.separator {
            result[10] = u16::from(sep);
            pair(&mut result[11..], (time / 3600) as u16);
            result[13] = u16::from(b':');
            pair(&mut result[14..], (time / 60 % 60) as u16);
            result[16] = u16::from(b':');
            pair(&mut result[17..], (time % 60) as u16);
            if self.millis {
                result[19] = u16::from(b'.');
                let ms = (value.nanos / 1_000_000) as u16;
                result[20] = u16::from(b'0') + ms / 100;
                pair(&mut result[21..], ms % 100);
            }
        }
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_dates_round_trip_and_other_inputs_defer_to_resolver() {
        assert!(Preset::get(-1).is_none());
        assert!(Preset::get(FORMATS.len() as i32).is_none());
        for (id, preset) in FORMATS.iter().enumerate() {
            let units = preset.template.encode_utf16().collect::<Vec<_>>();
            assert_eq!(Preset::id(&units), Some(id as i32));
            for year in [1, 4, 100, 400, 1900, 2000, 2024, 9999] {
                for month in 1..=12 {
                    let day = epoch_day(year, month, month_length(year, month));
                    let value = DateTime {
                        seconds: day * DAY_SECONDS + 86399 - 3600,
                        offset: 3600,
                        nanos: 987654321,
                    };
                    let mut output = preset.format(value, DATE | TIME).unwrap();
                    let parsed = preset.parse_local(&output, Resolver::Smart).unwrap();
                    assert_eq!(parsed.date, Some(day));
                    assert_eq!(
                        parsed.time,
                        preset.separator.map(
                            |_| 86399_000_000_000 + if preset.millis { 987_000_000 } else { 0 }
                        )
                    );
                    if preset.era {
                        assert!(preset.parse_local(&output, Resolver::Strict).is_none());
                    }
                    for pos in 0..output.len() {
                        let prev = std::mem::replace(&mut output[pos], 0xd800);
                        assert!(preset.parse_local(&output, Resolver::Smart).is_none());
                        output[pos] = prev;
                    }
                }
            }
        }
    }
}
