//! Builder parameters survive build(). Each result owns a fresh Calendar.
use super::super::http::{GuestArray, units};
use super::*;
use abi::builder as op;

const WEEK_YEAR: usize = FIELD_COUNT;
const ERAS: [(i64, i64, i64); 5] = [
    (1868, 1, 1),
    (1912, 7, 30),
    (1926, 12, 25),
    (1989, 1, 8),
    (2019, 5, 1),
];

#[derive(Default)]
struct Builder {
    instant: Option<i64>,
    // Only the last assignment of each field participates in stamp order.
    fields: Option<Vec<(usize, i64)>>,
    strict: bool,
    week: Option<(i64, i64)>,
    kind: Option<i32>,
}

fn kind(id: &str) -> CalendarResult<i32> {
    match id {
        "gregory" | "gregorian" => Ok(op::GREGORY),
        "iso8601" => Ok(op::ISO),
        "buddhist" => Ok(op::BUDDHIST),
        "japanese" => Ok(op::JAPANESE),
        _ => Err(op::BAD_TYPE),
    }
}

impl Builder {
    fn set(&mut self, operation: i32, value: i64, pairs: &[i32]) -> CalendarResult<()> {
        match operation {
            op::INSTANT => {
                if self.fields.is_some() {
                    return Err(op::HAS_FIELDS);
                }
                self.instant = Some(value);
            }
            op::WEEK => {
                let first = value >> 32;
                let min = i64::from(value as i32);
                if !(1..=7).contains(&first) || !(1..=7).contains(&min) {
                    return Err(op::BAD_ARGUMENT);
                }
                self.week = Some((first, min));
            }
            op::LENIENT => self.strict = value == 0,
            op::TYPE => {
                if self.kind.is_some_and(|previous| previous != value as i32) {
                    return Err(op::OVERRIDE);
                }
                self.kind = Some(value as i32);
            }
            op::SINGLE | op::FIELDS | op::WEEK_DATE => {
                if pairs.len() % 2 != 0 {
                    return Err(op::BAD_ARGUMENT);
                }
                if operation == op::SINGLE
                    && pairs.first().is_none_or(|&n| n as usize >= FIELD_COUNT)
                {
                    return Err(op::BAD_FIELD);
                }
                if operation == op::WEEK_DATE {
                    self.instant = None;
                } else if self.instant.is_some() {
                    return Err(op::HAS_INSTANT);
                }
                let fields = self.fields.get_or_insert_with(Vec::new);
                for pair in pairs.chunks_exact(2) {
                    let index = pair[0] as usize;
                    if index >= FIELD_COUNT && !(operation == op::WEEK_DATE && index == WEEK_YEAR) {
                        return Err(op::BAD_FIELD);
                    }
                    fields.retain(|&(i, _)| i != index);
                    fields.push((index, i64::from(pair[1])));
                }
            }
            _ => return Err(op::BAD_ARGUMENT),
        }
        Ok(())
    }

    fn apply(&mut self, calendar: &mut Calendar, default_type: &str) -> CalendarResult<i32> {
        let kind = match self.kind {
            Some(k) => k,
            None => *self.kind.insert(kind(default_type)?),
        };
        if kind == op::ISO {
            calendar.cutover = i64::MIN;
            self.week = Some((2, 4));
        } else {
            calendar.kind = kind;
            if kind == op::JAPANESE {
                calendar.cutover = i64::MIN;
            }
        }
        calendar.lenient = !self.strict;
        if let Some((first, min)) = self.week {
            calendar.first_day = first;
            calendar.min_days = min;
        }
        if let Some(time) = self.instant {
            calendar.set_time(time);
        } else if let Some(fields) = &self.fields {
            let mut week_year = None;
            let era = fields.iter().find(|p| p.0 == ERA).map(|p| p.1);
            for &(field, value) in fields {
                if field == WEEK_YEAR {
                    week_year = Some(value);
                    continue;
                }
                if field == YEAR {
                    week_year = None;
                }
                if kind == op::JAPANESE && field == ERA {
                    continue;
                }
                if kind == op::JAPANESE && field == YEAR {
                    let start = era_start(era.unwrap_or(ERAS.len() as i64))?;
                    calendar.set(YEAR, start + value - 1);
                } else {
                    calendar.set_public(field, value)?;
                }
            }
            if let Some(year) = week_year {
                if kind == op::JAPANESE {
                    return Err(op::UNSUPPORTED_WEEK);
                }
                let week = calendar.value(WEEK_OF_YEAR, 1);
                let day = calendar.value(DAY_OF_WEEK, calendar.first_day);
                calendar.set_week_date(year, (day << 32) | i64::from(week as u32))?;
            }
            calendar.complete()?;
        }
        Ok(calendar.kind)
    }
}

