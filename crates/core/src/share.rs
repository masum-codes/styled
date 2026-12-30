//! A look as one line of text that anybody can copy and send. Nothing but the text is needed to use it: no account, no
//! server, no connection. It holds how things look and where they are, and never what somebody has or does: no names, no
//! programs, no places, no paths. What is read comes from strangers, so only what is listed here is taken from it.
use crate::config::{Alerts, Config, Mate};
use crate::scene;
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Map, Value};
use styled_shapes::color::Color;

const SIGN: &str = "STYLED";
/// Behind the sign. A later one may be made in another way.
const KIND: u32 = 1;
const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
/// The longest text that is looked at.
const MOST: usize = 4_000_000;

/// What a look consists of. What is sent anywhere, such as the names of songs for their words, is left to everybody.
const PARTS: [(&str, &[&str]); 7] = [
    ("look", &["theme", "finish", "corners", "volume_corners", "glass", "tint", "accent", "icon", "font", "style", "speed", "animate", "marquee", "album_colour"]),
    ("bar", &["edge", "order", "panels_float", "greeting", "place", "hide", "reserve_space", "icon_size", "magnify", "labels", "disk"]),
    ("top", &["on", "height", "width", "gap", "background", "hides", "hides_full", "items"]),
    ("island", &["on", "idle", "corners", "hover", "yields", "attached", "place", "size", "width", "height"]),
    ("widgets", &["on", "seconds", "scale", "rings", "list"]),
    ("cursor", &["on", "moves", "arrow_moves", "clear", "tailed", "border", "finish"]),
    ("alerts", &["badge_colour"]),
];

/// The same since 1.0.11. A code from before says nothing about these, so they stay as they are.
const MORE: [(&str, &[&str]); 10] = [
    ("general", &["size", "menus", "files"]),
    ("bar", &["all_screens", "apps_on", "over_maximized", "middle_click_closes", "scroll_volume", "tray_section", "tray_by_ai"]),
    ("island", &["signs", "pages", "downloads", "devices", "battery", "locks", "quiet", "copied", "rounds"]),
    ("cursor", &["size"]),
    ("alerts", &["badge", "in_pill", "sound", "tune", "volume", "island_sounds", "seconds", "shots"]),
    ("home", &["media", "timer", "todo", "calendar"]),
    ("search", &["place", "all_apps"]),
    ("ai", &["number", "count", "detail"]),
    ("mate", &["on", "size", "who", "look", "tells"]),
    ("windows", &["panel", "gap", "clear"]),
];
/// Since 1.0.14.
const LATER: [(&str, &[&str]); 1] = [("bar", &["marks"])];
/// 2 tells that `MORE` is in it, 3 `LATER` too.
const EDITION: &str = "edition";

/// Only what differs from this is written, to keep it short. It must stay as it is, whatever the defaults become:
/// codes that were sent years ago count on it.
fn usual() -> Value {
    let mut v: Value = serde_json::from_str(include_str!("look1.json")).unwrap_or_default();
    for more in [include_str!("look2.json"), include_str!("look3.json")] {
        let more: Value = serde_json::from_str(more).unwrap_or_default();
        for (part, keys) in more.as_object().into_iter().flatten() {
            for (k, x) in keys.as_object().into_iter().flatten() {
                v[part][k] = x.clone();
            }
        }
    }
    v
}

#[derive(Debug, PartialEq)]
pub enum Why {
    /// There is no code in it.
    None,
    /// Something is missing or was changed on the way.
    Broken,
    /// From a Styled that is newer.
    Newer,
}
#[derive(Debug)]
pub struct Shared {
    parts: Value,
    /// One of our wallpapers, and whether it moves.
    pub wall: Option<(String, bool)>,
    /// Whether that moves with the sound that is played.
    pub sound: Option<bool>,
    /// A wallpaper of their own, as the file of a picture. It is not checked.
    pub picture: Option<Vec<u8>>,
}

