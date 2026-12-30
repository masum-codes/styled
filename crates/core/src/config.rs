//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use styled_shapes::around::Bend;
pub use crate::color::Finish;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(
    /// What a widget on the desktop shows: `Clock` in numbers, `Dial` with hands.
    Gadget { Clock, Dial, Calendar, Weather, Music, Computer, Limits, Screen, Sound, World, Focus, Photo }
);
choice!(
    /// What happens when the pointer is pushed into a corner of the screen.
    Corner { Nothing, Search, Start, Quick, Notifications, Clips, Desktop, Windows, Lock }
);
choice!(
    /// How large a widget is.
    Extent { Small, Medium, Large }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Glass {
    /// Whether it is made of the wallpaper. `blurs`: Windows blurs what is behind. Where it does not, live glass would be a
    /// plain colour without any tint, whoever chose it and whenever.
    pub fn of_wall(self, blurs: bool) -> bool {
        self == Glass::Wallpaper || self == Glass::Live && !blurs
    }
    /// Whether nothing shines through. `wall`: the blurred wallpaper is there.
    pub fn solid(self, blurs: bool, wall: bool) -> bool {
        self == Glass::Solid || !blurs && !wall
    }
}
impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    Notifications,
}

impl Island {
    pub const ALL: &'static [Island] =
        &[Island::Status, Island::Pill, Island::Apps, Island::Notifications, Island::Memory, Island::Cpu, Island::Disk, Island::Network, Island::Ai, Island::Github, Island::ScreenTime, Island::Wallpaper, Island::Tray];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub top: Top,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub island: Dynamic,
    pub speech: SpeechCfg,
    pub widgets: Widgets,
    pub wall: Wall,
    pub cursor: Pointer,
    pub mate: Mate,
    pub windows: crate::zones::Windows,
    pub keys: crate::keys::Keys,
    pub corners: Corners,
    pub setups: crate::setups::Setups,
}

/// The hot corners: top left, top right, and the two below.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Corners {
    pub at: [Corner; 4],
}

/// What the second bar can show, from the left to the right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Piece {
    App,
    Tray,
    Wallpaper,
    ScreenTime,
    Github,
    Ai,
    Network,
    Disk,
    Cpu,
    Memory,
    Weather,
    Wifi,
    Sound,
    Battery,
    Notifications,
    Clock,
}
/// What the frames of a game look like in the second bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FpsLook {
    #[default]
    Plain,
    /// Green, yellow or red.
    Colour,
    /// With a small curve of the last seconds.
    Curve,
}
impl Piece {
    pub const ALL: [Piece; 16] = [
        Piece::App,
        Piece::Tray,
        Piece::Wallpaper,
        Piece::ScreenTime,
        Piece::Github,
        Piece::Ai,
        Piece::Network,
        Piece::Disk,
        Piece::Cpu,
        Piece::Memory,
        Piece::Weather,
        Piece::Wifi,
        Piece::Sound,
        Piece::Battery,
        Piece::Notifications,
        Piece::Clock,
    ];
    /// The island of the other bar that is the same.
    pub fn island(self) -> Option<Island> {
        Some(match self {
            Piece::Tray => Island::Tray,
            Piece::Wallpaper => Island::Wallpaper,
            Piece::ScreenTime => Island::ScreenTime,
            Piece::Github => Island::Github,
            Piece::Ai => Island::Ai,
            Piece::Network => Island::Network,
            Piece::Disk => Island::Disk,
            Piece::Cpu => Island::Cpu,
            Piece::Memory => Island::Memory,
            Piece::Notifications => Island::Notifications,
            _ => return None,
        })
    }
}

