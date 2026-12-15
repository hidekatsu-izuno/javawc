//! Pattern-based ISO chronology date-time formatting.

use super::*;

mod builder;
mod layout;
mod offset;
mod preset;
mod resolved;

pub use layout::{Layout, Plan};
pub use preset::Preset;

pub use builder::LookupEntry;
pub use resolved::Resolved;

pub const DATE: i32 = 1;
pub const TIME: i32 = 2;
pub const ZONE: i32 = 4;
pub const OFFSET: i32 = 8;
// Partial dates share LocalDate storage, but do not expose the filler fields.
pub const YEAR_ONLY: i32 = 16;
pub const YEAR_MONTH: i32 = 32;
pub const MONTH_DAY: i32 = 64;

pub struct Names<'a> {
    pub eras: [&'a [&'a str]; 6],
    pub narrow_months: [&'a [&'a str]; 2],
    pub narrow_weekdays: [&'a [&'a str]; 2],
    pub months: &'a [&'a str],
    pub short_months: &'a [&'a str],
    pub standalone_months: &'a [&'a str],
    pub short_standalone_months: &'a [&'a str],
    pub standalone_weekdays: &'a [&'a str],
    pub short_standalone_weekdays: &'a [&'a str],
    pub weekdays: &'a [&'a str],
    pub short_weekdays: &'a [&'a str],
    pub offset_prefix: &'a str,
    pub am_pm: &'a [&'a str],
}

#[derive(Clone, Default)]
pub struct Pattern {
    parts: Vec<Part>,
    open: Vec<usize>,
}

#[derive(Clone)]
enum Part {
    // Relative spans survive append(formatter) without rebasing indices.
    Start(usize),
    End,
    Invalid(String),
    Literal(Vec<u16>),
    Insensitive(bool),
    Field(Field, usize),
    Boundary,
    Number(builder::Number),
    Lookup(std::sync::Arc<builder::TextLookup>),
    IsoTime,
    IsoOffset {
        require_minutes: bool,
        optional: bool,
    },
    IsoRegion,
    Rfc1123,
}

#[derive(Clone, Copy)]
enum Field {
    Era(bool),
    Year(bool),
    Month(bool),
    Day,
    Weekday(bool),
    Hour,
    ClockHourOfDay,
    ClockHourOfHalfDay,
    HourOfHalfDay,
    AmPm,
    Minute,
    Second,
    Fraction,
    Zone(bool),
    Offset(u8),
}

impl Pattern {
    // Localized formatters defer pattern resolution failures until use.
    pub fn localized(template: &str) -> Self {
        Self::compile(&template.encode_utf16().collect::<Vec<_>>()).unwrap_or_else(|error| Self {
            parts: vec![Part::Invalid(error)],
            open: Vec::new(),
        })
    }

    pub fn compile(pattern: &[u16]) -> Result<Self, String> {
        let mut compiled = Self::default();
        compiled.append_pattern(pattern)?;
        compiled.close_optionals();
        Ok(compiled)
    }

    pub fn optional_start(&mut self) {
        self.open.push(self.parts.len());
        self.parts.push(Part::Start(usize::MAX));
    }

    pub fn optional_end(&mut self) -> bool {
        let Some(start) = self.open.pop() else {
            return false;
        };
        if self.parts.len() == start + 1 {
            self.parts.pop();
        } else {
            self.parts.push(Part::End);
            self.parts[start] = Part::Start(self.parts.len() - start);
        }
        true
    }

    pub fn close_optionals(&mut self) {
        while self.optional_end() {}
    }

    pub fn case_insensitive(&mut self, insensitive: bool) {
        self.parts.push(Part::Insensitive(insensitive));
    }

    pub fn append_literal(&mut self, literal: Vec<u16>) {
        if !literal.is_empty() {
            self.parts.push(Part::Literal(literal));
        }
    }

