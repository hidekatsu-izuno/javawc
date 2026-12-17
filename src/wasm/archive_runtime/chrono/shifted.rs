//! Gregorian calendars with a different year origin. Epoch days, months,
//! leap rules and elapsed time are shared with LocalDate.
use super::*;

pub const MINGUO: i32 = 8;
pub const THAI: i32 = 16;

pub fn year_shift(calendar: i32) -> i64 {
    match calendar {
        MINGUO => -1911,
        THAI => 543,
        _ => unreachable!(),
    }
}

pub fn range(field: Field, shift: i64) -> Option<Range> {
    let min = -999_999_999 + shift;
    let max = 999_999_999 + shift;
    Some(match field {
        Field::Year => fixed(min, max),
        Field::ProlepticMonth => fixed(min * 12, max * 12 + 11),
        Field::YearOfEra => variable(1, max.min(1 - min), max.max(1 - min)),
        _ => return None,
    })
}

pub fn text(calendar: i32, day: i64) -> String {
    let (year, month, day) = civil_date(day);
    let year = year + year_shift(calendar);
    let label = match (calendar, year >= 1) {
        (MINGUO, true) => "Minguo ROC",
        (MINGUO, false) => "Minguo BEFORE_ROC",
        (_, true) => "ThaiBuddhist BE",
        (_, false) => "ThaiBuddhist BEFORE_BE",
    };
    let n = if year >= 1 { year } else { 1 - year };
    format!("{label} {n}-{month:02}-{day:02}")
}

pub fn execute(
    release: i32,
    calendar: i32,
    op: i32,
    ordinal: i32,
    mut args: [i64; 4],
) -> Result<[i64; 4], Failure> {
    use Field::*;
    let shift = year_shift(calendar);
    let year = civil_date(args[0]).0 + shift;
    let era = i64::from(year >= 1);
    let scalar = |value| [value, 0, 0, 0];
    let (op, field) = if op >= UNIT_PLUS {
        if Unit::at(ordinal) != Some(Unit::Eras) {
            return super::execute(release, op, ordinal, args);
        }
        if op == UNIT_UNTIL {
            return Ok(scalar(i64::from(civil_date(args[2]).0 + shift >= 1) - era));
        }
        args[2] = if op == UNIT_PLUS {
            era.checked_add(args[2])
        } else {
            era.checked_sub(args[2])
        }
        .ok_or_else(overflow)?;
        (FIELD_WITH, Era)
    } else {
        let Some(field @ (Year | YearOfEra | ProlepticMonth | Era)) = Field::at(ordinal) else {
            return super::execute(release, op, ordinal, args);
        };
        (op, field)
    };
    let local = Local {
        day: args[0],
        time: ABSENT,
    };
    let limits = range(field, shift).unwrap_or_else(|| field.range(release));
    match op {
        FIELD_RANGE if field == YearOfEra => Ok(fixed(
            1,
            if year >= 1 {
                999_999_999 + shift
            } else {
                1_000_000_000 - shift
            },
        )
        .0),
        FIELD_RANGE => Ok(limits.0),
        FIELD_GET => match field {
            Era => Ok(scalar(era)),
            Year => Ok(scalar(year)),
            YearOfEra => Ok(scalar(if year >= 1 { year } else { 1 - year })),
            ProlepticMonth if args[2] == 0 => Ok(scalar(local.get(field) + 12 * shift)),
            ProlepticMonth => Err(Failure {
                status: UNSUPPORTED,
                message: "Invalid field ProlepticMonth for get() method, use getLong() instead"
                    .into(),
            }),
            _ => unreachable!(),
        },
        FIELD_WITH => {
            let value = args[2];
            if !limits.valid(value) {
                return Err(Failure {
                    status: date::INVALID_DATE,
                    message: format!(
                        "Invalid value for {} (valid values {limits}): {value}",
                        field.label()
                    ),
                });
            }
            if field == ProlepticMonth {
                return Ok(local.with(field, value - shift * 12, release)?.pair());
            }
            let target = match field {
                Year => value,
                YearOfEra => {
                    if era == 1 {
                        value
                    } else {
                        1 - value
                    }
                }
                Era => {
                    if value == era {
                        year
                    } else {
                        1 - year
                    }
                }
                _ => unreachable!(),
            };
            Ok(local.with(Year, target - shift, release)?.pair())
        }
        _ => unreachable!(),
    }
}