/// The second bar, at the top of the screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Top {
    pub on: bool,
    /// Everything in it grows with that.
    pub height: f32,
    /// How much of the screen it takes, up to 1.
    pub width: f32,
    /// How far below the edge of the screen it is. None is as usual: at the edge, or a little below it when it floats.
    pub gap: Option<f32>,
    /// The glass. Without it there are only signs and words.
    pub background: bool,
    /// It leaves when a window reaches it, instead of keeping the windows below it.
    pub hides: bool,
    /// The same, but only for a window that fills the screen.
    pub hides_full: bool,
    /// One that never leaves stays over games and films in full screen, too.
    pub over_full: bool,
    /// What it shows. That is not on the other bar then.
    pub items: Vec<Piece>,
    /// How many frames a game shows in a second, and what that looks like. Only while there is a game.
    pub frames: bool,
    pub fps: FpsLook,
}
impl Top {
    /// Whether it ever leaves. Otherwise windows end below it.
    pub fn leaves(&self) -> bool {
        self.hides || self.hides_full
    }
    /// Whether it is there even over what is full screen.
    pub fn stays(&self) -> bool {
        self.on && self.over_full && !self.leaves()
    }
    pub const HEIGHT: (f32, f32) = (24.0, 56.0);
    /// Where its upper edge is.
    pub fn begins(&self) -> f32 {
        self.gap.unwrap_or(if self.width < 1.0 { 4.0 } else { 0.0 })
    }
    /// Back to the usual place and size. What it shows and when it hides stay.
    pub fn settle(&mut self) {
        let usual = Self::default();
        (self.height, self.width, self.gap) = (usual.height, usual.width, usual.gap);
    }
    pub const WIDTH: (f32, f32) = (0.5, 1.0);
    pub const GAP: f32 = 40.0;
    fn repair(&mut self) {
        self.gap = self.gap.filter(|g| g.is_finite()).map(|g| g.clamp(0.0, Self::GAP).round());
        let one = |v: f32, r: (f32, f32), usual: f32| if v.is_finite() { v.clamp(r.0, r.1) } else { usual };
        self.height = one(self.height, Self::HEIGHT, 32.0).round();
        self.width = one(self.width, Self::WIDTH, 1.0);
        let had = std::mem::take(&mut self.items);
        self.items = Piece::ALL.into_iter().filter(|p| had.contains(p)).collect();
    }
}
impl Default for Top {
    fn default() -> Self {
        Self { on: false, height: 32.0, width: 1.0, gap: None, background: true, hides: false, hides_full: false, over_full: true, frames: false, fps: FpsLook::Plain, items: vec![Piece::App, Piece::Weather, Piece::Wifi, Piece::Sound, Piece::Battery, Piece::Notifications, Piece::Clock] }
    }
}
impl Config {
    /// Whether the second bar is there and shows this.
    pub fn on_top(&self, p: Piece) -> bool {
        self.top_height() > 0.0 && self.top.items.contains(&p)
    }
    /// The top bar goes around the island. Without its background there is nothing that could.
    pub fn joined(&self) -> bool {
        self.docked() && self.island.attached && self.top.background
    }
    /// Whether the dynamic island has its place in the middle of the second bar.
    pub fn docked(&self) -> bool {
        self.island.on && self.top_height() > 0.0
    }
    pub fn island_on_top(&self, i: Island) -> bool {
        Piece::ALL.into_iter().any(|p| p.island() == Some(i) && self.on_top(p))
    }
    /// Whether the taskbar shows this. What the second bar has is here only if that was asked for.
    pub fn on_bar(&self, p: Piece) -> bool {
        let wanted = p.island().map_or(!self.bar.without.contains(&p), |i| self.bar.order.contains(&i));
        p != Piece::App && wanted && (!self.on_top(p) || self.bar.also.contains(&p))
    }
    /// An island that is left out because the second bar has it.
    pub fn moved_up(&self, i: Island) -> bool {
        Piece::ALL.into_iter().any(|p| p.island() == Some(i) && self.on_top(p) && !self.bar.also.contains(&p))
    }
    /// Have it on the taskbar or not, whatever the second bar does.
    pub fn put_on_bar(&mut self, p: Piece, on: bool) {
        self.bar.also.retain(|x| *x != p);
        if !on {
            match p.island() {
                // Taken off the second bar later, it is here again.
                _ if self.on_top(p) => {}
                Some(i) => self.bar.order.retain(|x| *x != i),
                None => self.bar.without.push(p),
            }
            return;
        }
        if self.on_top(p) {
            self.bar.also.push(p);
        }
        self.bar.without.retain(|x| *x != p);
        match p.island() {
            Some(i) if self.bar.order.contains(&i) => {}
            Some(Island::Tray) => self.bar.place_tray(),
            Some(i) => self.bar.order.push(i),
            None => {}
        }
    }
    /// How much of the screen the second bar needs. The other one may be up there itself; then there is only that.
    pub fn top_height(&self) -> f32 {
        let from = self.top.begins();
        // What floats keeps a little distance below as well.
        let below = if self.top.width < 1.0 || from > 0.0 { 2.0 } else { 0.0 };
        if self.top.on && self.bar.edge == Edge::Bottom { from + self.top.height + below } else { 0.0 }
    }
}

/// The widgets on the desktop.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Widgets {
    pub on: bool,
    /// They can be dragged. Otherwise they stay where they are.
    pub drag: bool,
    /// The clock with hands has one for the seconds.
    pub seconds: bool,
    /// How large all of them are, next to everything else of Styled.
    pub scale: f32,
    /// The colours of the processor, the memory, the disk and the network; an empty one is white.
    /// Nothing at all is a file from before 1.0.3.
    #[serde(default)]
    pub rings: Vec<String>,
    /// The cities of the world clocks.
    pub cities: Vec<String>,
    /// The pictures to be shown one after the other, and for how many minutes each; 0 for as long as nobody clicks.
    pub photos: Vec<String>,
    pub photo_minutes: u32,
    pub list: Vec<Card>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Card {
    #[serde(default)]
    pub id: u32,
    pub kind: Gadget,
    #[serde(default)]
    pub size: Extent,
    /// How far it is from the right and from the top; without that it takes a place that is free.
    #[serde(default)]
    pub at: Option<(f32, f32)>,
}
impl Default for Widgets {
    fn default() -> Self {
        let mut w = Self { on: true, drag: false, seconds: true, scale: 1.0, rings: vec![String::new(); 4], cities: crate::cities::USUAL.map(String::from).to_vec(), photos: vec![], photo_minutes: 10, list: vec![] };
        for (kind, size) in [(Gadget::Dial, Extent::Small), (Gadget::Calendar, Extent::Small), (Gadget::Weather, Extent::Medium), (Gadget::Music, Extent::Medium), (Gadget::Computer, Extent::Small)] {
            w.add(kind, size);
        }
        w
    }
}
impl Widgets {
    /// More than this fit on no screen.
    pub const MOST: usize = 40;
    pub fn has(&self, k: Gadget) -> bool {
        self.list.iter().any(|c| c.kind == k)
    }
    /// One more, at a place that is free.
    pub fn add(&mut self, kind: Gadget, size: Extent) {
        let id = self.list.iter().map(|c| c.id).max().unwrap_or(0) + 1;
        self.list.push(Card { id, kind, size, at: None });
    }
    pub const PHOTOS: usize = 50;
    fn repair(&mut self) {
        self.list.truncate(Self::MOST);
        self.photos.truncate(Self::PHOTOS);
        crate::cities::repair(&mut self.cities);
        // Its rings lie one inside the other since 1.0.3, and it is as large as the clock.
        if self.rings.is_empty() {
            self.list.iter_mut().filter(|c| c.kind == Gadget::Computer && c.size == Extent::Medium).for_each(|c| c.size = Extent::Small);
        }
        self.rings.resize(4, String::new());
        self.scale = if self.scale.is_finite() { self.scale.clamp(0.7, 1.6) } else { 1.0 };
        self.rings.iter_mut().filter(|r| Color::parse(r).is_none()).for_each(|r| r.clear());
        for i in 0..self.list.len() {
            let id = self.list[i].id;
            if id == 0 || self.list[..i].iter().any(|c| c.id == id) {
                self.list[i].id = self.list.iter().map(|c| c.id).max().unwrap_or(0).saturating_add(1);
            }
            let c = &mut self.list[i];
            c.at = c.at.filter(|a| a.0.is_finite() && a.1.is_finite()).map(|a| (a.0.max(0.0), a.1.max(0.0)));
        }
    }
}

