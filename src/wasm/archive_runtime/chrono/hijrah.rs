//! Umm al-Qura month lengths from OpenJDK. Each year stores the excess
//! over 354 days since the epoch and a 12-bit mask of 30-day months.
use super::*;

pub const CALENDAR: i32 = 32;
pub const ID: &str = "Hijrah-umalqura";
const FIRST: i64 = 1300;
const LAST: i64 = 1600;
const BASE: i64 = -31826;
const END: i64 = 74839;
const TABLE: &[u8; 903] = include_bytes!("../../../runtime_data/hijrah-months.bin");

fn invalid_date(message: impl Into<String>) -> date::Failure {
    date::Failure {
        kind: date::INVALID_DATE,
        message: message.into(),
    }
}
fn check_epoch(day: i64) -> Result<i64, date::Failure> {
    if (BASE..END).contains(&day) {
        Ok(day)
    } else {
        Err(invalid_date("Hijrah date out of range"))
    }
}

#[derive(Clone, Copy)]
struct Year {
    number: i64,
    start: i64,
    mask: u16,
}
impl Year {
    fn new(number: i64) -> Self {
        let n = number - FIRST;
        let i = n as usize * 3;
        Self {
            number,
            start: BASE + n * 354 + i64::from(TABLE[i]),
            mask: u16::from_be_bytes([TABLE[i + 1], TABLE[i + 2]]),
        }
    }
    fn length(self) -> i64 {
        348 + i64::from(self.mask.count_ones())
    }
    fn month_length(self, m: i64) -> i64 {
        29 + i64::from(self.mask >> (m - 1) & 1)
    }
    fn before(self, m: i64) -> i64 {
        let n = m - 1;
        n * 29 + i64::from((self.mask & ((1 << n) - 1)).count_ones())
    }
}

