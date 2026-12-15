//! The date, time, and unresolved fields exposed by a formatter's parse result.

use super::{super::super::chrono, *};
use chrono::{ABSENT, Field, NANOS_PER_SECOND};

pub struct Resolved {
    pub date: Option<i64>,
    pub time: Option<i64>,
    pub instant: Option<i64>,
    pub offset: Option<i32>,
    pub(super) zone: Option<Zone>,
    remaining: Vec<(Field, i64)>,
}

impl Resolved {
    pub fn from_instant(instant: crate::wasm::archive_runtime::instant::Instant) -> Self {
        let nanos = i64::from(instant.nanos);
        Self {
            date: None,
            time: None,
            instant: Some(instant.seconds),
            offset: None,
            zone: None,
            remaining: vec![
                (Field::NanoOfSecond, nanos),
                (Field::MicroOfSecond, nanos / 1000),
                (Field::MilliOfSecond, nanos / 1_000_000),
            ],
        }
    }

    pub(super) fn fixed_local(day: i64, time: Option<i64>) -> Self {
        Self {
            date: Some(day),
            time,
            instant: None,
            offset: None,
            zone: None,
            remaining: Vec::new(),
        }
    }

    pub(in crate::wasm::archive_runtime::zoned_date_time) fn from_iso(
        parsed: IsoParts,
        mode: i32,
        release: i32,
        override_zone: Option<&str>,
    ) -> Self {
        let date = (!time_only(mode)).then_some(parsed.local_seconds.div_euclid(DAY_SECONDS));
        let time = (!date_only(mode)).then_some(
            parsed.local_seconds.rem_euclid(DAY_SECONDS) * NANOS_PER_SECOND
                + i64::from(parsed.nanos),
        );
        let zone = parsed
            .zone
            .or_else(|| override_zone.and_then(|id| zone(id, false).ok()));
        let mut value = Self {
            date,
            time,
            zone,
            instant: None,
            offset: parsed.offset,
            remaining: Vec::new(),
        };
        value.resolve_instant(release);
        value
    }

    pub fn zone_id(&self) -> Option<&str> {
        self.zone.as_ref().map(|zone| zone.id.as_str())
    }

    pub fn get(&self, field: Field, release: i32) -> Option<i64> {
        match field {
            Field::InstantSeconds => self.instant,
            Field::OffsetSeconds => self.offset.map(i64::from),
            _ => self
                .remaining
                .iter()
                .find_map(|&(candidate, value)| (candidate == field).then_some(value))
                .or_else(|| {
                    chrono::execute(
                        release,
                        chrono::FIELD_GET,
                        field as i32,
                        [
                            self.date.unwrap_or(ABSENT),
                            self.time.unwrap_or(ABSENT),
                            0,
                            0,
                        ],
                    )
                    .ok()
                    .map(|result| result[0])
                }),
        }
    }

    pub(super) fn local_seconds(&self) -> Option<i64> {
        Some(self.date? * DAY_SECONDS + self.time? / NANOS_PER_SECOND)
    }

    fn resolve_instant(&mut self, release: i32) {
        if let Some(local) = self.local_seconds() {
            let zone_offset = self.zone.as_ref().map(|zone| zone.local_offsets(local).1);
            let offset = if release == 8 {
                zone_offset.or(self.offset)
            } else {
                self.offset.or(zone_offset)
            };
            self.instant = offset.map(|offset| local - i64::from(offset));
        }
    }
}

impl Parsed {
    pub(super) fn resolve(
        mut self,
        override_zone: Option<&str>,
        release: i32,
        resolver: Resolver,
    ) -> Result<Resolved, ParseError> {
        self.resolve_clock(release, resolver)?;
        self.resolve_time_fields(release)?;
        let mut date = self.date(resolver)?;
        let (time, next_day) = self.time(resolver)?;
        if let Some(time) = time {
            self.check_clock(time)?;
        }
        if let Some(day) = &mut date {
            *day += next_day;
            range(
                "EpochDay",
                *day,
                epoch_day(-MAX_YEAR, 1, 1),
                epoch_day(MAX_YEAR, 12, 31),
            )?;
        }
        let instant = self.unresolved(Field::InstantSeconds);
        let mut remaining = std::mem::take(&mut self.remaining);
        if date.is_none() {
            remaining.extend(
                [
                    (Field::Year, self.year),
                    (Field::YearOfEra, self.year_of_era),
                    (Field::Era, self.era),
                    (Field::MonthOfYear, self.month),
                    (Field::DayOfMonth, self.day),
                    (Field::DayOfWeek, self.weekday),
                ]
                .into_iter()
                .filter_map(|(field, value)| Some((field, value?))),
            );
        }
        if time.is_none() {
            remaining.extend(
                [
                    (Field::HourOfDay, self.hour),
                    (Field::HourOfAmPm, self.hour_half),
                    (Field::AmPmOfDay, self.am_pm),
                    (Field::MinuteOfHour, self.minute),
                    (Field::SecondOfMinute, self.second),
                    (Field::NanoOfSecond, self.nanos.map(i64::from)),
                ]
                .into_iter()
                .filter_map(|(field, value)| Some((field, value?))),
            );
        }
        let mut result = Resolved {
            date,
            time,
            instant,
            offset: self.offset,
            zone: self
                .zone
                .or_else(|| override_zone.and_then(|id| zone(id, false).ok())),
            remaining,
        };
        if result.local_seconds().is_some()
            && self.offset.is_some_and(|offset| offset.abs() > MAX_OFFSET)
        {
            return Err(ParseError::invalid(
                "Zone offset not in valid range: -18:00 to +18:00",
            ));
        }
        result.resolve_instant(release);
        Ok(result)
    }

