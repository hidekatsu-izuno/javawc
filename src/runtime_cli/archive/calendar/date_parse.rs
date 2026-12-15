//! java.util.Date.parse has a distinct, lenient English grammar. Scan the
//! guest UTF-16 directly, without a formatter or a locale-dependent parser.
use super::super::http::{GuestArray, units};
use super::{
    Caller, DAY, Import, Linker, MODULE, Result, Runtime, Timestamp, legacy_date_parts,
    legacy_default_calendar, on_calendar,
};

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::DateParse.name(),
        move |mut caller: Caller<'_, T>, input: GuestArray| -> Result<(i64, i32)> {
            let text = units(&mut caller, &input)?;
            Ok(match parse(runtime(caller.data_mut()), &text) {
                Some(ms) => (ms, 1),
                None => (0, 0),
            })
        },
    )?;
    Ok(())
}

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];
const DAYS: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];
// Minutes west of UTC, matching the sign of Date.getTimezoneOffset().
const ZONES: [(&str, i32); 11] = [
    ("gmt", 0),
    ("ut", 0),
    ("utc", 0),
    ("est", 300),
    ("edt", 240),
    ("cst", 360),
    ("cdt", 300),
    ("mst", 420),
    ("mdt", 360),
    ("pst", 480),
    ("pdt", 420),
];

fn parse(runtime: &mut Runtime, text: &[u16]) -> Option<i64> {
    let mut year = None;
    let (mut month, mut day, mut hour, mut minute, mut second) = (-1, -1, -1, -1, -1);
    let mut offset: i32 = -1;
    let mut sign = 0;
    let mut i = 0;
    while i < text.len() {
        let ch = u8::try_from(text[i]).ok()?;
        i += 1;
        match ch {
            0..=b' ' | b',' => continue,
            b'(' => {
                let mut level = 1;
                while i < text.len() && level > 0 {
                    let ch = text[i];
                    i += 1;
                    if ch == u16::from(b'(') {
                        level += 1;
                    } else if ch == u16::from(b')') {
                        level -= 1;
                    }
                }
            }
            b'-' | b'+' | b':' | b'/' => sign = ch,
            b'0'..=b'9' => {
                let mut n = i32::from(ch - b'0');
                while let Some(digit) = text
                    .get(i)
                    .and_then(|&u| u8::try_from(u).ok())
                    .filter(u8::is_ascii_digit)
                {
                    n = n.wrapping_mul(10).wrapping_add(i32::from(digit - b'0'));
                    i += 1;
                }
                let next = u8::try_from(text.get(i).copied().unwrap_or_default()).ok()?;
                let byte = i32::from(n as i8);
                if sign == b'+' || (sign == b'-' && year.is_some()) {
                    if !matches!(offset, -1 | 0) {
                        return None;
                    }
                    let minutes = if n < 24 {
                        n.wrapping_mul(60)
                    } else {
                        n % 100 + (n / 100) * 60
                    };
                    offset = if sign == b'+' {
                        minutes.wrapping_neg()
                    } else {
                        minutes
                    };
                } else if n >= 70 {
                    if year.is_some() || (!matches!(next, 0..=b' ' | b',' | b'/')) {
                        return None;
                    }
                    year = Some(n);
                } else if next == b':' {
                    if hour < 0 {
                        hour = byte;
                    } else if minute < 0 {
                        minute = byte;
                    } else {
                        return None;
                    }
                } else if next == b'/' {
                    if month < 0 {
                        month = i32::from(n.wrapping_sub(1) as i8);
                    } else if day < 0 {
                        day = byte;
                    } else {
                        return None;
                    }
                } else if !matches!(next, 0..=b' ' | b',' | b'-') {
                    return None;
                } else if hour >= 0 && minute < 0 {
                    minute = byte;
                } else if minute >= 0 && second < 0 {
                    second = byte;
                } else if day < 0 {
                    day = byte;
                } else if year.is_none() && month >= 0 {
                    year = Some(n);
                } else {
                    return None;
                }
                sign = 0;
            }
            _ => {
                let start = i - 1;
                while i < text.len() && u8::try_from(text[i]).is_ok_and(|u| u.is_ascii_alphabetic())
                {
                    i += 1;
                }
                let token = &text[start..i];
                if token.len() < 2 {
                    return None;
                }
                // Prefixes are accepted. For ambiguous names the last match wins.
                let matches = |word: &str| {
                    word.len() >= token.len()
                        && word
                            .bytes()
                            .zip(token)
                            .all(|(a, &b)| b < 128 && a.eq_ignore_ascii_case(&(b as u8)))
                };
                if let Some(&(_, zone)) = ZONES.iter().rev().find(|(name, _)| matches(name)) {
                    offset = zone;
                } else if let Some(index) = MONTHS.iter().rposition(|name| matches(name)) {
                    if month >= 0 {
                        return None;
                    }
                    month = index as i32;
                } else if matches("am") || matches("pm") {
                    if !(1..=12).contains(&hour) {
                        return None;
                    }
                    hour = hour % 12 + if matches("pm") { 12 } else { 0 };
                } else if !DAYS.iter().any(|name| matches(name)) {
                    return None;
                }
                sign = 0;
            }
        }
    }
    let mut year = year?;
    if month < 0 || day < 0 {
        return None;
    }
    if year < 100 {
        if runtime.date_century_start == 0 {
            runtime.date_century_start =
                legacy_date_parts(runtime, Timestamp::now().as_millisecond())[0] - 80;
        }
        let start = runtime.date_century_start;
        year += start / 100 * 100;
        if year < start {
            year += 100;
        }
    }
    let days = on_calendar(
        i64::from(year) + i64::from(month / 12),
        i64::from(month % 12 + 1),
        i64::from(day),
        year >= 1582,
    );
    let clock = i64::from((hour.max(0) * 60 + minute.max(0)) * 60 + second.max(0)) * 1000;
    if offset == -1 {
        Some(legacy_default_calendar(runtime).resolve_wall(
            days + clock.div_euclid(DAY),
            clock.rem_euclid(DAY),
            [None; 2],
        ))
    } else {
        Some(
            days.wrapping_mul(DAY)
                .wrapping_add(clock)
                .wrapping_add(i64::from(offset.wrapping_mul(60_000))),
        )
    }
}
