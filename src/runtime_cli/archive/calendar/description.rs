//! Render the current state without calling complete() or resolving dates.
use crate::runtime_cli::MutexExt;
use super::super::http::{GuestArray, char_array, units};
use super::*;
use std::fmt::Write;

const FIELDS: [&str; FIELD_COUNT] = [
    "ERA",
    "YEAR",
    "MONTH",
    "WEEK_OF_YEAR",
    "WEEK_OF_MONTH",
    "DAY_OF_MONTH",
    "DAY_OF_YEAR",
    "DAY_OF_WEEK",
    "DAY_OF_WEEK_IN_MONTH",
    "AM_PM",
    "HOUR",
    "HOUR_OF_DAY",
    "MINUTE",
    "SECOND",
    "MILLISECOND",
    "ZONE_OFFSET",
    "DST_OFFSET",
];

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::CalendarText.name(),
        |mut caller: Caller<'_, T>, handle: Handle, class: GuestArray, zone: GuestArray| {
            let mut result = units(&mut caller, &class)?;
            let zone = units(&mut caller, &zone)?;
            {
                let c = state(&caller, &handle)?.lock_unpoisoned();
                let time = c.time.map_or_else(|| "?".to_owned(), |t| t.to_string());
                let header = format!(
                    "[time={time},areFieldsSet={},areAllFieldsSet={},lenient={},zone=",
                    c.partial || c.complete,
                    c.all_fields || c.complete,
                    c.lenient
                );
                result.extend(header.encode_utf16());
                result.extend(zone);
                let mut text = format!(
                    ",firstDayOfWeek={},minimalDaysInFirstWeek={}",
                    c.first_day, c.min_days
                );
                for (index, name) in FIELDS.iter().enumerate() {
                    write!(text, ",{name}=")?;
                    if c.stamps[index] == 0 {
                        text.push('?');
                    } else {
                        write!(text, "{}", c.display_field(index))?;
                    }
                }
                text.push(']');
                result.extend(text.encode_utf16());
            }
            char_array(&mut caller, &class, result)
        },
    )?;
    Ok(())
}