    pub fn append_pattern(&mut self, pattern: &[u16]) -> Result<(), String> {
        let mut literal = Vec::new();
        let mut input = pattern;
        let mut quoted = false;
        while let Some((&unit, remaining)) = input.split_first() {
            input = remaining;
            if unit == u16::from(b'\'') {
                if input.first() == Some(&unit) {
                    literal.push(unit);
                    input = &input[1..];
                } else {
                    self.append_literal(std::mem::take(&mut literal));
                    quoted = !quoted;
                }
            } else if !quoted && u8::try_from(unit).is_ok_and(|value| value.is_ascii_alphabetic()) {
                let letter = unit as u8;
                let repeated = input.iter().take_while(|&&next| next == unit).count();
                input = &input[repeated..];
                let count = repeated + 1;
                self.append_literal(std::mem::take(&mut literal));
                let field = match letter {
                    b'G' if count <= 5 => Field::Era(false),
                    b'y' | b'u' if count <= 19 => Field::Year(letter == b'y'),
                    b'M' | b'L' if count <= 5 => Field::Month(letter == b'L'),
                    b'd' if count <= 2 => Field::Day,
                    b'c' if (3..=5).contains(&count) => Field::Weekday(true),
                    b'E' if count <= 5 => Field::Weekday(false),
                    b'H' if count <= 2 => Field::Hour,
                    b'k' if count <= 2 => Field::ClockHourOfDay,
                    b'h' if count <= 2 => Field::ClockHourOfHalfDay,
                    b'K' if count <= 2 => Field::HourOfHalfDay,
                    b'a' if count == 1 => Field::AmPm,
                    b'm' if count <= 2 => Field::Minute,
                    b's' if count <= 2 => Field::Second,
                    b'S' if count <= 9 => Field::Fraction,
                    b'z' if count <= 4 => Field::Zone(false),
                    b'V' if count == 2 => Field::Zone(true),
                    b'X' | b'x' | b'Z' if count <= 5 => Field::Offset(letter),
                    b'G' | b'y' | b'u' | b'M' | b'L' | b'd' | b'E' | b'H' | b'k' | b'h' | b'K'
                    | b'a' | b'm' | b's' | b'S' | b'z' | b'X' | b'x' | b'Z' => {
                        return Err(format!("Too many pattern letters: {}", char::from(letter)));
                    }
                    b'V' => return Err("Pattern letter count must be 2: V".into()),
                    _ => return Err(format!("Unknown pattern letter: {}", char::from(letter))),
                };
                self.parts.push(Part::Field(field, count));
            } else if !quoted && matches!(unit, 91 | 93) {
                self.append_literal(std::mem::take(&mut literal));
                if unit == u16::from(b'[') {
                    self.optional_start();
                } else if !self.optional_end() {
                    return Err("Pattern invalid as it contains ] without previous [".into());
                }
            } else if !quoted && matches!(unit, 35 | 123 | 125) {
                self.append_literal(std::mem::take(&mut literal));
                return Err(format!(
                    "Pattern includes reserved character: '{}'",
                    unit as u8 as char
                ));
            } else {
                literal.push(unit);
            }
        }
        if quoted {
            return Err(format!(
                "Pattern ends with an incomplete string literal: {}",
                String::from_utf16_lossy(pattern)
            ));
        }
        self.append_literal(literal);
        Ok(())
    }

    pub fn format(
        &self,
        value: DateTime,
        available: i32,
        zone: Option<&str>,
        names: &Names<'_>,
        release: i32,
    ) -> Result<Vec<u16>, (String, bool)> {
        let mut output = Vec::new();
        let mut checkpoints = Vec::new();
        let mut index = 0;
        while index < self.parts.len() {
            match &self.parts[index] {
                Part::Start(span) => checkpoints.push((index.saturating_add(*span), output.len())),
                Part::End => {
                    checkpoints.pop();
                }
                part => {
                    if let Err(error) = part.render(
                        &mut output,
                        value,
                        available,
                        zone,
                        names,
                        release,
                        !checkpoints.is_empty(),
                    ) {
                        // Only a missing field suppresses the enclosing optional.
                        if error.1
                            && let Some((end, length)) = checkpoints.pop()
                        {
                            output.truncate(length);
                            index = end;
                            continue;
                        }
                        return Err(error);
                    }
                }
            }
            index += 1;
        }
        Ok(output)
    }

    pub fn parse(
        &self,
        text: &[u16],
        names: &Names<'_>,
        override_zone: Option<&str>,
        release: i32,
        resolver: Resolver,
    ) -> Result<(DateTime, Option<String>), ParseError> {
        self.parse_fields(text, names, false, release)?
            .zoned(override_zone, release, resolver)
    }

