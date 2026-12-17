//! Japanese imperial dates store an ISO epoch day. Only the era, year of
//! era and day of year restart on an accession date.
use super::super::gregorian::epoch_day;
use super::*;

pub const CALENDAR: i32 = 24;
pub const NAMES: [&str; 5] = ["Meiji", "Taisho", "Showa", "Heisei", "Reiwa"];
const START: [(i64, u32, u32); 5] = [
    (1868, 1, 1),
    (1912, 7, 30),
    (1926, 12, 25),
    (1989, 1, 8),
    (2019, 5, 1),
];
pub const MINIMUM: &str = "JapaneseDate before Meiji 6 is not supported";
pub const ALIGNED: [Field; 4] = [
    Field::AlignedDayOfWeekInMonth,
    Field::AlignedDayOfWeekInYear,
    Field::AlignedWeekOfMonth,
    Field::AlignedWeekOfYear,
];

fn error(message: &str) -> date::Failure {
    date::Failure {
        kind: date::INVALID_DATE,
        message: message.into(),
    }
}
fn index(date: (i64, u32, u32)) -> usize {
    START
        .partition_point(|&start| start <= date)
        .saturating_sub(1)
}
fn first(i: usize, year: i64) -> i64 {
    let (y, m, d) = START[i];
    if year == y {
        epoch_day(y, m, d)
    } else {
        epoch_day(year, 1, 1)
    }
}
fn end(i: usize, year: i64) -> i64 {
    if let Some(&(y, m, d)) = START.get(i + 1)
        && y == year
    {
        return epoch_day(y, m, d);
    }
    epoch_day(year + 1, 1, 1)
}

pub fn supported(day: i64) -> Result<i64, date::Failure> {
    if day < epoch_day(1873, 1, 1) {
        Err(error(MINIMUM))
    } else {
        Ok(day)
    }
}

pub fn year(era: i64, yoe: i64) -> Result<i64, date::Failure> {
    let i = era.wrapping_add(1) as usize;
    let invalid = || error("Invalid yearOfEra value");
    let start = START.get(i).ok_or_else(invalid)?.0;
    let y = (start - 1).checked_add(yoe).ok_or_else(invalid)?;
    if yoe < 1 || y > 999_999_999 || START.get(i + 1).is_some_and(|next| y > next.0) {
        return Err(invalid());
    }
    Ok(y)
}

// The first operand packs the two signed int arguments (era, year of era).
pub fn of(packed: i64, b: i64, c: i64, ordinal: bool) -> Result<i64, date::Failure> {
    let era = packed >> 32;
    let yoe = i64::from(packed as i32);
    let i = (era + 1) as usize;
    let bad = || {
        error(if ordinal {
            "Invalid parameters"
        } else {
            "year, month, and day not valid for Era"
        })
    };
    let y = year(era, yoe).map_err(|_| bad())?;
    let day = if ordinal {
        first(i, y)
            .checked_add(b)
            .and_then(|d| d.checked_sub(1))
            .ok_or_else(bad)?
    } else {
        date::of(y, b, c).map_err(|_| bad())?
    };
    if day < first(i, y) || day >= end(i, y) {
        return Err(bad());
    }
    supported(day)
}

pub fn era(day: i64) -> i64 {
    index(civil_date(day)) as i64 - 1
}
pub fn year_of_era(day: i64) -> i64 {
    let date = civil_date(day);
    date.0 - START[index(date)].0 + 1
}
pub fn ordinal(day: i64) -> i64 {
    let date = civil_date(day);
    day - first(index(date), date.0) + 1
}
pub fn length(day: i64) -> i64 {
    let date = civil_date(day);
    let year = date.0;
    let i = index(date);
    end(i, year) - first(i, year)
}
pub fn text(day: i64) -> String {
    let (y, m, d) = civil_date(day);
    let i = index((y, m, d));
    format!("Japanese {} {}-{m:02}-{d:02}", NAMES[i], y - START[i].0 + 1)
}
pub fn range(field: Field) -> Option<Range> {
    Some(match field {
        Field::Year => fixed(1873, 999_999_999),
        Field::YearOfEra => variable(1, 15, 999_999_999 - START.last()?.0),
        Field::Era => fixed(-1, 3),
        Field::DayOfYear => variable(1, 7, 366),
        _ => return None,
    })
}
pub fn execute(
    release: i32,
    op: i32,
    ordinal: i32,
    mut args: [i64; 4],
) -> Result<[i64; 4], Failure> {
    use Field::*;
    let day = supported(args[0])?;
    let (y, m, d) = civil_date(day);
    let i = index((y, m, d));
    let yoe = y - START[i].0 + 1;
    let e = i as i64 - 1;
    let scalar = |n| [n, 0, 0, 0];
    let (op, field) = if op >= UNIT_PLUS && Unit::at(ordinal) == Some(Unit::Eras) {
        if op == UNIT_UNTIL {
            return Ok(scalar(era(args[2]) - e));
        }
        args[2] = if op == UNIT_PLUS {
            e.checked_add(args[2])
        } else {
            e.checked_sub(args[2])
        }
        .ok_or_else(overflow)?;
        (FIELD_WITH, Some(Era))
    } else {
        (
            op,
            if op < UNIT_PLUS {
                Field::at(ordinal)
            } else {
                None
            },
        )
    };
    if let Some(f) = field {
        if ALIGNED.contains(&f) {
            return Err(unsupported("field", f.label()));
        }
        if let Some(limits) = range(f) {
            match op {
                FIELD_RANGE => {
                    let r = match f {
                        DayOfYear => fixed(1, length(day)),
                        YearOfEra => {
                            // Calendar.getActualMaximum(YEAR) ends at Long.MAX_VALUE
                            // milliseconds for the current era.
                            let (last, month, dom) =
                                START.get(i + 1).copied().unwrap_or((292278994, 8, 18));
                            fixed(1, last - START[i].0 + 1 - i64::from((m, d) >= (month, dom)))
                        }
                        _ => limits,
                    };
                    return Ok(r.0);
                }
                FIELD_GET => {
                    return Ok(scalar(match f {
                        Era => e,
                        Year => y,
                        YearOfEra => yoe,
                        DayOfYear => day - first(i, y) + 1,
                        _ => unreachable!(),
                    }));
                }
                FIELD_WITH => {
                    let n = args[2];
                    if f == DayOfYear {
                        if n == day - first(i, y) + 1 {
                            return Ok([day, ABSENT, 0, 0]);
                        }
                    } else {
                        if !limits.valid(n) {
                            return Err(Failure {
                                status: date::INVALID_DATE,
                                message: format!(
                                    "Invalid value for {} (valid values {limits}): {n}",
                                    f.label()
                                ),
                            });
                        }
                        args[2] = match f {
                            Era => year(n, yoe)?,
                            YearOfEra => year(e, n)?,
                            _ => n,
                        };
                        return super::execute(release, op, Year as i32, args);
                    }
                }
                _ => unreachable!(),
            }
        }
    }
    let result = super::execute(release, op, ordinal, args)?;
    if matches!(op, FIELD_WITH | UNIT_PLUS | UNIT_MINUS) {
        supported(result[0])?;
    }
    Ok(result)
}
