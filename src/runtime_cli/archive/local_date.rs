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
    linker.func_wrap(
        MODULE,
        Import::LocalDateParse.name(),
        |mut caller: Caller<'_, T>,
         input: GuestArray|
         -> Result<(i64, i32, Option<GuestArray>, Option<GuestArray>)> {
            match abi::parse(&units(&mut caller, &input)?) {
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
    linker.func_wrap(
        MODULE,
        Import::LocalDateFormat.name(),
        |mut caller: Caller<'_, T>, day: i64, template: GuestArray| -> Result<GuestArray> {
            char_array(&mut caller, &template, abi::format(day).encode_utf16())
        },
    )?;
    Ok(())
}
