//! Host settings used by the OpenJDK TimeZone native methods.

use jiff::{Timestamp, tz::TimeZone};
use wasmtime::{Caller, Result};
use wasmtime_wasi::{cli::WasiCliView, p1::WasiP1Ctx, p2::bindings::cli::environment};

use super::{host_text, http_host::HostState};

pub(super) const CORE_MODULE: &str = "javawc:runtime/time-zone";
pub(super) const COMPONENT_INTERFACE: &str = "javawc:runtime/time-zone@0.1.0";

#[derive(Default)]
pub(super) struct Output(Vec<u8>);

impl Output {
    fn start(&mut self, setting: Option<&str>, offset_only: bool, compact: bool) -> i32 {
        let now = Timestamp::now();
        let id = if offset_only {
            Some(gmt_id(system_offset(setting, now)))
        } else {
            system_id(setting, now)
        };
        match id {
            Some(id) => host_text::encode(&mut self.0, &id, compact),
            None => {
                self.0.clear();
                -1
            }
        }
    }

    fn word(&self, offset: i32) -> u64 {
        host_text::read_word(&self.0, offset)
    }
}

fn guest_setting(wasi: &mut impl WasiCliView) -> Result<Option<String>> {
    Ok(environment::Host::get_environment(&mut wasi.cli())?
        .into_iter()
        .rev()
        .find_map(|(key, value)| (key == "TZ").then_some(value)))
}

fn normalized(setting: &str) -> &str {
    let setting = setting.strip_prefix(':').unwrap_or(setting);
    if cfg!(target_os = "linux") {
        return setting.strip_prefix("posix/").unwrap_or(setting);
    }
    setting
}

fn system_id(guest: Option<&str>, now: Timestamp) -> Option<String> {
    if let Some(setting) = guest.filter(|value| !value.is_empty()) {
        return Some(normalized(setting).to_owned());
    }
    if let Ok(setting) = std::env::var("TZ")
        && !setting.is_empty()
    {
        return Some(normalized(&setting).to_owned());
    }
    platform_id(now)
}

#[cfg(windows)]
fn platform_id(now: Timestamp) -> Option<String> {
    use windows_sys::Win32::System::Time::{
        DYNAMIC_TIME_ZONE_INFORMATION, GetDynamicTimeZoneInformation, TIME_ZONE_ID_INVALID,
    };

    let mut info = DYNAMIC_TIME_ZONE_INFORMATION::default();
    if unsafe { GetDynamicTimeZoneInformation(&mut info) } == TIME_ZONE_ID_INVALID {
        return None;
    }
    if info.TimeZoneKeyName[0] != 0 && info.DynamicDaylightTimeDisabled {
        return Some(gmt_id(-60 * info.Bias));
    }
    Some(
        TimeZone::try_system()
            .ok()
            .and_then(|tz| tz.iana_name().map(str::to_owned))
            .unwrap_or_else(|| gmt_id(platform_offset(now))),
    )
}

#[cfg(not(any(unix, windows)))]
fn platform_id(_: Timestamp) -> Option<String> {
    TimeZone::try_system()
        .ok()
        .and_then(|tz| tz.iana_name().map(str::to_owned))
}

fn zone_identifier(value: &str) -> bool {
    value.split('/').all(|part| {
        !part.is_empty()
            && part != "."
            && part != ".."
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_+.".contains(&byte))
    })
}

pub(super) fn configured_zone(setting: &str) -> Option<TimeZone> {
    let setting = normalized(setting);
    if zone_identifier(setting)
        && let Ok(zone) = TimeZone::get(setting)
    {
        return Some(zone);
    }
    // Resolve guest settings as zone names or POSIX rules within the runtime.
    TimeZone::posix(setting).ok()
}

fn system_offset(guest: Option<&str>, now: Timestamp) -> i32 {
    if let Some(setting) = guest.filter(|value| !value.is_empty()) {
        return configured_zone(setting).map_or(0, |zone| zone.to_offset(now).seconds());
    }
    platform_offset(now)
}

fn gmt_id(seconds: i32) -> String {
    let minutes = seconds / 60;
    if minutes == 0 {
        return "GMT".into();
    }
    let sign = if minutes < 0 { '-' } else { '+' };
    let absolute = minutes.unsigned_abs();
    format!("GMT{sign}{:02}:{:02}", absolute / 60, absolute % 60)
}

#[cfg(unix)]
fn platform_id(_: Timestamp) -> Option<String> {
    use std::{fs, path::Path};

    let localtime = Path::new("/etc/localtime");
    if let Ok(target) = fs::read_link(localtime)
        && let Some((_, name)) = target
            .to_str()
            .and_then(|target| target.rsplit_once("zoneinfo/"))
        && zone_identifier(normalized(name))
    {
        return Some(normalized(name).to_owned());
    }
    // /etc/localtime can be a copied or hard-linked TZif file. Compare
    // the data to known zone names rather than inferring a zone from its offset.
    let bytes = fs::read(localtime).ok()?;
    if !bytes.starts_with(b"TZif") {
        return None;
    }
    let zoneinfo = std::env::var_os("TZDIR");
    for root in zoneinfo.as_deref().map(Path::new).into_iter().chain(
        ["/usr/share/zoneinfo", "/var/db/timezone/zoneinfo"]
            .into_iter()
            .map(Path::new),
    ) {
        if let Some(name) = find_zonefile(root, &bytes) {
            return Some(name);
        }
    }
    None
}

