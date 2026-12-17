//! Locale week rules over epoch days and chronology-specific year boundaries.
use super::{hijrah, japanese, shifted};

use super::super::gregorian::{civil_date, epoch_day, month_length};

pub const VALUE: i32 = 0;
pub const LIMITS: i32 = 1;
pub const MOVE_TO_YEAR: i32 = 2;
// A Parsed accessor exposes ChronoField.range() even after resolving a date.
// Only explicit getFrom/rangeRefinedBy use this flag. Parsed.getLong delegates
// to the resolved date, whose own calendar supplies the actual year length.
pub const PARSED: i32 = 64;
pub const DISTINCT_ISO: i32 = 1 << 9;

#[derive(Clone, Copy)]
#[repr(i32)]
pub enum Field {
    Day,
    Month,
    Year,
    WeekBased,
    WeekBasedYear,
}

impl Field {
    const ALL: [Self; 5] = [
        Self::Day,
        Self::Month,
        Self::Year,
        Self::WeekBased,
        Self::WeekBasedYear,
    ];

    pub fn at(index: i32) -> Option<Self> {
        Self::ALL.get(index as usize).copied()
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Day => "DayOfWeek",
            Self::Month => "WeekOfMonth",
            Self::Year => "WeekOfYear",
            Self::WeekBased => "WeekOfWeekBasedYear",
            Self::WeekBasedYear => "WeekBasedYear",
        }
    }

    pub fn range(self) -> [i64; 4] {
        match self {
            Self::Day => [1, 1, 7, 7],
            Self::Month => [0, 1, 4, 6],
            Self::Year => [0, 1, 52, 54],
            Self::WeekBased => [1, 1, 52, 53],
            Self::WeekBasedYear => [-999_999_999, -999_999_999, 999_999_999, 999_999_999],
        }
    }
}

// A provider may define its own year boundary, day range and month size.
// Ask for a range only when the computation needs it. Crossing a week-year
// boundary requires a new date from the provider, not an ISO epoch lookup.
pub const HAS_RANGE: i32 = 4;
pub const NEED_RANGE: i32 = 1;
pub const PREVIOUS: i32 = 2;
pub const NEXT: i32 = 3;

// Return the distance from the provider's first day of the year.
// A relative day with the same weekday preserves the calendar's boundaries.
pub fn year_days(
    first: i32,
    minimum: i32,
    weekday: i32,
    length: i32,
    week: i32,
    dow: i32,
) -> Option<i64> {
    let rule = Rule::new(first, minimum)?;
    let origin = i64::from(weekday) - 4;
    let start = rule.first_week(origin);
    let last = (rule.first_week(origin + i64::from(length)) - start) / 7;
    Some(start - origin + 7 * (i64::from(week).min(last) - 1) + i64::from(dow) - 1)
}

pub fn provider_step(
    operation: i32,
    field: i32,
    first: i32,
    minimum: i32,
    weekday: i32,
    year: i32,
    day: i32,
    low: i32,
    high: i32,
) -> Option<(i64, i64, i32)> {
    let rule = Rule::new(first, minimum)?;
    let field = Field::at(field)?;
    let day = i64::from(day);
    let local = (i64::from(weekday) - rule.first_day).rem_euclid(7) + 1;
    let start = (day - local).rem_euclid(7);
    let offset = if start >= rule.minimum {
        7 - start
    } else {
        -start
    };
    let number = |n| (6 + offset + n) / 7;
    let current = number(day);
    let limits = operation & LIMITS != 0;
    let done = |n| Some((n, 0, 0));
    match field {
        Field::Day => return done(local),
        Field::Month | Field::Year if !limits => return done(current),
        Field::WeekBasedYear if current == 0 => return done(i64::from(year) - 1),
        Field::WeekBased if current == 0 => {
            return Some((day + if limits { 7 } else { 0 }, 0, PREVIOUS));
        }
        Field::WeekBased if !limits && current <= 50 => return done(current),
        _ => {}
    }
    if operation & HAS_RANGE == 0 {
        return Some((0, 0, NEED_RANGE));
    }
    let end = i64::from(high);
    let next = number(end + rule.minimum);
    match field {
        Field::Month | Field::Year => Some((number(i64::from(low)), number(end), 0)),
        Field::WeekBasedYear => done(i64::from(year) + i64::from(current >= next)),
        Field::WeekBased if limits && current >= next => Some((end - day + 8, 0, NEXT)),
        Field::WeekBased if limits => Some((1, next - 1, 0)),
        Field::WeekBased => done(if current >= next {
            current - next + 1
        } else {
            current
        }),
        Field::Day => unreachable!(),
    }
}

