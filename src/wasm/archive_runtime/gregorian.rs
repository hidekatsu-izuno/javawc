//! Proleptic Gregorian conversions shared by the Java time runtime.

const DAYS_PER_ERA: i128 = 146_097;
const UNIX_EPOCH: i128 = 719_468;

pub(crate) fn is_leap_year(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

pub(crate) fn month_length(year: i64, month: u32) -> u32 {
    match month {
        2 => 28 + u32::from(is_leap_year(year)),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Converts a valid civil date whose epoch day fits in an i64.
pub(crate) fn epoch_day(year: i64, month: u32, day: u32) -> i64 {
    let year = i128::from(year) - i128::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let march_month = i128::from(if month > 2 { month - 3 } else { month + 9 });
    let day_of_year = (153 * march_month + 2) / 5 + i128::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    (era * DAYS_PER_ERA + day_of_era - UNIX_EPOCH) as i64
}

pub(crate) fn civil_date(day: i64) -> (i64, u32, u32) {
    let day = i128::from(day) + UNIX_EPOCH;
    let era = day.div_euclid(DAYS_PER_ERA);
    let day_of_era = day.rem_euclid(DAYS_PER_ERA);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * march_month + 2) / 5 + 1;
    let month = if march_month < 10 {
        march_month + 3
    } else {
        march_month - 9
    };
    let year = year_of_era + era * 400 + i128::from(month <= 2);
    (year as i64, month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_gregorian_boundaries() {
        for (date, day) in [
            ((-999_999_999, 1, 1), -365_243_219_162),
            ((-400, 2, 29), -865_566),
            ((0, 1, 1), -719_528),
            ((1970, 1, 1), 0),
            ((2000, 2, 29), 11_016),
            ((999_999_999, 12, 31), 365_241_780_471),
        ] {
            assert_eq!(civil_date(day), date);
            assert_eq!(epoch_day(date.0, date.1, date.2), day);
        }
        for day in [i64::MIN, i64::MAX] {
            let (year, month, day_of_month) = civil_date(day);
            assert_eq!(epoch_day(year, month, day_of_month), day);
        }
    }
}
