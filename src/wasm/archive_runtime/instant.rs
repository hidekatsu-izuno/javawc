//! Operations on the seconds and nanosecond fields of a Java Instant.

use super::gregorian::{civil_date, epoch_day, month_length};

pub const MIN_SECOND: i64 = -31_557_014_167_219_200;
pub const MAX_SECOND: i64 = 31_556_889_864_403_199;
pub const NANOS_PER_SECOND: i64 = 1_000_000_000;

pub const DURATION_MULTIPLY: i32 = 0;
pub const DURATION_DIVIDE: i32 = 1;
pub const DURATION_RATIO: i32 = 2;
pub const DURATION_NUMBER_ERROR: i32 = 1;
pub const DURATION_ARITHMETIC_ERROR: i32 = 2;

pub const NORMALIZE: i32 = 0;
pub const ADD: i32 = 1;
pub const SUBTRACT: i32 = 2;
pub const SECONDS: i32 = 0;
pub const MILLIS: i32 = 1;
pub const NANOS: i32 = 2;
// Keep the three original scalar codes for previously compiled archives.
pub const CHRONO_BASE: i32 = 3;
pub const CHRONO_LAST: i32 = CHRONO_BASE + super::chrono::Unit::Days as i32;

pub const OK: i32 = 0;
pub const OVERFLOW: i32 = 1;
pub const OUT_OF_RANGE: i32 = 2;
pub const PARSED_INSTANT_RANGE: i32 = 1;
pub const PARSED_OFFSET_RANGE: i32 = 2;
pub const INSTANT_RANGE_MESSAGE: &str = "Instant exceeds minimum or maximum instant";

#[derive(Clone, Copy)]
pub struct Instant {
    pub seconds: i64,
    pub nanos: i32,
}

#[derive(Clone, Copy)]
pub enum MathError {
    Overflow,
    OutOfRange,
}

impl MathError {
    pub fn status(self) -> i32 {
        match self {
            Self::Overflow => OVERFLOW,
            Self::OutOfRange => OUT_OF_RANGE,
        }
    }
}

impl Instant {
    pub fn normalize(seconds: i64, adjustment: i64) -> Result<Self, MathError> {
        let seconds = seconds
            .checked_add(adjustment.div_euclid(NANOS_PER_SECOND))
            .ok_or(MathError::Overflow)?;
        if !(MIN_SECOND..=MAX_SECOND).contains(&seconds) {
            return Err(MathError::OutOfRange);
        }
        Ok(Self {
            seconds,
            nanos: adjustment.rem_euclid(NANOS_PER_SECOND) as i32,
        })
    }

    pub fn shift(self, operation: i32, amount: i64, unit: i32) -> Result<Self, MathError> {
        match operation {
            ADD => self.add(amount, unit),
            SUBTRACT if amount == i64::MIN => self.add(i64::MAX, unit)?.add(1, unit),
            SUBTRACT => self.add(-amount, unit),
            _ => unreachable!("invalid Instant arithmetic operation"),
        }
    }

    fn add(self, amount: i64, unit: i32) -> Result<Self, MathError> {
        let (seconds, nanos) = match unit {
            SECONDS => (amount, 0),
            MILLIS => (amount / 1_000, (amount % 1_000) * 1_000_000),
            NANOS => (amount / NANOS_PER_SECOND, amount % NANOS_PER_SECOND),
            CHRONO_BASE..=CHRONO_LAST => {
                let unit = super::chrono::Unit::at(unit - CHRONO_BASE).unwrap();
                let (whole, fraction) = unit.duration();
                if fraction == 0 {
                    (amount.checked_mul(whole).ok_or(MathError::Overflow)?, 0)
                } else {
                    let scale = NANOS_PER_SECOND / i64::from(fraction);
                    (amount / scale, (amount % scale) * i64::from(fraction))
                }
            }
            _ => unreachable!("invalid Instant arithmetic unit"),
        };
        let seconds = self
            .seconds
            .checked_add(seconds)
            .ok_or(MathError::Overflow)?;
        Self::normalize(seconds, i64::from(self.nanos) + nanos)
    }