pub fn execute(
    operation: i32,
    field: i32,
    day: i64,
    first: i32,
    minimum: i32,
    value: i64,
) -> Option<(i64, i64)> {
    use crate::wasm::archive_runtime::local_date::{MAX_DAY, MIN_DAY};
    if !(MIN_DAY..=MAX_DAY).contains(&day) {
        return None;
    }
    let rule = Rule::new(first, minimum)?;
    let field = Field::at(field)?;
    let calendar = operation & !7;
    if calendar != 0 {
        return Some(match operation & 7 {
            VALUE => (
                rule.calendar_value(calendar, field, day)
                    .unwrap_or(i64::MIN),
                0,
            ),
            LIMITS => rule
                .calendar_limits(calendar, field, day)
                .unwrap_or((i64::MIN, 0)),
            MOVE_TO_YEAR => (
                rule.calendar_move(calendar, day, value).unwrap_or(i64::MIN),
                0,
            ),
            _ => return None,
        });
    }
    Some(match operation {
        VALUE => (rule.value(field, day), 0),
        LIMITS => rule.limits(field, day),
        MOVE_TO_YEAR if (-999_999_999..=999_999_999).contains(&value) => {
            (rule.move_to_year(day, value), 0)
        }
        _ => return None,
    })
}

#[derive(Clone, Copy)]
pub struct Rule {
    pub(crate) first_day: i64,
    pub(crate) minimum: i64,
}

impl Rule {
    pub fn new(first_day: i32, minimum: i32) -> Option<Self> {
        ((1..=7).contains(&first_day) && (1..=7).contains(&minimum)).then_some(Self {
            first_day: i64::from(first_day),
            minimum: i64::from(minimum),
        })
    }

    pub fn value(self, field: Field, day: i64) -> i64 {
        let (year, month, _) = civil_date(day);
        match field {
            Field::Day => self.weekday(day),
            Field::Month => self.week_number(day, epoch_day(year, month, 1)),
            Field::Year => self.week_number(day, epoch_day(year, 1, 1)),
            Field::WeekBased => self.week_number(day, epoch_day(self.week_year(day, year), 1, 1)),
            Field::WeekBasedYear => self.week_year(day, year),
        }
    }

    pub fn limits(self, field: Field, day: i64) -> (i64, i64) {
        let (year, month, _) = civil_date(day);
        match field {
            Field::Day => (1, 7),
            Field::Month => self.period_limits(
                epoch_day(year, month, 1),
                epoch_day(year, month, month_length(year, month)),
            ),
            Field::Year => self.period_limits(epoch_day(year, 1, 1), epoch_day(year, 12, 31)),
            Field::WeekBased => (1, self.weeks_in_year(self.week_year(day, year))),
            Field::WeekBasedYear => (-999_999_999, 999_999_999),
        }
    }

    pub fn move_to_year(self, day: i64, year: i64) -> i64 {
        let week = self
            .value(Field::WeekBased, day)
            .min(self.weeks_in_year(year));
        self.first_week(epoch_day(year, 1, 1)) + (week - 1) * 7 + self.weekday(day) - 1
    }

    pub(crate) fn weekday(self, day: i64) -> i64 {
        (day + 4 - self.first_day).rem_euclid(7) + 1
    }

    pub(crate) fn first_week(self, day: i64) -> i64 {
        let offset = self.weekday(day) - 1;
        day - offset + if 7 - offset < self.minimum { 7 } else { 0 }
    }

    pub(crate) fn week_number(self, day: i64, period_start: i64) -> i64 {
        (day - self.first_week(period_start)).div_euclid(7) + 1
    }

    fn week_year(self, day: i64, year: i64) -> i64 {
        if day < self.first_week(epoch_day(year, 1, 1)) {
            year - 1
        } else if day >= self.first_week(epoch_day(year + 1, 1, 1)) {
            year + 1
        } else {
            year
        }
    }

    pub(crate) fn weeks_in_year(self, year: i64) -> i64 {
        let start = self.first_week(epoch_day(year, 1, 1));
        let next = self.first_week(epoch_day(year + 1, 1, 1));
        (next - start) / 7
    }