/// Speaking, and having it typed in English.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpeechCfg {
    /// The code of the language that is spoken, or empty: then it is found out.
    pub language: String,
}

/// Our own wallpaper.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wall {
    /// Its name in `scene`; empty is the picture Windows has.
    pub picture: String,
    /// The picture, GIF or video of the user, for when `picture` is `OWN`. It stays to choose again.
    pub file: String,
    pub moves: bool,
    /// Those made for it move with the sound that is played.
    pub sound: bool,
    /// The file that was there before ours, to have it back.
    pub before: String,
    /// The still picture is on the lock screen too.
    pub lock: bool,
}
impl Wall {
    /// In place of the name of one of ours.
    pub const OWN: &str = "own";
    pub fn own(&self) -> Option<&str> {
        (self.picture == Self::OWN && !self.file.is_empty()).then_some(&self.file)
    }
}
impl Default for Wall {
    fn default() -> Self {
        Wall { picture: String::new(), file: String::new(), moves: true, sound: true, before: String::new(), lock: false }
    }
}

/// Our own cursors.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pointer {
    pub on: bool,
    pub moves: bool,
    /// The usual arrow moves with the others.
    pub arrow_moves: bool,
    /// What is behind shines through.
    pub clear: bool,
    /// The arrow has a tail, like the one of Windows. Under another name than before they were drawn anew, without one.
    #[serde(rename = "tailed")]
    pub tail: bool,
    pub border: bool,
    /// A style of their own; without one they follow that of Styled.
    pub finish: Option<Finish>,
    /// How wide the picture is, in pixels of a screen that is not scaled. Those of Windows are 32.
    pub size: f32,
}
impl Pointer {
    pub const SIZE: (f32, f32) = (24.0, 96.0);
}
impl Default for Pointer {
    fn default() -> Self {
        Pointer { on: false, moves: true, arrow_moves: true, clear: true, tail: false, border: true, finish: None, size: 32.0 }
    }
}

/// Styled's own mate on the desktop.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mate {
    pub on: bool,
    /// How large it is.
    pub size: f32,
    /// Which of the characters it is.
    pub who: String,
    /// The colours it wears; empty for those of Styled.
    pub look: String,
    /// It shows messages and calls too.
    pub tells: bool,
}
impl Mate {
    pub const SIZE: (f32, f32) = (160.0, 900.0);
    pub const USUAL: f32 = 420.0;
}
impl Default for Mate {
    fn default() -> Self {
        Mate { on: false, size: Mate::USUAL, who: "Pixel".into(), look: String::new(), tells: true }
    }
}

/// The pill at the top of the screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dynamic {
    pub on: bool,
    /// Also when there is nothing to tell. It once was on for everybody, under the name `always`.
    #[serde(rename = "idle")]
    pub always: bool,
    /// Corner radius while it is open; the small pill follows in proportion.
    pub corners: f32,
    /// Opens when it is pointed at, not only when it is clicked.
    pub hover: bool,
    /// Makes way for a maximised window.
    pub yields: bool,
    /// One that is always there is so over games and films in full screen, too.
    pub over_full: bool,
    /// One piece with the top bar for as long as that is there: no glass and no border of its own.
    pub attached: bool,
    /// Where it was put, from 0 (left, top) to 1 (right, bottom); without that in the middle at the top.
    pub place: Option<(f32, f32)>,
    /// How large everything in it is, and how much wider and taller it is than its content asks for.
    pub size: f32,
    pub width: f32,
    pub height: f32,
    /// Who uses the microphone and the camera, and that the microphone was turned on or off.
    pub signs: bool,
    /// More to look at while it is open: weather, computer, devices and so on.
    pub pages: bool,
    pub downloads: bool,
    /// A short word about devices that come and go, the battery, Caps Lock, do not disturb, and what was copied.
    pub devices: bool,
    pub battery: bool,
    pub locks: bool,
    pub quiet: bool,
    pub copied: bool,
    /// The words of the song. Its title and artist are sent to LRCLIB for that, so it is off unless asked for.
    pub lyrics: bool,
    /// A break after each focus time, and then the next one.
    pub rounds: bool,
}
impl Dynamic {
    pub const SIZE: (f32, f32) = (0.7, 1.6);
    pub const WIDTH: (f32, f32) = (0.6, 2.0);
    pub const HEIGHT: (f32, f32) = (0.8, 1.6);
    /// Fully round.
    pub const CORNERS_MAX: f32 = 32.0;
    /// 0 for square, 1 for round ends.
    pub fn round(&self) -> f32 {
        self.corners / Self::CORNERS_MAX
    }
}
impl Default for Dynamic {
    fn default() -> Self {
        Self { on: true, always: false, corners: Self::CORNERS_MAX, hover: false, yields: true, over_full: true, attached: false, place: None, size: 1.0, width: 1.0, height: 1.0, signs: true, pages: true, downloads: true, devices: true, battery: true, locks: true, quiet: true, copied: false, lyrics: false, rounds: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// Off: Windows has everything back, and an icon by the clock waits to be clicked.
    pub on: bool,
    /// `auto` like Windows, or `en`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    /// The right button on the desktop and in File Explorer opens our menu.
    pub menus: bool,
    /// Folders open in our own file explorer.
    pub files: bool,
    /// Win+R opens our own window to run something.
    pub run: bool,
    /// The Settings app of Windows gets our colours, glass and corners.
    pub settings: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// The computer stays awake: when it was started when that was asked for, or 0. It ends with the next start.
    pub awake: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    /// What everything is made of.
    pub finish: Finish,
    /// Corner radius of the panels in device-independent pixels; everything else follows in proportion.
    pub corners: f32,
    /// Of the panel with the volume, in the same pixels. `None` until chosen: like everything else.
    pub volume_corners: Option<f32>,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    /// Of the icon of the program, `#rrggbb`; empty takes the accent.
    pub icon: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub animate: Animate,
    pub marquee: bool,
    pub album_colour: bool,
}

/// Whether things move, or are there at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Animate {
    #[default]
    Always,
    /// As "Animation effects" in Windows says.
    LikeWindows,
    Never,
}

/// How the bell says that there is something.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Badge {
    #[default]
    Number,
    Dot,
}

