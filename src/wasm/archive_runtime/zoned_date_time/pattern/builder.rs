//! Numeric and predefined printer/parser elements added by the formatter builder.

use super::*;
use crate::wasm::archive_runtime::chrono::{self, ABSENT, Field as ChronoField, NANOS_PER_SECOND};

#[derive(Clone, Copy)]
pub(super) enum Number {
    Value {
        field: ChronoField,
        width: Option<usize>,
    },
    Fraction {
        field: ChronoField,
        min: usize,
        max: usize,
        point: bool,
        range: (i64, i64),
    },
}

impl Number {
    pub(super) fn fixed_width(self, release: i32) -> Option<usize> {
        match self {
            Self::Value { width, .. } => width,
            Self::Fraction {
                min,
                max,
                point: false,
                ..
            } if min == max && release >= 11 => Some(min),
            _ => None,
        }
    }

    pub(super) fn field(self) -> ChronoField {
        match self {
            Self::Value { field, .. } | Self::Fraction { field, .. } => field,
        }
    }

    pub(super) fn format(
        self,
        value: DateTime,
        available: i32,
        release: i32,
    ) -> Result<String, (String, bool)> {
        let field = self.field();
        let number = chrono_value(value, available, field, release)
            .ok_or_else(|| (format!("Unsupported field: {}", field.label()), true))?;
        match self {
            Self::Value { width, .. } => {
                let Some(width) = width else {
                    return Ok(number.to_string());
                };
                if number < 0 {
                    return Err((
                        format!(
                            "Field {} cannot be printed as the value {number} cannot be negative according to the SignStyle",
                            field.label()
                        ),
                        false,
                    ));
                }
                let digits = number.to_string();
                if digits.len() > width {
                    return Err((
                        format!(
                            "Field {} cannot be printed as the value {number} exceeds the maximum print width of {width}",
                            field.label()
                        ),
                        false,
                    ));
                }
                Ok(format!("{number:0width$}"))
            }
            Self::Fraction {
                min,
                max,
                point,
                range,
                ..
            } => {
                let (lower, upper) = range;
                let size = i128::from(upper) - i128::from(lower) + 1;
                let scaled =
                    (i128::from(number) - i128::from(lower)) * 10i128.pow(max as u32) / size;
                let mut digits = format!("{scaled:0max$}");
                while digits.len() > min && digits.ends_with('0') {
                    digits.pop();
                }
                if point && !digits.is_empty() {
                    digits.insert(0, '.');
                }
                Ok(digits)
            }
        }
    }

    pub(super) fn parse(
        self,
        parser: &mut Parser<'_>,
        following: &[Part],
        parsed: &mut Parsed,
        release: i32,
    ) -> Result<(), ParseError> {
        let start = parser.position;
        let value = match self {
            Self::Value { width, .. } => {
                let negative = width.is_none() && parser.take(b'-');
                let min = width.unwrap_or(1);
                let max =
                    width.unwrap_or_else(|| reserved_width(parser, following, min, 19, release));
                parse_integer(parser, min, max, negative)
                    .ok_or_else(|| ParseError::syntax(start))?
            }
            Self::Fraction {
                min,
                max,
                point,
                range,
                ..
            } => {
                if point && !parser.take(b'.') {
                    return if min == 0 {
                        Ok(())
                    } else {
                        Err(ParseError::syntax(start))
                    };
                }
                let first = parser.position;
                let max = if point {
                    max
                } else {
                    reserved_width(parser, following, min, max, release)
                };
                let value = parser.number(min, max)?;
                let digits = parser.position - first;
                let (lower, upper) = range;
                let size = i128::from(upper) - i128::from(lower) + 1;
                let scaled = i128::from(value) * size / 10i128.pow(digits as u32);
                (scaled + i128::from(lower)) as i64
            }
        };
        parsed.capture(self.field(), value, start)
    }
}

// Preserve the exact UTF-16 units, including unpaired surrogates. Formatter
// snapshots share the immutable table even when the builder keeps growing.
pub type LookupEntry = (Option<i64>, Option<Vec<u16>>);