fn era_start(era: i64) -> CalendarResult<i64> {
    if era == 0 {
        return Ok(1);
    }
    ERAS.get((era - 1) as usize)
        .map(|e| e.0)
        .ok_or(abi::INVALID_DATE)
}

impl Calendar {
    pub(super) fn display_field(&self, field: usize) -> i64 {
        match (self.kind, field) {
            (op::BUDDHIST, YEAR) => self.fields[YEAR] + 543,
            (op::JAPANESE, ERA | YEAR) => {
                let date = (
                    self.fields[YEAR],
                    self.fields[MONTH] + 1,
                    self.fields[DAY_OF_MONTH],
                );
                let era = ERAS.partition_point(|&start| start <= date) as i64;
                if field == ERA {
                    era
                } else {
                    date.0 - era_start(era).unwrap() + 1
                }
            }
            _ => self.fields[field],
        }
    }

    pub(super) fn set_public(&mut self, field: usize, value: i64) -> CalendarResult<()> {
        match (self.kind, field) {
            (op::BUDDHIST, YEAR) => self.set(YEAR, value - 543),
            (op::JAPANESE, YEAR) => self.set(YEAR, era_start(self.display_field(ERA))? + value - 1),
            (op::JAPANESE, ERA) => self.set(YEAR, era_start(value)? + self.display_field(YEAR) - 1),
            _ => self.set(field, value),
        }
        Ok(())
    }
}

fn builder<'a, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a Mutex<Builder>> {
    handle
        .data(caller)?
        .and_then(|v| v.downcast_ref())
        .context("invalid Calendar.Builder handle")
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::CalendarBuilderNew.name(),
        |mut caller: Caller<'_, T>| ExternRef::new(&mut caller, Mutex::new(Builder::default())),
    )?;
    linker.func_wrap(
        MODULE,
        Import::CalendarBuilderSet.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         operation: i32,
         mut value: i64,
         data: Option<GuestArray>|
         -> Result<i32> {
            let mut pairs = Vec::new();
            if let Some(data) = data {
                if operation == op::TYPE {
                    let name = String::from_utf16_lossy(&units(&mut caller, &data)?);
                    let Ok(k) = kind(&name) else {
                        return Ok(op::BAD_TYPE);
                    };
                    value = i64::from(k);
                } else {
                    for i in 0..data.len(&caller)? {
                        pairs.push(data.get(&mut caller, i)?.i32().context("expected int[]")?);
                    }
                }
            }
            Ok(builder(&caller, &handle)?
                .lock()
                .unwrap()
                .set(operation, value, &pairs)
                .err()
                .unwrap_or(abi::OK))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CalendarBuilderApply.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         target: Handle,
         location: Rooted<StructRef>|
         -> Result<i32> {
            let [language, _, country, _] = locale::decimal_locale(&mut caller, &location)?;
            let default = if language == "th" && country == "TH" {
                "buddhist"
            } else {
                "gregory"
            };
            let extension = locale::calendar_type(&mut caller, &location)?;
            let mut calendar = state(&caller, &target)?.lock().unwrap();
            let result = builder(&caller, &handle)?
                .lock()
                .unwrap()
                .apply(&mut calendar, extension.as_deref().unwrap_or(default));
            Ok(result.unwrap_or_else(|status| if status < 0 { status } else { op::BAD_ARGUMENT }))
        },
    )?;
    Ok(())
}
