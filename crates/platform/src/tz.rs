//! What time it is elsewhere, from the time zones Windows knows, with their summer times.
use std::collections::HashMap;
use std::sync::OnceLock;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::Time::*;

fn all() -> &'static HashMap<String, DYNAMIC_TIME_ZONE_INFORMATION> {
    static ALL: OnceLock<HashMap<String, DYNAMIC_TIME_ZONE_INFORMATION>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut m = HashMap::new();
        for i in 0..1000 {
            let mut z = DYNAMIC_TIME_ZONE_INFORMATION::default();
            if unsafe { EnumDynamicTimeZoneInformation(i, &mut z) } != 0 {
                break;
            }
            let name = z.TimeZoneKeyName;
            m.insert(String::from_utf16_lossy(&name[..name.iter().position(|c| *c == 0).unwrap_or(name.len())]), z);
        }
        m
    })
}
const TICKS: i64 = 10_000_000;
/// From 1601, where Windows begins, to 1970.
const SINCE: i64 = 11_644_473_600;

fn from_seconds(s: i64) -> Option<SYSTEMTIME> {
    let t = (s + SINCE) * TICKS;
    let (f, mut out) = (FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }, SYSTEMTIME::default());
    unsafe { FileTimeToSystemTime(&f, &mut out).ok()? };
    Some(out)
}
fn to_seconds(s: &SYSTEMTIME) -> Option<i64> {
    let mut f = FILETIME::default();
    unsafe { SystemTimeToFileTime(s, &mut f).ok()? };
    Some(((f.dwHighDateTime as i64) << 32 | f.dwLowDateTime as i64) / TICKS - SINCE)
}
/// How many seconds this zone is ahead of UTC at that time.
pub fn ahead(zone: &str, utc: i64) -> Option<i64> {
    let (from, mut to) = (from_seconds(utc)?, SYSTEMTIME::default());
    unsafe { SystemTimeToTzSpecificLocalTimeEx(Some(all().get(zone)?), &from, &mut to).ok()? };
    Some(to_seconds(&to)? - utc)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_city_has_its_time() {
        for (name, zone) in styled_core::cities::ALL {
            assert!(ahead(zone, 1_780_000_000).is_some(), "{name}: {zone}");
        }
        // 15 January and 15 July 2026.
        let (winter, summer) = (1_768_478_400, 1_784_116_800);
        assert_eq!((ahead("Tokyo Standard Time", winter), ahead("Tokyo Standard Time", summer)), (Some(9 * 3600), Some(9 * 3600)));
        assert_eq!((ahead("GMT Standard Time", winter), ahead("GMT Standard Time", summer)), (Some(0), Some(3600)));
        assert_eq!((ahead("Eastern Standard Time", winter), ahead("Eastern Standard Time", summer)), (Some(-5 * 3600), Some(-4 * 3600)));
        assert_eq!(ahead("India Standard Time", winter), Some(19800));
        assert_eq!(ahead("nowhere", winter), None);
    }
}