    pub fn parse_temporal(
        &self,
        text: &[u16],
        names: &Names<'_>,
        override_zone: Option<&str>,
        insensitive: bool,
        release: i32,
        resolver: Resolver,
    ) -> Result<Resolved, ParseError> {
        self.parse_fields(text, names, insensitive, release)?
            .resolve(override_zone, release, resolver)
    }

    pub fn parse_prefix(
        &self,
        text: &[u16],
        names: &Names<'_>,
        release: i32,
    ) -> Result<(Option<Resolved>, usize), ParseError> {
        let (parsed, length) = self.read_prefix(text, names, false, release)?;
        Ok((parsed.resolve(None, release, Resolver::Smart).ok(), length))
    }

    fn parse_fields(
        &self,
        text: &[u16],
        names: &Names<'_>,
        insensitive: bool,
        release: i32,
    ) -> Result<Parsed, ParseError> {
        let (fields, length) = self.read_prefix(text, names, insensitive, release)?;
        if length != text.len() {
            return Err(ParseError::trailing(length));
        }
        Ok(fields)
    }

    fn read_prefix(
        &self,
        text: &[u16],
        names: &Names<'_>,
        mut insensitive: bool,
        release: i32,
    ) -> Result<(Parsed, usize), ParseError> {
        let mut parser = Parser { text, position: 0 };
        let mut fields = Parsed::default();
        let mut checkpoints = Vec::new();
        let mut index = 0;
        while index < self.parts.len() {
            match &self.parts[index] {
                Part::Start(span) => {
                    checkpoints.push((index.saturating_add(*span), parser.position, fields.clone()))
                }
                Part::End => {
                    checkpoints.pop();
                }
                part => {
                    if let Err(error) = part.read(
                        &mut parser,
                        &mut fields,
                        &self.parts[index + 1..],
                        names,
                        &mut insensitive,
                        release,
                    ) {
                        // Case directives are parser settings, not parsed field values.
                        if error.cause.is_none()
                            && let Some((end, position, previous)) = checkpoints.pop()
                        {
                            fields = previous;
                            parser.position = position;
                            index = end;
                            continue;
                        }
                        return Err(error);
                    }
                }
            }
            index += 1;
        }
        Ok((fields, parser.position))
    }
}