pub(super) struct TextLookup {
    field: ChronoField,
    labels: std::collections::HashMap<Option<i64>, Option<Vec<u16>>>,
    parse_order: Vec<Option<i64>>,
}

impl TextLookup {
    pub(super) fn format(
        &self,
        value: DateTime,
        available: i32,
        release: i32,
        output: &mut Vec<u16>,
    ) -> Result<(), (String, bool)> {
        let number = chrono_value(value, available, self.field, release)
            .ok_or_else(|| (format!("Unsupported field: {}", self.field.label()), true))?;
        if let Some(Some(label)) = self.labels.get(&Some(number)) {
            output.extend_from_slice(label);
        } else {
            output.extend(number.to_string().encode_utf16());
        }
        Ok(())
    }

    pub(super) fn parse(
        &self,
        parser: &mut Parser<'_>,
        fields: &mut Parsed,
        insensitive: bool,
        release: i32,
    ) -> Result<(), ParseError> {
        let start = parser.position;
        let input = &parser.text[start..];
        for key in &self.parse_order {
            let label = self.labels[key].as_ref().ok_or_else(|| {
                ParseError::invalid(match release {
                    8 | 11 => "null",
                    17 => r#"Cannot invoke "String.length()" because "<local9>" is null"#,
                    _ => r#"Cannot invoke "String.length()" because "itText" is null"#,
                })
            })?;
            if input.get(..label.len()).is_some_and(|prefix| {
                prefix == label || insensitive && insensitive_eq(prefix, label)
            }) {
                let number = key.ok_or_else(|| ParseError::invalid(if release <= 11 { "null" } else {
                    r#"Cannot invoke "java.lang.Long.longValue()" because the return value of "java.util.Map$Entry.getValue()" is null"#
                }))?;
                fields.capture(self.field, number, start)?;
                parser.position += label.len();
                return Ok(());
            }
        }
        Err(ParseError::syntax(start))
    }
}

impl Pattern {
    pub fn append_lookup(&mut self, field: ChronoField, entries: Vec<LookupEntry>) -> bool {
        // Sorting a null label against another label fails during construction.
        // A single null label only fails when the parser tries to read it.
        if entries.iter().any(|(_, v)| v.is_none()) && entries.iter().any(|(_, v)| v.is_some()) {
            return false;
        }
        // Prefer the longest match. For a repeated label the last mapping wins.
        let mut parse_order: Vec<_> = entries.iter().rev().map(|(key, _)| *key).collect();
        let labels: std::collections::HashMap<_, _> = entries.into_iter().collect();
        parse_order.sort_by_key(|key| std::cmp::Reverse(labels[key].as_ref().map_or(0, Vec::len)));
        self.parts
            .push(Part::Lookup(std::sync::Arc::new(TextLookup {
                field,
                labels,
                parse_order,
            })));
        true
    }

    pub fn append_value(&mut self, field: ChronoField, width: Option<i32>) -> Result<(), String> {
        if let Some(width) = width
            && !(1..=19).contains(&width)
        {
            return Err(format!(
                "The width must be from 1 to 19 inclusive but was {width}"
            ));
        }
        self.parts.push(Part::Number(Number::Value {
            field,
            width: width.map(|width| width as usize),
        }));
        Ok(())
    }

    pub fn append_text(&mut self, field: ChronoField, style: i32) -> Result<(), String> {
        let standalone = style % 2 == 1;
        let width = match style {
            0 | 1 => 4,
            2 | 3 => 3,
            4 | 5 => 5,
            _ => return Err("Invalid text style".into()),
        };
        let part = match field {
            ChronoField::Era if !standalone => Field::Era(false),
            ChronoField::MonthOfYear => Field::Month(standalone),
            ChronoField::DayOfWeek => Field::Weekday(standalone),
            ChronoField::AmPmOfDay if !standalone => Field::AmPm,
            _ => return self.append_value(field, None),
        };
        self.parts.push(Part::Field(part, width));
        Ok(())
    }

