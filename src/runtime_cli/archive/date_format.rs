//! Locale-sensitive rendering of Java SimpleDateFormat patterns.

mod date_symbols;
mod parse;

use std::{collections::HashMap, sync::OnceLock};

use javawc::wasm::archive_runtime::{
    Import, MODULE,
    zoned_date_time::pattern::{CalendarLabels, DayPeriods},
};
use jiff::{
    Timestamp,
    tz::{Offset, TimeZone},
};
use wasmtime::{Caller, ExternRef, Linker, Result, Rooted, StructRef, error::Context};

use super::{
    Runtime,
    calendar::civil as calendar,
    http::{GuestArray, char_array, units},
    legacy_time_zone, locale, message_format,
};
use crate::runtime_cli::timezone::configured_zone;

type Handle = Rooted<ExternRef>;

pub(in crate::runtime_cli) use parse::servlet_parse_http_date;

// SimpleDateFormat recognizes both short and long names. An explicit
// daylight name sets DST_OFFSET even on dates outside the summer season.
pub(super) fn english_zones() -> impl Iterator<Item = (&'static str, &'static str, i64)> {
    const HOUR: i64 = 3_600_000;
    [
        ("UTC", "Coordinated Universal Time", "UTC", 0),
        ("GMT", "Greenwich Mean Time", "GMT", 0),
        ("PST", "Pacific Standard Time", "America/Los_Angeles", 0),
        ("PDT", "Pacific Daylight Time", "America/Los_Angeles", HOUR),
        ("MST", "Mountain Standard Time", "America/Denver", 0),
        ("MDT", "Mountain Daylight Time", "America/Denver", HOUR),
        ("CST", "Central Standard Time", "America/Chicago", 0),
        ("CDT", "Central Daylight Time", "America/Chicago", HOUR),
        ("EST", "Eastern Standard Time", "America/New_York", 0),
        ("EDT", "Eastern Daylight Time", "America/New_York", HOUR),
        ("AKST", "Alaska Standard Time", "America/Anchorage", 0),
        ("AKDT", "Alaska Daylight Time", "America/Anchorage", HOUR),
        ("AST", "Atlantic Standard Time", "America/Halifax", 0),
        ("ADT", "Atlantic Daylight Time", "America/Halifax", HOUR),
        ("NST", "Newfoundland Standard Time", "America/St_Johns", 0),
        (
            "NDT",
            "Newfoundland Daylight Time",
            "America/St_Johns",
            HOUR,
        ),
        ("JST", "Japan Standard Time", "Asia/Tokyo", 0),
        ("KST", "Korean Standard Time", "Asia/Seoul", 0),
        ("CET", "Central European Standard Time", "Europe/Paris", 0),
        ("CEST", "Central European Summer Time", "Europe/Paris", HOUR),
        (
            "EET",
            "Eastern European Standard Time",
            "Europe/Helsinki",
            0,
        ),
        (
            "EEST",
            "Eastern European Summer Time",
            "Europe/Helsinki",
            HOUR,
        ),
        (
            "AEST",
            "Australian Eastern Standard Time",
            "Australia/Sydney",
            0,
        ),
        (
            "AEDT",
            "Australian Eastern Daylight Time",
            "Australia/Sydney",
            HOUR,
        ),
        ("NZST", "New Zealand Standard Time", "Pacific/Auckland", 0),
        (
            "NZDT",
            "New Zealand Daylight Time",
            "Pacific/Auckland",
            HOUR,
        ),
    ]
    .into_iter()
    .flat_map(|(short, long, zone, dst)| [(short, zone, dst), (long, zone, dst)])
}

fn servlet_date_context() -> DateContext {
    DateContext {
        symbols: symbols(
            25,
            &["en".into(), String::new(), "US".into(), String::new()],
        ),
        zero: '0',
        zone: DateZone {
            zone: TimeZone::UTC,
            fixed_name: None,
        },
    }
}

