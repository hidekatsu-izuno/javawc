//! ISO temporal metadata and arithmetic shared by the local date and time types.

use super::{
    gregorian::{civil_date, month_length},
    instant, local_date as date,
};

pub mod hijrah;
pub mod japanese;
pub mod shifted;
pub mod week;

pub const NANOS_PER_SECOND: i64 = 1_000_000_000;
pub const NANOS_PER_DAY: i64 = 86_400 * NANOS_PER_SECOND;
pub const ABSENT: i64 = i64::MIN;
pub const UNSUPPORTED: i32 = 3;

// Field operations use the last operand to distinguish a
// partial date from a LocalDate with the same internal epoch day.
pub const YEAR_ONLY: i64 = 1;
pub const YEAR_MONTH: i64 = 2;
pub const MONTH_DAY: i64 = 3;

pub const FIELD_GET: i32 = 0;
pub const FIELD_RANGE: i32 = 1;
pub const FIELD_WITH: i32 = 2;
pub const UNIT_PLUS: i32 = 3;
pub const UNIT_MINUS: i32 = 4;
pub const UNIT_UNTIL: i32 = 5;

macro_rules! units {
    ($($kind:ident => ($name:literal, $label:literal, $seconds:expr, $nanos:expr)),+ $(,)?) => {
        #[derive(Clone, Copy, Eq, PartialEq)]
        pub enum Unit { $($kind),+ }
        impl Unit {
            const VALUES: &'static [Self] = &[$(Self::$kind),+];
            pub const NAMES: &'static [&'static str] = &[$($name),+];
            pub fn at(index: i32) -> Option<Self> { Self::VALUES.get(index as usize).copied() }
            pub fn name(self) -> &'static str { Self::NAMES[self as usize] }
            pub fn label(self) -> &'static str { match self { $(Self::$kind => $label),+ } }
            pub fn duration(self) -> (i64, i32) { match self { $(Self::$kind => ($seconds, $nanos)),+ } }
        }
    };
}

units! {
    Nanos => ("NANOS", "Nanos", 0, 1),
    Micros => ("MICROS", "Micros", 0, 1000),
    Millis => ("MILLIS", "Millis", 0, 1_000_000),
    Seconds => ("SECONDS", "Seconds", 1, 0),
    Minutes => ("MINUTES", "Minutes", 60, 0),
    Hours => ("HOURS", "Hours", 3600, 0),
    HalfDays => ("HALF_DAYS", "HalfDays", 43_200, 0),
    Days => ("DAYS", "Days", 86_400, 0),
    Weeks => ("WEEKS", "Weeks", 604_800, 0),
    Months => ("MONTHS", "Months", 31_556_952 / 12, 0),
    Years => ("YEARS", "Years", 31_556_952, 0),
    Decades => ("DECADES", "Decades", 31_556_952 * 10, 0),
    Centuries => ("CENTURIES", "Centuries", 31_556_952 * 100, 0),
    Millennia => ("MILLENNIA", "Millennia", 31_556_952 * 1000, 0),
    Eras => ("ERAS", "Eras", 31_556_952 * 1_000_000_000, 0),
    Forever => ("FOREVER", "Forever", i64::MAX, 999_999_999),
}

impl Unit {
    fn nanos(self) -> Option<i64> {
        (self as usize <= Unit::HalfDays as usize).then(|| {
            let (seconds, nanos) = self.duration();
            seconds * NANOS_PER_SECOND + i64::from(nanos)
        })
    }
}

macro_rules! fields {
    ($($kind:ident => ($name:literal, $label:literal, $base:ident, $range:ident, $values:expr)),+ $(,)?) => {
        #[derive(Clone, Copy, Eq, PartialEq)]
        pub enum Field { $($kind),+ }
        impl Field {
            const VALUES: &'static [Self] = &[$(Self::$kind),+];
            pub const NAMES: &'static [&'static str] = &[$($name),+];
            pub fn at(index: i32) -> Option<Self> { Self::VALUES.get(index as usize).copied() }
            pub fn name(self) -> &'static str { Self::NAMES[self as usize] }
            pub fn label(self) -> &'static str { match self { $(Self::$kind => $label),+ } }
            pub fn units(self) -> (Unit, Unit) { match self { $(Self::$kind => (Unit::$base, Unit::$range)),+ } }
            pub fn range(self, release: i32) -> Range { match self { $(Self::$kind => $values),+ }.for_release(self, release) }
        }
    };
}

