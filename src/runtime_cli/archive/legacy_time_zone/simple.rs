//! Recurring Java SimpleTimeZone rules. Transition times are milliseconds,
//! including 24:00, and need not be representable by an IANA offset.
use crate::runtime_cli::MutexExt;
use super::*;
use abi::simple as op;
use calendar::civil::{CUTOVER, civil, month_length, on_calendar, weekday};

#[derive(Clone, Default, PartialEq)]
struct Rule {
    mode: i32,
    month: i32,
    day: i32,
    weekday: i32,
    time: i32,
    clock: i32,
}

impl Rule {
    fn decode(side: &str, args: &[i32], constructor: bool) -> std::result::Result<Self, String> {
        let [month, mut day, mut dow, time, clock] = match *args {
            [m, d, t] => [m, d, 0, t, 0],
            [m, d, w, t] => [m, d, w, t, 0],
            [m, d, w, t, c] if constructor => [m, d, w, t, c],
            [m, d, w, t, after] => [
                m,
                if after != 0 { d } else { d.wrapping_neg() },
                w.wrapping_neg(),
                t,
                0,
            ],
            _ => return Err("Invalid rule".into()),
        };
        let mut mode = 0;
        if day != 0 {
            if !(0..12).contains(&month) {
                return Err(format!("Illegal {side} month {month}"));
            }
            if !(0..=DAY_MILLIS as i32).contains(&time) {
                return Err(format!("Illegal {side} time {time}"));
            }
            mode = match dow.cmp(&0) {
                std::cmp::Ordering::Equal => 1,
                std::cmp::Ordering::Greater => 2,
                std::cmp::Ordering::Less => {
                    dow = dow.wrapping_neg();
                    if day > 0 {
                        3
                    } else {
                        day = day.wrapping_neg();
                        4
                    }
                }
            };
            if !(0..=7).contains(&dow) {
                return Err(format!("Illegal {side} day of week {dow}"));
            }
            if mode == 2 {
                if !(-5..=5).contains(&day) {
                    return Err(format!("Illegal {side} day of week in month {day}"));
                }
            } else if !(1..=month_length(2001, i64::from(month) + 1, true))
                .contains(&i64::from(day))
            {
                return Err(format!("Illegal {side} day {day}"));
            }
        }
        Ok(Self {
            mode,
            month,
            day,
            weekday: dow,
            time,
            clock,
        })
    }