    pub fn append_fraction(
        &mut self,
        field: ChronoField,
        min: i32,
        max: i32,
        point: bool,
        release: i32,
    ) -> Result<(), String> {
        let [lower, large_min, small_max, upper] = field.range(release).0;
        if lower != large_min || small_max != upper {
            return Err(format!(
                "Field must have a fixed set of values: {}",
                field.label()
            ));
        }
        if !(0..=9).contains(&min) {
            return Err(format!(
                "Minimum width must be from 0 to 9 inclusive but was {min}"
            ));
        }
        if !(1..=9).contains(&max) {
            return Err(format!(
                "Maximum width must be from 1 to 9 inclusive but was {max}"
            ));
        }
        if max < min {
            return Err(format!(
                "Maximum width must exceed or equal the minimum width but {max} < {min}"
            ));
        }
        self.parts.push(Part::Number(Number::Fraction {
            field,
            min: min as usize,
            max: max as usize,
            point,
            range: (lower, upper),
        }));
        Ok(())
    }

    pub fn append_offset_id(&mut self) {
        self.parts.push(Part::Field(Field::Offset(b'X'), 5));
    }

    pub fn append_formatter(&mut self, source: Option<&Self>, style: i32) {
        self.parts.push(Part::Boundary);
        if let Some(source) = source {
            self.parts.extend(source.parts.iter().cloned());
        } else if style == RFC_1123 {
            self.case_insensitive(true);
            self.parts.push(Part::Rfc1123);
        } else {
            if !matches!(style, ISO_TIME | ISO_DATE) {
                self.case_insensitive(true);
            }
            if !time_only(style) {
                let date: Vec<_> = "uuuu-MM-dd".encode_utf16().collect();
                self.append_pattern(&date).expect("ISO date pattern");
            }
            if !date_only(style) {
                if !time_only(style) {
                    self.append_literal(vec![u16::from(b'T')]);
                }
                self.parts.push(Part::IsoTime);
            }
            if optional_offset(style)
                || matches!(
                    style,
                    ISO_OFFSET_DATE | ISO_OFFSET_TIME | ISO_OFFSET | ISO_ZONED
                )
            {
                self.parts.push(Part::IsoOffset {
                    require_minutes: matches!(style, ISO_OFFSET_TIME | ISO_OFFSET_DATE),
                    optional: optional_offset(style),
                });
            }
            if matches!(style, ISO_ZONED | ISO_OPTIONAL_DATE_TIME) {
                self.parts.push(Part::IsoRegion);
            }
        }
        self.parts.push(Part::Boundary);
    }
}

fn parse_integer(parser: &mut Parser<'_>, min: usize, max: usize, negative: bool) -> Option<i64> {
    let start = parser.position;
    let mut value = 0i64;
    for _ in 0..max {
        let Some(digit) = parser.digit() else { break };
        let digit = i64::from(digit);
        let next = value.checked_mul(10).and_then(|shifted| {
            if negative {
                shifted.checked_sub(digit)
            } else {
                shifted.checked_add(digit)
            }
        });
        let Some(next) = next else {
            parser.position -= 1;
            break;
        };
        value = next;
    }
    (parser.position - start >= min && (!negative || value != 0)).then_some(value)
}

pub(super) fn iso_region(parser: &Parser<'_>) -> Option<(usize, Zone)> {
    if parser.current()? != u16::from(b'[') {
        return None;
    }
    let start = parser.position + 1;
    let count = parser.text[start..]
        .iter()
        .position(|&unit| unit == u16::from(b']'))?;
    let name = String::from_utf16(&parser.text[start..start + count]).ok()?;
    Some((start + count + 1, zone(&name, false).ok()?))
}