pub(in crate::runtime_cli) fn servlet_http_date(value: i64) -> String {
    static HTTP_DATE: OnceLock<Program> = OnceLock::new();
    let program = HTTP_DATE.get_or_init(|| Program {
        century: (0, 1970),
        parts: compile(
            &"EEE, dd MMM yyyy HH:mm:ss 'GMT'"
                .encode_utf16()
                .collect::<Vec<_>>(),
        )
        .expect("valid HTTP date pattern"),
        context: servlet_date_context(),
    });
    let (text, _, _) = program.render(value, -1);
    String::from_utf16_lossy(&text)
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    date_symbols::link(linker)?;
    linker.func_wrap(
        MODULE,
        Import::DateStyle.name(),
        |mut caller: Caller<'_, T>,
         template: GuestArray,
         location: Rooted<StructRef>,
         release: i32,
         style: i32| {
            let location = locale::decimal_locale(&mut caller, &location)?;
            let pattern = symbols(release, &location)
                .styles
                .get(style as usize)
                .context("invalid date style")?;
            char_array(&mut caller, &template, pattern.encode_utf16())
        },
    )?;
    parse::link(linker)?;
    linker.func_wrap(
        MODULE,
        Import::DatePattern.name(),
        move |mut caller: Caller<'_, T>,
              pattern: GuestArray,
              location: Option<Rooted<StructRef>>,
              previous: Option<Handle>,
              release: i32,
              default_pattern: i32|
              -> Result<(Option<Handle>, Option<GuestArray>, GuestArray)> {
            let (context, century) = if let Some(previous) = previous {
                let previous = program(&caller, &previous)?;
                (previous.context.clone(), previous.century)
            } else {
                let location = location
                    .map(|location| locale::decimal_locale(&mut caller, &location))
                    .transpose()?
                    .unwrap_or_else(|| {
                        locale::default_format_locale(runtime(caller.data_mut()), true)
                    });
                date_context(runtime(caller.data_mut()), release, &location)
            };
            let pattern = if default_pattern != 0 {
                char_array(
                    &mut caller,
                    &pattern,
                    context.symbols.pattern.encode_utf16(),
                )?
            } else {
                pattern
            };
            match compile(&units(&mut caller, &pattern)?) {
                Ok(parts) => Ok((
                    Some(ExternRef::new(
                        &mut caller,
                        Program {
                            parts,
                            context,
                            century,
                        },
                    )?),
                    None,
                    pattern,
                )),
                Err(message) => Ok((
                    None,
                    Some(char_array(&mut caller, &pattern, message.encode_utf16())?),
                    pattern,
                )),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DateRender.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         template: GuestArray,
         value: i64,
         field: i32|
         -> Result<(GuestArray, i32, i32)> {
            let program = program(&caller, &handle)?;
            let (text, begin, end) = program.render(value, field);
            Ok((char_array(&mut caller, &template, text)?, begin, end))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DateFields.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         template: GuestArray,
         value: i64,
         field: i32,
         zone: Handle,
         attributes: Option<Handle>|
         -> Result<_> {
            let live = legacy_time_zone::state(&caller, &zone)?;
            let (text, begin, end) = {
                let live = live.lock().expect("date format time zone");
                let program = program(&caller, &handle)?;
                if let Some(handle) = attributes {
                    let mut runs = message_format::attributes::runs(&caller, &handle)?;
                    program.render_fields(value, field, Some(&live), |id, start, end| {
                        runs.add(
                            javawc::wasm::archive_runtime::message_format::DATE_BASE + id as usize,
                            start,
                            end,
                            0,
                        )
                    })
                } else {
                    program.render_in(value, field, Some(&live))
                }
            };
            Ok((char_array(&mut caller, &template, text)?, begin, end))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DateRenderZone.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         template: GuestArray,
         value: i64,
         field: i32,
         zone: Handle|
         -> Result<(GuestArray, i32, i32)> {
            let live = legacy_time_zone::state(&caller, &zone)?;
            let (text, begin, end) = {
                let live = live.lock().expect("date format time zone");
                program(&caller, &handle)?.render_in(value, field, Some(&live))
            };
            Ok((char_array(&mut caller, &template, text)?, begin, end))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DateDescribe.name(),
        move |mut caller: Caller<'_, T>,
              template: GuestArray,
              value: i64,
              release: i32|
              -> Result<GuestArray> {
            let text = describe(runtime(caller.data_mut()), release, value);
            char_array(&mut caller, &template, text)
        },
    )?;
    Ok(())
}

pub(super) fn describe(runtime: &super::Runtime, release: i32, value: i64) -> Vec<u16> {
    let context = DateContext {
        symbols: symbols(
            release,
            &["en".into(), String::new(), "US".into(), String::new()],
        ),
        zero: '0',
        zone: default_zone(runtime),
    };
    let parts = compile(
        &"EEE MMM dd HH:mm:ss z yyyy"
            .encode_utf16()
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let (text, _, _) = Program {
        parts,
        context,
        century: (0, 1970),
    }
    .render(value, -1);
    text
}

fn date_context(
    runtime: &Runtime,
    release: i32,
    location: &[String; 4],
) -> (DateContext, (i64, i32)) {
    let symbols = symbols(release, location);
    let zone = default_zone(runtime);
    let (time, year) = super::calendar::parse::century_start(&zone, symbols);
    (
        DateContext {
            symbols,
            zero: message_format::formatter_symbols(release, location).0,
            zone,
        },
        (time, year as i32),
    )
}

pub(super) struct MessageDate {
    pub raw: Vec<u16>,
    program: Program,
    pub pattern: Vec<u16>,
}

impl MessageDate {
    pub(super) fn snapshot(&self) -> (Program, legacy_time_zone::Rules) {
        let zone = legacy_time_zone::Rules::from_date_zone(self.program.context.zone.clone());
        (self.program.clone(), zone)
    }

    pub fn new(
        runtime: &Runtime,
        release: i32,
        location: &[String; 4],
        time: Option<bool>,
        style: &[u16],
    ) -> Result<Self, String> {
        let (context, century) = date_context(runtime, release, location);
        let styles = &context.symbols.styles;
        let keyword = String::from_utf16_lossy(style)
            .trim_ascii()
            .to_ascii_lowercase();
        let index = match time {
            None => Some(23), // Plain Date uses SHORT date and SHORT time.
            Some(time) => ["full", "long", "medium", "short"]
                .iter()
                .position(|&s| s == keyword || (keyword.is_empty() && s == "medium"))
                .map(|i| i + if time { 4 } else { 0 }),
        };
        let raw: Vec<u16> = match index {
            Some(i) => styles[i].encode_utf16().collect(),
            None => style.to_vec(),
        };
        let parts = compile(&raw)?;
        // JDK 25 walks DateFormat.Style in declaration order. Earlier
        // releases try DEFAULT (MEDIUM), SHORT, MEDIUM, LONG, FULL.
        // Each style checks date first, then time.
        let order = if release >= 25 {
            [0, 1, 2, 3]
        } else {
            [2, 3, 1, 0]
        };
        let mut pattern = Vec::new();
        if let Some(i) = order
            .into_iter()
            .flat_map(|i| [i, i + 4])
            .find(|&i| styles[i].encode_utf16().eq(raw.iter().copied()))
        {
            pattern.extend(if i < 4 { ",date" } else { ",time" }.encode_utf16());
            pattern.extend([",full", ",long", "", ",short"][i % 4].encode_utf16());
        } else {
            pattern.extend(",date,".encode_utf16());
            pattern.extend_from_slice(&raw);
        }
        Ok(Self {
            program: Program {
                context,
                century,
                parts,
            },
            pattern,
            raw,
        })
    }

    pub(super) fn attributed(&self, millis: i64, record: impl FnMut(i32, i32, i32)) -> Vec<u16> {
        self.program.render_fields(millis, -1, None, record).0
    }

    pub fn render(&self, millis: i64) -> Vec<u16> {
        self.program.render(millis, -1).0
    }

    pub fn parse(&self, input: &[u16]) -> Option<(i64, usize)> {
        parse::parse_message(&self.program, input).filter(|&(_, n)| n > 0)
    }
}

fn program<'a, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a Program> {
    handle
        .data(caller)?
        .and_then(|value| value.downcast_ref())
        .context("invalid date format program")
}

#[derive(Clone)]
struct DateContext {
    symbols: &'static Symbols,
    zero: char,
    zone: DateZone,
}

#[derive(Clone)]
pub(super) struct DateZone {
    pub(super) zone: TimeZone,
    pub(super) fixed_name: Option<String>,
}

#[derive(Clone)]
pub(super) struct Program {
    century: (i64, i32),
    parts: Vec<Part>,
    context: DateContext,
}

#[derive(Clone)]
enum Part {
    Literal(Vec<u16>),
    Field(u8, usize),
}

fn compile(pattern: &[u16]) -> Result<Vec<Part>, String> {
    let mut parts = Vec::new();
    let mut literal = Vec::new();
    let mut quoted = false;
    let mut input = pattern;
    while let Some((&unit, rest)) = input.split_first() {
        input = rest;
        if unit == u16::from(b'\'') {
            if input.first() == Some(&unit) {
                literal.push(unit);
                input = &input[1..];
            } else {
                quoted = !quoted;
            }
        } else if !quoted && u8::try_from(unit).is_ok_and(|unit| unit.is_ascii_alphabetic()) {
            let letter = unit as u8;
            if !b"GyYMLwWDdFEuaHkKhmsSzZX".contains(&letter) {
                return Err(format!(
                    "Illegal pattern character '{}'",
                    char::from(letter)
                ));
            }
            let count = input.iter().take_while(|&&next| next == unit).count();
            input = &input[count..];
            if letter == b'X' && count >= 3 {
                return Err(format!("invalid ISO 8601 format: length={}", count + 1));
            }
            if !literal.is_empty() {
                parts.push(Part::Literal(std::mem::take(&mut literal)));
            }
            parts.push(Part::Field(letter, count + 1));
        } else {
            literal.push(unit);
        }
    }
    if quoted {
        return Err("Unterminated quote".into());
    }
    if !literal.is_empty() {
        parts.push(Part::Literal(literal));
    }
    Ok(parts)
}

impl Program {
    fn render(&self, value: i64, field: i32) -> (Vec<u16>, i32, i32) {
        self.render_in(value, field, None)
    }

    fn render_in(
        &self,
        value: i64,
        field: i32,
        rules: Option<&legacy_time_zone::Rules>,
    ) -> (Vec<u16>, i32, i32) {
        self.render_fields(value, field, rules, |_, _, _| {})
    }

    fn render_fields(
        &self,
        value: i64,
        field: i32,
        rules: Option<&legacy_time_zone::Rules>,
        mut record: impl FnMut(i32, i32, i32),
    ) -> (Vec<u16>, i32, i32) {
        let instant = Timestamp::from_millisecond(value).unwrap_or_else(|_| {
            if value < 0 {
                Timestamp::MIN
            } else {
                Timestamp::MAX
            }
        });
        let live = rules.map(legacy_time_zone::Rules::date_zone);
        let active = live.as_ref().unwrap_or(&self.context.zone);
        let zone = active.zone.to_offset_info(instant);
        let millis_offset = rules.map_or_else(
            || i64::from(zone.offset().seconds()) * 1000,
            |rules| rules.offsets(value).into_iter().sum(),
        );
        let offset = (millis_offset / 1000) as i32;
        let local = i128::from(value) + i128::from(millis_offset);
        let epoch_day = local.div_euclid(86_400_000) as i64;
        let in_day = local.rem_euclid(86_400_000) as i64;
        let (year, month, day) = calendar::civil(epoch_day, calendar::CUTOVER);
        let symbols = self.context.symbols;
        let year_start = epoch_first_day(year, 1);
        let year_week = week_start(year_start, symbols);
        let next_year = week_start(epoch_first_day(year + 1, 1), symbols);
        let (week_year, week_origin) = if epoch_day < year_week {
            (year - 1, week_start(epoch_first_day(year - 1, 1), symbols))
        } else if epoch_day >= next_year {
            (year + 1, next_year)
        } else {
            (year, year_week)
        };
        let standalone = self
            .parts
            .iter()
            .filter(|part| matches!(part, Part::Field(_, _)))
            .count()
            == 1;
        let hour = in_day / 3_600_000;
        let hour12 = hour % 12;
        let weekday = (epoch_day + 4).rem_euclid(7) as usize + 1;
        let mut output = Vec::new();
        let (mut start, mut end) = (0, 0);
        for part in &self.parts {
            let (letter, count) = match part {
                Part::Literal(text) => {
                    output.extend_from_slice(text);
                    continue;
                }
                Part::Field(letter, count) => (*letter, *count),
            };
            let (id, item) = match letter {
                b'G' => (0, Item::Text(symbols.eras[usize::from(year >= 1)])),
                b'y' | b'Y' => {
                    let mut value = if letter == b'Y' { week_year } else { year };
                    if symbols.calendar == "buddhist" {
                        value += 543;
                    }
                    if value <= 0 {
                        value = 1 - value;
                    }
                    (
                        1,
                        Item::Number(if count == 2 { value % 100 } else { value }),
                    )
                }
                b'M' | b'L' if count >= 3 => {
                    let texts = match (letter == b'L' || standalone, count >= 4) {
                        (true, true) => &symbols.standalone,
                        (true, false) => &symbols.short_standalone,
                        (false, true) => &symbols.months,
                        (false, false) => &symbols.short_months,
                    };
                    (2, Item::Text(texts[month as usize - 1]))
                }
                b'M' | b'L' => (2, Item::Number(month)),
                b'd' => (3, Item::Number(day)),
                b'k' => (4, Item::Number(if hour == 0 { 24 } else { hour })),
                b'H' => (5, Item::Number(hour)),
                b'm' => (6, Item::Number(in_day / 60_000 % 60)),
                b's' => (7, Item::Number(in_day / 1000 % 60)),
                b'S' => (8, Item::Number(in_day % 1000)),
                b'E' => (
                    9,
                    Item::Text(if count >= 4 {
                        symbols.weekdays[weekday]
                    } else {
                        symbols.short_weekdays[weekday]
                    }),
                ),
                b'u' => (9, Item::Number((weekday as i64 + 5).rem_euclid(7) + 1)),
                b'D' => (10, Item::Number(epoch_day - year_start + 1)),
                b'F' => (11, Item::Number((day - 1) / 7 + 1)),
                b'w' => (12, Item::Number((epoch_day - week_origin) / 7 + 1)),
                b'W' => (
                    13,
                    Item::Number(
                        (epoch_day - week_start(epoch_first_day(year, month), symbols))
                            .div_euclid(7)
                            + 1,
                    ),
                ),
                b'a' => (14, Item::Text(symbols.am_pm[(hour / 12) as usize])),
                b'h' => (15, Item::Number(if hour12 == 0 { 12 } else { hour12 })),
                b'K' => (16, Item::Number(hour12)),
                b'z' if active.fixed_name.is_some() => {
                    (17, Item::Text(active.fixed_name.as_deref().unwrap()))
                }
                b'z' if count >= 4 && zone.abbreviation() == "UTC" => (17, Item::Text(symbols.utc)),
                b'z' if count >= 4 && zone.abbreviation() == "GMT" => (17, Item::Text(symbols.gmt)),
                b'z' => (17, Item::Text(zone.abbreviation())),
                b'Z' => (17, Item::Owned(offset_text(offset, 2))),
                b'X' if offset == 0 => (17, Item::Text("Z")),
                b'X' => (17, Item::Owned(offset_text(offset, count))),
                _ => unreachable!("compiled date field"),
            };
            let begin = output.len();
            match item {
                Item::Number(number) => {
                    let decimal = format!("{number:0count$}");
                    output.extend(decimal.bytes().map(|byte| {
                        if byte.is_ascii_digit() {
                            self.context.zero as u16 + u16::from(byte - b'0')
                        } else {
                            u16::from(byte)
                        }
                    }));
                }
                Item::Text(text) => output.extend(text.encode_utf16()),
                Item::Owned(text) => output.extend(text.encode_utf16()),
            }
            record(id, begin as i32, output.len() as i32);
            if field == id && end == start && output.len() != begin {
                start = begin as i32;
                end = output.len() as i32;
            }
        }
        (output, start, end)
    }
}

enum Item<'a> {
    Number(i64),
    Text(&'a str),
    Owned(String),
}

fn epoch_first_day(year: i64, month: i64) -> i64 {
    calendar::period_start(year, month, calendar::CUTOVER)
}

fn week_start(day: i64, symbols: &Symbols) -> i64 {
    calendar::week_start(day, symbols.first_day, symbols.min_days)
}

fn offset_text(seconds: i32, count: usize) -> String {
    let sign = if seconds < 0 { '-' } else { '+' };
    let minutes = seconds.unsigned_abs() / 60;
    let (hours, minutes) = (minutes / 60, minutes % 60);
    match count {
        1 => format!("{sign}{hours:02}"),
        2 => format!("{sign}{hours:02}{minutes:02}"),
        _ => format!("{sign}{hours:02}:{minutes:02}"),
    }
}

pub(super) fn default_zone(runtime: &Runtime) -> DateZone {
    runtime.legacy_time_zone_default.as_ref().map_or_else(
        || system_zone(runtime),
        |rules| rules.lock().unwrap().date_zone(),
    )
}

pub(super) fn system_zone(runtime: &Runtime) -> DateZone {
    let setting = runtime
        .properties
        .get("user.timezone")
        .or_else(|| runtime.environment.get("TZ"));
    if let Some(offset) = setting.and_then(|setting| fixed_offset(setting)) {
        return DateZone {
            zone: offset.to_time_zone(),
            fixed_name: Some(format!("GMT{}", offset_text(offset.seconds(), 3))),
        };
    }
    let zone = setting.map_or_else(TimeZone::system, |setting| {
        configured_zone(setting).unwrap_or_else(|| TimeZone::get("GMT").expect("GMT time zone"))
    });
    DateZone {
        zone,
        fixed_name: None,
    }
}

pub(super) fn fixed_offset(setting: &str) -> Option<Offset> {
    let rest = setting.strip_prefix("GMT")?;
    let (sign, digits) = if let Some(digits) = rest.strip_prefix('-') {
        (-1, digits)
    } else {
        (1, rest.strip_prefix('+')?)
    };
    if !digits.is_ascii() {
        return None;
    }
    let (hours, minutes) = if let Some((hours, minutes)) = digits.split_once(':') {
        if hours.is_empty() || hours.len() > 2 || minutes.len() != 2 {
            return None;
        }
        (hours, minutes)
    } else {
        match digits.len() {
            1 | 2 => (digits, "0"),
            3 | 4 => digits.split_at(digits.len() - 2),
            _ => return None,
        }
    };
    if !hours
        .bytes()
        .chain(minutes.bytes())
        .all(|digit| digit.is_ascii_digit())
    {
        return None;
    }
    let hours: i32 = hours.parse().ok()?;
    let minutes: i32 = minutes.parse().ok()?;
    (hours <= 23 && minutes <= 59)
        .then(|| Offset::from_seconds(sign * (hours * 3600 + minutes * 60)).ok())
        .flatten()
}

struct TimeText {
    era_and_calendar: [&'static str; 18],
    months: [[&'static str; 12]; 2],
    weekdays: [[&'static str; 8]; 2],
}

pub(super) struct Symbols {
    pub(super) first_day: i64,
    pub(super) min_days: i64,
    pub(super) calendar: &'static str,
    pattern: &'static str,
    time_text: std::sync::Arc<TimeText>,
    periods: Option<std::sync::Arc<DayPeriods>>,
    calendar_eras: CalendarLabels,
    time_names: Option<Box<[Option<Vec<&'static str>>; 9]>>,
    pub(super) time_styles: std::sync::Arc<[&'static str; 24]>,
    styles: std::sync::Arc<[&'static str; 24]>,
    months: Vec<&'static str>,
    short_months: Vec<&'static str>,
    standalone: Vec<&'static str>,
    short_standalone: Vec<&'static str>,
    weekdays: Vec<&'static str>,
    short_weekdays: Vec<&'static str>,
    am_pm: Vec<&'static str>,
    eras: Vec<&'static str>,
    utc: &'static str,
    gmt: &'static str,
    offset_prefix: &'static str,
}

impl Symbols {
    pub(super) fn time_names(
        &'static self,
    ) -> javawc::wasm::archive_runtime::zoned_date_time::pattern::Names<'static> {
        let names = |index: usize, base: &'static [&'static str]| {
            self.time_names
                .as_ref()
                .and_then(|data| data[index].as_deref())
                .unwrap_or(base)
        };
        javawc::wasm::archive_runtime::zoned_date_time::pattern::Names {
            week: javawc::wasm::archive_runtime::chrono::week::Rule::new(
                ((self.first_day + 5) % 7 + 1) as i32,
                self.min_days as i32,
            )
            .expect("valid calendar week definition"),
            calendar_eras: self.calendar_eras,
            periods: self.periods.as_deref(),
            eras: std::array::from_fn(|style| {
                let start = style * 3;
                &self.time_text.era_and_calendar[start..start + 2]
            }),
            narrow_months: [&self.time_text.months[0], &self.time_text.months[1]],
            narrow_weekdays: [&self.time_text.weekdays[0], &self.time_text.weekdays[1]],
            months: names(0, &self.months),
            short_months: names(1, &self.short_months),
            standalone_months: names(2, &self.standalone),
            short_standalone_months: names(3, &self.short_standalone),
            weekdays: names(4, &self.weekdays),
            short_weekdays: names(5, &self.short_weekdays),
            standalone_weekdays: names(7, &self.weekdays),
            short_standalone_weekdays: names(8, &self.short_weekdays),
            offset_prefix: self.offset_prefix,
            am_pm: names(6, &self.am_pm),
        }
    }
}

type Locales = HashMap<&'static str, Symbols>;
static DATE_SYMBOLS: [OnceLock<Locales>; 5] = [const { OnceLock::new() }; 5];

// A row groups all locale tags and releases that use the same labels.
fn grouped_labels<T: Clone>(
    data: &'static str,
    release: i32,
    decode: impl Fn(&'static str) -> T,
) -> HashMap<&'static str, T> {
    let mut result = HashMap::new();
    let version = release.to_string();
    for line in data.lines() {
        let (groups, source) = line.split_once('\t').unwrap();
        for group in groups.split(';') {
            let (versions, tags) = group.split_once(':').unwrap();
            if versions.split(',').any(|v| v == version) {
                let rules = decode(source);
                for tag in tags.split(',') {
                    result.insert(tag, rules.clone());
                }
            }
        }
    }
    result
}

fn locales(release: i32) -> &'static Locales {
    let index = super::string_case::release_index(release).expect("DateFormat release");
    DATE_SYMBOLS[index].get_or_init(|| {
        let data = [
            include_str!("../../runtime_data/date-format-8.tsv"),
            include_str!("../../runtime_data/date-format-11.tsv"),
            include_str!("../../runtime_data/date-format-17.tsv"),
            include_str!("../../runtime_data/date-format-21.tsv"),
            include_str!("../../runtime_data/date-format-25.tsv"),
        ][index];
        let styles = [
            include_str!("../../runtime_data/date-styles-8.tsv"),
            include_str!("../../runtime_data/date-styles-11.tsv"),
            include_str!("../../runtime_data/date-styles-17.tsv"),
            include_str!("../../runtime_data/date-styles-21.tsv"),
            include_str!("../../runtime_data/date-styles-25.tsv"),
        ][index];
        let mut periods = if release >= 17 {
            grouped_labels(
                include_str!("../../runtime_data/day-period.tsv"),
                release,
                |data| std::sync::Arc::new(DayPeriods::new(data)),
            )
        } else {
            HashMap::new()
        };
        let mut by_tag = HashMap::new();
        for row in styles.lines() {
            let mut columns = row.split('\t');
            let tags = columns.next().expect("date style locales");
            let patterns: [&str; 24] = std::array::from_fn(|_| columns.next().expect("date style"));
            let patterns = std::sync::Arc::new(patterns);
            for tag in tags.split(',') {
                by_tag.insert(tag, patterns.clone());
            }
        }
        let modern = [
            include_str!("../../runtime_data/time-styles-8.tsv"),
            include_str!("../../runtime_data/time-styles-11.tsv"),
            include_str!("../../runtime_data/time-styles-17.tsv"),
            include_str!("../../runtime_data/time-styles-21.tsv"),
            include_str!("../../runtime_data/time-styles-25.tsv"),
        ][index];
        let mut overrides = HashMap::new();
        for row in modern.lines() {
            let mut fields = row.split('\t');
            let tag = fields.next().unwrap();
            let style = fields.next().unwrap().parse::<usize>().unwrap();
            let patterns = overrides.entry(tag).or_insert_with(|| by_tag[tag].clone());
            std::sync::Arc::make_mut(patterns)[style] = fields.next().unwrap();
        }
        let names = [
            include_str!("../../runtime_data/time-names-8.tsv"),
            include_str!("../../runtime_data/time-names-11.tsv"),
            include_str!("../../runtime_data/time-names-17.tsv"),
            include_str!("../../runtime_data/time-names-21.tsv"),
            include_str!("../../runtime_data/time-names-25.tsv"),
        ][index];
        let mut time_names = HashMap::new();
        for row in names.lines() {
            let mut fields = row.split('\t');
            let tag = fields.next().unwrap();
            let slot = fields.next().unwrap().parse::<usize>().unwrap();
            let data = time_names
                .entry(tag)
                .or_insert_with(|| Box::new(std::array::from_fn(|_| None)));
            data[slot] = Some(fields.next().unwrap().split('\u{1f}').collect());
        }
        // Each row shares a set of localized labels across equivalent locales.
        let text = [
            include_str!("../../runtime_data/time-text-8.tsv"),
            include_str!("../../runtime_data/time-text-11.tsv"),
            include_str!("../../runtime_data/time-text-17.tsv"),
            include_str!("../../runtime_data/time-text-21.tsv"),
            include_str!("../../runtime_data/time-text-25.tsv"),
        ][index];
        let mut time_text = HashMap::new();
        for row in text.lines() {
            let mut fields = row.split('\t');
            let tags = fields.next().unwrap();
            let mut next = || fields.next().expect("time display name");
            let mut data = TimeText {
                era_and_calendar: std::array::from_fn(|_| next()),
                months: [[""; 12]; 2],
                weekdays: [[""; 8]; 2],
            };
            for style in 0..2 {
                data.months[style] = std::array::from_fn(|_| next());
                // Convert ISO Monday-first data to DateFormatSymbols' Sunday-first indexing.
                for day in 1..=7 {
                    data.weekdays[style][day % 7 + 1] = next();
                }
            }
            let labels = std::sync::Arc::new(data);
            for tag in tags.split(',') {
                time_text.insert(tag, labels.clone());
            }
        }
        let offsets = [
            "",
            "",
            include_str!("../../runtime_data/date-time-offset-17.tsv"),
            include_str!("../../runtime_data/date-time-offset-21.tsv"),
            include_str!("../../runtime_data/date-time-offset-25.tsv"),
        ][index]
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .collect::<HashMap<_, _>>();
        data.lines()
            .enumerate()
            .map(|(row, line)| {
                let mut fields = line.split('\t');
                let mut next = || fields.next().expect("OpenJDK date symbols field");
                let tag = next();
                let split = |text: &'static str| text.split('\u{1f}').collect();
                (
                    tag,
                    Symbols {
                        first_day: next().parse().unwrap(),
                        min_days: next().parse().unwrap(),
                        calendar: next(),
                        pattern: next(),
                        time_text: time_text[tag].clone(),
                        periods: periods.remove(tag),
                        calendar_eras: CalendarLabels::for_locale(index, row),
                        time_names: time_names.remove(tag),
                        time_styles: overrides.get(tag).unwrap_or(&by_tag[tag]).clone(),
                        styles: by_tag[tag].clone(),
                        months: split(next()),
                        short_months: split(next()),
                        standalone: split(next()),
                        short_standalone: split(next()),
                        weekdays: split(next()),
                        short_weekdays: split(next()),
                        am_pm: split(next()),
                        eras: split(next()),
                        utc: next(),
                        gmt: next(),
                        offset_prefix: offsets.get(tag).copied().unwrap_or("GMT"),
                    },
                )
            })
            .collect()
    })
}

pub(super) fn symbols(release: i32, location: &[String; 4]) -> &'static Symbols {
    let [language, script, country, variant] = location.each_ref().map(String::as_str);
    let language = match language {
        "iw" => "he",
        "ji" => "yi",
        "in" => "id",
        "" => "und",
        language => language,
    };
    let tag = |fields: &[&str]| {
        fields
            .iter()
            .copied()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("-")
    };
    let keys = [
        tag(&[language, script, country, variant]),
        tag(&[language, script, country]),
        tag(&[language, script]),
        tag(&[language, country]),
    ];
    let choices = locales(release);
    keys.iter()
        .map(String::as_str)
        .chain([language, "und"])
        .find_map(|tag| choices.get(tag))
        .expect("OpenJDK date symbols")
}