fields! {
    NanoOfSecond => ("NANO_OF_SECOND", "NanoOfSecond", Nanos, Seconds, fixed(0, 999_999_999)),
    NanoOfDay => ("NANO_OF_DAY", "NanoOfDay", Nanos, Days, fixed(0, NANOS_PER_DAY - 1)),
    MicroOfSecond => ("MICRO_OF_SECOND", "MicroOfSecond", Micros, Seconds, fixed(0, 999_999)),
    MicroOfDay => ("MICRO_OF_DAY", "MicroOfDay", Micros, Days, fixed(0, NANOS_PER_DAY / 1000 - 1)),
    MilliOfSecond => ("MILLI_OF_SECOND", "MilliOfSecond", Millis, Seconds, fixed(0, 999)),
    MilliOfDay => ("MILLI_OF_DAY", "MilliOfDay", Millis, Days, fixed(0, NANOS_PER_DAY / 1_000_000 - 1)),
    SecondOfMinute => ("SECOND_OF_MINUTE", "SecondOfMinute", Seconds, Minutes, fixed(0, 59)),
    SecondOfDay => ("SECOND_OF_DAY", "SecondOfDay", Seconds, Days, fixed(0, 86_399)),
    MinuteOfHour => ("MINUTE_OF_HOUR", "MinuteOfHour", Minutes, Hours, fixed(0, 59)),
    MinuteOfDay => ("MINUTE_OF_DAY", "MinuteOfDay", Minutes, Days, fixed(0, 1439)),
    HourOfAmPm => ("HOUR_OF_AMPM", "HourOfAmPm", Hours, HalfDays, fixed(0, 11)),
    ClockHourOfAmPm => ("CLOCK_HOUR_OF_AMPM", "ClockHourOfAmPm", Hours, HalfDays, fixed(1, 12)),
    HourOfDay => ("HOUR_OF_DAY", "HourOfDay", Hours, Days, fixed(0, 23)),
    ClockHourOfDay => ("CLOCK_HOUR_OF_DAY", "ClockHourOfDay", Hours, Days, fixed(1, 24)),
    AmPmOfDay => ("AMPM_OF_DAY", "AmPmOfDay", HalfDays, Days, fixed(0, 1)),
    DayOfWeek => ("DAY_OF_WEEK", "DayOfWeek", Days, Weeks, fixed(1, 7)),
    AlignedDayOfWeekInMonth => ("ALIGNED_DAY_OF_WEEK_IN_MONTH", "AlignedDayOfWeekInMonth", Days, Weeks, fixed(1, 7)),
    AlignedDayOfWeekInYear => ("ALIGNED_DAY_OF_WEEK_IN_YEAR", "AlignedDayOfWeekInYear", Days, Weeks, fixed(1, 7)),
    DayOfMonth => ("DAY_OF_MONTH", "DayOfMonth", Days, Months, variable(1, 28, 31)),
    DayOfYear => ("DAY_OF_YEAR", "DayOfYear", Days, Years, variable(1, 365, 366)),
    EpochDay => ("EPOCH_DAY", "EpochDay", Days, Forever, fixed(date::MIN_DAY, date::MAX_DAY)),
    AlignedWeekOfMonth => ("ALIGNED_WEEK_OF_MONTH", "AlignedWeekOfMonth", Weeks, Months, variable(1, 4, 5)),
    AlignedWeekOfYear => ("ALIGNED_WEEK_OF_YEAR", "AlignedWeekOfYear", Weeks, Years, fixed(1, 53)),
    MonthOfYear => ("MONTH_OF_YEAR", "MonthOfYear", Months, Years, fixed(1, 12)),
    ProlepticMonth => ("PROLEPTIC_MONTH", "ProlepticMonth", Months, Forever, fixed(-999_999_999 * 12, 999_999_999 * 12 + 11)),
    YearOfEra => ("YEAR_OF_ERA", "YearOfEra", Years, Forever, variable(1, 999_999_999, 1_000_000_000)),
    Year => ("YEAR", "Year", Years, Forever, fixed(-999_999_999, 999_999_999)),
    Era => ("ERA", "Era", Eras, Forever, fixed(0, 1)),
    InstantSeconds => ("INSTANT_SECONDS", "InstantSeconds", Seconds, Forever, fixed(i64::MIN, i64::MAX)),
    OffsetSeconds => ("OFFSET_SECONDS", "OffsetSeconds", Seconds, Forever, fixed(-64_800, 64_800)),
}

