//! The single settings of Windows: its own list of them, read and ranked.
use crate::search::fold;
use std::collections::{HashMap, HashSet};

/// How to get to a setting.
#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    /// A page of the settings, and what to point at there.
    Page(String, String),
    /// An item of the Control Panel, and which of its pages.
    Panel(String, String),
    /// A page of Windows Security.
    Guard(String),
    /// A program of Windows.
    Run(String),
}

/// As it is written in the list, with names that Windows has yet to put into words.
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub words: String,
    pub glyph: Option<char>,
    pub way: Way,
    /// It is the page as a whole.
    pub whole: bool,
    /// Only there on some computers.
    pub maybe: bool,
}

#[derive(Clone, Debug)]
pub struct Setting {
    pub name: String,
    /// The page it is on.
    pub place: String,
    pub glyph: Option<char>,
    pub way: Way,
    low: String,
    low_place: String,
    /// What else people call it, one per line.
    words: String,
}

fn text(s: &str) -> String {
    s.trim().replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}
/// What is in the first `tag`, whatever its attributes.
fn tag<'a>(s: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}");
    let i = s.match_indices(&open).map(|m| m.0 + open.len()).find(|&i| s[i..].starts_with(['>', ' ']))?;
    let from = i + s[i..].find('>')? + 1;
    if s[..from].ends_with("/>") {
        return None;
    }
    Some(&s[from..from + s[from..].find(&format!("</{tag}>"))?])
}

pub fn parse(xml: &str) -> Vec<Entry> {
    xml.split("<SearchableContent").skip(1).filter_map(entry).collect()
}
fn entry(s: &str) -> Option<Entry> {
    let (attrs, s) = s.split_once('>')?;
    let get = |t| tag(s, t).map(text).filter(|t| !t.is_empty());
    let (way, whole) = if let Some(link) = get("DeepLink") {
        let way = match get("HostID")?.as_str() {
            "{12B1697E-D3A0-4DBC-B568-CCF64A3F934D}" => Way::Run(link),
            "{7E0522FC-1AC4-41CA-AFD0-3610417A9C41}" => {
                let (name, page) = link.split_once('\\').unwrap_or((&link, ""));
                Way::Panel(name.into(), page.into())
            }
            "{6E6DDBCB-9C89-434B-A994-D5F22239523B}" => Way::Guard(link),
            _ => return None,
        };
        (way, false)
    } else {
        let path = tag(s, "Path")?;
        let mut nodes: Vec<String> = path.split("<Node").skip(1).filter_map(|n| Some(text(&n[n.find('>')? + 1..n.find("</Node>")?]))).collect();
        if nodes.is_empty() {
            // As older versions write it.
            nodes = ["PageID", "GroupID", "SettingID"].iter().filter_map(|t| tag(path, t).map(text)).collect();
        }
        nodes.retain(|n| !n.is_empty());
        let page = nodes.first()?.clone();
        let whole = nodes.len() == 1;
        (Way::Page(page, if whole { String::new() } else { nodes.pop()? }), whole)
    };
    // Only this font has the pictures where ours has them.
    let glyph = get("Glyph").filter(|_| get("FontFamily").is_some_and(|f| f == "Segoe Fluent Icons" || f == "Segoe MDL2 Assets")).and_then(|g| g.chars().next()).filter(|c| ('\u{e000}'..='\u{f8ff}').contains(c));
    Some(Entry { id: get("Filename")?, name: get("Description")?, words: get("HighKeywords").unwrap_or_default(), glyph, way, whole, maybe: attrs.contains("IncludeWithFeature") || s.contains("<Condition") })
}

pub fn low(s: &str) -> String {
    s.chars().map(fold).collect()
}