impl Look {
    /// `windows`: animation effects are on there.
    pub fn moves(&self, windows: bool) -> bool {
        match self.animate {
            Animate::Always => true,
            Animate::LikeWindows => windows,
            Animate::Never => false,
        }
    }
    /// The accent in a style: the one that was chosen, or else that of the style, or else that of the wallpaper.
    pub fn accent_in(&self, f: Finish, windows: Option<Color>, wallpaper: Color) -> Color {
        let chosen = match self.accent.as_str() {
            "windows" => windows,
            c => Color::parse(c),
        };
        chosen.or(f.own()).unwrap_or(wallpaper)
    }
    /// The blue of the icon.
    pub const ICON: &'static str = "#1fa0f5";
    /// What the interface is drawn for.
    pub const CORNERS: f32 = 28.0;
    pub const CORNERS_MAX: f32 = 40.0;
    /// Half the height of the panel with the volume: its ends are round then.
    pub const VOLUME_CORNERS_MAX: f32 = 16.0;
    pub fn volume_radius(&self) -> f32 {
        self.volume_corners.unwrap_or(self.corners).clamp(0.0, Self::VOLUME_CORNERS_MAX)
    }
    /// How round corners are, 1 as designed.
    pub fn round(&self) -> f32 {
        self.corners / Self::CORNERS
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands. Saved under another name than before 0.6.9, when every
    /// file said `false` because that was the default and hardly because somebody chose it.
    #[serde(rename = "panels_float")]
    pub floating_panels: bool,
    /// The pill greets while it has nothing to say. Otherwise it is only there when it has.
    pub greeting: bool,
    /// Pointing at the edge brings the hidden bar over a maximised window too, not only the Windows key.
    pub over_maximized: bool,
    /// Where it was put, from 0 (left, top) to 1 (right, bottom); without that in the middle of its edge.
    /// `edge` is then the one that is closer.
    pub place: Option<(f32, f32)>,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub scroll_volume: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// What the icons of the apps say about their windows.
    pub marks: Marks,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    /// Several apps behind one icon.
    pub folders: Vec<crate::folders::Folder>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
    /// The tray icons have a place on the bar. Files from before 0.7.6 do not say so, and get it once.
    pub tray_section: bool,
    /// They sit to the left of the AI limits. Files from before 0.7.7 do not say so, and have them moved there once.
    pub tray_by_ai: bool,
    /// What is here although the second bar has it as well.
    pub also: Vec<Piece>,
    /// What of the status is not wanted here, whether the second bar has it or not.
    pub without: Vec<Piece>,
}

impl Bar {
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                self.place_tray();
            }
        }
    }
    /// Put the tray icons to the left of the AI limits, or next to the apps without them.
    pub fn place_tray(&mut self) {
        self.order.retain(|i| *i != Island::Tray);
        let of = |x: Island| self.order.iter().position(|i| *i == x);
        let at = of(Island::Ai).or(of(Island::Apps).map(|i| i + 1)).unwrap_or(self.order.len());
        self.order.insert(at, Island::Tray);
    }
}

