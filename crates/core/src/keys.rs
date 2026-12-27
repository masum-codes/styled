//! Shortcuts the user can choose. In the settings they are written like `win+shift+k`.
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Keys pressed together. `key` is the virtual key of Windows; 0 for no shortcut at all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Combo {
    pub win: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: u16,
}

/// Why keys cannot be taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum No {
    /// Without Win, Ctrl or Alt one could not type any more.
    Alone,
    /// Windows needs them, or keeps them to itself.
    Windows,
    /// Copy, paste and the like.
    Programs,
    /// Styled opens the apps on the bar with them.
    Apps,
    /// Not a key that has a name.
    Unknown,
}

const NAMES: [(&str, u16); 27] = [
    ("space", 0x20),
    ("enter", 0x0D),
    ("tab", 0x09),
    ("backspace", 0x08),
    ("pageup", 0x21),
    ("pagedown", 0x22),
    ("end", 0x23),
    ("home", 0x24),
    ("left", 0x25),
    ("up", 0x26),
    ("right", 0x27),
    ("down", 0x28),
    ("insert", 0x2D),
    ("delete", 0x2E),
    ("esc", 0x1B),
    (";", 0xBA),
    ("=", 0xBB),
    (",", 0xBC),
    ("-", 0xBD),
    (".", 0xBE),
    ("/", 0xBF),
    ("`", 0xC0),
    ("[", 0xDB),
    ("\\", 0xDC),
    ("]", 0xDD),
    ("'", 0xDE),
    ("pause", 0x13),
];

fn name(key: u16) -> Option<String> {
    Some(match key {
        0x30..=0x39 | 0x41..=0x5A => (key as u8 as char).to_ascii_lowercase().to_string(),
        0x60..=0x69 => format!("num{}", key - 0x60),
        0x70..=0x87 => format!("f{}", key - 0x6F),
        _ => NAMES.iter().find(|n| n.1 == key)?.0.to_string(),
    })
}

impl Combo {
    pub const NONE: Combo = Combo { win: false, ctrl: false, alt: false, shift: false, key: 0 };
    pub const fn win(key: u16) -> Combo {
        Combo { win: true, key, ..Self::NONE }
    }
    pub fn is_none(&self) -> bool {
        self.key == 0
    }
    pub fn parse(s: &str) -> Option<Combo> {
        let mut c = Combo::NONE;
        for part in s.to_lowercase().split('+').map(str::trim) {
            match part {
                "win" => c.win = true,
                "ctrl" => c.ctrl = true,
                "alt" => c.alt = true,
                "shift" => c.shift = true,
                "" if s.trim().is_empty() => return Some(c),
                _ if c.key == 0 => c.key = (1..256).find(|k| name(*k).as_deref() == Some(part))?,
                _ => return None,
            }
        }
        (c.key != 0).then_some(c)
    }
    fn parts(&self) -> Vec<String> {
        let mods = [(self.win, "win"), (self.ctrl, "ctrl"), (self.alt, "alt"), (self.shift, "shift")];
        mods.iter().filter(|m| m.0).map(|m| m.1.to_string()).chain(name(self.key)).collect()
    }
    /// As it is shown: `Win + Shift + K`.
    pub fn show(&self) -> String {
        let nice = |p: String| match p.as_str() {
            "pageup" => "Page Up".into(),
            "pagedown" => "Page Down".into(),
            _ => p[..1].to_uppercase() + &p[1..],
        };
        self.parts().into_iter().map(nice).collect::<Vec<_>>().join(" + ")
    }
    /// May it be a shortcut of ours?
    pub fn allowed(&self) -> Result<(), No> {
        let only = |win, ctrl, alt| (self.win, self.ctrl, self.alt) == (win, ctrl, alt);
        match self.key {
            k if name(k).is_none() => Err(No::Unknown),
            _ if only(false, false, false) => Err(No::Alone),
            // Lock, screenshots, going through windows, the Task Manager.
            0x4C if only(true, false, false) => Err(No::Windows),
            0x53 if only(true, false, false) && self.shift => Err(No::Windows),
            0x1B => Err(No::Windows),
            0x09 if self.alt || self.win => Err(No::Windows),
            0x73 if only(false, false, true) => Err(No::Windows),
            0x2E if self.ctrl && self.alt => Err(No::Windows),
            0x31..=0x39 if only(true, false, false) => Err(No::Apps),
            // All letters and digits, for there is always a program that knows them.
            0x30..=0x5A | 0x08..=0x2E if only(false, true, false) && !self.shift => Err(No::Programs),
            _ => Ok(()),
        }
    }
}
impl Serialize for Combo {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.parts().join("+"))
    }
}
impl<'a> Deserialize<'a> for Combo {
    fn deserialize<D: Deserializer<'a>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Combo::parse(&s).filter(|c| c.is_none() || c.allowed().is_ok()).ok_or_else(|| serde::de::Error::custom("not a shortcut"))
    }
}