impl Part {
    fn render(
        &self,
        output: &mut Vec<u16>,
        value: DateTime,
        available: i32,
        zone: Option<&str>,
        names: &Names<'_>,
        release: i32,
        optional: bool,
    ) -> Result<(), (String, bool)> {
        let (field, width) = match self {
            Part::Start(_) | Part::End => unreachable!(),
            Part::Invalid(message) => return Err((message.clone(), false)),
            Part::Literal(text) => {
                output.extend_from_slice(text);
                return Ok(());
            }
            Part::Insensitive(_) | Part::Boundary => return Ok(()),
            Part::Lookup(table) => {
                table.format(value, available, release, output)?;
                return Ok(());
            }
            Part::Number(number) => {
                output.extend(number.format(value, available, release)?.encode_utf16());
                return Ok(());
            }
            Part::IsoTime | Part::Rfc1123 => {
                let (style, required) = if matches!(self, Part::IsoTime) {
                    (ISO_TIME, TIME)
                } else {
                    (RFC_1123, DATE | TIME | OFFSET)
                };
                for (bit, field) in [
                    (DATE, "DayOfMonth"),
                    (TIME, "HourOfDay"),
                    (OFFSET, "OffsetSeconds"),
                ] {
                    if required & bit != 0 && available & bit == 0 {
                        return Err((format!("Unsupported field: {field}"), true));
                    }
                }
                output.extend(
                    value
                        .format(style, zone)
                        .map_err(|message| (message, false))?
                        .encode_utf16(),
                );
                return Ok(());
            }
            Part::IsoOffset { optional, .. } => {
                if *optional && available & OFFSET == 0 {
                    return Ok(());
                }
                if available & OFFSET == 0 {
                    return Err(("Unsupported field: OffsetSeconds".into(), true));
                }
                output.extend(offset_id(value.offset).encode_utf16());
                return Ok(());
            }
            Part::IsoRegion => {
                if let Some(id) = zone.filter(|id| !id.starts_with(['+', '-']) && *id != "Z") {
                    output.push(u16::from(b'['));
                    output.extend(id.encode_utf16());
                    output.push(u16::from(b']'));
                }
                return Ok(());
            }
            Part::Field(field, width) => (*field, *width),
        };
        let (required, name, selector) = field.attributes();
        if available & required == 0 {
            if required == ZONE && !optional {
                return Err(("Unable to extract ZoneId from temporal".into(), false));
            }
            return Err((format!("Unsupported field: {name}"), true));
        }
        let number = value.field(selector);
        match field {
            Field::Era(standalone) => {
                let labels = names.era_names(standalone, width);
                output.extend(labels[usize::from(number > 0)].encode_utf16());
            }
            Field::Month(standalone) if width >= 3 => {
                let table = names.months(standalone, width);
                output.extend(table[number as usize - 1].encode_utf16());
            }
            Field::Weekday(standalone) => {
                let table = names.weekdays(standalone, width);
                output.extend(table[number as usize % 7 + 1].encode_utf16());
            }
            Field::Year(era) => {
                let year = if era && number <= 0 {
                    1 - number
                } else {
                    number
                };
                let magnitude = year.unsigned_abs();
                let text = if width == 2 {
                    format!("{:02}", magnitude % 100)
                } else if year < 0 {
                    format!("-{magnitude:0width$}")
                } else if width >= 4 && magnitude.to_string().len() > width {
                    format!("+{year}")
                } else {
                    format!("{year:0width$}")
                };
                output.extend(text.encode_utf16());
            }
            Field::Fraction => {
                let digits = value.nanos / 10_i32.pow((9 - width) as u32);
                output.extend(format!("{digits:0width$}").encode_utf16());
            }
            Field::AmPm => output.extend(names.am_pm[(number / 12) as usize].encode_utf16()),
            Field::ClockHourOfDay => {
                let hour = if number == 0 { 24 } else { number };
                output.extend(format!("{hour:0width$}").encode_utf16());
            }
            Field::ClockHourOfHalfDay | Field::HourOfHalfDay => {
                let hour = number % 12;
                let hour = if hour == 0 && matches!(field, Field::ClockHourOfHalfDay) {
                    12
                } else {
                    hour
                };
                output.extend(format!("{hour:0width$}").encode_utf16());
            }
            Field::Offset(letter) => {
                output.extend(
                    offset::render(value.offset, letter, width, names.offset_prefix).encode_utf16(),
                );
            }
            Field::Zone(id_only) => {
                let id = zone.map_or_else(|| offset_id(value.offset), str::to_owned);
                let abbreviation = (!id_only && width <= 3)
                    .then(|| region_rules(&id))
                    .flatten()
                    .and_then(|rules| {
                        let at = Timestamp::from_second(value.seconds).ok()?;
                        Some(rules.to_offset_info(at).abbreviation().to_owned())
                    });
                output.extend(abbreviation.as_deref().unwrap_or(&id).encode_utf16());
            }
            _ => output.extend(format!("{number:0width$}").encode_utf16()),
        }
        Ok(())
    }