/// Numbers as people would write them: 0.62 and not 0.6200000047683716.
fn tidy(v: &mut Value) {
    match v {
        Value::Number(n) if n.is_f64() => *v = json!((n.as_f64().unwrap_or(0.0) * 1e5).round() / 1e5),
        Value::Array(a) => a.iter_mut().for_each(tidy),
        Value::Object(o) => o.values_mut().for_each(tidy),
        _ => {}
    }
}
fn parts(c: &Config) -> Value {
    let all = serde_json::to_value(c).unwrap_or_default();
    let mut out = Map::new();
    for (part, keys) in PARTS.iter().chain(&MORE).chain(&LATER) {
        let one = out.entry(*part).or_insert_with(|| json!({}));
        for k in *keys {
            if let Some(v) = all.get(part).and_then(|p| p.get(k)) {
                one[*k] = v.clone();
            }
        }
    }
    let mut v = Value::Object(out);
    tidy(&mut v);
    v
}

/// The look of this configuration. `accent`: the colour it has here, if it comes from something the others do not have.
pub fn write(c: &Config, accent: Option<Color>, picture: Option<&[u8]>) -> String {
    let (mut all, usual) = (parts(c), usual());
    if let Some(a) = accent {
        all["look"]["accent"] = a.hex().into();
    }
    // The file of it is only here.
    if c.alerts.tune == "own" {
        all["alerts"]["tune"] = usual["alerts"]["tune"].clone();
    }
    let mut out = Map::new();
    out.insert(EDITION.into(), 3.into());
    for (part, v) in all.as_object().into_iter().flatten() {
        let other: Map<_, _> = v.as_object().into_iter().flatten().filter(|(k, v)| usual.get(part).and_then(|u| u.get(k)) != Some(v)).map(|(k, v)| (k.clone(), v.clone())).collect();
        if !other.is_empty() {
            out.insert(part.clone(), other.into());
        }
    }
    if picture.is_none() && scene::find(&c.wall.picture).is_some() {
        out.insert("wall".into(), json!([c.wall.picture, c.wall.moves, c.wall.sound]));
    }
    let text = Value::Object(out).to_string();
    let mut b = (text.len() as u32).to_le_bytes().to_vec();
    b.extend(text.as_bytes());
    b.extend(picture.unwrap_or_default());
    let mut all = sum(&b).to_le_bytes().to_vec();
    all.extend(b);
    format!("{SIGN}{KIND}-{}.", coded(&all))
}

/// Find a code in a text, with whatever was written around it.
pub fn read(text: &str) -> Result<Shared, Why> {
    let (mut rest, mut why) = (text.get(..MOST).unwrap_or(text), Why::None);
    while let Some(at) = rest.find(SIGN) {
        rest = &rest[at + SIGN.len()..];
        let Some((kind, code)) = rest.split_once('-').and_then(|(k, c)| Some((k.parse::<u32>().ok()?, c))) else { continue };
        if kind != KIND {
            why = Why::Newer;
            continue;
        }
        match code.split_once('.').and_then(|(c, _)| opened(&plain(c)?)) {
            Some(s) => return Ok(s),
            None => why = Why::Broken,
        }
    }
    Err(why)
}
fn opened(b: &[u8]) -> Option<Shared> {
    let (s, b) = b.split_first_chunk::<4>()?;
    if u32::from_le_bytes(*s) != sum(b) {
        return None;
    }
    let (n, b) = b.split_first_chunk::<4>()?;
    let (text, picture) = b.split_at_checked(u32::from_le_bytes(*n) as usize)?;
    let parts: Value = serde_json::from_slice(text).ok().filter(Value::is_object)?;
    let wall = parts.get("wall").and_then(|w| Some((w.get(0)?.as_str()?, w.get(1)?.as_bool()?)));
    let wall = wall.filter(|w| scene::find(w.0).is_some()).map(|w| (w.0.to_string(), w.1));
    let sound = wall.as_ref().and_then(|_| parts["wall"].get(2)?.as_bool());
    Some(Shared { wall, sound, picture: (!picture.is_empty()).then(|| picture.to_vec()), parts })
}

