//! Archive imports for immutable proleptic Gregorian dates.

use javawc::wasm::archive_runtime::{Import, MODULE, local_date as abi};
use wasmtime::{Caller, Linker, Result};

use super::{
    Runtime, date_format,
    http::{GuestArray, char_array, units},
};

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::WeekYearDays.name(),
        |first, minimum, weekday, length, week, dow| {
            javawc::wasm::archive_runtime::chrono::week::year_days(
                first, minimum, weekday, length, week, dow,
            )
            .ok_or_else(|| wasmtime::Error::msg("invalid week definition"))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::WeekProviderOp.name(),
        |operation, field, first, minimum, weekday, year, day, low, high| {
            javawc::wasm::archive_runtime::chrono::week::provider_step(
                operation, field, first, minimum, weekday, year, day, low, high,
            )
            .ok_or_else(|| wasmtime::Error::msg("invalid provider week field"))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::WeekFieldOp.name(),
        |operation, field, day, first, minimum, value| {
            javawc::wasm::archive_runtime::chrono::week::execute(
                operation, field, day, first, minimum, value,
            )
            .ok_or_else(|| wasmtime::Error::msg("invalid week field operation"))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DatesUntil.name(),
        |mut caller: Caller<'_, T>,
         start: i64,
         end: i64,
         months: i64,
         days: i64,
         template: GuestArray|
         -> Result<(i64, Option<GuestArray>)> {
            match abi::dates_until(start, end, months, days) {
                Ok(size) => Ok((size, None)),
                Err(message) => Ok((
                    0,
                    Some(char_array(&mut caller, &template, message.encode_utf16())?),
                )),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::PeriodBetween.name(),
        |start: i64, end: i64| {
            abi::period_between(start, end)
                .ok_or_else(|| wasmtime::Error::msg("invalid Java epoch day"))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::LocalDateOp.name(),
        move |mut caller: Caller<'_, T>, release: i32, operation: i32, a: i64, b: i64, c: i64| {
            let result = if operation == abi::NOW {
                let zone = date_format::default_zone(runtime(caller.data_mut()));
                let now = zone.zone.to_datetime(jiff::Timestamp::now());
                let date = now.date();
                abi::of(
                    i64::from(date.year()),
                    i64::from(date.month()),
                    i64::from(date.day()),
                )
            } else {
                abi::execute(release, operation, a, b, c)
            };
            result.map_or_else(|error| (0, error.kind), |day| (day, 0))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::LocalDateMessage.name(),
        |mut caller: Caller<'_, T>,
         release: i32,
         operation: i32,
         a: i64,
         b: i64,
         c: i64,
         template: GuestArray|
         -> Result<GuestArray> {
            let failure =
                abi::execute(release, operation, a, b, c).expect_err("failed LocalDate operation");
            char_array(&mut caller, &template, failure.message.encode_utf16())
        },
    )?;
    for (parse, format, kind) in [
        (
            Import::StrictYearParse,
            Import::YearFormat,
            abi::Iso::StrictYear,
        ),
        (Import::YearParse, Import::YearFormat, abi::Iso::Year),
        (
            Import::MonthDayParse,
            Import::MonthDayFormat,
            abi::Iso::MonthDay,
        ),
        (
            Import::LocalDateParse,
            Import::LocalDateFormat,
            abi::Iso::Date,
        ),
        (
            Import::YearMonthParse,
            Import::YearMonthFormat,
            abi::Iso::YearMonth,
        ),
    ] {
        linker.func_wrap(
            MODULE,
            parse.name(),
            move |mut caller: Caller<'_, T>,
                  input: GuestArray|
                  -> Result<(i64, i32, Option<GuestArray>, Option<GuestArray>)> {
                let text = units(&mut caller, &input)?;
                match abi::parse_iso(&text, kind) {
                    Ok(day) => Ok((day, -1, None, None)),
                    Err(failure) => {
                        let message = char_array(&mut caller, &input, failure.message)?;
                        let cause = failure
                            .cause
                            .map(|cause| char_array(&mut caller, &input, cause.encode_utf16()))
                            .transpose()?;
                        Ok((0, failure.index, Some(message), cause))
                    }
                }
            },
        )?;
        if kind == abi::Iso::StrictYear {
            continue;
        }
        linker.func_wrap(
            MODULE,
            format.name(),
            move |mut caller: Caller<'_, T>,
                  day: i64,
                  template: GuestArray|
                  -> Result<GuestArray> {
                let text = abi::format_iso(day, kind);
                char_array(&mut caller, &template, text.encode_utf16())
            },
        )?;
    }
    Ok(())
}