    fn read(
        &self,
        parser: &mut Parser<'_>,
        fields: &mut Parsed,
        following: &[Part],
        names: &Names<'_>,
        case_insensitive: &mut bool,
        release: i32,
    ) -> Result<(), ParseError> {
        let first = parser.position;
        let insensitive = *case_insensitive;
        let (field, width) = match self {
            Part::Start(_) | Part::End => unreachable!(),
            Part::Literal(literal) => {
                let tail = &parser.text[parser.position..];
                if !tail.get(..literal.len()).is_some_and(|value| {
                    value == literal || insensitive && insensitive_eq(value, literal)
                }) {
                    return Err(ParseError::syntax(parser.position));
                }
                parser.position += literal.len();
                return Ok(());
            }
            Part::Insensitive(value) => {
                *case_insensitive = *value;
                return Ok(());
            }
            Part::Invalid(message) => return Err(ParseError::invalid(message.clone())),
            Part::Boundary => return Ok(()),
            Part::Lookup(table) => {
                table.parse(parser, fields, insensitive, release)?;
                return Ok(());
            }
            Part::Number(number) => {
                number.parse(parser, following, fields, release)?;
                return Ok(());
            }
            Part::IsoTime => {
                fields.parse_time(parser, false)?;
                return Ok(());
            }
            Part::IsoOffset { optional: true, .. } => {
                if let Some(offset) = parser.optional_offset() {
                    set(&mut fields.offset, offset, first)?;
                }
                return Ok(());
            }
            Part::IsoOffset {
                require_minutes, ..
            } => {
                set(
                    &mut fields.offset,
                    parser.offset(false, *require_minutes || release == 8)?,
                    first,
                )?;
                return Ok(());
            }
            Part::IsoRegion => {
                if fields.offset.is_some()
                    && let Some((end, zone)) = builder::iso_region(parser)
                {
                    fields.zone = Some(zone);
                    parser.position = end;
                    *case_insensitive = false;
                }
                return Ok(());
            }
            Part::Rfc1123 => {
                fields.parse_rfc(parser, release)?;
                return Ok(());
            }
            Part::Field(field, width) => (*field, *width),
        };
        let number_width = if width == 1 { 2 } else { width };
        match field {
            Field::Era(standalone) => {
                let labels = names.era_names(standalone, width);
                let era = parse_name(parser, labels, insensitive)?;
                set(&mut fields.era, era as i64, first)?;
            }
            Field::Year(era) => {
                let negative = width != 2 && parser.take(b'-');
                let positive = !negative && width >= 4 && parser.take(b'+');
                let digits = parser.position;
                let max = if width == 2 {
                    2
                } else {
                    reserved_width(parser, following, width, width.max(10), release)
                };
                let year =
                    year_digits(parser, width, max).ok_or_else(|| ParseError::syntax(first))?;
                let count = parser.position - digits;
                if (negative && year == 0)
                    || (width >= 4 && !negative && positive != (count > width))
                {
                    return Err(ParseError::syntax(first));
                }
                let year = if width == 2 {
                    year + 2000
                } else if negative {
                    -year
                } else {
                    year
                };
                let slot = if era {
                    &mut fields.year_of_era
                } else {
                    &mut fields.year
                };
                set(slot, year, first)?;
            }
            Field::Month(standalone) if width >= 3 => {
                let values = names.months(standalone, width);
                let month = (parse_name(parser, values, insensitive)? + 1) as i64;
                set(&mut fields.month, month, first)?;
            }
            Field::Weekday(standalone) => {
                let values = names.weekdays(standalone, width);
                let weekday = ((parse_name(parser, values, insensitive)? + 5) % 7 + 1) as i64;
                set(&mut fields.weekday, weekday, first)?;
            }
            Field::AmPm => {
                let half_day = parse_name(parser, names.am_pm, insensitive)? as i64;
                set(&mut fields.am_pm, half_day, first)?;
            }
            Field::Month(_)
            | Field::Day
            | Field::Hour
            | Field::ClockHourOfDay
            | Field::ClockHourOfHalfDay
            | Field::HourOfHalfDay
            | Field::Minute
            | Field::Second => {
                let target = match field {
                    Field::Month(_) => &mut fields.month,
                    Field::Day => &mut fields.day,
                    Field::Hour => &mut fields.hour,
                    Field::ClockHourOfDay => &mut fields.clock_hour_day,
                    Field::ClockHourOfHalfDay => &mut fields.clock_hour_half,
                    Field::HourOfHalfDay => &mut fields.hour_half,
                    Field::Minute => &mut fields.minute,
                    _ => &mut fields.second,
                };
                let max = reserved_width(parser, following, width, number_width, release);
                set(target, parser.number(width, max)?, first)?;
            }
            Field::Fraction => {
                // Older fraction parsers point at the first invalid digit
                // when the full field fits, but at its start for short input.
                let digits = if matches!(release, 8 | 11) && parser.text.len() - first >= width {
                    let mut digits = 0;
                    for _ in 0..width {
                        digits = digits * 10
                            + parser
                                .digit()
                                .ok_or_else(|| ParseError::syntax(parser.position))?;
                    }
                    digits
                } else {
                    parser.number(width, width)? as i32
                };
                let nanos = digits * 10_i32.pow((9 - width) as u32);
                set(&mut fields.nanos, nanos, first)?;
            }
            Field::Offset(letter) => {
                let value = offset::parse(
                    parser,
                    letter,
                    width,
                    insensitive,
                    release,
                    names.offset_prefix,
                )?;
                set(&mut fields.offset, value, first)?;
            }
            Field::Zone(_) => {
                let length = parser.text[first..]
                    .iter()
                    .take_while(|&&unit| {
                        u8::try_from(unit).is_ok_and(|value| {
                            value.is_ascii_alphanumeric() || b"_/:+-~.".contains(&value)
                        })
                    })
                    .count();
                let id = String::from_utf16_lossy(&parser.text[first..first + length]);
                fields.zone =
                    Some(parse_zone(&id, insensitive).ok_or_else(|| ParseError::syntax(first))?);
                parser.position += length;
            }
        }
        Ok(())
    }
}