/// How an app on the taskbar shows that it is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MarkStyle {
    /// A short line below it.
    #[default]
    Line,
    /// Corners around it that change with its windows.
    Frame,
    Nothing,
}
/// A little sign on one side of the icon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Sign {
    #[default]
    Nothing,
    Dot,
    Square,
    Diamond,
    Plus,
    Number,
}
/// How a maximised window differs from another one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FullMark {
    Same,
    #[default]
    Corners,
    Frame,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkSize {
    Distance,
    Radius,
    Thick,
    Leg,
    Line,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Marks {
    pub style: MarkStyle,
    pub distance: f32,
    pub radius: f32,
    pub thick: f32,
    /// How far a corner goes on after the bend, and the line of a minimised app.
    pub leg: f32,
    pub line: f32,
    pub bend: Bend,
    /// The corners below are one line.
    pub joined: bool,
    pub full: FullMark,
    /// The corners that are not there show faintly.
    pub faint: bool,
    /// The app in front has thicker lines.
    pub bold: bool,
    /// Minimised as soon as one of its windows is, and not only when all of them are.
    pub any_down: bool,
    pub several: Sign,
    pub news: Sign,
    pub pinned: Sign,
    pub front: Sign,
    /// `#rrggbb`: of the app in front, empty takes the accent; of the others, empty is grey.
    pub colour: String,
    pub others: String,
}
impl Default for Marks {
    fn default() -> Self {
        Self {
            style: MarkStyle::Line,
            distance: 3.0,
            radius: 5.0,
            thick: 2.0,
            leg: 4.0,
            line: 12.0,
            bend: Bend::Round,
            joined: true,
            full: FullMark::Corners,
            faint: false,
            bold: false,
            any_down: false,
            several: Sign::Dot,
            news: Sign::Dot,
            pinned: Sign::Nothing,
            front: Sign::Nothing,
            colour: String::new(),
            others: String::new(),
        }
    }
}
impl Marks {
    /// So much of its place on the bar an icon may take, with everything around it.
    pub const ROOM: f32 = 37.0;
    pub fn size(&mut self, of: MarkSize) -> &mut f32 {
        match of {
            MarkSize::Distance => &mut self.distance,
            MarkSize::Radius => &mut self.radius,
            MarkSize::Thick => &mut self.thick,
            MarkSize::Leg => &mut self.leg,
            MarkSize::Line => &mut self.line,
        }
    }
    /// From where to where it goes, and in what steps, beside an icon this large.
    pub fn range(&self, of: MarkSize, icon: f32) -> (f32, f32, f32) {
        match of {
            MarkSize::Distance => (0.0, ((Self::ROOM - icon) / 2.0 - self.thick).clamp(0.0, 8.0), 0.5),
            MarkSize::Radius => (0.0, 14.0, 1.0),
            MarkSize::Thick => (1.0, 4.0, 0.5),
            MarkSize::Leg => (0.0, 12.0, 1.0),
            MarkSize::Line => (4.0, 26.0, 1.0),
        }
    }
    fn repair(&mut self) {
        let usual = Marks::default();
        for of in [MarkSize::Distance, MarkSize::Radius, MarkSize::Thick, MarkSize::Leg, MarkSize::Line] {
            let (from, mut to, _) = self.range(of, 0.0);
            if of == MarkSize::Distance {
                to = 8.0;
            }
            let u = *usual.clone().size(of);
            let v = self.size(of);
            *v = if v.is_finite() { v.clamp(from, to) } else { u };
        }
        for c in [&mut self.colour, &mut self.others] {
            if Color::parse(c).is_none() {
                c.clear();
            }
        }
    }
}

impl Bar {
    /// Put down where it is: at an edge it belongs to that edge, elsewhere to the closer one.
    pub fn settle(&mut self) {
        let Some((x, y)) = self.place else { return };
        self.edge = if y < 0.5 { Edge::Top } else { Edge::Bottom };
        if x == 0.5 && (y == 0.0 || y == 1.0) {
            self.place = None;
        }
    }
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub todo: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Where the search that stands alone was moved to, as shares of the room there is; `None` for the middle.
    pub place: Option<(f32, f32)>,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    /// On the bell, while there are notifications.
    pub badge: Badge,
    /// `#rrggbb`, or empty for the accent.
    pub badge_colour: String,
    pub do_not_disturb: bool,
    pub in_pill: bool,
    /// The pop-ups of Windows stay out of sight while the island shows the same.
    pub hide_banners: bool,
    pub sound: bool,
    /// One of our own sounds, or "own" for the file `own_sound`.
    pub tune: String,
    pub own_sound: String,
    /// How loud they are, beside everything else that is heard: 0 to 1.
    pub volume: f32,
    /// Little sounds for what the island does.
    pub island_sounds: bool,
    /// For messages of Discord too, which has a sound of its own.
    pub discord: bool,
    /// Windows does not play its own.
    pub hush_windows: bool,
    /// Nor do the apps that bring one along.
    pub hush_apps: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
    /// The user's own key for GIPHY. Without one nothing is asked there.
    pub giphy: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Ask Claude Code and Codex for the limits of the account they are signed in to.
    pub claude: bool,
    pub codex: bool,
    /// Only while somebody looks at the limits, never in the background.
    pub antigravity: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            on: true,
            language: "auto".into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            menus: true,
            files: true,
            run: true,
            settings: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            awake: 0,
            }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            finish: Finish::Smooth,
            corners: Look::CORNERS,
            volume_corners: None,
            icon: Look::ICON.into(),
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            animate: Animate::Always,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Status, Pill, Apps, Tray, Ai, Notifications],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: true,
            greeting: false,
            over_maximized: false,
            place: None,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            middle_click_closes: false,
            scroll_volume: true,
            labels: true,
            disk: DiskShows::Free,
            marks: Marks::default(),
            pins: None,
            folders: vec![],
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
            tray_section: true,
            tray_by_ai: true,
            also: vec![],
            without: vec![],
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, todo: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, place: None, all_apps: true }
    }
}
impl Alerts {
    pub const RED: &'static str = "#ef4444";
}
impl Default for Alerts {
    fn default() -> Self {
        Self { badge: Badge::Number, badge_colour: Alerts::RED.into(), do_not_disturb: false, in_pill: true, hide_banners: true, sound: true, tune: "chime".into(), own_sound: String::new(), volume: 1.0, island_sounds: true, discord: false, hush_windows: true, hush_apps: false, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true, giphy: String::new() }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, claude: false, codex: true, antigravity: false, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            top: section(&t, "top"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            island: section(&t, "island"),
            speech: section(&t, "speech"),
            widgets: section(&t, "widgets"),
            wall: section(&t, "wall"),
            cursor: section(&t, "cursor"),
            mate: section(&t, "mate"),
            windows: section(&t, "windows"),
            keys: section(&t, "keys"),
            corners: section(&t, "corners"),
            setups: section(&t, "setups"),
        };
        c.repair();
        // They used to be a list in Home. Whoever had it there gets it on the bar; the next save forgets the old switch.
        let was = t.get("home").and_then(|h| h.get("notifications")).and_then(|n| n.as_bool());
        let missing = was == Some(true) && !c.bar.order.contains(&Island::Notifications);
        // 0.6.8 put them beside the clock, 0.6.9 before the AI limits. Files from then know no badge.
        let has = |s: &str, k: &str| t.get(s).is_some_and(|s| s.get(k).is_some());
        let next = |a, b| c.bar.order.windows(2).any(|p| p == [a, b]);
        let earlier = next(Island::Notifications, Island::Ai) || has("bar", "floating_panels") && next(Island::Status, Island::Notifications);
        if missing || earlier && !has("alerts", "badge") {
            c.bar.order.retain(|i| *i != Island::Notifications);
            let at = c.bar.order.iter().position(|i| *i == Island::Ai).map_or(c.bar.order.len(), |i| i + 1);
            c.bar.order.insert(at, Island::Notifications);
        }
        // 0.9.28 and 0.9.29 could put our look on the folders of Windows instead. That is gone, so ours open again.
        if has("general", "explorer") {
            c.general.files = true;
        }
        if !has("bar", "tray_section") && !c.bar.order.contains(&Island::Tray) {
            c.bar.place_tray();
        }
        if !has("bar", "tray_by_ai") && c.bar.order.contains(&Island::Tray) && c.bar.order.contains(&Island::Ai) {
            c.bar.place_tray();
        }
        c
    }
    pub fn repair(&mut self) {
        self.widgets.repair();
        self.top.repair();
        self.windows.repair();
        self.setups.repair();
        crate::folders::repair(&mut self.bar.folders);
        self.bar.marks.repair();
        if self.general.language != "en" {
            self.general.language = "auto".into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.look.corners = if self.look.corners.is_finite() { self.look.corners.clamp(0.0, Look::CORNERS_MAX).round() } else { Look::CORNERS };
        self.look.volume_corners = self.look.volume_corners.filter(|c| c.is_finite()).map(|c| c.clamp(0.0, Look::VOLUME_CORNERS_MAX).round());
        self.island.corners = if self.island.corners.is_finite() { self.island.corners.clamp(0.0, Dynamic::CORNERS_MAX).round() } else { Dynamic::CORNERS_MAX };
        self.cursor.size = if self.cursor.size.is_finite() { self.cursor.size.clamp(Pointer::SIZE.0, Pointer::SIZE.1).round() } else { 32.0 };
        self.mate.size = if self.mate.size.is_finite() { self.mate.size.clamp(Mate::SIZE.0, Mate::SIZE.1).round() } else { Mate::USUAL };
        let within = |v: f32, r: (f32, f32)| if v.is_finite() { v.clamp(r.0, r.1) } else { 1.0 };
        self.island.size = within(self.island.size, Dynamic::SIZE);
        self.island.width = within(self.island.width, Dynamic::WIDTH);
        self.island.height = within(self.island.height, Dynamic::HEIGHT);
        for p in [&mut self.island.place, &mut self.bar.place, &mut self.search.place] {
            *p = p.filter(|p| p.0.is_finite() && p.1.is_finite()).map(|p| (p.0.clamp(0.0, 1.0), p.1.clamp(0.0, 1.0)));
        }
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        if !self.look.icon.is_empty() && Color::parse(&self.look.icon).is_none() {
            self.look.icon = Look::ICON.into();
        }
        if !self.alerts.badge_colour.is_empty() && Color::parse(&self.alerts.badge_colour).is_none() {
            self.alerts.badge_colour = Alerts::RED.into();
        }
        self.alerts.volume = if self.alerts.volume.is_finite() { self.alerts.volume.clamp(0.0, 1.0) } else { 1.0 };
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glass_never_loses_its_tint_by_itself() {
        // Windows blurs: live stays live, and nothing waits for the wallpaper.
        assert!(!Glass::Live.of_wall(true) && !Glass::Live.solid(true, false) && !Glass::Wallpaper.solid(true, false));
        // It does not: the wallpaper takes over, and only until it is there is it plain.
        for g in [Glass::Live, Glass::Wallpaper] {
            assert!(g.of_wall(false) && g.solid(false, false) && !g.solid(false, true));
        }
        assert!([(true, true), (false, true), (false, false)].iter().all(|&(b, w)| Glass::Solid.solid(b, w) && !Glass::Solid.of_wall(b)));
    }
    #[test]
    fn our_explorer_comes_back_once() {
        let mut c = Config::parse("[general]\nfiles = false\npanel = false\nexplorer = true");
        assert!(c.general.files);
        // Whoever turns it off after that keeps it so.
        c.general.files = false;
        assert!(!Config::parse(&toml::to_string(&c).unwrap()).general.files);
    }
    #[test]
    fn a_file_with_auto_update_is_still_read() {
        // There was such a switch up to 1.0.3.
        assert!(Config::parse("[general]\nauto_update = true\nwelcomed = true").general.welcomed);
    }
    #[test]
    fn widgets_stay_put_until_somebody_lets_them_go() {
        assert!(!Config::parse("").widgets.drag && !Config::parse("[widgets]\non = true").widgets.drag);
        assert!(Config::parse("[widgets]\ndrag = true").widgets.drag);
    }
    #[test]
    fn the_second_bar_stays_in_its_bounds() {
        let c = |s: &str| Config::parse(s);
        assert_eq!(c("").top_height(), 0.0, "only for who wants it");
        assert_eq!(c("[top]\non = true").top_height(), 32.0);
        assert!(!c("[top]\non = true").top.leaves() && c("[top]\nhides_full = true").top.leaves(), "always there, unless somebody wants it otherwise");
        assert!(c("[top]\non = true").docked() && !c("").docked() && !c("[top]\non = true\n[island]\non = false").docked());
        assert!(!c("[top]\non = true").island.attached && c("[top]\non = true\n[island]\nattached = true").island.attached, "only for who wants it");
        assert_eq!(c("[top]\non = true\nheight = 500.0\nwidth = 0.1").top, Top { on: true, height: 56.0, width: 0.5, ..Top::default() });
        assert_eq!(c("[top]\non = true\n[bar]\nedge = \"top\"").top_height(), 0.0, "not two at one edge");
        assert_eq!((c("[top]\non = true\nwidth = 0.8").top_height(), c("[top]\non = true\nwidth = 0.8\ngap = 0.0").top_height()), (38.0, 34.0));
        let mut far = c("[top]\non = true\nheight = 40.0\ngap = 900.0\nhides = true");
        assert_eq!((far.top.gap, far.top_height()), (Some(40.0), 82.0));
        far.top.settle();
        assert_eq!((far.top_height(), far.top.hides), (32.0, true), "back at the edge, and the rest stays");
        let c = c("[top]\non = true\nitems = [\"clock\", \"cpu\", \"clock\"]");
        assert_eq!(c.top.items, [Piece::Cpu, Piece::Clock]);
        assert!(c.on_top(Piece::Clock) && c.island_on_top(Island::Cpu) && !c.on_top(Piece::Wifi) && !c.island_on_top(Island::Memory));
    }
    #[test]
    fn a_part_can_be_on_either_bar_or_both() {
        let mut c = Config::parse("[top]\non = true\nitems = [\"clock\", \"cpu\"]");
        assert!(!c.on_bar(Piece::Clock) && c.on_bar(Piece::Wifi) && !c.on_bar(Piece::Cpu), "in one place, unless asked for");
        for p in [Piece::Clock, Piece::Cpu, Piece::Tray, Piece::Wifi] {
            c.put_on_bar(p, true);
            assert!(c.on_bar(p), "{p:?}");
        }
        assert!(c.on_top(Piece::Clock) && c.on_top(Piece::Cpu) && !c.moved_up(Island::Cpu), "and still up there");
        let again = Config::parse(&toml::to_string(&c).unwrap());
        assert_eq!((&again.bar.also, &again.bar.without), (&c.bar.also, &c.bar.without));
        for p in [Piece::Clock, Piece::Cpu, Piece::Tray, Piece::Wifi] {
            c.put_on_bar(p, false);
            assert!(!c.on_bar(p), "{p:?}");
        }
        c.top.items.clear();
        assert!(c.on_bar(Piece::Clock) && c.on_bar(Piece::Cpu), "it is not lost when it leaves the second bar");
        assert!(!c.on_bar(Piece::Wifi) && !c.on_bar(Piece::Tray), "what was not wanted stays away");
        c.put_on_bar(Piece::Wifi, true);
        assert!(c.on_bar(Piece::Wifi) && c.bar.without.is_empty());
    }
    #[test]
    fn marks_stay_within_reason() {
        let m = Config::parse("[bar.marks]\nstyle = \"frame\"\nthick = 99.0\nradius = nan\ncolour = \"loud\"\nothers = \"#4ade80\"\nseveral = \"number\"").bar.marks;
        assert_eq!((m.style, m.thick, m.radius, m.several), (MarkStyle::Frame, 4.0, 5.0, Sign::Number));
        assert_eq!((m.colour.as_str(), m.others.as_str(), m.joined), ("", "#4ade80", true));
        assert_eq!(Marks::default().range(MarkSize::Distance, 26.0).1, 3.5);
        assert_eq!(Marks::default().range(MarkSize::Distance, 36.0).1, 0.0);
    }
    #[test]
    fn the_rings_of_the_computer_have_a_colour_each() {
        let w = |s: &str| Config::parse(s).widgets;
        let size = |w: &Widgets| w.list.iter().find(|c| c.kind == Gadget::Computer).unwrap().size;
        let card = "[[widgets.list]]\nkind = \"computer\"\nsize = \"medium\"\n";
        let old = w(&format!("[widgets]\non = true\n{card}"));
        assert_eq!((size(&old), old.rings.len()), (Extent::Small, 4), "as large as the clock, once");
        let own = w(&format!("[widgets]\nrings = [\"#4ade80\", \"loud\", \"\"]\n{card}"));
        assert_eq!((size(&own), own.rings), (Extent::Medium, vec!["#4ade80".to_string(), String::new(), String::new(), String::new()]), "whoever makes it larger again keeps that");
        assert_eq!(size(&w("")), Extent::Small);
        assert_eq!((w("").scale, w("[widgets]\nscale = 9.0").scale, w("[widgets]\nscale = nan").scale), (1.0, 1.6, 1.0));
    }
    #[test]
    fn the_language_of_windows_unless_it_is_english() {
        let l = |s: &str| Config::parse(s).general.language;
        assert_eq!((l(""), l("[general]\nlanguage = \"en\""), l("[general]\nlanguage = \"bn\"")), ("auto".into(), "en".into(), "auto".into()));
    }
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(Config::parse("[bar]\nfloating_panels = false").bar.floating_panels, "the old default is no choice");
        c.bar.floating_panels = false;
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\ntray_section = true\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Apps, Island::Tray]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_right(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.first(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn the_tray_gets_its_section_once() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\", \"ai\"]");
        assert_eq!(c.bar.order, [Island::Status, Island::Pill, Island::Apps, Island::Tray, Island::Ai]);
        c.bar.order.retain(|i| *i != Island::Tray);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c, "taken off the bar, it stays off");
        let own = Config::parse("[bar]\norder = [\"tray\", \"status\", \"pill\", \"apps\"]");
        assert_eq!(own.bar.order, [Island::Tray, Island::Status, Island::Pill, Island::Apps], "where the user had it");
    }
    #[test]
    fn the_tray_moves_beside_the_limits_once() {
        let old = "[bar]\ntray_section = true\norder = [\"cpu\", \"tray\", \"status\", \"pill\", \"apps\", \"ai\", \"notifications\"]";
        let mut c = Config::parse(old);
        assert_eq!(c.bar.order[4..], [Island::Tray, Island::Ai, Island::Notifications]);
        c.bar.order.rotate_left(1);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c, "moved by the user, it stays there");
        c.bar.order.retain(|i| *i != Island::Tray);
        c.bar.toggle_tray_pin("app:chat:1");
        assert!(c.bar.order.windows(2).any(|p| p == [Island::Tray, Island::Ai]));
    }
    #[test]
    fn notifications_move_from_home_to_the_bar_once() {
        let bar = "[bar]\ntray_section = true\norder = [\"cpu\", \"status\", \"pill\", \"apps\", \"ai\"]\n";
        let mut c = Config::parse(&format!("{bar}[home]\nnotifications = true\n"));
        assert_eq!(c.bar.order, [Island::Cpu, Island::Status, Island::Pill, Island::Apps, Island::Ai, Island::Notifications]);
        let beside = "tray_section = true\norder = [\"status\", \"notifications\", \"pill\", \"apps\", \"ai\"]\n";
        assert_eq!(Config::parse(&format!("[bar]\nfloating_panels = false\n{beside}")).bar.order[4], Island::Notifications, "from beside the clock");
        assert_eq!(Config::parse(&format!("[bar]\npanels_float = true\n{beside}")).bar.order[1], Island::Notifications, "put there by the user");
        let before = "[bar]\ntray_section = true\npanels_float = true\norder = [\"status\", \"pill\", \"apps\", \"notifications\", \"ai\"]\n";
        assert_eq!(Config::parse(before).bar.order[4], Island::Notifications, "from before the limits");
        assert_eq!(Config::parse(&format!("{before}[alerts]\nbadge = \"dot\"\n")).bar.order[3], Island::Notifications, "put there by the user");
        c.bar.order.retain(|i| *i != Island::Notifications);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c, "taken off the bar, it stays off");
        assert!(!Config::parse(&format!("{bar}[home]\nnotifications = false\n")).bar.order.contains(&Island::Notifications));
    }
    #[test]
    fn the_icon_is_blue_unless_told_otherwise() {
        let icon = |s: &str| Config::parse(s).look.icon;
        assert_eq!(icon(""), Look::ICON);
        assert_eq!(icon("[look]\nicon = \"#4ade80\"\n"), "#4ade80");
        assert_eq!(icon("[look]\nicon = \"\"\n"), "", "the accent");
        assert_eq!(icon("[look]\nicon = \"loud\"\n"), Look::ICON);
    }
    #[test]
    fn the_badge_is_a_red_number_unless_told_otherwise() {
        let a = |s: &str| Config::parse(s).alerts;
        assert_eq!((a("").badge, a("").badge_colour.as_str()), (Badge::Number, Alerts::RED));
        let own = a("[alerts]\nbadge = \"dot\"\nbadge_colour = \"#4ade80\"\n");
        assert_eq!((own.badge, own.badge_colour.as_str()), (Badge::Dot, "#4ade80"));
        assert_eq!(a("[alerts]\nbadge_colour = \"loud\"\n").badge_colour, Alerts::RED);
        assert_eq!(a("[alerts]\nbadge_colour = \"\"\n").badge_colour, "", "the accent");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("styled-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let loud = |t: &str| Config::parse(t).alerts.volume;
        assert_eq!((loud("[alerts]\nvolume = 0.4"), loud("[alerts]\nvolume = 7.0"), loud("[alerts]\nvolume = nan"), loud("")), (0.4, 1.0, 1.0, 1.0));
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
    #[test]
    fn style_and_corners_are_kept_and_old_files_look_as_before() {
        let old = Config::parse("[look]\ntint = 0.5\n").look;
        assert_eq!((old.finish, old.round()), (Finish::Smooth, 1.0));
        let c = Config::parse("[look]\nfinish = \"fluent-glass\"\ncorners = 0.0\n");
        assert_eq!((c.look.finish, c.look.round()), (Finish::FluentGlass, 0.0));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        let odd = Config::parse("[look]\nfinish = \"velvet\"\ncorners = 999.0\n").look;
        assert_eq!((odd.finish, odd.corners), (Finish::Smooth, Look::CORNERS_MAX));
        // Whose accent it is.
        let (win, wall) = (Color::parse("#112233"), Color::WHITE);
        let accent = |s: &str, f| Config::parse(&format!("[look]\naccent = \"{s}\"\n")).look.accent_in(f, win, wall);
        assert_eq!((accent("", Finish::Smooth), Some(accent("", Finish::Ruby))), (wall, Finish::Ruby.own()));
        assert_eq!((Some(accent("windows", Finish::Ruby)), Some(accent("#445566", Finish::Ruby))), (win, Color::parse("#445566")));
        // The cursors follow the style until they have one.
        let mut c = Config::parse("[cursor]\nfinish = \"lagoon\"\n");
        assert_eq!((c.cursor.finish, Config::default().cursor.finish), (Some(Finish::Lagoon), None));
        assert_eq!(["9999.0", "1.0", "nan"].map(|s| Config::parse(&format!("[mate]\nsize = {s}")).mate.size), [Mate::SIZE.1, Mate::SIZE.0, Mate::USUAL]);
        let m = Config::parse("[mate]\non = true\n").mate;
        assert!(m.who == "Pixel" && m.look.is_empty() && m.tells);
        c.cursor.finish = None;
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()).cursor.finish, None);
        // The volume follows the rest until it has corners of its own.
        let volume = |s: &str| Config::parse(&format!("[look]\n{s}")).look.volume_radius();
        assert_eq!((volume("corners = 11.0"), volume("corners = 30.0")), (11.0, Look::VOLUME_CORNERS_MAX));
        assert_eq!((volume("corners = 11.0\nvolume_corners = 4.0"), volume("volume_corners = 99.0")), (4.0, Look::VOLUME_CORNERS_MAX));
        // The dynamic island is round until told otherwise, whatever the rest is.
        let island = |s: &str| Config::parse(s).island.round();
        assert_eq!((island("[look]\ncorners = 0.0"), island("[island]\ncorners = 16.0"), island("[island]\ncorners = -4.0")), (1.0, 0.5, 0.0));
        let mut own = Config::default();
        own.look.volume_corners = Some(5.0);
        own.island.corners = 7.0;
        assert_eq!(Config::parse(&toml::to_string_pretty(&own).unwrap()), own);
    }
}
