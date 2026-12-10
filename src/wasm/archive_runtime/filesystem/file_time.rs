//! Java FileTime keeps the source granularity even when Instant saturates.

use std::cmp::Ordering;

use crate::wasm::archive_runtime::{
    gregorian::civil_date,
    instant::{Instant, MAX_SECOND, MIN_SECOND, NANOS_PER_SECOND},
};

pub const INSTANT: i32 = -1;
pub const MILLIS_METHOD: i32 = -2;
pub const NANOS: i32 = 0;
pub const MICROS: i32 = 1;
pub const MILLIS: i32 = 2;
pub const SECONDS: i32 = 3;
const DAYS: i32 = 6;
const SECONDS_PER_DAY: i64 = 86_400;
const SCALES: [i64; 7] = [
    1,
    1_000,
    1_000_000,
    NANOS_PER_SECOND,
    60_000_000_000,
    3_600_000_000_000,
    86_400_000_000_000,
];

#[derive(Clone, Copy)]
pub struct FileTime {
    pub value: i64,
    pub unit: i32,
    pub nanos: i32,
}

fn scale(unit: i32) -> i128 {
    i128::from(SCALES[unit as usize])
}

fn clamp(value: i128) -> i64 {
    value.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
}

fn convert(value: i64, from: i32, to: i32) -> i64 {
    clamp(i128::from(value) * scale(from) / scale(to))
}

impl FileTime {
    pub fn from_unix(seconds: i64, nanos: i64) -> Self {
        let (value, unit) = if nanos == 0 {
            (seconds, SECONDS)
        } else if let Some(total) = seconds
            .checked_mul(NANOS_PER_SECOND)
            .and_then(|seconds| seconds.checked_add(nanos))
        {
            (total, NANOS)
        } else {
            (
                seconds.wrapping_mul(1_000_000).wrapping_add(nanos / 1_000),
                MICROS,
            )
        };
        Self {
            value,
            unit,
            nanos: 0,
        }
    }

    pub fn to(self, unit: i32) -> i64 {
        if unit == MILLIS_METHOD {
            if self.unit != INSTANT {
                return convert(self.value, self.unit, MILLIS);
            }
            return self.value.checked_mul(1_000).map_or_else(
                || if self.value < 0 { i64::MIN } else { i64::MAX },
                |millis| millis.wrapping_add(i64::from(self.nanos / 1_000_000)),
            );
        }
        if self.unit != INSTANT {
            return convert(self.value, self.unit, unit);
        }
        let seconds = convert(self.value, SECONDS, unit);
        if seconds == i64::MIN || seconds == i64::MAX {
            seconds
        } else {
            seconds.saturating_add(convert(i64::from(self.nanos), NANOS, unit))
        }
    }

    pub fn instant(self) -> Instant {
        if self.unit == INSTANT {
            return Instant {
                seconds: self.value,
                nanos: self.nanos,
            };
        }
        let total = i128::from(self.value) * scale(self.unit);
        let divisor = i128::from(NANOS_PER_SECOND);
        let seconds = total.div_euclid(divisor);
        if seconds <= i128::from(MIN_SECOND) {
            Instant {
                seconds: MIN_SECOND,
                nanos: 0,
            }
        } else if seconds >= i128::from(MAX_SECOND) {
            Instant {
                seconds: MAX_SECOND,
                nanos: (NANOS_PER_SECOND - 1) as i32,
            }
        } else {
            Instant {
                seconds: seconds as i64,
                nanos: total.rem_euclid(divisor) as i32,
            }
        }
    }

    fn days_and_excess(self) -> (i64, i64) {
        let (value, unit) = if self.unit == INSTANT {
            (self.value, SECONDS)
        } else {
            (self.value, self.unit)
        };
        let days = convert(value, unit, DAYS);
        let excess = convert(value - convert(days, DAYS, unit), unit, NANOS);
        (days, excess)
    }

    pub fn compare(self, other: Self) -> Ordering {
        if self.unit == other.unit && self.unit != INSTANT {
            return self.value.cmp(&other.value);
        }
        let left = self.instant();
        let right = other.instant();
        (left.seconds, left.nanos)
            .cmp(&(right.seconds, right.nanos))
            .then_with(|| {
                if matches!(left.seconds, MIN_SECOND | MAX_SECOND) {
                    self.days_and_excess().cmp(&other.days_and_excess())
                } else {
                    Ordering::Equal
                }
            })
    }

    pub fn format(self, cached_instant: bool) -> String {
        let Instant { seconds, nanos } = if self.unit >= SECONDS && !cached_instant {
            Instant {
                seconds: convert(self.value, self.unit, SECONDS),
                nanos: 0,
            }
        } else {
            self.instant()
        };
        let (year, month, day) = civil_date(seconds.div_euclid(SECONDS_PER_DAY));
        let mut year = year as i32;
        if year <= 0 {
            year = year.wrapping_sub(1);
        }
        let time = seconds.rem_euclid(SECONDS_PER_DAY);
        let (hour, minute, second) = (time / 3600, time / 60 % 60, time % 60);
        let sign = if year < 0 { "-" } else { "" };
        let year = year.unsigned_abs();
        let mut result =
            format!("{sign}{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}");
        if nanos != 0 {
            result.push('.');
            result.push_str(format!("{nanos:09}").trim_end_matches('0'));
        }
        result.push('Z');
        result
    }
}
