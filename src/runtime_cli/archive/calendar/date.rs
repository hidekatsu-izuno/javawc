//! Legacy Date components use years relative to 1900 and zero-based months.
use super::super::http::{GuestArray, char_array};
use super::*;

const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

// Immutable snapshots let a cloned Date continue a chain of setters independently.
// Keep the input fields until a getter commits the normalized instant.
#[derive(Clone)]
struct Pending {
    parts: [i32; 6],
    millis: i64,
    zone: legacy_time_zone::Shared,
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::DateCompose.name(),
        move |mut caller: Caller<'_, T>,
              year: i32,
              month: i32,
              day: i32,
              hour: i32,
              minute: i32,
              second: i32,
              utc: i32| {
            let mut cal = legacy_default_calendar(runtime(caller.data_mut()));
            if utc != 0 {
                cal.set(ZONE_OFFSET, 0);
                cal.set(DST_OFFSET, 0);
            }
            compose(cal, [year, month, day, hour, minute, second], 0)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DateComponent.name(),
        move |mut caller: Caller<'_, T>, instant: i64, index: i32| -> Result<i32> {
            let cal = legacy_default_calendar(runtime(caller.data_mut()));
            let fields = cal.fields_at(instant, [None; 2]);
            Ok(match index {
                6 => (fields[DAY_OF_WEEK] - 1) as i32,
                7 => (-(fields[ZONE_OFFSET] + fields[DST_OFFSET]) / MINUTE_MILLIS) as i32,
                0..=5 => parts(fields)[index as usize],
                _ => return Err(wasmtime::format_err!("invalid Date component")),
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DateUpdate.name(),
        move |mut caller: Caller<'_, T>,
              instant: i64,
              previous: Option<Handle>,
              index: i32,
              value: i32|
              -> Result<(i64, Handle)> {
            let mut pending = if let Some(handle) = previous {
                handle
                    .data(&caller)?
                    .and_then(|data| data.downcast_ref::<Pending>())
                    .context("invalid Date components")?
                    .clone()
            } else {
                let cal = legacy_default_calendar(runtime(caller.data_mut()));
                let fields = cal.fields_at(instant, [None; 2]);
                Pending {
                    parts: parts(fields),
                    millis: fields[MILLISECOND],
                    zone: cal.zone,
                }
            };
            *pending
                .parts
                .get_mut(index as usize)
                .context("invalid Date field")? = value;
            let time = compose(
                Calendar::empty(pending.zone.clone(), 1, 1),
                pending.parts,
                pending.millis,
            )?;
            Ok((time, ExternRef::new(&mut caller, pending)?))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DateGmt.name(),
        |mut caller: Caller<'_, T>, template: GuestArray, instant: i64| {
            let (year, month, day) = civil(instant.div_euclid(DAY), civil::CUTOVER);
            let secs = instant.rem_euclid(DAY) / 1000;
            let name = MONTH_NAMES[month as usize - 1];
            let text = format!(
                "{day} {name} {year} {:02}:{:02}:{:02} GMT",
                secs / 3600,
                secs / 60 % 60,
                secs % 60
            );
            char_array(&mut caller, &template, text.encode_utf16())
        },
    )?;
    Ok(())
}

fn parts(fields: [i64; FIELD_COUNT]) -> [i32; 6] {
    let year = if fields[ERA] == 0 {
        1 - fields[YEAR]
    } else {
        fields[YEAR]
    };
    [
        year - 1900,
        fields[MONTH],
        fields[DAY_OF_MONTH],
        fields[HOUR_OF_DAY],
        fields[MINUTE],
        fields[SECOND],
    ]
    .map(|n| n as i32)
}

fn compose(mut cal: Calendar, parts: [i32; 6], millis: i64) -> Result<i64> {
    let [year, month, day, hour, minute, second] = parts;
    let year = year.wrapping_add(1900).wrapping_add(month.div_euclid(12));
    cal.set(MILLISECOND, millis);
    resolve_parts(
        cal,
        [year, month.rem_euclid(12) + 1, day, hour, minute, second],
    )
}