/// The settings there are on this computer, each of them once. `here` are the ones Windows itself finds; without them
/// those that are not everywhere are left out. The names have been put into words by now.
pub fn settings(all: Vec<Entry>, here: &HashSet<String>) -> Vec<Setting> {
    let all: Vec<Entry> = all.into_iter().filter(|e| if here.is_empty() { !e.maybe } else { here.contains(&e.id) }).collect();
    let mut pages: HashMap<&str, &str> = HashMap::new();
    for e in all.iter().filter(|e| e.whole) {
        if let Way::Page(p, _) = &e.way {
            let name = pages.entry(p).or_insert(&e.name);
            if e.name.len() < name.len() {
                *name = &e.name;
            }
        }
    }
    let mut seen = HashSet::new();
    let mut out = vec![];
    // A page before a setting of the same name.
    for e in all.iter().filter(|e| e.whole).chain(all.iter().filter(|e| !e.whole)) {
        let name = low(&e.name);
        if e.name.is_empty() || !seen.insert(name.clone()) {
            continue;
        }
        let place = match &e.way {
            Way::Page(p, _) if !e.whole => pages.get(p.as_str()).copied().unwrap_or(""),
            _ => "",
        };
        let words = low(&e.words).split([';', '|']).map(str::trim).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("\n");
        out.push(Setting { name: e.name.clone(), place: place.into(), glyph: e.glyph, way: e.way.clone(), low: name, low_place: low(place), words });
    }
    out
}

/// Words people put around what they look for.
const FILLERS: &[&str] = &["a", "an", "the", "my", "to", "in", "on", "off", "of", "for", "how", "do", "i", "set", "turn", "change", "enable", "disable", "open", "setting", "settings", "windows"];

/// Where `w` begins a word of `s`: at the very front of a line, or further on.
fn begins(s: &str, w: &str) -> Option<bool> {
    let mut found = None;
    for (i, _) in s.match_indices(w) {
        match s[..i].chars().next_back() {
            None | Some('\n') => return Some(true),
            Some(c) if !c.is_alphanumeric() => found = Some(false),
            _ => {}
        }
    }
    found
}

impl Setting {
    /// How well it fits, and whether its name does. Every word has to be somewhere, except for fillers.
    fn rate(&self, words: &[&str], whole: &str) -> Option<(i32, bool)> {
        let serious = words.iter().any(|w| !FILLERS.contains(w));
        let (mut total, mut hit, mut named) = (0, false, true);
        for w in words {
            let filler = serious && FILLERS.contains(w);
            let (points, own, name) = match (begins(&self.low, w), begins(&self.words, w), begins(&self.low_place, w)) {
                (Some(front), ..) => (if front { 800 } else { 600 }, true, true),
                (_, Some(front), _) => (if front { 380 } else { 320 }, true, false),
                (_, _, Some(_)) => (280, false, false),
                _ if filler => continue,
                _ => return None,
            };
            total += points + w.chars().count() as i32 * 4;
            if !filler {
                hit |= own;
                named &= name;
            }
        }
        if !hit {
            return None;
        }
        if self.low == whole {
            total += 200;
        } else if words.len() > 1 {
            // Side by side, as they were typed.
            total += if begins(&self.low, whole).is_some() { 150 } else if begins(&self.words, whole).is_some() { 300 } else { 0 };
        }
        Some((total - self.low.chars().count() as i32 / 4, named))
    }
}