#[derive(Clone, Copy)]
struct Date {
    year: Year,
    month: i64,
    day: i64,
}
impl Date {
    fn of(release: i32, y: i64, m: i64, d: i64, clamp: bool) -> Result<Self, date::Failure> {
        if !(1..=12).contains(&m) {
            return Err(invalid_date(format!("Invalid Hijrah month: {m}")));
        }
        if y == LAST + 1 && m == 1 && (d >= 1 || clamp) {
            // OpenJDK indexes one past its sentinel. Reproduce the reported
            // exception without reading outside the packed table.
            return Err(date::Failure {
                kind: date::HIJRAH_BOUNDS,
                message: if release == 8 {
                    "3613"
                } else {
                    "Index 3613 out of bounds for length 3613"
                }
                .into(),
            });
        }
        if !(FIRST..=LAST).contains(&y) {
            return Err(invalid_date(format!(
                "Invalid Hijrah date, year: {y}, month: {m}"
            )));
        }
        let year = Year::new(y);
        let length = year.month_length(m);
        let day = if clamp { d.min(length) } else { d };
        if day < 1 || day > length {
            return Err(invalid_date(format!("Invalid Hijrah day of month: {day}")));
        }
        Ok(Self {
            year,
            month: m,
            day,
        })
    }
    fn at(epoch: i64) -> Result<Self, date::Failure> {
        check_epoch(epoch)?;
        // Cumulative extra days are less than one year. The estimate can
        // overshoot by at most one year, and likewise for the month.
        let mut year = Year::new((FIRST + (epoch - BASE) / 354).min(LAST));
        if epoch < year.start {
            year = Year::new(year.number - 1);
        }
        let n = epoch - year.start;
        let mut month = (n / 29 + 1).min(12);
        if n < year.before(month) {
            month -= 1;
        }
        Ok(Self {
            year,
            month,
            day: n - year.before(month) + 1,
        })
    }
    fn ordinal(self) -> i64 {
        self.year.before(self.month) + self.day
    }
    fn epoch(self) -> i64 {
        self.year.start + self.ordinal() - 1
    }
    fn months(self) -> i64 {
        self.year.number * 12 + self.month - 1
    }
    fn move_months(self, release: i32, n: i64) -> Result<Self, Failure> {
        let months = self.months().checked_add(n).ok_or_else(overflow)?;
        let year = months.div_euclid(12);
        if !(FIRST..=LAST).contains(&year) {
            return Err(invalid_date(format!("Invalid Hijrah year: {year}")).into());
        }
        Ok(Self::of(
            release,
            year,
            months.rem_euclid(12) + 1,
            self.day,
            true,
        )?)
    }
    fn get(self, field: Field) -> Result<i64, Failure> {
        use Field::*;
        Ok(match field {
            DayOfWeek => (self.epoch() + 3).rem_euclid(7) + 1,
            AlignedDayOfWeekInMonth => (self.day - 1) % 7 + 1,
            AlignedDayOfWeekInYear => (self.ordinal() - 1) % 7 + 1,
            DayOfMonth => self.day,
            DayOfYear => self.ordinal(),
            EpochDay => self.epoch(),
            AlignedWeekOfMonth => (self.day - 1) / 7 + 1,
            AlignedWeekOfYear => (self.ordinal() - 1) / 7 + 1,
            MonthOfYear => self.month,
            ProlepticMonth => self.months(),
            YearOfEra | Year => self.year.number,
            Era => 1,
            _ => return Err(unsupported("field", field.label())),
        })
    }
    fn with(self, release: i32, f: Field, n: i64) -> Result<i64, Failure> {
        use Field::*;
        let y = self.year.number;
        let m = self.month;
        let d = self.day;
        let cur = self.get(f)?;
        let limits = range(f).unwrap_or_else(|| f.range(release));
        if !limits.valid(n) {
            return Err(invalid_date(format!(
                "Invalid value for {} (valid values {limits}): {n}",
                f.label()
            ))
            .into());
        }
        let epoch = match f {
            DayOfWeek | AlignedDayOfWeekInMonth | AlignedDayOfWeekInYear => self.epoch() + n - cur,
            AlignedWeekOfMonth | AlignedWeekOfYear => self.epoch() + 7 * (n - cur),
            DayOfMonth => Self::of(release, y, m, n, true)?.epoch(),
            DayOfYear => self.year.start + n.min(self.year.length()) - 1,
            EpochDay => n,
            MonthOfYear => Self::of(release, y, n, d, true)?.epoch(),
            ProlepticMonth => self.move_months(release, n - cur)?.epoch(),
            Year | YearOfEra => Self::of(release, n, m, d, true)?.epoch(),
            Era => Self::of(release, 1 - y, m, d, true)?.epoch(),
            _ => return Err(unsupported("field", f.label())),
        };
        Ok(check_epoch(epoch)?)
    }
}

pub fn range(f: Field) -> Option<Range> {
    use Field::*;
    Some(match f {
        DayOfMonth => variable(1, 29, 30),
        DayOfYear => fixed(1, 355),
        AlignedWeekOfMonth => fixed(1, 5),
        Year | YearOfEra => fixed(FIRST, LAST),
        Era => fixed(1, 1),
        _ => return None,
    })
}
pub(super) fn year_start(year: i64) -> Option<i64> {
    (FIRST..=LAST)
        .contains(&year)
        .then(|| Year::new(year).start)
}

pub(super) fn week_period(day: i64) -> Option<super::week::Period> {
    let d = Date::at(day).ok()?;
    Some(super::week::Period {
        year: d.year.number,
        start: d.year.start,
        end: d.year.start + d.year.length(),
        month: day + 1 - d.day,
        month_length: d.year.month_length(d.month),
    })
}

pub fn ordinal(day: i64) -> Result<i64, date::Failure> {
    Ok(Date::at(day)?.ordinal())
}
pub fn parts(day: i64) -> Result<(i64, i64, i64), date::Failure> {
    let d = Date::at(day)?;
    Ok((d.year.number, d.month, d.day))
}
pub fn text(day: i64) -> Option<String> {
    let d = Date::at(day).ok()?;
    Some(format!(
        "{ID} AH {}-{:02}-{:02}",
        d.year.number, d.month, d.day
    ))
}

