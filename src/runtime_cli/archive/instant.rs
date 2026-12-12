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
        Import::DurationScale.name(),
        |seconds: i64, nanos: i32, amount: i64| {
            // Multiply the two components separately so both products fit i128.
            let fraction = i128::from(nanos) * i128::from(amount);
            let seconds =
                i128::from(seconds) * i128::from(amount) + fraction.div_euclid(1_000_000_000);
            match i64::try_from(seconds) {
                Ok(seconds) => (seconds, fraction.rem_euclid(1_000_000_000) as i32),
                Err(_) => (0, -1),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::PeriodParse.name(),
        |mut caller: Caller<'_, T>, input: GuestArray| -> Result<(i32, i32, i32, i32, i32)> {
            let text = String::from_utf16_lossy(&units(&mut caller, &input)?);
            Ok(match parse_period(&text) {
                Ok([years, months, weeks, days]) => (years, months, weeks, days, 0),
                Err(status) => (0, 0, 0, 0, status),
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DurationParse.name(),
        |mut caller: Caller<'_, T>,
         input: GuestArray,
         release: i32|
         -> Result<(i64, i32, Option<GuestArray>)> {
            let text = String::from_utf16_lossy(&units(&mut caller, &input)?);
            match parse_duration(&text, release) {
                Ok((seconds, nanos)) => Ok((seconds, nanos, None)),
                Err(message) => Ok((
                    0,
                    0,
                    Some(char_array(&mut caller, &input, message.encode_utf16())?),
                )),
            }
        },
    )?;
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

// Check the entire grammar before converting numbers, as Period.parse does.
// Week conversion runs in the guest through Math.multiplyExact and addExact.
fn parse_period(text: &str) -> std::result::Result<[i32; 4], i32> {
    let (sign, text) = match text.as_bytes().first() {
        Some(b'-') => (-1, &text[1..]),
        Some(b'+') => (1, &text[1..]),
        _ => (1, text),
    };
    let mut rest = text
        .strip_prefix(['P', 'p'])
        .filter(|s| !s.is_empty())
        .ok_or(1)?;
    let mut parts = ["0"; 4];
    let mut next = 0;
    while !rest.is_empty() {
        let bytes = rest.as_bytes();
        let start = usize::from(matches!(bytes[0], b'-' | b'+'));
        let digits = bytes[start..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count();
        if digits == 0 {
            return Err(1);
        }
        let end = start + digits;
        let unit = bytes.get(end).ok_or(1)?.to_ascii_uppercase();
        let index = b"YMWD"
            .iter()
            .position(|&c| c == unit)
            .filter(|&i| i >= next)
            .ok_or(1)?;
        parts[index] = &rest[..end];
        next = index + 1;
        rest = &rest[end + 1..];
    }
    let mut result = [0; 4];
    for (value, part) in result.iter_mut().zip(parts) {
        *value = part
            .parse::<i32>()
            .map_err(|_| 2)?
            .checked_mul(sign)
            .ok_or(3)?;
    }
    Ok(result)
}

// ISO-8601 Duration permits a sign on the entire duration and on each field.
// Keep fractional seconds separate until all whole-second additions succeed.
fn parse_duration(text: &str, release: i32) -> std::result::Result<(i64, i32), &'static str> {
    const INVALID: &str = "Text cannot be parsed to a Duration";
    const OVERFLOW: &str = "Text cannot be parsed to a Duration: overflow";
    let mut input = text.as_bytes();
    let take_sign = |s: &mut &[u8]| {
        let negative = s.first() == Some(&b'-');
        if negative || s.first() == Some(&b'+') {
            *s = &s[1..];
        }
        negative
    };
    let negate = take_sign(&mut input);
    if !matches!(input.first(), Some(b'P' | b'p')) {
        return Err(INVALID);
    }
    input = &input[1..];
    let mut time = false;
    let mut last = 0;
    let mut parts = [0i64; 4];
    let mut nanos = 0i64;
    while !input.is_empty() {
        if input[0].eq_ignore_ascii_case(&b'T') {
            if time || (input.len() == 1 && input[0] == b'T') {
                return Err(INVALID);
            }
            time = true;
            input = &input[1..];
            continue;
        }
        let raw = input;
        let negative = take_sign(&mut input);
        let length = input.iter().take_while(|b| b.is_ascii_digit()).count();
        if length == 0 {
            return Err(INVALID);
        }
        input = &input[length..];
        let digits = std::str::from_utf8(&raw[..raw.len() - input.len()]).map_err(|_| INVALID)?;
        let fraction = matches!(input.first(), Some(b'.' | b','));
        if fraction {
            input = &input[1..];
            let mut scale = 100_000_000;
            while let Some(digit @ b'0'..=b'9') = input.first().copied() {
                if scale == 0 {
                    return Err(INVALID);
                }
                nanos += i64::from(digit - b'0') * scale;
                scale /= 10;
                input = &input[1..];
            }
        }
        let unit = input.first().ok_or(INVALID)?.to_ascii_uppercase();
        let (rank, scale, error) = match (unit, time, fraction) {
            (b'D', false, false) => (1, 86400, "Text cannot be parsed to a Duration: days"),
            (b'H', true, false) => (2, 3600, "Text cannot be parsed to a Duration: hours"),
            (b'M', true, false) => (3, 60, "Text cannot be parsed to a Duration: minutes"),
            (b'S', true, _) => (4, 1, "Text cannot be parsed to a Duration: seconds"),
            _ => return Err(INVALID),
        };
        if rank <= last {
            return Err(INVALID);
        }
        last = rank;
        let value = digits.parse::<i64>().map_err(|_| error)?;
        if negative && (value != 0 || release >= 9) {
            nanos = -nanos;
        }
        parts[rank - 1] = value.checked_mul(scale).ok_or(error)?;
        input = &input[1..];
    }
    if last == 0 {
        return Err(INVALID);
    }
    let seconds = parts
        .into_iter()
        .rev()
        .try_fold(0i64, i64::checked_add)
        .ok_or(OVERFLOW)?;
    let total =
        (i128::from(seconds) * 1_000_000_000 + i128::from(nanos)) * if negate { -1 } else { 1 };
    Ok((
        i64::try_from(total.div_euclid(1_000_000_000)).map_err(|_| OVERFLOW)?,
        total.rem_euclid(1_000_000_000) as i32,
    ))
}