/// The best ones for what was typed, with how well they fit.
pub fn find<'a>(all: &'a [Setting], query: &str) -> Vec<(i32, &'a Setting)> {
    /// What is only called so elsewhere shall not push out everything else.
    const OTHERS: usize = 3;
    const MOST: usize = 5;
    let whole = low(query.trim());
    if whole.chars().count() < 2 {
        return vec![];
    }
    let words: Vec<&str> = whole.split_whitespace().collect();
    let mut v: Vec<_> = all.iter().filter_map(|s| s.rate(&words, &whole).map(|(n, named)| (n, named, s))).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.2.name.len().cmp(&b.2.name.len())));
    let mut others = 0;
    v.retain(|x| x.1 || {
        others += 1;
        others <= OTHERS
    });
    v.into_iter().take(MOST).map(|x| (x.0, x.2)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    const LIST: &str = r#"<?xml version="1.0"?><PCSettings>
<SearchableContent><Filename>Display</Filename><ApplicationInformation><FontFamily>Segoe Fluent Icons</FontFamily><Glyph>@@</Glyph></ApplicationInformation>
 <SettingIdentity><SettingPaths><Path><Node Type="Page">PageDisplay</Node></Path></SettingPaths></SettingIdentity><SettingInformation><Description>Display</Description><HighKeywords>screen;monitor</HighKeywords></SettingInformation></SearchableContent>
<SearchableContent IncludeWithFeature="X"><Filename>Night</Filename><ApplicationInformation><FontFamily>Settings Fluent Icons</FontFamily><Glyph></Glyph></ApplicationInformation>
 <SettingIdentity><SettingPaths><Path><Node Type="Page">PageDisplay</Node><Node Type="Group">G</Node><Node Type="Setting">NightOn</Node></Path></SettingPaths></SettingIdentity><SettingInformation><Description>Night light</Description><HighKeywords>blue light reduction;sleep</HighKeywords></SettingInformation></SearchableContent>
<SearchableContent><Filename>Speed</Filename><SettingIdentity><SettingPaths><Path><PageID>PageMouse</PageID><GroupID>G</GroupID><SettingID>MouseSpeed</SettingID></Path></SettingPaths></SettingIdentity><SettingInformation><Description>Change the mouse pointer speed</Description></SettingInformation></SearchableContent>
<SearchableContent><Filename>Again</Filename><SettingIdentity><SettingPaths><Path><Node Type="Page">PageOther</Node></Path></SettingPaths></SettingIdentity><SettingInformation><Description>night Light</Description></SettingInformation></SearchableContent>
<SearchableContent><Filename>Classic</Filename><ApplicationInformation><DeepLink>Microsoft.Mouse\2</DeepLink><Icon>x</Icon></ApplicationInformation><SettingIdentity><PageID>p</PageID><HostID>{7E0522FC-1AC4-41CA-AFD0-3610417A9C41}</HostID></SettingIdentity><SettingInformation><Description>Pointers &amp; trails</Description></SettingInformation></SearchableContent>
<SearchableContent><Filename>Broken</Filename></SearchableContent><SearchableContent"#;
    fn list(here: &[&str]) -> Vec<Setting> {
        settings(parse(LIST), &here.iter().map(|s| s.to_string()).collect())
    }
    #[test]
    fn the_list_is_read() {
        let v = parse(&LIST.replace("@@", "\u{e7f4}"));
        assert_eq!(v.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["Display", "Night", "Speed", "Again", "Classic"]);
        assert_eq!((v[0].whole, v[0].glyph, v[1].glyph, v[1].maybe), (true, Some('\u{e7f4}'), None, true));
        assert_eq!(v[1].way, Way::Page("PageDisplay".into(), "NightOn".into()));
        assert_eq!(v[2].way, Way::Page("PageMouse".into(), "MouseSpeed".into()));
        assert_eq!((v[4].name.as_str(), &v[4].way), ("Pointers & trails", &Way::Panel("Microsoft.Mouse".into(), "2".into())));
    }
    #[test]
    fn only_what_is_there_and_once() {
        let names = |v: &[Setting]| v.iter().map(|s| s.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&list(&["Display", "Night"])), ["Display", "Night light"]);
        assert_eq!(list(&["Display", "Night"])[1].place, "Display");
        // Nobody says what is there: what may be missing is left out.
        assert!(list(&[]).iter().all(|s| s.name != "Night light"));
        assert_eq!(list(&["Night", "Again"]).len(), 1);
    }
    #[test]
    fn found_by_name_by_other_words_and_in_a_sentence() {
        let v = list(&["Display", "Night", "Speed", "Classic"]);
        let first = |q: &str| find(&v, q).first().map(|x| x.1.name.clone()).unwrap_or_default();
        assert_eq!(first("night"), "Night light");
        assert_eq!(first("blue light"), "Night light");
        assert_eq!(first("monitor"), "Display");
        assert_eq!(first("mouse speed"), "Change the mouse pointer speed");
        assert_eq!(first("how to turn on night light"), "Night light");
        assert_eq!(first("display night"), "Night light");
        for none in ["n", "", "ight", "night zebra", "zebra"] {
            assert_eq!(first(none), "", "{none}");
        }
    }
}
