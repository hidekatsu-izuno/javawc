//! Calendar field establishment for legacy date parsing.

use crate::runtime_cli::MutexExt;
use super::*;

#[derive(Clone, Copy, Eq, PartialEq)]
#[repr(usize)]
pub(in crate::runtime_cli::archive) enum Field {
    Era = ERA,
    Year = YEAR,
    Month = MONTH,
    WeekOfYear = WEEK_OF_YEAR,
    WeekOfMonth = WEEK_OF_MONTH,
    Day = DAY_OF_MONTH,
    DayOfYear = DAY_OF_YEAR,
    Weekday = DAY_OF_WEEK,
    WeekdayInMonth = DAY_OF_WEEK_IN_MONTH,
    AmPm = AM_PM,
    Hour = HOUR,
    HourOfDay = HOUR_OF_DAY,
    Minute = MINUTE,
    Second = SECOND,
    Millisecond = MILLISECOND,
    RawOffset = ZONE_OFFSET,
    DstOffset = DST_OFFSET,
    WeekYear = FIELD_COUNT,
}

pub(in crate::runtime_cli::archive) type Fields = Vec<(Field, i64)>;

pub(in crate::runtime_cli::archive) fn century_start(
    zone: &date_format::DateZone,
    symbols: &date_format::Symbols,
) -> (i64, i64) {
    let now = Timestamp::now().as_millisecond();
    let mut calendar = Calendar::new(legacy_time_zone::shared(zone.clone()), symbols, 0, now);
    calendar.add(YEAR as i32, -80).expect("current century");
    let start = calendar.resolve().expect("date after adding years");
    (start, calendar.fields[YEAR])
}

pub(in crate::runtime_cli::archive) fn explicit_century<T>(
    caller: &Caller<'_, T>,
    handle: &Handle,
    time: i64,
) -> Result<i32> {
    let mut calendar = state(caller, handle)?.lock_unpoisoned();
    calendar.set_time(time);
    Ok(calendar.fields[YEAR] as i32)
}

pub(in crate::runtime_cli::archive) fn zone_id<T>(
    caller: &Caller<'_, T>,
    handle: &Handle,
    release: i32,
) -> Result<Option<&'static str>> {
    let calendar = state(caller, handle)?.lock_unpoisoned();
    let current = calendar.zone.lock_unpoisoned();
    Ok(legacy_time_zone::named_id(current.id(), release))
}

pub(in crate::runtime_cli::archive) fn same_zone<T>(
    caller: &Caller<'_, T>,
    handle: &Handle,
    id: &str,
) -> Result<bool> {
    let calendar = state(caller, handle)?.lock_unpoisoned();
    let current = calendar.zone.lock_unpoisoned();
    Ok(current.same_zone(&legacy_time_zone::lookup(id)))
}

pub(in crate::runtime_cli::archive) fn establish<T>(
    caller: &Caller<'_, T>,
    handle: &Handle,
    fields: &Fields,
    zone: Option<&str>,
    ambiguous_year: Option<Field>,
    century_start: i64,
) -> Result<CalendarResult<i64>> {
    let mut calendar = state(caller, handle)?.lock_unpoisoned();
    let old_zone = zone.map(|id| {
        std::mem::replace(
            &mut calendar.zone,
            std::sync::Arc::new(Mutex::new(legacy_time_zone::lookup(id))),
        )
    });
    let result = resolve_date(&mut calendar, fields, ambiguous_year, century_start);
    if let Some(old_zone) = old_zone {
        // The guest installs its TimeZone object, which owns the replacement native rules.
        calendar.zone = old_zone;
    }
    Ok(result)
}

pub(in crate::runtime_cli::archive) fn establish_date(
    default_zone: &date_format::DateZone,
    symbols: &date_format::Symbols,
    fields: &Fields,
    zone: Option<&str>,
    ambiguous_year: Option<Field>,
    century_start: i64,
) -> CalendarResult<i64> {
    let zone = match zone {
        Some(id) => std::sync::Arc::new(Mutex::new(legacy_time_zone::lookup(id))),
        None => legacy_time_zone::shared(default_zone.clone()),
    };
    let mut calendar = Calendar::empty(zone, symbols.first_day, symbols.min_days);
    resolve_date(&mut calendar, fields, ambiguous_year, century_start)
}

fn resolve_date(
    calendar: &mut Calendar,
    fields: &Fields,
    ambiguous_year: Option<Field>,
    century_start: i64,
) -> CalendarResult<i64> {
    let result = establish_fields(calendar, fields, None);
    if let Some(field) = ambiguous_year
        && result.is_ok_and(|time| time < century_start)
    {
        return establish_fields(calendar, fields, Some(field));
    }
    result
}

fn establish_fields(
    calendar: &mut Calendar,
    fields: &Fields,
    advance_century: Option<Field>,
) -> CalendarResult<i64> {
    calendar.operation(abi::CLEAR, 0, 0)?;
    let week_year = fields
        .iter()
        .rposition(|&(field, _)| field == Field::WeekYear);
    let year = fields.iter().rposition(|&(field, _)| field == Field::Year);
    let week_date = week_year > year;
    for &(field, value) in fields {
        if field != Field::WeekYear {
            calendar.set(
                field as usize,
                value
                    + if advance_century == Some(field) {
                        100
                    } else {
                        0
                    },
            );
        }
    }
    if week_date {
        let (_, year) = fields[week_year.expect("week date")];
        let year = year
            + if advance_century == Some(Field::WeekYear) {
                100
            } else {
                0
            };
        let week = calendar.value(WEEK_OF_YEAR, 1);
        let weekday = calendar.value(DAY_OF_WEEK, calendar.first_day);
        let (week, weekday) = if calendar.lenient {
            let day = weekday - 1;
            (week + day.div_euclid(7), day.rem_euclid(7) + 1)
        } else {
            (week, weekday)
        };
        calendar.set_week_date(year, weekday << 32 | (week & 0xffff_ffff))?;
    }
    calendar.resolve()
}