impl Shared {
    /// Everything but the wallpaper. What this Styled does not know stays as it is.
    pub fn put(&self, c: &mut Config) {
        let usual = usual();
        let edition = self.parts.get(EDITION).and_then(Value::as_u64).unwrap_or(1);
        for (part, keys) in PARTS.into_iter().chain(MORE.into_iter().filter(|_| edition >= 2)).chain(LATER.into_iter().filter(|_| edition >= 3)) {
            for k in keys {
                let given = self.parts.get(part).and_then(|p| p.get(k));
                let Some(v) = given.or_else(|| usual.get(part)?.get(k)) else { continue };
                match part {
                    "look" => one(&mut c.look, k, v),
                    "bar" => one(&mut c.bar, k, v),
                    "top" => one(&mut c.top, k, v),
                    "island" => one(&mut c.island, k, v),
                    "widgets" => one(&mut c.widgets, k, v),
                    "cursor" => one(&mut c.cursor, k, v),
                    "general" => one(&mut c.general, k, v),
                    "home" => one(&mut c.home, k, v),
                    "search" => one(&mut c.search, k, v),
                    "ai" => one(&mut c.ai, k, v),
                    "mate" => one(&mut c.mate, k, v),
                    "windows" => one(&mut c.windows, k, v),
                    _ => one(&mut c.alerts, k, v),
                }
            }
        }
        if c.look.font.chars().count() > 64 || c.look.font.contains(char::is_control) {
            c.look.font.clear();
        }
        for (s, usual) in [(&mut c.mate.who, Mate::default().who), (&mut c.mate.look, String::new()), (&mut c.alerts.tune, Alerts::default().tune)] {
            if s.len() > 32 || !s.chars().all(|c| c.is_alphanumeric() || " -_".contains(c)) {
                *s = usual;
            }
        }
        c.repair();
    }
}
/// Change one value, if it fits there.
fn one<T: Serialize + DeserializeOwned>(to: &mut T, k: &str, v: &Value) {
    let Ok(mut all) = serde_json::to_value(&*to) else { return };
    all[k] = v.clone();
    if let Ok(x) = serde_json::from_value(all) {
        *to = x;
    }
}