fn year_digits(parser: &mut Parser<'_>, min: usize, max: usize) -> Option<i64> {
    let start = parser.position;
    let mut value = 0i64;
    for _ in 0..max {
        let Some(digit) = parser.digit() else { break };
        value = value.checked_mul(10)?.checked_add(i64::from(digit))?;
    }
    (parser.position - start >= min).then_some(value)
}

fn set<T: Copy + PartialEq>(
    target: &mut Option<T>,
    value: T,
    index: usize,
) -> Result<(), ParseError> {
    if target.is_some_and(|prior| prior != value) {
        return Err(ParseError::syntax(index));
    }
    *target = Some(value);
    Ok(())
}

fn reserved_width(
    parser: &Parser<'_>,
    following: &[Part],
    min: usize,
    max: usize,
    release: i32,
) -> usize {
    if min == max {
        return max;
    }
    let digits = following
        .iter()
        .map_while(|part| match part {
            Part::Field(
                Field::Year(_)
                | Field::Month(_)
                | Field::Day
                | Field::Hour
                | Field::ClockHourOfDay
                | Field::ClockHourOfHalfDay
                | Field::HourOfHalfDay
                | Field::Minute
                | Field::Second,
                2,
            ) => Some(2),
            Part::Number(number) => number.fixed_width(release),
            _ => None,
        })
        .sum::<usize>();
    if digits == 0 {
        return max;
    }
    let available = parser.text[parser.position..]
        .iter()
        .take(max.saturating_add(digits))
        .take_while(|&&unit| (u16::from(b'0')..=u16::from(b'9')).contains(&unit))
        .count();
    available.saturating_sub(digits).clamp(min, max)
}

fn parse_zone(id: &str, insensitive: bool) -> Option<Zone> {
    if let Ok(exact) = zone(id, false) {
        return Some(exact);
    }
    if !insensitive {
        return None;
    }
    if let Ok(named) = zone(&id.to_ascii_uppercase(), false) {
        return Some(named);
    }
    let rules = TimeZone::get(id)
        .ok()
        .or_else(|| TimeZoneDatabase::bundled().get(id).ok())?;
    zone(rules.iana_name()?, false).ok()
}

impl Field {
    fn attributes(self) -> (i32, &'static str, i32) {
        match self {
            Self::Era(_) => (DATE | YEAR_ONLY | YEAR_MONTH, "Era", YEAR),
            Self::Year(true) => (DATE | YEAR_ONLY | YEAR_MONTH, "YearOfEra", YEAR),
            Self::Year(false) => (DATE | YEAR_ONLY | YEAR_MONTH, "Year", YEAR),
            Self::Month(_) => (DATE | YEAR_MONTH | MONTH_DAY, "MonthOfYear", MONTH),
            Self::Day => (DATE | MONTH_DAY, "DayOfMonth", DAY),
            Self::Weekday(_) => (DATE, "DayOfWeek", WEEKDAY),
            Self::Hour => (TIME, "HourOfDay", HOUR),
            Self::ClockHourOfDay => (TIME, "ClockHourOfDay", HOUR),
            Self::ClockHourOfHalfDay => (TIME, "ClockHourOfAmPm", HOUR),
            Self::HourOfHalfDay => (TIME, "HourOfAmPm", HOUR),
            Self::AmPm => (TIME, "AmPmOfDay", HOUR),
            Self::Minute => (TIME, "MinuteOfHour", MINUTE),
            Self::Second => (TIME, "SecondOfMinute", SECOND),
            Self::Fraction => (TIME, "NanoOfSecond", 0),
            Self::Zone(_) => (ZONE, "ZoneId", 0),
            Self::Offset(_) => (OFFSET, "OffsetSeconds", 0),
        }
    }
}