    fn instant(&self, year: i64, gregorian: bool, raw: i32, prior_dst: i32) -> i128 {
        let month = i64::from(self.month) + 1;
        let day = i64::from(self.day);
        let dow = i64::from(self.weekday);
        let first = on_calendar(year, month, 1, gregorian);
        let date = match self.mode {
            2 if day > 0 => first + (dow - weekday(first)).rem_euclid(7) + 7 * (day - 1),
            2 => {
                let last = first + month_length(year, month, gregorian) - 1;
                last - (weekday(last) - dow).rem_euclid(7) + 7 * (day + 1)
            }
            3 => first + day - 1 + (dow - weekday(first + day - 1)).rem_euclid(7),
            4 => first + day - 1 - (weekday(first + day - 1) - dow).rem_euclid(7),
            _ => first + day - 1,
        };
        let offset = match self.clock {
            2 => 0,                           // UTC
            0 => raw.wrapping_add(prior_dst), // wall time
            _ => raw,                         // standard time
        };
        i128::from(date) * i128::from(DAY_MILLIS) + i128::from(self.time.wrapping_sub(offset))
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct Simple {
    start: Rule,
    end: Rule,
    year: i32,
    savings: i32,
}

impl Simple {
    pub(super) fn savings(&self) -> i32 {
        if self.start.day != 0 && self.end.day != 0 {
            self.savings
        } else {
            0
        }
    }
    pub(super) fn same(&self, other: &Self) -> bool {
        self == other || (self.savings() == 0 && other.savings() == 0)
    }

    pub(super) fn daylight(&self, time: i64, raw: i32) -> i64 {
        if self.savings() == 0 {
            return 0;
        }
        let gregorian = time >= CUTOVER * DAY_MILLIS;
        let local = time.wrapping_add(i64::from(raw)).div_euclid(DAY_MILLIS);
        let year = civil(local, if gregorian { i64::MIN } else { i64::MAX }).0;
        if year < i64::from(self.year) {
            return 0;
        }
        let start = |year| self.start.instant(year, gregorian, raw, 0);
        let end = |year| self.end.instant(year, gregorian, raw, self.savings);
        let time = i128::from(time);
        let (mut from, mut until) = (start(year), end(year));
        if from > until {
            if time < until {
                from = start(year - 1);
            } else {
                until = end(year + 1);
            }
        }
        if (from..until).contains(&time) {
            i64::from(self.savings)
        } else {
            0
        }
    }

    fn set_savings(&mut self, value: i32) -> std::result::Result<(), String> {
        if value <= 0 {
            return Err(format!("Illegal daylight saving value: {value}"));
        }
        self.savings = value;
        Ok(())
    }
    fn update(&mut self, op: i32, args: &[i32]) -> std::result::Result<(), String> {
        match (op, args) {
            (op::INIT, _) if matches!(args.len(), 8 | 9 | 11) => {
                let width = if args.len() == 11 { 5 } else { 4 };
                self.start = Rule::decode("start", &args[..width], true)?;
                self.end = Rule::decode("end", &args[width..2 * width], true)?;
                if let Some(&value) = args.get(width * 2) {
                    self.set_savings(value)?;
                }
            }
            (op::START, _) => self.start = Rule::decode("start", args, false)?,
            (op::END, _) => self.end = Rule::decode("end", args, false)?,
            (op::YEAR, [year]) => self.year = *year,
            (op::SAVINGS, [value]) => self.set_savings(*value)?,
            _ => return Err("Invalid rule".into()),
        }
        Ok(())
    }

    pub(super) fn hash(&self, zone: &Rules, release: i64) -> i32 {
        let raw = zone.raw_offset();
        let values = [&self.start, &self.end]
            .into_iter()
            .flat_map(|r| [r.month, r.day, r.weekday, r.time]);
        // The selected 17 maintenance release includes the newer hash implementation.
        if !matches!(release, 17 | 25) {
            return values.fold(raw, |a, b| a ^ b);
        }
        let combine = |a: i32, b: i32| a.wrapping_mul(31).wrapping_add(b);
        let id = zone.id.iter().copied().map(i32::from).fold(0, combine);
        let base = combine(id, raw);
        if self.savings() == 0 {
            combine(base, 1237)
        } else {
            values.fold(combine(base, 1231), combine)
        }
    }

    fn description(&self, zone: &Rules) -> String {
        use std::fmt::Write;
        let mut text = format!(
            "[id={},offset={},dstSavings={},useDaylight={},startYear={}",
            String::from_utf16_lossy(&zone.id),
            zone.raw_offset(),
            self.savings,
            self.savings() != 0,
            self.year
        );
        for (s, r) in [("start", &self.start), ("end", &self.end)] {
            write!(
                text,
                ",{s}Mode={},{s}Month={},{s}Day={},{s}DayOfWeek={},{s}Time={},{s}TimeMode={}",
                r.mode, r.month, r.day, r.weekday, r.time, r.clock
            )
            .unwrap();
        }
        text.push(']');
        text
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::SimpleZoneNew.name(),
        |mut caller: Caller<'_, T>, input: GuestArray, raw: i32| {
            let mut rules = Rules::new("", TimeZone::UTC);
            rules.id = units(&mut caller, &input)?;
            rules.adjustment = raw;
            rules.simple = Some(Box::new(Simple {
                start: Rule::default(),
                end: Rule::default(),
                year: 0,
                savings: 3_600_000,
            }));
            ExternRef::new(&mut caller, Arc::new(Mutex::new(rules)))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::SimpleZoneRule.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         op: i32,
         array: GuestArray,
         chars: GuestArray|
         -> Result<Option<GuestArray>> {
            let count = array.len(&caller)?;
            wasmtime::ensure!(count <= 11, "invalid rule length");
            let mut args = [0; 11];
            for i in 0..count {
                args[i as usize] = array
                    .get(&mut caller, i)?
                    .i32()
                    .context("expected rule integers")?;
            }
            let state = state(&caller, &handle)?;
            let result = state
                .lock_unpoisoned()
                .simple
                .as_mut()
                .context("expected SimpleTimeZone")?
                .update(op, &args[..count as usize]);
            result
                .err()
                .map(|msg| char_array(&mut caller, &chars, msg.encode_utf16()))
                .transpose()
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::SimpleZoneText.name(),
        |mut caller: Caller<'_, T>, handle: Handle, chars: GuestArray| -> Result<GuestArray> {
            let state = state(&caller, &handle)?;
            let zone = state.lock_unpoisoned();
            let text = zone
                .simple
                .as_ref()
                .context("expected SimpleTimeZone")?
                .description(&zone);
            char_array(&mut caller, &chars, text.encode_utf16())
        },
    )?;
    Ok(())
}
