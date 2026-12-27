//! What the dynamic island works out by itself: downloads, the words of a song, the moon.
use crate::date::Date;
use serde_json::Value;
use std::collections::HashSet;

/// How the files end that browsers and other programs write while they are still fetching.
const PARTS: [&str; 8] = [".crdownload", ".opdownload", ".partial", ".part", ".fdmdownload", ".!qb", ".!ut", ".aria2"];

/// What a file will be called once it is all there; `None` if it is no download that is under way.
pub fn unfinished(name: &str) -> Option<&str> {
    let low = name.to_ascii_lowercase();
    PARTS.iter().find(|e| low.len() > e.len() && low.ends_with(**e)).map(|e| &name[..name.len() - e.len()])
}
/// Whether opening it runs it. Such a file is only shown where it is.
pub fn runs(name: &str) -> bool {
    const RUN: [&str; 16] = ["exe", "msi", "msix", "appx", "bat", "cmd", "com", "scr", "ps1", "vbs", "js", "jar", "reg", "lnk", "hta", "msixbundle"];
    name.rsplit_once('.').is_some_and(|(_, e)| RUN.contains(&e.to_ascii_lowercase().as_str()))
}

/// A download that is under way.
#[derive(Clone, Debug, PartialEq)]
pub struct Fetch {
    /// Empty while the browser has not decided on one.
    pub name: String,
    pub size: u64,
    /// Bytes per second.
    pub speed: f64,
}
struct Part {
    file: String,
    size: u64,
    speed: f64,
    at: f64,
}
impl Part {
    fn grow(&mut self, size: u64, now: f64) {
        let time = now - self.at;
        if time > 0.2 {
            let v = size.saturating_sub(self.size) as f64 / time;
            // Calmer than the disk, which is written to in gulps.
            self.speed = if self.speed == 0.0 { v } else { self.speed * 0.6 + v * 0.4 };
            (self.size, self.at) = (size, now);
        }
    }
}
/// Follows the downloads in a folder from one look at it to the next.
#[derive(Default)]
pub struct Fetching {
    parts: Vec<Part>,
    whole: HashSet<String>,
    looked: bool,
}
impl Fetching {
    /// `files`: every name in the folder with its size; `now` in seconds. Returns the names of those that have arrived.
    pub fn look(&mut self, files: &[(String, u64)], now: f64) -> Vec<String> {
        let whole: HashSet<String> = files.iter().filter(|f| f.1 > 0 && unfinished(&f.0).is_none()).map(|f| f.0.clone()).collect();
        let mut old = std::mem::take(&mut self.parts);
        let mut new = vec![];
        for (file, size) in files.iter().filter(|f| unfinished(&f.0).is_some()) {
            match old.iter().position(|p| p.file == *file) {
                Some(i) => {
                    let mut p = old.swap_remove(i);
                    p.grow(*size, now);
                    self.parts.push(p);
                }
                None => new.push((file, *size)),
            }
        }
        for (file, size) in new {
            // The browser has given it another name on the way.
            let was = old.iter().position(|p| size >= p.size && unfinished(&p.file).is_some_and(|n| n.starts_with("Unconfirmed ")));
            let mut p = was.map_or(Part { file: String::new(), size, speed: 0.0, at: now }, |i| old.swap_remove(i));
            p.file = file.clone();
            p.grow(size, now);
            self.parts.push(p);
        }
        let mut fresh: Vec<&String> = whole.iter().filter(|n| self.looked && !self.whole.contains(*n)).collect();
        fresh.sort();
        let mut done = vec![];
        for p in old {
            let name = unfinished(&p.file).unwrap_or("");
            // What was stopped leaves nothing behind.
            let at = fresh.iter().position(|n| *n == name).or_else(|| (!fresh.is_empty()).then_some(0));
            if let Some(i) = at {
                done.push(fresh.remove(i).clone());
            }
        }
        (self.whole, self.looked) = (whole, true);
        done
    }
    pub fn now(&self) -> Vec<Fetch> {
        self.parts
            .iter()
            .map(|p| {
                let n = unfinished(&p.file).unwrap_or("");
                Fetch { name: if n.starts_with("Unconfirmed ") { String::new() } else { n.into() }, size: p.size, speed: p.speed }
            })
            .collect()
    }
}

/// The lines of a song and when each is sung, in seconds.
pub type Words = Vec<(f64, String)>;

