//! What a character tells one: the time, the weather, the battery, or how long a timer still runs.
use windows::core::PCWSTR;
use windows::Win32::Globalization::{GetTimeFormatEx, TIME_NOSECONDS};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::GetLocalTime;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sky {
    Clear,
    Partly,
    #[default]
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tell {
    /// Where the hands of a clock are, as parts of a turn.
    pub hands: Option<(f32, f32)>,
    /// How much there is of something.
    pub part: Option<f32>,
    pub sky: Sky,
    pub night: bool,
    pub words: String,
    /// What can be made of dots: figures, and small pictures for small letters.
    pub dots: String,
    /// For one who has two leaves for it; an empty one shows the dial.
    pub halves: (String, String),
}
impl Tell {
    pub fn time() -> Self {
        let now = unsafe { GetLocalTime() };
        let (h, m) = (now.wHour as f32, now.wMinute as f32 + now.wSecond as f32 / 60.0);
        let mut s = [0u16; 32];
        let n = unsafe { GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(&now), PCWSTR::null(), Some(&mut s)) };
        let words = String::from_utf16_lossy(&s[..(n - 1).max(0) as usize]);
        // As it is written here, whether that goes up to 12 or 24.
        let hour: String = words.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
        let hour = if hour.is_empty() { now.wHour.to_string() } else { hour };
        let minute = format!("{:02}", now.wMinute);
        Self { hands: Some(((h + m / 60.0) / 12.0 % 1.0, m / 60.0)), words, dots: format!("{hour}:{minute}"), halves: (hour, minute), ..Default::default() }
    }
    /// `None` where there is no battery.
    pub fn battery() -> Option<Self> {
        let mut p = SYSTEM_POWER_STATUS::default();
        unsafe { GetSystemPowerStatus(&mut p) }.ok()?;
        // 128: there is none; 255: nobody knows.
        (p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100).then(|| Self::charge(p.BatteryLifePercent as u32))
    }
    pub fn charge(n: u32) -> Self {
        Self { part: Some(n as f32 / 100.0), words: format!("{n} %"), dots: format!("{n}%"), halves: (String::new(), n.to_string()), ..Default::default() }
    }
    pub fn left(secs: f32, of: f32) -> Self {
        let s = secs.max(0.0).ceil() as u32;
        let (a, b) = if s >= 3600 { (s / 3600, s % 3600 / 60) } else { (s / 60, s % 60) };
        let long = if s >= 3600 { format!("{a}:{b:02}:{:02}", s % 60) } else { format!("{a}:{b:02}") };
        Self { part: Some(secs / of.max(1.0)), words: long, dots: format!("{a}:{b:02}"), halves: (a.to_string(), format!("{b:02}")), ..Default::default() }
    }
    pub fn weather(temp: &str, sky: Sky, night: bool, words: &str) -> Self {
        let c = match sky {
            Sky::Clear if night => 'm',
            Sky::Clear => 's',
            Sky::Partly | Sky::Cloudy => 'c',
            Sky::Fog => 'f',
            Sky::Rain => 'r',
            Sky::Snow => 'n',
            Sky::Storm => 't',
        };
        Self { sky, night, words: format!("{temp} {words}").trim().into(), dots: format!("{c}{temp}"), halves: (String::new(), temp.into()), ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_in_every_way() {
        let t = Tell::left(272.2, 600.0);
        assert_eq!((t.words.as_str(), t.dots.as_str(), t.halves.0.as_str(), t.halves.1.as_str()), ("4:33", "4:33", "4", "33"));
        assert_eq!((Tell::left(3725.0, 7200.0).words, Tell::left(-3.0, 60.0).dots), ("1:02:05".into(), "0:00".into()));
        assert_eq!(Tell::weather("-3°", Sky::Snow, false, "Snow").dots, "n-3°");
        let t = Tell::time();
        assert!(t.dots.split(':').count() == 2 && !t.words.is_empty() && t.hands.is_some_and(|h| h.0 < 1.0 && h.1 <= 1.0), "{t:?}");
    }
}