    pub fn until(
        self,
        end: Self,
        unit: super::chrono::Unit,
        release: i32,
    ) -> Result<i64, MathError> {
        use super::chrono::Unit;
        let seconds = end
            .seconds
            .checked_sub(self.seconds)
            .ok_or(MathError::Overflow)?;
        let nanos = i64::from(end.nanos) - i64::from(self.nanos);
        let nanos_until = || {
            seconds
                .checked_mul(NANOS_PER_SECOND)
                .and_then(|whole| whole.checked_add(nanos))
                .ok_or(MathError::Overflow)
        };
        match unit {
            Unit::Nanos => nanos_until(),
            // Older releases convert at different points, affecting both
            // overflow and rounding at millisecond boundaries.
            Unit::Micros if release < 21 => Ok(nanos_until()? / 1_000),
            Unit::Millis if release < 21 => end
                .epoch_milli()?
                .checked_sub(self.epoch_milli()?)
                .ok_or(MathError::Overflow),
            Unit::Micros | Unit::Millis => {
                let fraction = i64::from(unit.duration().1);
                let scale = NANOS_PER_SECOND / fraction;
                let whole = seconds.checked_mul(scale).ok_or(MathError::Overflow)?;
                let result = (i128::from(whole) * i128::from(fraction) + i128::from(nanos))
                    / i128::from(fraction);
                i64::try_from(result).map_err(|_| MathError::Overflow)
            }
            _ => {
                // Round towards zero before converting to larger whole units.
                let whole = if seconds > 0 && nanos < 0 {
                    seconds - 1
                } else if seconds < 0 && nanos > 0 {
                    seconds + 1
                } else {
                    seconds
                };
                Ok(whole / unit.duration().0)
            }
        }
    }

    pub fn epoch_milli(self) -> Result<i64, MathError> {
        let nanos = i64::from(self.nanos) / 1_000_000;
        let (seconds, remainder) = if self.seconds < 0 && self.nanos != 0 {
            (self.seconds + 1, nanos - 1_000)
        } else {
            (self.seconds, nanos)
        };
        seconds
            .checked_mul(1_000)
            .and_then(|millis| millis.checked_add(remainder))
            .ok_or(MathError::Overflow)
    }

    pub fn format(self) -> String {
        self.format_precision(-2)
    }

    // -2 groups fractional digits in threes, -1 trims all trailing zeros.
    pub(super) fn format_precision(self, precision: i32) -> String {
        let (year, month, day) = civil_date(self.seconds.div_euclid(86_400));
        let time = self.seconds.rem_euclid(86_400);
        let year = match year {
            0..=9999 => format!("{year:04}"),
            10000.. => format!("+{year}"),
            _ => format!("-{:04}", year.abs()),
        };
        let hour = time / 3_600;
        let minute = time / 60 % 60;
        let second = time % 60;
        let mut text = format!("{year}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}");
        if precision > 0 || (precision < 0 && self.nanos != 0) {
            let digits = format!("{:09}", self.nanos);
            let significant = digits.trim_end_matches('0').len();
            let width = match precision {
                -2 => significant.div_ceil(3) * 3,
                -1 => significant,
                _ => precision as usize,
            };
            text.push('.');
            text.push_str(&digits[..width]);
        }
        text.push('Z');
        text
    }
}

pub struct ParseError {
    pub index: usize,
    pub kind: ParseErrorKind,
}

pub enum ParseErrorKind {
    Syntax,
    Trailing,
    OffsetRange,
    Range(Instant),
}

pub fn parse(text: &[u16], release: i32) -> Result<Instant, ParseError> {
    let (instant, consumed, _) = parse_prefix(text, release, -2, true)?;
    if consumed < text.len() {
        return Err(ParseError {
            index: consumed,
            kind: ParseErrorKind::Trailing,
        });
    }
    Instant::normalize(instant.seconds, i64::from(instant.nanos)).map_err(|_| ParseError {
        index: 0,
        kind: ParseErrorKind::Range(instant),
    })
}

