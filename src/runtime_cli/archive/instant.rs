use std::{
    fmt::Write as _,
    time::{SystemTime, UNIX_EPOCH},
};

use javawc::wasm::archive_runtime::{Import, MODULE, instant::*};
use wasmtime::{Caller, Linker, Result, ensure};

use super::http::{GuestArray, char_array, units};

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::DurationFormat.name(),
        |mut caller: Caller<'_, T>, anchor: GuestArray, seconds: i64, nanos: i32, release: i32| {
            ensure!(
                (0..1_000_000_000).contains(&nanos),
                "invalid Duration nanoseconds"
            );
            let text = format_duration(seconds, nanos, release);
            char_array(&mut caller, &anchor, text.encode_utf16())
        },
    )?;
    linker.func_wrap(MODULE, Import::InstantNow.name(), |release: i32| {
        let (seconds, nanos) = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(duration) => (
                duration.as_secs() as i64,
                i64::from(duration.subsec_nanos()),
            ),
            Err(error) => {
                let duration = error.duration();
                (
                    -(duration.as_secs() as i64),
                    -i64::from(duration.subsec_nanos()),
                )
            }
        };
        let seconds = seconds + nanos.div_euclid(NANOS_PER_SECOND);
        let mut nanos = nanos.rem_euclid(NANOS_PER_SECOND) as i32;
        if release == 8 {
            nanos -= nanos % 1_000_000;
        }
        (seconds, nanos)
    })?;
    linker.func_wrap(
        MODULE,
        Import::InstantMath.name(),
        |operation: i32, seconds: i64, nanos: i32, amount: i64, unit: i32| {
            ensure!(
                matches!(operation, NORMALIZE | ADD | SUBTRACT),
                "invalid Instant operation"
            );
            ensure!(
                matches!(unit, SECONDS | MILLIS | NANOS),
                "invalid Instant unit"
            );
            let result = if operation == NORMALIZE {
                Instant::normalize(seconds, amount)
            } else {
                Instant { seconds, nanos }.shift(operation, amount, unit)
            };
            Ok(match result {
                Ok(value) => (OK, value.seconds, value.nanos),
                Err(error) => (error.status(), 0, 0),
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::InstantEpochMilli.name(),
        |seconds: i64, nanos: i32| match (Instant { seconds, nanos }).epoch_milli() {
            Ok(millis) => (OK, millis),
            Err(error) => (error.status(), 0),
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::InstantParse.name(),
        |mut caller: Caller<'_, T>, input: GuestArray, release: i32| {
            let text = units(&mut caller, &input)?;
            match parse(&text, release) {
                Ok(value) => Ok((value.seconds, value.nanos, -1, 0, None, None)),
                Err(error) => {
                    let (message, cause) = parse_message(&text, &error, release);
                    let message = char_array(&mut caller, &input, message)?;
                    let (kind, cause) = if let Some((kind, cause)) = cause {
                        (
                            kind,
                            Some(char_array(&mut caller, &input, cause.encode_utf16())?),
                        )
                    } else {
                        (0, None)
                    };
                    Ok((0, 0, error.index as i32, kind, Some(message), cause))
                }
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::InstantFormat.name(),
        |mut caller: Caller<'_, T>, anchor: GuestArray, seconds: i64, nanos: i32| {
            let text = Instant { seconds, nanos }.format();
            char_array(&mut caller, &anchor, text.encode_utf16())
        },
    )?;
    Ok(())
}

fn format_duration(seconds: i64, nanos: i32, release: i32) -> String {
    let negative_fraction = seconds < 0 && nanos != 0;
    let effective = seconds + i64::from(negative_fraction && release > 8);
    let mut rest = effective % 60;
    let hours = effective / 3600;
    let minutes = effective % 3600 / 60;
    let mut result = String::from("PT");
    if hours != 0 {
        let _ = write!(result, "{hours}H");
    }
    if minutes != 0 {
        let _ = write!(result, "{minutes}M");
    }
    if rest == 0 && nanos == 0 && result.len() > 2 {
        return result;
    }
    let negative_fraction = negative_fraction && (release > 8 || rest < 0);
    if negative_fraction && release == 8 {
        rest += 1;
    }
    if negative_fraction && rest == 0 {
        result.push('-');
    }
    let _ = write!(result, "{rest}");
    if nanos != 0 {
        let fraction = if negative_fraction {
            1_000_000_000 - nanos
        } else {
            nanos
        };
        result.push('.');
        result.push_str(format!("{fraction:09}").trim_end_matches('0'));
    }
    result.push('S');
    result
}

fn parse_message(
    text: &[u16],
    error: &ParseError,
    release: i32,
) -> (Vec<u16>, Option<(i32, String)>) {
    let mut message: Vec<_> = "Text '".encode_utf16().collect();
    message.extend(text.iter().take(64));
    if text.len() > 64 {
        message.extend("...".encode_utf16());
    }
    message.extend("' could not be parsed".encode_utf16());
    let mut cause = None;
    match error.kind {
        ParseErrorKind::Syntax => {
            message.extend(format!(" at index {}", error.index).encode_utf16())
        }
        ParseErrorKind::Trailing => {
            message.extend(format!(", unparsed text found at index {}", error.index).encode_utf16())
        }
        ParseErrorKind::OffsetRange => {
            cause = Some((
                PARSED_OFFSET_RANGE,
                "Value out of range: Hour[0-23], Minute[0-59], Second[0-59]".into(),
            ))
        }
        ParseErrorKind::Range(value) => {
            cause = Some((PARSED_INSTANT_RANGE, unresolved(value, release)))
        }
    }
    if let Some((_, cause)) = &cause {
        message.extend(": ".encode_utf16());
        message.extend(cause.encode_utf16());
    }
    (message, cause)
}

fn unresolved(value: Instant, release: i32) -> String {
    let fields = [
        ("InstantSeconds", value.seconds),
        ("NanoOfSecond", i64::from(value.nanos)),
        ("MicroOfSecond", i64::from(value.nanos / 1_000)),
        ("MilliOfSecond", i64::from(value.nanos / 1_000_000)),
    ];
    // Keep the field order used by typical OpenJDK builds for these releases.
    let order = match release {
        8 => [0, 2, 1, 3],
        11 => [0, 2, 3, 1],
        17 | 21 => [0, 1, 3, 2],
        _ => [1, 0, 3, 2],
    };
    let fields = order.map(|index| {
        let (name, value) = fields[index];
        format!("{name}={value}")
    });
    format!(
        "Unable to obtain Instant from TemporalAccessor: {{{}}},ISO of type java.time.format.Parsed",
        fields.join(", ")
    )
}
