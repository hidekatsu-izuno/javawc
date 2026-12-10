//! Compact arithmetic for standard fields and units on Wasm GC local temporals.

use javawc::wasm::archive_runtime::{Import, MODULE, chrono as abi, local_date};
use wasmtime::{Caller, Linker, Result};

use super::http::{GuestArray, char_array};

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ChronoOp.name(),
        |mut caller: Caller<'_, T>,
         release: i32,
         operation: i32,
         ordinal: i32,
         day: i64,
         time: i64,
         argument: i64,
         other_time: i64,
         template: GuestArray|
         -> Result<(i64, i64, i64, i64, i32, Option<GuestArray>)> {
            let valid = match operation {
                abi::FIELD_GET..=abi::FIELD_WITH => abi::Field::at(ordinal).is_some(),
                abi::UNIT_PLUS..=abi::UNIT_UNTIL => abi::Unit::at(ordinal).is_some(),
                _ => false,
            };
            let valid_day = |day| {
                day == abi::ABSENT || (local_date::MIN_DAY..=local_date::MAX_DAY).contains(&day)
            };
            let valid_time = |time| time == abi::ABSENT || (0..abi::NANOS_PER_DAY).contains(&time);
            if !valid
                || !valid_day(day)
                || !valid_time(time)
                || (day == abi::ABSENT && time == abi::ABSENT)
                || (operation == abi::UNIT_UNTIL
                    && (!valid_day(argument)
                        || !valid_time(other_time)
                        || (day == abi::ABSENT) != (argument == abi::ABSENT)
                        || (time == abi::ABSENT) != (other_time == abi::ABSENT)))
            {
                return Err(wasmtime::Error::msg("invalid local temporal operation"));
            }
            match abi::execute(
                release,
                operation,
                ordinal,
                [day, time, argument, other_time],
            ) {
                Ok([a, b, c, d]) => Ok((a, b, c, d, 0, None)),
                Err(error) => Ok((
                    0,
                    0,
                    0,
                    0,
                    error.status,
                    Some(char_array(
                        &mut caller,
                        &template,
                        error.message.encode_utf16(),
                    )?),
                )),
            }
        },
    )?;
    Ok(())
}