pub(super) fn parse_prefix(
    text: &[u16],
    release: i32,
    precision: i32,
    insensitive: bool,
) -> Result<(Instant, usize, bool), ParseError> {
    let mut parser = Parser {
        text,
        position: 0,
        insensitive,
    };
    let year = parser.year().map_err(syntax)?;
    parser.expect(b'-').map_err(syntax)?;
    let month = parser.two_digits().map_err(syntax)?;
    parser.expect(b'-').map_err(syntax)?;
    let day = parser.two_digits().map_err(syntax)?;
    parser.expect(b'T').map_err(syntax)?;
    let hour = parser.two_digits().map_err(syntax)?;
    parser.expect(b':').map_err(syntax)?;
    let minute = parser.two_digits().map_err(syntax)?;
    parser.expect(b':').map_err(syntax)?;
    let second = parser.two_digits().map_err(syntax)?;
    let nanos = parser.fraction(precision, release)?;
    let offset = parser.offset(release)?;
    // ISO_INSTANT resolves the year within a 10,000-year cycle before
    // applying the cycle count. The date itself repeats every 400 years.
    let year_in_cycle = i64::from(year as i32 % 10_000);

    if !(1..=12).contains(&month) || day == 0 || day > month_length(year_in_cycle, month) {
        return Err(syntax(0));
    }
    let time = match (hour, minute, second, nanos) {
        (24, 0, 0, 0) => 86_400,
        (23, 59, 60, _) => 86_399,
        (0..=23, 0..=59, 0..=59, _) => hour * 3_600 + minute * 60 + second,
        _ => return Err(syntax(0)),
    };
    if offset.unsigned_abs() > 18 * 3_600 {
        return Err(syntax(0));
    }
    let days = epoch_day(year_in_cycle, month, day) + year / 10_000 * 3_652_425;
    let seconds = days * 86_400 + i64::from(time) - i64::from(offset);
    Ok((Instant { seconds, nanos }, parser.position, second == 60))
}

fn syntax(index: usize) -> ParseError {
    ParseError {
        index,
        kind: ParseErrorKind::Syntax,
    }
}

struct Parser<'a> {
    insensitive: bool,
    text: &'a [u16],
    position: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.text
            .get(self.position)
            .and_then(|&unit| u8::try_from(unit).ok())
    }

    fn take(&mut self, character: u8) -> bool {
        if self.peek().is_some_and(|unit| {
            unit == character || self.insensitive && unit.eq_ignore_ascii_case(&character)
        }) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, character: u8) -> Result<(), usize> {
        self.take(character).then_some(()).ok_or(self.position)
    }

    fn digits(&mut self, limit: usize) -> (i64, usize) {
        let start = self.position;
        let mut value = 0;
        while self.position - start < limit {
            let Some(digit @ b'0'..=b'9') = self.peek() else {
                break;
            };
            value = value * 10 + i64::from(digit - b'0');
            self.position += 1;
        }
        (value, self.position - start)
    }

    fn two_digits(&mut self) -> Result<u32, usize> {
        let start = self.position;
        let (value, length) = self.digits(2);
        (length == 2).then_some(value as u32).ok_or(start)
    }

    fn year(&mut self) -> Result<i64, usize> {
        let negative = self.take(b'-');
        let positive = !negative && self.take(b'+');
        let start = self.position;
        let (year, length) = self.digits(10);
        if length < 4 {
            return Err(start);
        }
        if (length > 4 && !negative) != positive || (negative && year == 0) {
            return Err(0);
        }
        Ok(if negative { -year } else { year })
    }

    fn fraction(&mut self, precision: i32, release: i32) -> Result<i32, ParseError> {
        if !self.take(b'.') {
            return if precision > 0 {
                Err(syntax(self.position))
            } else {
                Ok(0)
            };
        }
        let first = self.position;
        let max = if precision < 0 { 9 } else { precision as usize };
        let (value, length) = self.digits(max);
        // In 8 and 11 the first non-digit was counted while checking
        // the minimum width, then left for the offset parser.
        let lookahead = usize::from(release <= 11 && self.peek().is_some());
        if precision > 0 && length + lookahead < max {
            return Err(syntax(first));
        }
        Ok(value as i32 * 10_i32.pow(9 - length as u32))
    }

    fn offset(&mut self, release: i32) -> Result<i32, ParseError> {
        let start = self.position;
        if self.take(b'Z') {
            return Ok(0);
        }
        if release <= 11 {
            return Err(syntax(start));
        }
        let negative = self.take(b'-');
        if !negative && !self.take(b'+') {
            return Err(syntax(start));
        }
        let hour = self.two_digits().map_err(|_| syntax(start))?;
        self.expect(b':').map_err(|_| syntax(start))?;
        let minute = self.two_digits().map_err(|_| syntax(start))?;
        if hour > 23 || minute > 59 {
            return Err(ParseError {
                index: 0,
                kind: ParseErrorKind::OffsetRange,
            });
        }
        let second_start = self.position;
        let second = if self.take(b':') {
            match self.two_digits() {
                Ok(second @ 0..=59) => second,
                _ => {
                    self.position = second_start;
                    0
                }
            }
        } else {
            0
        };
        let parts = (hour * 3_600 + minute * 60 + second) as i32;
        Ok(if negative { -parts } else { parts })
    }
}
