//! SQL escape literals use the legacy Java calendar and the active default time zone.

mod parse;

use javawc::wasm::archive_runtime::{Import, MODULE, sql_date_time as abi};
use wasmtime::{Caller, Linker, Result};

use super::{
    Runtime, calendar,
    http::{GuestArray, char_array, units},
};

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::SqlDateTimeCompose.name(),
        move |mut caller: Caller<'_, T>,
              year: i32,
              month: i32,
              day: i32,
              hour: i32,
              minute: i32,
              second: i32| {
            calendar::legacy_date_millis(
                runtime(caller.data_mut()),
                [year, month, day, hour, minute, second],
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::SqlDateTimeParts.name(),
        move |mut caller: Caller<'_, T>, millis: i64| {
            let [year, month, day, hour, minute, second] =
                calendar::legacy_date_parts(runtime(caller.data_mut()), millis);
            (year, month, day, hour, minute, second)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::SqlDateTimeText.name(),
        move |mut caller: Caller<'_, T>,
              template: GuestArray,
              millis: i64,
              nanos: i32,
              kind: i32| {
            let fields = calendar::legacy_date_parts(runtime(caller.data_mut()), millis);
            char_array(
                &mut caller,
                &template,
                render(fields, nanos, kind).encode_utf16(),
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::SqlDateTimeParse.name(),
        move |mut caller: Caller<'_, T>, input: GuestArray, kind: i32, release: i32| {
            let text = units(&mut caller, &input)?;
            match parse::value(&text, kind, release) {
                Ok((fields, nanos)) => {
                    let time = calendar::legacy_date_millis(runtime(caller.data_mut()), fields)?;
                    Ok((time, nanos, 0, None))
                }
                Err(parse::Error::Format) => Ok((0, 0, abi::BAD_FORMAT, None)),
                Err(parse::Error::Number(message)) => {
                    let detail = char_array(&mut caller, &input, message)?;
                    Ok((0, 0, abi::BAD_NUMBER, Some(detail)))
                }
            }
        },
    )?;
    Ok(())
}

fn render([year, month, day, hour, minute, second]: [i32; 6], nanos: i32, kind: i32) -> String {
    if kind == abi::TIME {
        return format!("{hour:02}:{minute:02}:{second:02}");
    }
    let digits = if kind == abi::DATE {
        4
    } else {
        year.max(0).to_string().len().max(4)
    };
    let mut year = year;
    let mut output = vec![b'0'; digits];
    for position in output.iter_mut().rev() {
        *position = (i32::from(b'0') + year % 10) as u8;
        year /= 10;
    }
    let year = std::str::from_utf8(&output).expect("SQL year contains decimal characters");
    if kind == abi::DATE {
        return format!("{year}-{month:02}-{day:02}");
    }
    let fraction = format!("{nanos:09}");
    let fraction = if nanos == 0 {
        "0"
    } else {
        fraction.trim_end_matches('0')
    };
    format!("{year}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{fraction}")
}