#[derive(Clone, Copy)]
pub struct Range(pub [i64; 4]);

fn fixed(min: i64, max: i64) -> Range {
    Range([min, min, max, max])
}

fn variable(min: i64, small: i64, large: i64) -> Range {
    Range([min, min, small, large])
}

impl Range {
    fn for_release(self, field: Field, release: i32) -> Self {
        match field {
            Field::EpochDay if release == 8 => fixed(-365_249_999_634, 365_249_999_634),
            Field::InstantSeconds if release >= 25 => {
                fixed(instant::MIN_SECOND, instant::MAX_SECOND)
            }
            _ => self,
        }
    }

    fn valid(self, value: i64) -> bool {
        (self.0[0]..=self.0[3]).contains(&value)
    }

    fn fits_int(self) -> bool {
        self.0[0] >= i64::from(i32::MIN) && self.0[3] <= i64::from(i32::MAX)
    }
}

impl std::fmt::Display for Range {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [min, large_min, small_max, max] = self.0;
        write!(f, "{min}")?;
        if min != large_min {
            write!(f, "/{large_min}")?;
        }
        write!(f, " - {small_max}")?;
        if small_max != max {
            write!(f, "/{max}")?;
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct Failure {
    pub status: i32,
    pub message: String,
}

impl From<date::Failure> for Failure {
    fn from(failure: date::Failure) -> Self {
        Self {
            status: failure.kind,
            message: failure.message,
        }
    }
}

fn unsupported(kind: &str, name: &str) -> Failure {
    Failure {
        status: UNSUPPORTED,
        message: format!("Unsupported {kind}: {name}"),
    }
}

fn overflow() -> Failure {
    Failure {
        status: date::OVERFLOW,
        message: "long overflow".into(),
    }
}

fn invalid(field: Field, value: i64, release: i32) -> Failure {
    Failure {
        status: date::INVALID_DATE,
        message: format!(
            "Invalid value for {} (valid values {}): {value}",
            field.label(),
            field.range(release)
        ),
    }
}

#[derive(Clone, Copy)]
struct Local {
    day: i64,
    time: i64,
}

impl Local {
    fn has_date(self) -> bool {
        self.day != ABSENT
    }
    fn has_time(self) -> bool {
        self.time != ABSENT
    }
    fn pair(self) -> [i64; 4] {
        [self.day, self.time, 0, 0]
    }

    fn supports(self, field: Field) -> bool {
        if (field as usize) < Field::DayOfWeek as usize {
            self.has_time()
        } else {
            (field as usize) <= Field::Era as usize && self.has_date()
        }
    }

    fn range(self, field: Field, release: i32) -> Range {
        use Field::*;
        match field {
            DayOfMonth => fixed(1, i64::from(length(self.day))),
            DayOfYear => fixed(
                1,
                date::execute(release, date::YEAR_LENGTH, self.day, 0, 0).unwrap(),
            ),
            AlignedWeekOfMonth => fixed(1, if length(self.day) == 28 { 4 } else { 5 }),
            YearOfEra => fixed(
                1,
                if civil_date(self.day).0 <= 0 {
                    1_000_000_000
                } else {
                    999_999_999
                },
            ),
            _ => field.range(release),
        }
    }

    fn get(self, field: Field) -> i64 {
        use Field::*;
        if (field as usize) < DayOfWeek as usize {
            let seconds = self.time / NANOS_PER_SECOND;
            let hour = seconds / 3600;
            let am_hour = hour % 12;
            let part = self.time % NANOS_PER_SECOND;
            return match field {
                NanoOfSecond => part,
                NanoOfDay => self.time,
                MicroOfSecond => part / 1000,
                MicroOfDay => self.time / 1000,
                MilliOfSecond => part / 1_000_000,
                MilliOfDay => self.time / 1_000_000,
                SecondOfMinute => seconds % 60,
                SecondOfDay => seconds,
                MinuteOfHour => seconds / 60 % 60,
                MinuteOfDay => seconds / 60,
                HourOfAmPm => am_hour,
                ClockHourOfAmPm => {
                    if am_hour == 0 {
                        12
                    } else {
                        am_hour
                    }
                }
                HourOfDay => hour,
                ClockHourOfDay => {
                    if hour == 0 {
                        24
                    } else {
                        hour
                    }
                }
                AmPmOfDay => hour / 12,
                _ => unreachable!(),
            };
        }
        let (year, month, day) = civil_date(self.day);
        let day = i64::from(day);
        let month = i64::from(month);
        let day_of_year = self.day - super::gregorian::epoch_day(year, 1, 1) + 1;
        match field {
            DayOfWeek => (self.day + 3).rem_euclid(7) + 1,
            AlignedDayOfWeekInMonth => (day - 1) % 7 + 1,
            AlignedDayOfWeekInYear => (day_of_year - 1) % 7 + 1,
            DayOfMonth => day,
            DayOfYear => day_of_year,
            EpochDay => self.day,
            AlignedWeekOfMonth => (day - 1) / 7 + 1,
            AlignedWeekOfYear => (day_of_year - 1) / 7 + 1,
            MonthOfYear => month,
            ProlepticMonth => year * 12 + month - 1,
            YearOfEra => {
                if year >= 1 {
                    year
                } else {
                    1 - year
                }
            }
            Year => year,
            Era => i64::from(year >= 1),
            _ => unreachable!(),
        }
    }

    fn with(mut self, field: Field, value: i64, release: i32) -> Result<Self, Failure> {
        use Field::*;
        if !field.range(release).valid(value) {
            return Err(invalid(field, value, release));
        }
        if (field as usize) < DayOfWeek as usize {
            if field == NanoOfDay {
                self.time = value;
                return Ok(self);
            }
            if matches!(field, MicroOfDay | MilliOfDay) {
                self.time = value * if field == MicroOfDay { 1000 } else { 1_000_000 };
                return Ok(self);
            }
            if matches!(field, MicroOfSecond | MilliOfSecond) {
                let nanos = value
                    * if field == MicroOfSecond {
                        1000
                    } else {
                        1_000_000
                    };
                self.time += nanos - self.get(NanoOfSecond);
                return Ok(self);
            }
            let delta = match field {
                ClockHourOfAmPm => value % 12 - self.get(HourOfAmPm),
                ClockHourOfDay => value % 24 - self.get(HourOfDay),
                _ => value - self.get(field),
            };
            let scale = match field {
                NanoOfSecond => 1,
                SecondOfMinute | SecondOfDay => NANOS_PER_SECOND,
                MinuteOfHour | MinuteOfDay => 60 * NANOS_PER_SECOND,
                HourOfAmPm | ClockHourOfAmPm | HourOfDay | ClockHourOfDay => {
                    3600 * NANOS_PER_SECOND
                }
                AmPmOfDay => NANOS_PER_DAY / 2,
                _ => unreachable!(),
            };
            self.time = (self.time + delta * scale).rem_euclid(NANOS_PER_DAY);
            return Ok(self);
        }
        let year = civil_date(self.day).0;
        let delta = value - self.get(field);
        self.day = match field {
            DayOfWeek | AlignedDayOfWeekInMonth | AlignedDayOfWeekInYear => {
                date::execute(release, date::PLUS, self.day, delta, date::DAYS)?
            }
            AlignedWeekOfMonth | AlignedWeekOfYear => {
                date::execute(release, date::PLUS, self.day, delta, date::WEEKS)?
            }
            EpochDay => date::execute(release, date::OF_EPOCH_DAY, value, 0, 0)?,
            DayOfMonth => date::execute(release, date::WITH_DAY, self.day, value, 0)?,
            DayOfYear => date::execute(release, date::WITH_YEAR_DAY, self.day, value, 0)?,
            MonthOfYear => date::execute(release, date::WITH_MONTH, self.day, value, 0)?,
            ProlepticMonth => date::execute(release, date::PLUS, self.day, delta, date::MONTHS)?,
            YearOfEra => date::execute(
                release,
                date::WITH_YEAR,
                self.day,
                if year >= 1 { value } else { 1 - value },
                0,
            )?,
            Year => date::execute(release, date::WITH_YEAR, self.day, value, 0)?,
            Era if delta != 0 => date::execute(release, date::WITH_YEAR, self.day, 1 - year, 0)?,
            Era => self.day,
            _ => unreachable!(),
        };
        Ok(self)
    }

    fn supports_unit(self, unit: Unit) -> bool {
        if unit.nanos().is_some() {
            self.has_time()
        } else {
            unit != Unit::Forever && self.has_date()
        }
    }

    fn plus(mut self, unit: Unit, amount: i64, release: i32) -> Result<Self, Failure> {
        use Unit::*;
        if let Some(nanos) = unit.nanos() {
            let units_per_day = NANOS_PER_DAY / nanos;
            // LocalDateTime retains the JDK's legacy 256-half-day split.
            let (days, remaining) = if self.has_date() && unit == HalfDays {
                (amount / 256, amount % 256)
            } else {
                (amount / units_per_day, amount % units_per_day)
            };
            let time = self.time + remaining * nanos;
            if self.has_date() {
                let carry = time.div_euclid(NANOS_PER_DAY);
                self.day = date::execute(release, date::PLUS, self.day, days + carry, date::DAYS)?;
            }
            self.time = time.rem_euclid(NANOS_PER_DAY);
            return Ok(self);
        }
        let unit = match unit {
            Days => (date::DAYS, 1),
            Weeks => (date::WEEKS, 1),
            Months => (date::MONTHS, 1),
            Years => (date::YEARS, 1),
            Decades => (date::YEARS, 10),
            Centuries => (date::YEARS, 100),
            Millennia => (date::YEARS, 1000),
            Eras => {
                let era = self
                    .get(Field::Era)
                    .checked_add(amount)
                    .ok_or_else(overflow)?;
                return self.with(Field::Era, era, release);
            }
            _ => unreachable!(),
        };
        let amount = amount.checked_mul(unit.1).ok_or_else(overflow)?;
        self.day = date::execute(release, date::PLUS, self.day, amount, unit.0)?;
        Ok(self)
    }

    fn until(self, mut end: Self, unit: Unit) -> Result<i64, Failure> {
        use Unit::*;
        if let Some(nanos) = unit.nanos() {
            let days = if self.has_date() {
                end.day - self.day
            } else {
                0
            };
            let total =
                i128::from(days) * i128::from(NANOS_PER_DAY) + i128::from(end.time - self.time);
            return i64::try_from(total / i128::from(nanos)).map_err(|_| overflow());
        }
        if self.has_time() {
            if end.day > self.day && end.time < self.time {
                end.day -= 1;
            } else if end.day < self.day && end.time > self.time {
                end.day += 1;
            }
        }
        if unit == Days {
            return Ok(end.day - self.day);
        }
        if unit == Weeks {
            return Ok((end.day - self.day) / 7);
        }
        if unit == Eras {
            return Ok(end.get(Field::Era) - self.get(Field::Era));
        }
        let months =
            |value: Self| value.get(Field::ProlepticMonth) * 32 + value.get(Field::DayOfMonth);
        let difference = (months(end) - months(self)) / 32;
        Ok(difference
            / match unit {
                Months => 1,
                Years => 12,
                Decades => 120,
                Centuries => 1200,
                Millennia => 12_000,
                _ => unreachable!(),
            })
    }
}

fn length(day: i64) -> u32 {
    let (year, month, _) = civil_date(day);
    month_length(year, month)
}

pub fn execute(release: i32, op: i32, ordinal: i32, values: [i64; 4]) -> Result<[i64; 4], Failure> {
    let local = Local {
        day: values[0],
        time: values[1],
    };
    let scalar = |value| [value, 0, 0, 0];
    if op <= FIELD_WITH {
        let field = Field::at(ordinal).expect("ChronoField ordinal");
        if values[3] != 0 {
            if op == FIELD_WITH && !field.range(release).valid(values[2]) {
                return Err(invalid(field, values[2], release));
            }
            use Field::*;
            let supported = match values[3] {
                YEAR_ONLY => matches!(field, YearOfEra | Year | Era),
                YEAR_MONTH => {
                    matches!(field, MonthOfYear | ProlepticMonth | YearOfEra | Year | Era)
                }
                MONTH_DAY => matches!(field, MonthOfYear | DayOfMonth),
                _ => false,
            };
            if !supported || !local.has_date() {
                return Err(unsupported("field", field.label()));
            }
            if op == FIELD_RANGE
                && values[3] == MONTH_DAY
                && field == DayOfMonth
                && length(local.day) == 29
            {
                return Ok(variable(1, 28, 29).0);
            }
            if op == FIELD_GET && values[2] != 0 && field == ProlepticMonth {
                return Err(invalid(field, local.get(field), release));
            }
        }
        if !local.supports(field) {
            return Err(unsupported("field", field.label()));
        }
        match op {
            FIELD_GET => {
                if values[2] != 0 && !local.range(field, release).fits_int() {
                    return Err(Failure {
                        status: UNSUPPORTED,
                        message: format!(
                            "Invalid field '{}' for get() method, use getLong() instead",
                            field.label()
                        ),
                    });
                }
                return Ok(scalar(local.get(field)));
            }
            FIELD_RANGE => return Ok(local.range(field, release).0),
            FIELD_WITH => return Ok(local.with(field, values[2], release)?.pair()),
            _ => unreachable!(),
        }
    }
    let unit = Unit::at(ordinal).expect("ChronoUnit ordinal");
    if !local.supports_unit(unit) {
        return Err(unsupported("unit", unit.label()));
    }
    let amount = values[2];
    match op {
        UNIT_PLUS => Ok(local.plus(unit, amount, release)?.pair()),
        UNIT_MINUS if amount == i64::MIN => Ok(local
            .plus(unit, i64::MAX, release)?
            .plus(unit, 1, release)?
            .pair()),
        UNIT_MINUS => Ok(local.plus(unit, -amount, release)?.pair()),
        UNIT_UNTIL => Ok(scalar(local.until(
            Local {
                day: values[2],
                time: values[3],
            },
            unit,
        )?)),
        _ => unreachable!("unknown temporal operation"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_time_arithmetic_carries_into_the_next_day() {
        let day = date::of(2024, 2, 28).unwrap();
        let time = 23 * 3600 * NANOS_PER_SECOND;
        let actual = execute(25, UNIT_PLUS, Unit::Hours as i32, [day, time, 1, 0]).unwrap();
        assert_eq!(actual, [day + 1, 0, 0, 0]);

        let actual = execute(25, UNIT_PLUS, Unit::Months as i32, [day + 1, time, 12, 0]).unwrap();
        assert_eq!(actual, [date::of(2025, 2, 28).unwrap(), time, 0, 0]);
    }
}