fn chrono_value(value: DateTime, available: i32, field: ChronoField, release: i32) -> Option<i64> {
    let (day, local_seconds) = value.local();
    if field == ChronoField::OffsetSeconds {
        return (available & OFFSET != 0).then_some(i64::from(value.offset));
    }
    if field == ChronoField::InstantSeconds {
        return (available & (DATE | TIME | OFFSET) == DATE | TIME | OFFSET)
            .then_some(value.seconds);
    }
    let partial = match available & (YEAR_ONLY | YEAR_MONTH | MONTH_DAY) {
        YEAR_ONLY => chrono::YEAR_ONLY,
        YEAR_MONTH => chrono::YEAR_MONTH,
        MONTH_DAY => chrono::MONTH_DAY,
        _ => 0,
    };
    let day = if available & DATE != 0 || partial != 0 {
        day
    } else {
        ABSENT
    };
    let time = if available & TIME != 0 {
        local_seconds * NANOS_PER_SECOND + i64::from(value.nanos)
    } else {
        ABSENT
    };
    chrono::execute(
        release,
        chrono::FIELD_GET,
        field as i32,
        [day, time, 0, partial],
    )
    .ok()
    .map(|parts| parts[0])
}

impl Parsed {
    pub(super) fn parse_time(
        &mut self,
        parser: &mut Parser<'_>,
        rfc: bool,
    ) -> Result<(), ParseError> {
        let start = parser.position;
        let (hour, minute, second, nanos) = parser.time(rfc)?;
        set(&mut self.hour, hour, start)?;
        set(&mut self.minute, minute, start)?;
        set(&mut self.second, second, start)?;
        set(&mut self.nanos, nanos, start)
    }

    pub(super) fn parse_rfc(
        &mut self,
        parser: &mut Parser<'_>,
        release: i32,
    ) -> Result<(), ParseError> {
        let start = parser.position;
        let weekday = parser
            .text_value(&WEEKDAYS)
            .filter(|_| parser.take(b',') && parser.take(b' '));
        if let Some(weekday) = weekday {
            set(&mut self.weekday, i64::from(weekday + 1), start)?;
        } else {
            parser.position = start;
        }
        set(&mut self.day, parser.number(1, 9)?, parser.position)?;
        parser.expect(b' ')?;
        let month = parser
            .text_value(&MONTHS)
            .ok_or_else(|| ParseError::syntax(parser.position))?;
        set(&mut self.month, i64::from(month + 1), parser.position)?;
        parser.expect(b' ')?;
        set(&mut self.year, parser.number(1, 9)?, parser.position)?;
        parser.expect(b' ')?;
        self.parse_time(parser, true)?;
        parser.expect(b' ')?;
        set(
            &mut self.offset,
            parser.offset(true, release == 8)?,
            parser.position,
        )
    }

    pub(super) fn capture(
        &mut self,
        field: ChronoField,
        value: i64,
        index: usize,
    ) -> Result<(), ParseError> {
        use ChronoField::*;
        let slot = match field {
            Year => &mut self.year,
            YearOfEra => &mut self.year_of_era,
            Era => &mut self.era,
            MonthOfYear => &mut self.month,
            DayOfMonth => &mut self.day,
            DayOfWeek => &mut self.weekday,
            HourOfDay => &mut self.hour,
            ClockHourOfDay => &mut self.clock_hour_day,
            ClockHourOfAmPm => &mut self.clock_hour_half,
            HourOfAmPm => &mut self.hour_half,
            AmPmOfDay => &mut self.am_pm,
            MinuteOfHour => &mut self.minute,
            SecondOfMinute => &mut self.second,
            NanoOfSecond => {
                let value = i32::try_from(value).map_err(|_| ParseError::syntax(index))?;
                return set(&mut self.nanos, value, index);
            }
            OffsetSeconds => {
                let value = i32::try_from(value).map_err(|_| ParseError::syntax(index))?;
                return set(&mut self.offset, value, index);
            }
            _ => {
                if let Some((_, previous)) =
                    self.remaining.iter().find(|&&(other, _)| field == other)
                {
                    return if previous == &value {
                        Ok(())
                    } else {
                        Err(ParseError::syntax(index))
                    };
                }
                self.remaining.push((field, value));
                return Ok(());
            }
        };
        set(slot, value, index)
    }
}