/// What can be given keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    Spot,
    Start,
    Clips,
    Quick,
    Tray,
    /// The microphone, on or off.
    Mic,
    /// Speak, and have it typed in English.
    Dictate,
}
impl Shortcut {
    pub const ALL: [Shortcut; 7] = [Shortcut::Spot, Shortcut::Start, Shortcut::Clips, Shortcut::Quick, Shortcut::Tray, Shortcut::Mic, Shortcut::Dictate];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keys {
    /// The search in the middle of the screen.
    pub search: Combo,
    pub start: Combo,
    pub clipboard: Combo,
    pub quick_settings: Combo,
    pub tray: Combo,
    pub microphone: Combo,
    pub voice_typing: Combo,
}
impl Default for Keys {
    fn default() -> Self {
        Self { search: Combo::win(0x20), start: Combo::win(0x53), clipboard: Combo::win(0x56), quick_settings: Combo::win(0x41), tray: Combo::win(0x42), microphone: Combo::NONE, voice_typing: Combo::win(0x43) }
    }
}
impl Keys {
    pub fn get(&self, s: Shortcut) -> Combo {
        match s {
            Shortcut::Spot => self.search,
            Shortcut::Start => self.start,
            Shortcut::Clips => self.clipboard,
            Shortcut::Quick => self.quick_settings,
            Shortcut::Tray => self.tray,
            Shortcut::Mic => self.microphone,
            Shortcut::Dictate => self.voice_typing,
        }
    }
    pub fn set(&mut self, s: Shortcut, c: Combo) {
        *match s {
            Shortcut::Spot => &mut self.search,
            Shortcut::Start => &mut self.start,
            Shortcut::Clips => &mut self.clipboard,
            Shortcut::Quick => &mut self.quick_settings,
            Shortcut::Tray => &mut self.tray,
            Shortcut::Mic => &mut self.microphone,
            Shortcut::Dictate => &mut self.voice_typing,
        } = c;
    }
    /// Who has these keys already, apart from `s`.
    pub fn taken(&self, s: Shortcut, c: Combo) -> Option<Shortcut> {
        Shortcut::ALL.into_iter().find(|o| *o != s && !c.is_none() && self.get(*o) == c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn written_and_read_back() {
        for (text, shown) in [("win+space", "Win + Space"), ("ctrl+alt+shift+f12", "Ctrl + Alt + Shift + F12"), ("alt+pageup", "Alt + Page Up"), ("win+=", "Win + ="), ("win+num5", "Win + Num5")] {
            let c = Combo::parse(text).unwrap();
            assert_eq!((c.parts().join("+").as_str(), c.show().as_str()), (text, shown));
        }
        assert_eq!(Combo::parse(" Shift + WIN + k "), Combo::parse("win+shift+k"));
        assert_eq!(Combo::parse(""), Some(Combo::NONE));
        for bad in ["win", "win+", "win+a+b", "win+banana", "hyper+k"] {
            assert_eq!(Combo::parse(bad), None, "{bad}");
        }
    }
    #[test]
    fn what_others_need_is_left_alone() {
        let ask = |s: &str| Combo::parse(s).unwrap().allowed();
        for s in ["k", "shift+space", "f5"] {
            assert_eq!(ask(s), Err(No::Alone), "{s}");
        }
        for s in ["win+l", "win+shift+s", "alt+tab", "win+tab", "alt+f4", "ctrl+alt+delete", "ctrl+shift+esc"] {
            assert_eq!(ask(s), Err(No::Windows), "{s}");
        }
        assert_eq!((ask("ctrl+c"), ask("win+3"), ask("win+shift+3")), (Err(No::Programs), Err(No::Apps), Err(No::Apps)));
        for s in ["win+space", "alt+space", "ctrl+shift+k", "ctrl+alt+3", "ctrl+f9", "win+shift+space", "win+s"] {
            assert_eq!(ask(s), Ok(()), "{s}");
        }
        assert_eq!(Combo::win(0x5B).allowed(), Err(No::Unknown));
    }
    #[test]
    fn defaults_are_allowed_and_apart() {
        let k = Keys::default();
        for s in Shortcut::ALL {
            assert!((k.get(s).is_none() || k.get(s).allowed().is_ok()) && k.taken(s, k.get(s)).is_none());
        }
        assert_eq!(k.taken(Shortcut::Spot, Combo::win(0x56)), Some(Shortcut::Clips));
        assert_eq!(k.taken(Shortcut::Spot, Combo::NONE), None, "several may have none");
    }
    #[test]
    fn a_wrong_one_in_the_file_falls_back() {
        let c = crate::config::Config::parse("[keys]\nsearch = \"ctrl+shift+k\"\nstart = \"win+l\"\ntray = \"\"\n").keys;
        assert_eq!((c.search, c.start, c.tray), (Combo::parse("ctrl+shift+k").unwrap(), Keys::default().start, Combo::NONE));
    }
}
