//! English is the source language; the key is the English text itself.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{OnceLock, RwLock};

static POLISH: AtomicBool = AtomicBool::new(false);

pub fn set_polish(on: bool) {
    POLISH.store(on, Ordering::Relaxed);
}
pub fn polish() -> bool {
    POLISH.load(Ordering::Relaxed)
}

fn table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| include_str!("pl.txt").lines().filter_map(|l| l.split_once(" = ")).collect())
}

type Table = HashMap<&'static str, &'static str>;
/// A language that is not built in, by its code. What it does not know stays English.
static OTHER: RwLock<Option<(String, &'static Table)>> = RwLock::new(None);

/// Texts live as long as the program, as those that are built in do. A language is not chosen often.
pub fn set_other(to: Option<(&str, &crate::tongue::Texts)>) {
    let to = to.map(|(code, all)| {
        let t: Table = texts().into_iter().filter_map(|en| Some((en, all.get(en).filter(|o| crate::tongue::fits(en, o))?))).map(|(en, o)| (en, &*o.clone().leak())).collect();
        (code.to_string(), &*Box::leak(Box::new(t)))
    });
    if let Ok(mut o) = OTHER.write() {
        *o = to;
    }
}
pub fn other() -> Option<String> {
    OTHER.read().ok()?.as_ref().map(|o| o.0.clone())
}
fn in_other(en: &str) -> Option<&'static str> {
    OTHER.read().ok()?.as_ref()?.1.get(en).copied()
}
/// Everything the interface may say, once each.
pub fn texts() -> Vec<&'static str> {
    let short = DAYS.iter().map(|d| &d[..3]);
    let all = include_str!("pl.txt").lines().filter_map(|l| l.split_once(" = ")).map(|l| l.0);
    let mut seen = std::collections::HashSet::new();
    all.chain(DAYS).chain(short).chain(MONTHS).chain(COUNTED).filter(|t| seen.insert(*t)).collect()
}
/// What `plural` is asked for.
#[rustfmt::skip]
const COUNTED: [&str; 22] = [
    "window", "windows", "agent waits for you", "agents wait for you", "agent at work", "agents at work", "character", "characters",
    "item", "items", "folder", "folders", "file", "files", "day", "days", "account with limits", "accounts with limits",
    "reset left to use", "resets left to use", "minute", "minutes",
];

pub fn tr(en: &'static str) -> &'static str {
    if polish() {
        table().get(en).copied().unwrap_or(en)
    } else {
        in_other(en).unwrap_or(en)
    }
}
pub fn known(en: &str) -> bool {
    table().contains_key(en)
}

/// `n` of something, with Polish plural forms: `plural(5, "app", "apps", ["aplikacja", "aplikacje", "aplikacji"])`.
pub fn plural(n: u64, one: &str, many: &str, pl: [&str; 3]) -> String {
    let word = if polish() {
        match (n, n % 10, n % 100) {
            (1, ..) => pl[0],
            (_, 2..=4, t) if !(12..=14).contains(&t) => pl[1],
            _ => pl[2],
        }
    } else {
        let word = if n == 1 { one } else { many };
        in_other(word).unwrap_or(word)
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_PL: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"];
const MONTHS_PL_NOM: [&str; 12] = ["Styczeń", "Luty", "Marzec", "Kwiecień", "Maj", "Czerwiec", "Lipiec", "Sierpień", "Wrzesień", "Październik", "Listopad", "Grudzień"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_PL: [&str; 7] = ["poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota", "niedziela"];
const SHORT_PL: [&str; 7] = ["pon.", "wt.", "śr.", "czw.", "pt.", "sob.", "niedz."];

pub fn weekday(w: usize) -> &'static str {
    if polish() {
        DAYS_PL[w % 7]
    } else {
        tr(DAYS[w % 7])
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    if polish() {
        SHORT_PL[w % 7]
    } else {
        tr(&DAYS[w % 7][..3])
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    if polish() {
        MONTHS_PL_NOM[i]
    } else {
        tr(MONTHS[i])
    }
}
/// Polish names of days are written small, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `czwartek, 24 grudnia`.
pub fn long_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    if polish() {
        format!("{}, {} {}", weekday(d.weekday()), d.d, MONTHS_PL[i])
    } else {
        format!("{}, {} {}", weekday(d.weekday()), tr(MONTHS[i]), d.d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        let p = ["plik", "pliki", "plików"];
        let f = |n| plural(n, "file", "files", p);
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        set_polish(true);
        assert_eq!((0..7).map(|d| capital(weekday(d))).collect::<String>(), "PoniedziałekWtorekŚrodaCzwartekPiątekSobotaNiedziela");
        assert_eq!([f(1), f(3), f(5), f(12), f(22)], ["1 plik", "3 pliki", "5 plików", "12 plików", "22 pliki"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "czwartek, 24 grudnia");
        set_polish(false);
        // One that is not built in, and does not know everything.
        let bn: crate::tongue::Texts = [("Thursday", "বৃহস্পতিবার"), ("December", "ডিসেম্বর"), ("files", "ফাইল"), ("Close", "বন্ধ করুন"), ("Styled {} is here", "এসেছে")].map(|(a, b)| (a.to_string(), b.to_string())).into();
        set_other(Some(("bn", &bn)));
        assert_eq!((tr("Close"), tr("Open"), tr("Styled {} is here"), other().as_deref()), ("বন্ধ করুন", "Open", "Styled {} is here", Some("bn")));
        assert_eq!((f(2), f(1), long_date(crate::date::Date::new(2026, 12, 24))), ("2 ফাইল".into(), "1 file".into(), "বৃহস্পতিবার, ডিসেম্বর 24".into()));
        set_other(None);
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");
    }
}