impl<'a> Names<'a> {
    fn era_names(&self, standalone: bool, width: usize) -> &'a [&'a str] {
        let style = match width {
            4 => 0,
            5 => 4,
            _ => 2,
        };
        self.eras[style + usize::from(standalone)]
    }

    pub fn months(&self, standalone: bool, width: usize) -> &'a [&'a str] {
        match (standalone, width) {
            (_, 5) => self.narrow_months[usize::from(standalone)],
            (true, 3) => self.short_standalone_months,
            (true, _) => self.standalone_months,
            (false, 3) => self.short_months,
            _ => self.months,
        }
    }

    pub fn weekdays(&self, standalone: bool, width: usize) -> &'a [&'a str] {
        if width == 5 {
            return self.narrow_weekdays[usize::from(standalone)];
        }
        if standalone {
            return if width <= 3 {
                self.short_standalone_weekdays
            } else {
                self.standalone_weekdays
            };
        }
        if width <= 3 {
            self.short_weekdays
        } else {
            self.weekdays
        }
    }
}

fn parse_name(
    parser: &mut Parser<'_>,
    options: &[&str],
    insensitive: bool,
) -> Result<usize, ParseError> {
    let input = &parser.text[parser.position..];
    let (index, len) = options
        .iter()
        .enumerate()
        .filter_map(|(index, text)| {
            let text: Vec<_> = text.encode_utf16().collect();
            if text.is_empty() {
                return None;
            }
            let value = input.get(..text.len())?;
            (value == text || insensitive && insensitive_eq(value, &text))
                .then_some((index, text.len()))
        })
        .max_by_key(|&(_, len)| len)
        .ok_or_else(|| ParseError::syntax(parser.position))?;
    parser.position += len;
    Ok(index)
}

fn insensitive_eq(left: &[u16], right: &[u16]) -> bool {
    left.iter().zip(right).all(|(&left, &right)| {
        left == right
            || char::from_u32(left.into())
                .zip(char::from_u32(right.into()))
                .is_some_and(|(left, right)| {
                    left.to_uppercase().eq(right.to_uppercase())
                        || left.to_lowercase().eq(right.to_lowercase())
                })
    })
}

#[derive(Clone, Default)]
struct Parsed {
    year: Option<i64>,
    era: Option<i64>,
    year_of_era: Option<i64>,
    month: Option<i64>,
    day: Option<i64>,
    weekday: Option<i64>,
    hour: Option<i64>,
    clock_hour_day: Option<i64>,
    clock_hour_half: Option<i64>,
    hour_half: Option<i64>,
    am_pm: Option<i64>,
    minute: Option<i64>,
    second: Option<i64>,
    nanos: Option<i32>,
    zone: Option<Zone>,
    offset: Option<i32>,
    remaining: Vec<(super::super::chrono::Field, i64)>,
}

impl Parsed {
    fn zoned(
        self,
        override_zone: Option<&str>,
        release: i32,
        resolver: Resolver,
    ) -> Result<(DateTime, Option<String>), ParseError> {
        let resolved = self.resolve(override_zone, release, resolver)?;
        let local = resolved.local_seconds().ok_or_else(|| {
            ParseError::invalid("Unable to obtain ZonedDateTime from parsed fields")
        })?;
        let nanos = resolved
            .time
            .map_or(0, |time| (time % 1_000_000_000) as i32);
        let zone = resolved.zone.or_else(|| resolved.offset.map(Zone::fixed)).ok_or_else(|| {
            let time = DateTime { seconds: local, nanos, offset: 0 };
            let text = time.format(LOCAL_DATE_TIME_TEXT, None).unwrap();
            ParseError::invalid(format!("Unable to obtain ZonedDateTime from TemporalAccessor: {{}},ISO resolved to {text} of type java.time.format.Parsed"))
        })?;
        let instant = resolved.instant.expect("date, time, and zone");
        let value = DateTime {
            seconds: instant,
            nanos,
            offset: zone.offset(instant),
        };
        let region = (!zone.id.starts_with(['+', '-']) && zone.id != "Z").then_some(zone.id);
        Ok((value, region))
    }
}
