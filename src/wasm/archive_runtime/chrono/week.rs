//! Week numbering over proleptic Gregorian epoch days.

use super::super::gregorian::{civil_date, epoch_day, month_length};

pub const VALUE: i32 = 0;
pub const LIMITS: i32 = 1;
pub const MOVE_TO_YEAR: i32 = 2;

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
struct Rule {
    first_day: i64,
    minimum: i64,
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

    fn weekday(self, day: i64) -> i64 {
        (day + 4 - self.first_day).rem_euclid(7) + 1
    }

    fn first_week(self, day: i64) -> i64 {
        let offset = self.weekday(day) - 1;
        day - offset + if 7 - offset < self.minimum { 7 } else { 0 }
    }

    fn week_number(self, day: i64, period_start: i64) -> i64 {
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

    fn weeks_in_year(self, year: i64) -> i64 {
        let start = self.first_week(epoch_day(year, 1, 1));
        let next = self.first_week(epoch_day(year + 1, 1, 1));
        (next - start) / 7
    }

    fn period_limits(self, start: i64, end: i64) -> (i64, i64) {
        (self.week_number(start, start), self.week_number(end, start))
    }
}