    fn unresolved(&self, field: Field) -> Option<i64> {
        self.remaining
            .iter()
            .find_map(|&(candidate, value)| (candidate == field).then_some(value))
    }

    fn resolve_time_fields(&mut self, release: i32) -> Result<(), ParseError> {
        for (field, unit) in [
            (Field::NanoOfDay, 1),
            (Field::MicroOfDay, 1_000),
            (Field::MilliOfDay, 1_000_000),
            (Field::SecondOfDay, NANOS_PER_SECOND),
            (Field::MinuteOfDay, 60 * NANOS_PER_SECOND),
        ] {
            let Some(value) = self.unresolved(field) else {
                continue;
            };
            let [min, _, _, max] = field.range(release).0;
            range(field.label(), value, min, max)?;
            let nanos = value * unit;
            let seconds = nanos / NANOS_PER_SECOND;
            set_hour(&mut self.hour, seconds / 3_600, "HourOfDay", field.label())?;
            set_hour(
                &mut self.minute,
                seconds / 60 % 60,
                "MinuteOfHour",
                field.label(),
            )?;
            if field != Field::MinuteOfDay {
                set_hour(
                    &mut self.second,
                    seconds % 60,
                    "SecondOfMinute",
                    field.label(),
                )?;
            }
            if unit < NANOS_PER_SECOND {
                let mut prior = self.nanos.map(i64::from);
                set_hour(
                    &mut prior,
                    nanos % NANOS_PER_SECOND,
                    "NanoOfSecond",
                    field.label(),
                )?;
                self.nanos = prior.map(|value| value as i32);
            }
        }
        Ok(())
    }

    // Keep the three year-related fields independent until resolution. A
    // strict parse without a sign or era can leave YearOfEra unresolved.
    fn resolve_year(&mut self, resolver: Resolver) -> Result<(), ParseError> {
        let Some(value) = self.year_of_era else {
            if let Some(era) = self.era {
                range("Era", era, 0, 1)?;
            }
            return Ok(());
        };
        if resolver != Resolver::Lenient && !(1..=MAX_YEAR + 1).contains(&value) {
            return Err(ParseError::invalid(format!(
                "Invalid value for YearOfEra (valid values 1 - 999999999/1000000000): {value}"
            )));
        }
        let bce = match self.era {
            Some(0) => true,
            Some(1) => false,
            Some(other) => {
                return Err(ParseError::invalid(format!(
                    "Invalid value for era: {other}"
                )));
            }
            None => match self.year {
                Some(year) => year <= 0,
                None if resolver == Resolver::Strict => return Ok(()),
                None => false,
            },
        };
        let year = if bce {
            1i64.checked_sub(value)
                .ok_or_else(|| ParseError::invalid("long overflow"))?
        } else {
            value
        };
        if let Some(previous) = self.year
            && previous != year
        {
            return Err(ParseError::invalid(format!(
                "Conflict found: Year {previous} differs from Year {year}"
            )));
        }
        self.year = Some(year);
        self.year_of_era = None;
        self.era = None;
        Ok(())
    }

    fn date(&mut self, resolver: Resolver) -> Result<Option<i64>, ParseError> {
        if let Some(epoch) = self.unresolved(Field::EpochDay) {
            range(
                "EpochDay",
                epoch,
                epoch_day(-MAX_YEAR, 1, 1),
                epoch_day(MAX_YEAR, 12, 31),
            )?;
            let (year, month, day) = civil_date(epoch);
            for (name, parsed, actual) in [
                ("Year", self.year, year),
                ("Era", self.era, i64::from(year >= 1)),
                (
                    "YearOfEra",
                    self.year_of_era,
                    if year >= 1 { year } else { 1 - year },
                ),
                ("MonthOfYear", self.month, i64::from(month)),
                ("DayOfMonth", self.day, i64::from(day)),
                ("DayOfWeek", self.weekday, (epoch + 3).rem_euclid(7) + 1),
            ] {
                if let Some(parsed) = parsed
                    && parsed != actual
                {
                    return Err(ParseError::invalid(format!(
                        "Conflict found: Field {name} {actual} differs from {name} {parsed} derived from {}",
                        date_text(year, month, day)
                    )));
                }
            }
            return Ok(Some(epoch));
        }
        self.resolve_year(resolver)?;
        let (Some(year), Some(month), Some(day)) = (self.year, self.month, self.day) else {
            return Ok(None);
        };
        let epoch = resolver.date(year, month, day)?;
        let (year, month, day) = civil_date(epoch);
        if let Some(era) = self.era {
            let actual = i64::from(year >= 1);
            if actual != era {
                return Err(ParseError::invalid(format!(
                    "Conflict found: Field Era {actual} differs from Era {era} derived from {}",
                    date_text(year, month, day),
                )));
            }
        }
        if let Some(weekday) = self.weekday {
            let actual = (epoch + 3).rem_euclid(7) + 1;
            if actual != weekday {
                return Err(ParseError::invalid(format!(
                    "Conflict found: Field DayOfWeek {actual} differs from DayOfWeek {weekday} derived from {}",
                    date_text(year, month, day),
                )));
            }
        }
        Ok(Some(epoch))
    }

