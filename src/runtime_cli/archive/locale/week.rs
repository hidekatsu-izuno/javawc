//! Locale-specific first weekdays and minimum days from the Java release profiles.

use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, Linker, Result};

use super::{Locale, Object, read_locale, region_override, unicode_value};

const PROFILE: &str = include_str!("../../../runtime_data/week-fields.tsv");
const RELEASE_8: i32 = 8;
const SUNDAY: i32 = 7;
const MONDAY: i32 = 1;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::LocaleWeek.name(),
        |mut caller: Caller<'_, T>, locale: Object, release: i32| {
            let locale = read_locale(&mut caller, &locale)?;
            Ok(first_week(&locale, release))
        },
    )?;
    Ok(())
}

pub(super) fn first_week(locale: &Locale, release: i32) -> (i32, i32) {
    let country = String::from_utf16_lossy(&locale.country);
    if release == RELEASE_8 {
        let language = String::from_utf16_lossy(&locale.language);
        let location = [language, String::new(), country, String::new()];
        let symbols = super::super::date_format::symbols(release, &location);
        return (
            ((symbols.first_day + 5) % 7 + 1) as i32,
            symbols.min_days as i32,
        );
    }

    let region = region_override(locale, release).unwrap_or(country);
    let (first, minimum) = region_week(&region, release);
    let first = unicode_value(locale.extensions.as_deref(), "fw")
        .and_then(|value| {
            ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]
                .into_iter()
                .position(|candidate| candidate == value)
        })
        .map_or(first, |index| index as i32 + 1);
    (first, minimum)
}

fn region_week(region: &str, release: i32) -> (i32, i32) {
    if region.is_empty() {
        return (SUNDAY, 1);
    }
    let release = release.to_string();
    for line in PROFILE.lines() {
        let (profile, values) = line.split_once('\t').expect("week profile");
        if profile != release {
            continue;
        }
        let (week, regions) = values.rsplit_once('\t').expect("week profile regions");
        if regions
            .split_ascii_whitespace()
            .any(|candidate| candidate == region)
        {
            let bytes = week.as_bytes();
            return (i32::from(bytes[0] - b'0'), i32::from(bytes[2] - b'0'));
        }
    }
    (MONDAY, 1)
}