#[cfg(unix)]
fn find_zonefile(root: &std::path::Path, data: &[u8]) -> Option<String> {
    use std::fs;

    if !root.is_dir() {
        return None;
    }
    let matches = |name: &str| {
        let candidate = root.join(name);
        fs::metadata(&candidate)
            .is_ok_and(|metadata| metadata.is_file() && metadata.len() == data.len() as u64)
            && fs::read(candidate).is_ok_and(|bytes| bytes == data)
    };
    if let Some(name) = ["UTC", "GMT"].into_iter().find(|name| matches(name)) {
        return Some(name.to_owned());
    }
    jiff::tz::db()
        .available()
        .find(|name| zone_identifier(name.as_str()) && matches(name.as_str()))
        .map(|name| name.as_str().to_owned())
}

#[cfg(unix)]
fn platform_offset(now: Timestamp) -> i32 {
    let Ok(time) = libc::time_t::try_from(i128::from(now.as_second())) else {
        return 0;
    };
    let mut local = std::mem::MaybeUninit::uninit();
    // libc fills the local broken-down time using the host configuration.
    let local = unsafe { libc::localtime_r(&time, local.as_mut_ptr()) };
    if local.is_null() {
        return 0;
    }
    let mut offset = [0u8; 6];
    let size = unsafe {
        libc::strftime(
            offset.as_mut_ptr().cast(),
            offset.len(),
            c"%z".as_ptr(),
            local,
        )
    };
    if size != 5 {
        return 0;
    }
    let digits = &offset[1..5];
    if !digits.iter().all(u8::is_ascii_digit) {
        return 0;
    }
    let pair = |high: u8, low: u8| i32::from(high - b'0') * 10 + i32::from(low - b'0');
    let seconds = pair(digits[0], digits[1]) * 3600 + pair(digits[2], digits[3]) * 60;
    if offset[0] == b'-' { -seconds } else { seconds }
}

#[cfg(windows)]
fn platform_offset(now: Timestamp) -> i32 {
    use windows_sys::Win32::System::{
        SystemServices::{TIME_ZONE_ID_DAYLIGHT, TIME_ZONE_ID_STANDARD},
        Time::{GetTimeZoneInformation, TIME_ZONE_ID_INVALID, TIME_ZONE_INFORMATION},
    };

    if let Ok(setting) = std::env::var("TZ")
        && let Some(zone) = configured_zone(&setting)
    {
        return zone.to_offset(now).seconds();
    }
    let mut info = TIME_ZONE_INFORMATION::default();
    let adjustment = match unsafe { GetTimeZoneInformation(&mut info) } {
        TIME_ZONE_ID_INVALID => return 0,
        TIME_ZONE_ID_STANDARD => info.StandardBias,
        TIME_ZONE_ID_DAYLIGHT => info.DaylightBias,
        _ => 0,
    };
    (info.Bias + adjustment) * -60
}

#[cfg(not(any(unix, windows)))]
fn platform_offset(now: Timestamp) -> i32 {
    TimeZone::try_system().map_or(0, |zone| zone.to_offset(now).seconds())
}

pub(super) fn link_core<T: 'static>(
    linker: &mut wasmtime::Linker<T>,
    state: fn(&mut T) -> (&mut Output, &mut WasiP1Ctx),
) -> Result<()> {
    linker.func_wrap(
        CORE_MODULE,
        "start",
        move |mut caller: Caller<'_, T>, offset_only: i32, compact: i32| {
            let (output, wasi) = state(caller.data_mut());
            let setting = guest_setting(wasi)?;
            Ok(output.start(setting.as_deref(), offset_only != 0, compact != 0))
        },
    )?;
    linker.func_wrap(
        CORE_MODULE,
        "word",
        move |mut caller: Caller<'_, T>, offset: i32| state(caller.data_mut()).0.word(offset),
    )?;
    Ok(())
}

pub(super) fn link(linker: &mut wasmtime::component::Linker<HostState>) -> Result<()> {
    let mut interface = linker.instance(COMPONENT_INTERFACE)?;
    interface.func_wrap("start", |mut store, (offset_only, compact): (i32, i32)| {
        let state = store.data_mut();
        let setting = guest_setting(state)?;
        Ok((state
            .timezone
            .start(setting.as_deref(), offset_only != 0, compact != 0),))
    })?;
    interface.func_wrap("word", |store, (offset,): (i32,)| {
        Ok((store.data().timezone.word(offset),))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn formats_offsets_for_iana_and_posix_settings() {
        let winter = "2025-01-15T12:00:00Z".parse().unwrap();
        let summer = "2025-07-15T12:00:00Z".parse().unwrap();
        let posix = Some("EST5EDT,M3.2.0,M11.1.0");
        assert_eq!(gmt_id(system_offset(posix, winter)), "GMT-05:00");
        assert_eq!(gmt_id(system_offset(posix, summer)), "GMT-04:00");
        assert_eq!(
            gmt_id(system_offset(Some("Asia/Kathmandu"), summer)),
            "GMT+05:45"
        );
        assert_eq!(gmt_id(system_offset(Some("UTC"), winter)), "GMT");
        assert_eq!(
            gmt_id(system_offset(Some("../etc/localtime"), winter)),
            "GMT"
        );
        assert_eq!(
            system_id(Some(":Asia/Kathmandu"), summer).as_deref(),
            Some("Asia/Kathmandu")
        );
        #[cfg(target_os = "linux")]
        assert_eq!(
            system_id(Some(":posix/Asia/Kathmandu"), summer).as_deref(),
            Some("Asia/Kathmandu")
        );
    }
}