pub fn local(release: i32, op: i32, a: i64, b: i64, c: i64) -> Result<i64, date::Failure> {
    use date::*;
    match op {
        HIJRAH_OF => return Ok(Date::of(release, a, b, c, false)?.epoch()),
        HIJRAH_YEAR_DAY => {
            let y = Date::of(release, a, 1, 1, false)?.year;
            if b > y.length() {
                return Err(invalid_date(format!("Invalid dayOfYear: {b}")));
            }
            return check_epoch(y.start + i64::from((b as i32).wrapping_sub(1)));
        }
        HIJRAH_EPOCH => return check_epoch(i64::from(a as i32)),
        HIJRAH_LEAP => {
            return Ok(i64::from(
                (FIRST..=LAST).contains(&a) && Year::new(a).length() > 354,
            ));
        }
        _ => {}
    }
    let d = Date::at(a)?;
    Ok(match op {
        HIJRAH_MONTH_LENGTH => d.year.month_length(d.month),
        HIJRAH_LENGTH => d.year.length(),
        HIJRAH_HASH => (d.year.number << 11) + (d.month << 6) + d.day,
        HIJRAH_PERIOD => {
            let end = Date::at(b)?;
            let mut months = end.months() - d.months();
            let mut days = end.day - d.day;
            if months > 0 && days < 0 {
                months -= 1;
                days = b - d
                    .move_months(release, months)
                    .map_err(|e| invalid_date(e.message))?
                    .epoch();
            } else if months < 0 && days > 0 {
                months += 1;
                days -= end.year.month_length(end.month);
            }
            // Three signed components fit in 16 bits each over 301 years.
            ((months / 12) << 32) | ((months % 12 & 0xffff) << 16) | (days & 0xffff)
        }
        _ => unreachable!(),
    })
}

pub fn execute(release: i32, op: i32, ordinal: i32, args: [i64; 4]) -> Result<[i64; 4], Failure> {
    let d = Date::at(args[0])?;
    let n = args[2];
    let scalar = |v| [v, 0, 0, 0];
    let pair = |day| [day, ABSENT, 0, 0];
    if op <= FIELD_WITH {
        let f = Field::at(ordinal).expect("checked field");
        let v = d.get(f)?;
        return Ok(match op {
            FIELD_GET => scalar(v),
            FIELD_RANGE => {
                match f {
                    Field::DayOfMonth => fixed(1, d.year.month_length(d.month)),
                    Field::DayOfYear => fixed(1, d.year.length()),
                    _ => range(f).unwrap_or_else(|| f.range(release)),
                }
                .0
            }
            _ => pair(d.with(release, f, n)?),
        });
    }
    use Unit::*;
    let u = Unit::at(ordinal).expect("checked unit");
    let years = match u {
        Years => 1,
        Decades => 10,
        Centuries => 100,
        Millennia => 1000,
        Months | Days | Weeks | Eras => 0,
        _ => return Err(unsupported("unit", u.label())),
    };
    if op == UNIT_UNTIL {
        let end = Date::at(n)?;
        let months = ((end.months() - d.months()) * 32 + end.day - d.day) / 32;
        return Ok(scalar(match u {
            Days => n - args[0],
            Weeks => (n - args[0]) / 7,
            Eras => 0,
            Months => months,
            _ => months / (12 * years),
        }));
    }
    let n = if op == UNIT_MINUS {
        n.checked_neg().ok_or_else(overflow)?
    } else {
        n
    };
    let epoch = match u {
        Days | Weeks => {
            let delta = n
                .checked_mul(if u == Weeks { 7 } else { 1 })
                .ok_or_else(overflow)?;
            check_epoch(i64::from(args[0].wrapping_add(delta) as i32))?
        }
        Months => d.move_months(release, n)?.epoch(),
        Eras => d.with(release, Field::Era, n.checked_add(1).ok_or_else(overflow)?)?,
        _ => {
            let amount = n.checked_mul(years).ok_or_else(overflow)?;
            let year = d.year.number.checked_add(amount).ok_or_else(overflow)?;
            Date::of(release, year, d.month, d.day, true)?.epoch()
        }
    };
    Ok(pair(epoch))
}