    fn period_limits(self, start: i64, end: i64) -> (i64, i64) {
        (self.week_number(start, start), self.week_number(end, start))
    }
}

// A Japanese era transition splits one civil year into two week periods.
// end is exclusive, and month spans the entire civil month.
pub(super) struct Period {
    pub year: i64,
    pub start: i64,
    pub end: i64,
    pub month: i64,
    pub month_length: i64,
}
impl Period {
    fn at(cal: i32, day: i64) -> Option<Self> {
        if cal & PARSED != 0 {
            let mut p = Self::at(cal & !PARSED, day)?;
            p.end = p.start + 366;
            p.month_length = 31;
            return Some(p);
        }
        if cal == hijrah::CALENDAR {
            return hijrah::week_period(day);
        }
        let (y, m, d) = civil_date(day);
        let (year, start, end) = if cal == japanese::CALENDAR {
            japanese::supported(day).ok()?;
            let start = day + 1 - japanese::ordinal(day);
            (y, start, start + japanese::length(day))
        } else {
            let shift = match cal {
                0 => 0,
                shifted::MINGUO | shifted::THAI => shifted::year_shift(cal),
                _ => return None,
            };
            (y + shift, epoch_day(y, 1, 1), epoch_day(y + 1, 1, 1))
        };
        Some(Self {
            year,
            start,
            end,
            month: day + 1 - i64::from(d),
            month_length: i64::from(month_length(y, m)),
        })
    }
}

impl Rule {
    pub(crate) fn calendar_value(self, cal: i32, field: Field, day: i64) -> Option<i64> {
        if cal == 0 {
            return Some(self.value(field, day));
        }
        let p = Period::at(cal, day)?;
        let n = self.week_number(day, p.start);
        let next = self.first_week(p.end);
        Some(match field {
            Field::Day => self.weekday(day),
            Field::Month => self.week_number(day, p.month),
            Field::Year => n,
            Field::WeekBasedYear => {
                p.year
                    + if n == 0 {
                        -1
                    } else if day >= next {
                        1
                    } else {
                        0
                    }
            }
            // WeekFields checks the end boundary only after week 50.
            Field::WeekBased if n == 0 => self.calendar_value(cal & !PARSED, field, p.start - 1)?,
            Field::WeekBased if n > 50 && day >= next => (day - next) / 7 + 1,
            Field::WeekBased => n,
        })
    }

    fn calendar_limits(self, cal: i32, field: Field, day: i64) -> Option<(i64, i64)> {
        let p = Period::at(cal, day)?;
        Some(match field {
            Field::Day => (1, 7),
            Field::Month => self.period_limits(p.month, p.month + p.month_length - 1),
            Field::Year => self.period_limits(p.start, p.end - 1),
            Field::WeekBasedYear => (-999_999_999, 999_999_999),
            Field::WeekBased => {
                let period = if day < self.first_week(p.start) {
                    Period::at(cal & !PARSED, p.start - 8)?
                } else if day >= self.first_week(p.end) {
                    Period::at(cal & !PARSED, p.end + 7)?
                } else {
                    p
                };
                (
                    1,
                    (self.first_week(period.end) - self.first_week(period.start)) / 7,
                )
            }
        })
    }

    pub(crate) fn same_month(cal: i32, start: i64, day: i64) -> bool {
        Period::at(cal, start).is_some_and(|p| (p.month..p.month + p.month_length).contains(&day))
    }

    pub(crate) fn week_date(
        self,
        cal: i32,
        jan1: i64,
        week: i64,
        dow: i64,
        lenient: bool,
    ) -> Option<i64> {
        let start = self.first_week(jan1);
        let week = if lenient {
            week
        } else {
            let end = Period::at(cal, jan1)?.end;
            week.min((self.first_week(end) - start) / 7)
        };
        let offset = week.checked_sub(1)?.checked_mul(7)?;
        (start + dow - 1).checked_add(offset)
    }

    fn calendar_move(self, cal: i32, day: i64, year: i64) -> Option<i64> {
        let jan1 = match cal {
            hijrah::CALENDAR => hijrah::year_start(year)?,
            japanese::CALENDAR => epoch_day(year, 1, 1),
            shifted::MINGUO | shifted::THAI => epoch_day(year - shifted::year_shift(cal), 1, 1),
            _ => return None,
        };
        let week = self.calendar_value(cal, Field::WeekBased, day)?;
        self.week_date(cal, jan1, week, self.weekday(day), false)
    }
}