    fn resolve_clock(&mut self, release: i32, resolver: Resolver) -> Result<(), ParseError> {
        if let Some(clock) = self.clock_hour_day.take() {
            if resolver != Resolver::Lenient && (clock != 0 || resolver == Resolver::Strict) {
                range("ClockHourOfDay", clock, 1, 24)?;
            }
            set_hour(
                &mut self.hour,
                if clock == 24 { 0 } else { clock },
                "HourOfDay",
                "ClockHourOfDay",
            )?;
        }
        if let Some(clock) = self.clock_hour_half.take() {
            if resolver != Resolver::Lenient && (clock != 0 || resolver == Resolver::Strict) {
                range("ClockHourOfAmPm", clock, 1, 12)?;
            }
            set_hour(
                &mut self.hour_half,
                if clock == 12 { 0 } else { clock },
                "HourOfAmPm",
                "ClockHourOfAmPm",
            )?;
        }
        if let Some(hour) = self.hour_half
            && resolver != Resolver::Lenient
            && (release >= 17 || self.am_pm.is_none())
        {
            range("HourOfAmPm", hour, 0, 11)?;
        }
        if let Some(half_day) = self.am_pm {
            range("AmPmOfDay", half_day, 0, 1)?;
            if let Some(hour) = self.hour_half {
                set_hour(
                    &mut self.hour,
                    half_day * 12 + hour,
                    "HourOfDay",
                    "AmPmOfDay",
                )?;
                self.hour_half = None;
                self.am_pm = None;
            } else if release >= 17
                && self.hour.is_none()
                && self.minute.is_none()
                && self.second.is_none()
                && self.nanos.is_none()
            {
                self.hour = Some(half_day * 12 + 6);
                self.am_pm = None;
            }
        }
        Ok(())
    }

    fn check_clock(&self, time: i64) -> Result<(), ParseError> {
        let hour = time / (3600 * NANOS_PER_SECOND);
        for (field, expected, actual) in [
            ("AmPmOfDay", self.am_pm, hour / 12),
            ("HourOfAmPm", self.hour_half, hour % 12),
        ] {
            if let Some(expected) = expected
                && expected != actual
            {
                let clock = DateTime {
                    seconds: time / NANOS_PER_SECOND,
                    nanos: (time % NANOS_PER_SECOND) as i32,
                    offset: 0,
                }
                .format(LOCAL_TIME_TEXT, None)
                .expect("resolved time");
                return Err(ParseError::invalid(format!(
                    "Conflict found: Field {field} {actual} differs from {field} {expected} derived from {clock}"
                )));
            }
        }
        Ok(())
    }

    fn time(&self, resolver: Resolver) -> Result<(Option<i64>, i64), ParseError> {
        let nanos = self.nanos.unwrap_or(0);
        let seconds = resolver.seconds(
            self.hour.unwrap_or(0),
            self.minute.unwrap_or(0),
            self.second.unwrap_or(0),
            nanos,
        )?;
        let resolved = self.hour.filter(|_| {
            (self.minute.is_some() || self.second.is_none() && self.nanos.is_none())
                && (self.second.is_some() || self.nanos.is_none())
        });
        let next_day = if resolved.is_some() {
            seconds.div_euclid(DAY_SECONDS)
        } else {
            0
        };
        let time =
            resolved.map(|_| seconds.rem_euclid(DAY_SECONDS) * NANOS_PER_SECOND + i64::from(nanos));
        Ok((time, next_day))
    }
}

fn set_hour(
    field: &mut Option<i64>,
    value: i64,
    target: &str,
    source: &str,
) -> Result<(), ParseError> {
    if let Some(previous) = *field
        && previous != value
    {
        return Err(ParseError::invalid(format!(
            "Conflict found: {target} {previous} differs from {target} {value} while resolving  {source}"
        )));
    }
    *field = Some(value);
    Ok(())
}