/// FNV-1a: enough to notice that something was lost.
fn sum(b: &[u8]) -> u32 {
    b.iter().fold(0x811c_9dc5, |h, b| (h ^ *b as u32).wrapping_mul(0x0100_0193))
}
/// Letters, digits, `-` and `_`: no chat makes anything else of them.
fn coded(b: &[u8]) -> String {
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = c.iter().enumerate().fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        out.extend((0..=c.len()).map(|i| ABC[(n >> (18 - 6 * i)) as usize & 63] as char));
    }
    out
}
fn plain(s: &str) -> Option<Vec<u8>> {
    let (mut out, mut n, mut bits) = (Vec::with_capacity(s.len() / 4 * 3), 0u32, 0);
    // Some programs break long lines.
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace()) {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        (n, bits) = (n << 6 | v as u32, bits + 6);
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::*;
    use crate::feeds::Town;
    use styled_shapes::color::Finish;

    /// Only for the time when a new kind of code is made: `cargo test usual_look -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn usual_look() {
        println!("LOOK{}", parts(&Config::default()));
    }
    fn mine() -> Config {
        let mut c = Config::default();
        (c.look.finish, c.look.tint, c.look.accent, c.look.font, c.look.corners) = (Finish::Ruby, 0.44, "#ff8800".into(), "Georgia".into(), 12.0);
        (c.bar.edge, c.bar.place, c.bar.icon_size) = (Edge::Top, Some((0.25, 0.0)), 31.0);
        (c.top.on, c.top.height, c.island.size, c.island.place) = (true, 40.0, 1.2, Some((0.1, 0.9)));
        c.widgets.list.truncate(2);
        c.widgets.list[0].at = Some((120.5, 44.0));
        (c.cursor.on, c.cursor.finish, c.cursor.tail) = (true, Some(Finish::Neon), true);
        c.alerts.badge_colour = "#00ff00".into();
        (c.mate.on, c.mate.who, c.mate.look, c.mate.size, c.cursor.size) = (true, "Robot".into(), "neon".into(), 300.0, 48.0);
        (c.general.size, c.general.files, c.island.battery, c.island.copied) = (Size::Large, false, false, false);
        (c.bar.scroll_volume, c.bar.tray_section, c.alerts.badge, c.alerts.volume) = (false, false, Badge::Dot, 0.4);
        (c.home.todo, c.search.place, c.ai.detail, c.windows.gap) = (false, Some((0.3, 0.2)), Detail::Names, true);
        (c.bar.marks.style, c.bar.marks.several, c.bar.marks.colour) = (MarkStyle::Frame, Sign::Number, "#4ade80".into());
        (c.wall.picture, c.wall.moves) = (scene::ALL[3].name.into(), false);
        c.repair();
        c
    }
    #[test]
    fn every_part_is_there_and_has_its_usual_value() {
        let (now, usual) = (parts(&Config::default()), usual());
        for (part, keys) in PARTS.into_iter().chain(MORE).chain(LATER) {
            for k in keys {
                assert!(now[part].get(k).is_some() && usual[part].get(k).is_some(), "{part}.{k}");
            }
        }
    }
    #[test]
    fn a_look_arrives_as_it_was() {
        let a = mine();
        let code = write(&a, None, None);
        assert!(code.len() < 2000, "fits into one message everywhere: {}", code.len());
        // With words around it, and lines that were broken on the way.
        let sent = format!("my STYLED look:\r\n```{}\r\n{}``` enjoy.", &code[..60], &code[60..]);
        let s = read(&sent).unwrap();
        let mut b = Config::default();
        s.put(&mut b);
        assert_eq!((parts(&b), s.wall, s.picture), (parts(&a), Some((scene::ALL[3].name.into(), false)), None));
        // And back: also what is as usual in the one and not in the other.
        read(&write(&Config::default(), None, None)).unwrap().put(&mut b);
        assert_eq!(parts(&b), parts(&Config::default()));
    }
    #[test]
    fn every_style_and_wallpaper_can_be_sent() {
        for f in Finish::ALL {
            for w in &scene::ALL {
                let mut c = Config::default();
                (c.look.finish, c.wall.picture) = (f, w.name.into());
                let s = read(&write(&c, None, None)).unwrap();
                let mut to = Config::default();
                s.put(&mut to);
                assert_eq!((to.look.finish, s.wall), (f, Some((w.name.to_string(), true))));
            }
        }
    }
    #[test]
    fn nothing_private_is_sent_or_changed() {
        let mut a = mine();
        a.general.name = "Secret".into();
        a.weather.town = Some(Town { name: "Secret".into(), region: "Secret".into(), lat: 1.0, lon: 2.0 });
        (a.bar.pins, a.bar.hidden_apps, a.feeds.github, a.wall.before) = (Some(vec!["Secret".into()]), vec!["Secret".into()], "Secret".into(), "C:\\Secret.png".into());
        a.bar.icons.insert("Secret".into(), "Secret".into());
        let code = write(&a, None, None);
        let raw = plain(code.trim_end_matches('.').split_once('-').unwrap().1).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("Secret"));
        let mut b = a.clone();
        read(&write(&Config::default(), None, None)).unwrap().put(&mut b);
        assert_eq!((b.general.name, b.weather, b.bar.pins, b.bar.icons, b.wall), (a.general.name, a.weather, a.bar.pins, a.bar.icons, a.wall));
    }
    #[test]
    fn a_stranger_can_only_change_the_look() {
        let evil = |v: Value| {
            let t = v.to_string();
            let mut b = (t.len() as u32).to_le_bytes().to_vec();
            b.extend(t.as_bytes());
            let mut all = sum(&b).to_le_bytes().to_vec();
            all.extend(b);
            read(&format!("STYLED1-{}.", coded(&all)))
        };
        let s = evil(json!({"general": {"on": false, "name": "x"}, "island": {"lyrics": true, "size": 1e9}, "bar": {"icons": {"a": "b"}, "icon_size": "big", "pins": []},
            "look": {"accent": "red; rm", "font": "x".repeat(500), "tint": null, "corners": -5}, "cursor": {"size": 96}, "widgets": {"list": vec![json!({"kind": "dial"}); 900]}, "wall": ["../../x", true]}));
        let (s, mut c) = (s.unwrap(), Config::default());
        s.put(&mut c);
        let d = Config::default();
        assert_eq!((&c.general, c.island.lyrics, &c.bar.icons, &c.bar.pins, c.bar.icon_size, c.cursor.size), (&d.general, d.island.lyrics, &d.bar.icons, &d.bar.pins, 26.0, 32.0));
        assert_eq!((c.look.accent.as_str(), c.look.font.as_str(), c.look.corners, c.island.size, s.wall), ("", "", 0.0, Dynamic::SIZE.1, None));
        assert!(c.widgets.list.len() <= Widgets::MOST && c.look.tint.is_finite());
        assert!(evil(json!([1, 2])).is_err());
    }
    /// Written by 1.0.10. What was not in it then stays as it is.
    #[test]
    fn a_code_from_before_changes_only_what_is_in_it() {
        let t = json!({"look": {"corners": 12.0}, "wall": [scene::ALL[2].name, true]}).to_string();
        let mut b = (t.len() as u32).to_le_bytes().to_vec();
        b.extend(t.as_bytes());
        let mut all = sum(&b).to_le_bytes().to_vec();
        all.extend(b);
        let s = read(&format!("STYLED1-{}.", coded(&all))).unwrap();
        let (a, mut c) = (mine(), mine());
        s.put(&mut c);
        assert_eq!((&c.mate, &c.general, &c.home, c.cursor.size, c.island.battery), (&a.mate, &a.general, &a.home, a.cursor.size, a.island.battery));
        assert_eq!((c.look.corners, c.look.finish, s.sound), (12.0, Finish::Smooth, None));
    }
    #[test]
    fn a_sound_of_ones_own_is_not_sent() {
        let mut a = mine();
        (a.alerts.tune, a.alerts.own_sound) = ("own".into(), "C:\\Secret.mp3".into());
        let mut b = Config::default();
        read(&write(&a, None, None)).unwrap().put(&mut b);
        assert_eq!((b.alerts.tune.as_str(), b.alerts.own_sound.as_str()), ("chime", ""));
    }
    #[test]
    fn what_is_no_code_is_told_apart() {
        let code = write(&mine(), None, None);
        let cut = format!("{}.", &code[..code.len() - 9]);
        for (t, w) in [("", Why::None), ("hello STYLED", Why::None), (&code[..code.len() - 30], Why::Broken), (&cut, Why::Broken), ("STYLED1-.", Why::Broken), ("STYLED1-é.", Why::Broken), ("STYLED2-abc.", Why::Newer)] {
            assert_eq!(read(t).err(), Some(w), "{t}");
        }
        // The good one of two.
        assert!(read(&format!("{cut} {code}")).is_ok());
    }
    #[test]
    fn a_picture_and_the_colour_go_along() {
        let p: Vec<u8> = (0..70_001u32).map(|i| (i * 7) as u8).collect();
        let s = read(&write(&mine(), Color::parse("#123456"), Some(&p))).unwrap();
        let mut c = Config::default();
        s.put(&mut c);
        assert_eq!((c.look.accent.as_str(), s.wall, s.picture), ("#123456", None, Some(p)));
    }
}