/// Reads `[01:23.45] a line`; several times may stand before one line.
pub fn words(lrc: &str) -> Words {
    let mut v: Words = vec![];
    for line in lrc.lines() {
        let (mut rest, mut times) = (line.trim(), vec![]);
        while let Some((t, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some(at) = t.split_once(':').and_then(|(m, s)| Some(m.trim().parse::<u32>().ok()? as f64 * 60.0 + s.trim().parse::<f64>().ok().filter(|s| (0.0..60.0).contains(s))?)) else { break };
            times.push(at);
            rest = after.trim_start();
        }
        v.extend(times.into_iter().map(|t| (t, rest.to_string())));
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}
/// Which line is sung now.
pub fn sung(v: &Words, now: f64) -> Option<usize> {
    v.partition_point(|l| l.0 <= now).checked_sub(1)
}
/// Where to ask LRCLIB for a song: exactly, or for everything like it.
pub fn words_url(title: &str, artist: &str, length: f64, exact: bool) -> String {
    let (t, a) = (crate::search::encode(title), crate::search::encode(artist));
    if exact {
        format!("https://lrclib.net/api/get?track_name={t}&artist_name={a}&duration={:.0}", length)
    } else {
        format!("https://lrclib.net/api/search?track_name={t}&artist_name={a}")
    }
}
/// The words out of its answer, if they come with times and the song is as long as this one.
pub fn words_in(json: &str, length: f64) -> Option<Words> {
    let v: Value = serde_json::from_str(json).ok()?;
    let one = |x: &Value| {
        let same = x["duration"].as_f64().is_some_and(|d| length <= 0.0 || (d - length).abs() < 4.0);
        x["syncedLyrics"].as_str().filter(|_| same).map(words).filter(|w| !w.is_empty())
    };
    match v.as_array() {
        Some(a) => a.iter().find_map(one),
        None => one(&v),
    }
}

/// How far the moon is on its way from one new moon to the next, 0–1.
pub fn moon(d: Date) -> f64 {
    // The new moon of the 6th of January 2000, 18:14.
    ((d.days() - Date::new(2000, 1, 6).days()) as f64 + 0.5 - 0.76).rem_euclid(29.530_588_853) / 29.530_588_853
}
/// Which of the eight shapes of the moon that is, from the new one on.
pub fn moon_shape(d: Date) -> usize {
    (moon(d) * 8.0).round() as usize % 8
}

#[cfg(test)]
mod tests {
    use super::*;
    fn f(v: &[(&str, u64)]) -> Vec<(String, u64)> {
        v.iter().map(|x| (x.0.to_string(), x.1)).collect()
    }
    #[test]
    fn a_download_from_begin_to_end() {
        let mut d = Fetching::default();
        assert!(d.look(&f(&[("old.zip", 5)]), 0.0).is_empty(), "what was there before is no news");
        assert!(d.look(&f(&[("old.zip", 5), ("Unconfirmed 12.crdownload", 100)]), 1.0).is_empty());
        assert_eq!(d.now()[0].name, "", "it has no name yet");
        assert!(d.look(&f(&[("old.zip", 5), ("new.zip.crdownload", 1100)]), 2.0).is_empty(), "it only has another name");
        assert!(d.look(&f(&[("old.zip", 5), ("new.zip.crdownload", 2100)]), 3.0).is_empty());
        let now = d.now();
        assert_eq!((now.len(), now[0].name.as_str(), now[0].size), (1, "new.zip", 2100));
        assert!(now[0].speed > 500.0);
        assert_eq!(d.look(&f(&[("old.zip", 5), ("new.zip", 3000)]), 4.0), ["new.zip"]);
        assert!(d.now().is_empty());
    }
    #[test]
    fn what_was_stopped_or_copied_is_no_download() {
        let mut d = Fetching::default();
        d.look(&[], 0.0);
        d.look(&f(&[("a.iso.part", 10)]), 1.0);
        assert!(d.look(&[], 2.0).is_empty(), "stopped");
        assert!(d.look(&f(&[("copied.txt", 9)]), 3.0).is_empty(), "somebody put it there");
        // The browser holds the place with an empty file.
        d.look(&f(&[("copied.txt", 9), ("b.pdf", 0), ("b.pdf.part", 10)]), 4.0);
        assert_eq!(d.look(&f(&[("copied.txt", 9), ("b.pdf", 20)]), 5.0), ["b.pdf"]);
    }
    #[test]
    fn two_at_once() {
        let mut d = Fetching::default();
        d.look(&f(&[("a.zip.crdownload", 1), ("b.zip.crdownload", 1)]), 0.0);
        assert_eq!(d.look(&f(&[("a.zip.crdownload", 2), ("b.zip", 9)]), 1.0), ["b.zip"]);
        assert_eq!(d.now().len(), 1);
    }
    #[test]
    fn endings() {
        assert_eq!(unfinished("x.tar.gz.CRDOWNLOAD"), Some("x.tar.gz"));
        assert_eq!((unfinished("party"), unfinished(".part"), unfinished("ż.part")), (None, None, Some("ż")));
        assert!(runs("Setup.EXE") && runs("a.msi") && !runs("a.pdf") && !runs("exe"));
    }
    #[test]
    fn words_of_a_song() {
        let w = words("[ar:Somebody]\n[00:12.50] first\n[00:20.00][01:00.5]again\n\nno time\n[00:15.00]");
        assert_eq!(w, [(12.5, "first".to_string()), (15.0, String::new()), (20.0, "again".into()), (60.5, "again".into())]);
        assert_eq!((sung(&w, 3.0), sung(&w, 12.5), sung(&w, 59.0), sung(&w, 900.0)), (None, Some(0), Some(2), Some(3)));
    }
    #[test]
    fn only_words_with_times_for_this_song() {
        let one = r#"{"duration":200.0,"syncedLyrics":"[00:01.00] a"}"#;
        assert_eq!(words_in(one, 201.0).map(|w| w.len()), Some(1));
        assert_eq!(words_in(one, 240.0), None, "another recording");
        let list = r#"[{"duration":200,"syncedLyrics":null},{"duration":199,"syncedLyrics":"[00:01.00] b"}]"#;
        assert_eq!(words_in(list, 200.0).unwrap()[0].1, "b");
        assert_eq!((words_in("", 1.0), words_in("[]", 1.0)), (None, None));
        assert!(words_url("A & B", "C", 200.4, true).contains("A%20%26%20B"), "{}", words_url("A & B", "C", 200.4, true));
    }
    #[test]
    fn the_moon() {
        // Full on the 13th of September 2019 and the 3rd of January 2026, new on the 2nd of July 2019.
        assert_eq!(moon_shape(Date::new(2019, 9, 14)), 4);
        assert_eq!(moon_shape(Date::new(2026, 1, 3)), 4);
        assert_eq!(moon_shape(Date::new(2019, 7, 2)), 0);
    }
}
