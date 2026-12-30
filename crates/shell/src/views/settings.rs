//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use styled_core::live;
use styled_core::tongue;
use styled_core::around::Bend;
use styled_core::color::{Color, Palette};
use styled_core::config::*;
use styled_core::keys::{Keys, Shortcut};
use styled_core::date::minutes;
use styled_core::i18n::{plural, tr};
use styled_core::release::{Version, REPO};
use crate::accounts::{Access, Maker};
use styled_core::usage::seats;
use styled_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 620.0;
/// The window is held by this part of it.
pub const HEAD: f32 = 58.0;
/// Wider than this one would have to look for the switch that belongs to a text.
const WIDEST: f32 = 900.0;
const NAV: f32 = 216.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;

/// These have a sign that is drawn here: a screen with what the page is about.
const BARS: [char; 3] = ['1', '2', '3'];
fn sign(ui: &Ui, i: usize, a: Rect, col: Color) {
    let r = a.center(15.0, 12.0);
    ui.p.stroke(r, 3.0, 1.2, col);
    let r = r.inset(2.6, 2.6);
    ui.p.fill(match i {
        0 => rect(r.x, r.bottom() - 2.4, r.w, 2.4),
        1 => rect(r.x, r.y, r.w, 2.4),
        _ => rect(r.cx() - 2.8, r.y, 5.6, 2.8),
    }, 1.2, col);
}

pub fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Wall => (g::PICTURE, tr("Wallpaper")),
        Page::Cursor => (g::MOUSE, tr("Cursor")),
        Page::Mate => (g::PERSON, tr("Mate")),
        Page::Bar => (BARS[0], tr("Taskbar")),
        Page::Top => (BARS[1], tr("Top bar")),
        Page::Isle => (BARS[2], tr("Dynamic island")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Widgets => (g::GRID, tr("Widgets")),
        Page::Windows => (g::LAYOUT, tr("Window layouts")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Keyboard shortcuts")),
        Page::Speech => (g::MIC, tr("Voice typing")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(styled_core::APP, top, 15.0, 600, c.text);
    ui.field(nav.cut_top(34.0), Field::Setting, tr("Search settings"), Some(g::SEARCH), 13.0);
    nav.cut_top(8.0);
    let words = words(ui.st);
    // All of them fit, however low the panel is.
    let step = (nav.h / Page::ALL.len() as f32).min(37.0);
    for x in Page::ALL {
        let r = nav.cut_top(step).inset(0.0, 1.0);
        let on = x == p && words.is_empty();
        let (gl, name) = page(x);
        if on {
            ui.here(r);
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        let (at, col) = (q.cut_left(18.0), if on { c.accent } else { c.dim });
        match BARS.iter().position(|b| *b == gl) {
            Some(i) => sign(ui, i, at, col),
            None => ui.p.icon(gl, at, 15.0, col),
        }
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), if ui.st.maxed { '\u{E923}' } else { g::MAXIMIZE }, tr("Maximise"), Act::Enlarge);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::MINIMIZE, tr("Minimise"), Act::Shrink);
    ui.text(if words.is_empty() { page(p).1 } else { tr("Results") }, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    if a.w > WIDEST {
        a = a.center(WIDEST, a.h);
    }
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List::new(ui, rect(0.0, 0.0, a.w, 1e5), true);
        l.all(p);
        1e5 - l.a.h
    };
    if h == 0.0 {
        return ui.empty(a, g::SEARCH, tr("Nothing found"), ui.st.draft(Field::Setting));
    }
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    List::new(ui, a, false).all(p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    /// What is searched for. With it only the rows that fit are there, from every page.
    words: Vec<String>,
    page: &'static str,
    section: String,
    /// The heading above the last row that was found.
    headed: String,
}

fn words(st: &State) -> Vec<String> {
    st.draft(Field::Setting).split_whitespace().map(|w| w.to_lowercase()).collect()
}

type Pick<'x> = (&'x str, bool, Change);

impl<'u, 'a, 'p> List<'u, 'a, 'p> {
    fn new(ui: &'u mut Ui<'a, 'p>, a: Rect, dry: bool) -> Self {
        let words = words(ui.st);
        List { ui, a, dry, words, page: "", section: String::new(), headed: String::new() }
    }
    /// A page, or what was found on all of them.
    fn all(&mut self, p: Page) {
        if self.words.is_empty() {
            return rows(self, p);
        }
        for x in Page::ALL {
            self.page = page(x).1;
            rows(self, x);
        }
    }
    /// Whether a row is to be shown; the first one of its section brings the heading.
    fn fits(&mut self, title: &str, sub: &str) -> bool {
        if self.words.is_empty() {
            return true;
        }
        let text = format!("{title} {sub} {}", self.section).to_lowercase();
        if !self.words.iter().all(|w| text.contains(w.as_str())) {
            return false;
        }
        let head = if self.section == self.page { self.page.to_string() } else { format!("{} · {}", self.page, self.section) };
        if head != self.headed {
            self.heading(&head);
            self.headed = head;
        }
        true
    }
    fn section(&mut self, s: &str) {
        if self.words.is_empty() {
            self.heading(s);
        } else {
            self.section = s.into();
        }
    }
    fn heading(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        if !self.fits(title, sub) {
            return None;
        }
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        let w = items.iter().map(|i| self.ui.p.measure(i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * if items.len() > 5 { 0.7 } else { 0.62 });
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let v: Vec<_> = items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect();
        let from = self.ui.out.spots.len();
        self.ui.segments(r, &v);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A slider at `at`, from 0 to 1, that says it is at `shown`.
    fn percent(&mut self, title: &str, sub: &str, at: f32, shown: f32, s: Slide) {
        let Some(q) = self.row(title, sub, 270.0) else { return };
        self.ui.slider(rect(q.right() - 258.0, q.cy() - 15.0, 200.0, 30.0), at, None, title, s);
        let c = self.ui.c.text;
        self.ui.right(&format!("{} %", (shown * 100.0).round() as i32), rect(q.right() - 50.0, q.y, 50.0, q.h), 12.5, 400, c);
    }
    /// A slider for a size around the icons of the apps.
    fn mark(&mut self, title: &str, sub: &str, of: MarkSize) {
        let Some(q) = self.row(title, sub, 270.0) else { return };
        let (mut m, icon) = (self.ui.st.cfg.bar.marks.clone(), self.ui.st.cfg.bar.icon_size);
        let (from, to, _) = m.range(of, icon);
        let v = m.size(of).clamp(from, to);
        let at = if to > from { (v - from) / (to - from) } else { 0.0 };
        self.ui.slider(rect(q.right() - 258.0, q.cy() - 15.0, 200.0, 30.0), at, None, title, Slide::Mark(of));
        let c = self.ui.c.text;
        self.ui.right(&format!("{v} px"), rect(q.right() - 54.0, q.y, 54.0, q.h), 12.5, 400, c);
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        if !self.words.is_empty() {
            return;
        }
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn shortcut_name(s: Shortcut) -> &'static str {
    match s {
        Shortcut::Spot => tr("Search in the middle"),
        Shortcut::Start => tr("Start and search"),
        Shortcut::Clips => tr("Clipboard"),
        Shortcut::Quick => tr("Quick settings"),
        Shortcut::Tray => tr("Apps in the background"),
        Shortcut::Mic => tr("Microphone on or off"),
        Shortcut::Dictate => tr("Speak any language, type English"),
    }
}
/// The keys of a shortcut: a click waits for others.
fn shortcut(l: &mut List, st: &State, s: Shortcut) {
    let (keys, waits) = (st.cfg.keys.get(s), st.choosing == Some(s));
    let label = match () {
        _ if waits => tr("Press the keys…").to_string(),
        _ if keys.is_none() => tr("None").to_string(),
        _ => keys.show(),
    };
    let refused = st.refused.as_ref().filter(|r| r.0 == s).map(|r| r.1.as_str());
    let off = match s {
        Shortcut::Clips if !st.cfg.feeds.clipboard || !st.cfg.general.clips_key => tr("Works while Win+V above is on"),
        Shortcut::Start | Shortcut::Quick | Shortcut::Tray if !st.cfg.general.win_key && keys == Keys::default().get(s) => tr("Works while the Windows key above is on"),
        _ => "",
    };
    let w = l.ui.p.measure(&label, 13.0, 600) + 32.0;
    let Some(q) = l.row(shortcut_name(s), refused.unwrap_or(off), w + 40.0) else { return };
    let r = rect(q.right() - 38.0 - w, q.cy() - 16.0, w, 32.0);
    l.ui.button(r, None, &label, if waits { Kind::Primary } else { Kind::Normal }, Act::Choose(s)).detail = shortcut_name(s).into();
    if !keys.is_none() && !waits {
        let none = Act::Set(Rc::new(move |c| c.keys.set(s, styled_core::keys::Combo::NONE)));
        l.ui.icon_button(rect(q.right() - 32.0, q.cy() - 16.0, 32.0, 32.0), g::CLOSE, tr("Remove"), none).detail = shortcut_name(s).into();
    }
}

/// What a part of the second bar is called.
fn piece_name(p: Piece) -> &'static str {
    match p {
        Piece::App => tr("App in front"),
        Piece::Weather => tr("Weather"),
        Piece::Wifi => tr("Wi-Fi"),
        Piece::Sound => tr("Sound"),
        Piece::Battery => tr("Battery"),
        Piece::Clock => tr("Clock"),
        _ => p.island().map_or("", island_name),
    }
}
pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::Notifications => tr("Notifications"),
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section("Styled");
            l.toggle(tr("Use Styled"), tr("Off gives everything back to Windows. The Styled icon by the clock turns it on again"), cfg.general.on, |c| c.general.on ^= true);
            l.section(tr("Basics"));
            let english = cfg.general.language == "en";
            match st.tongue.busy {
                Some((code, far)) => {
                    let far = format!("{} {} {:.0}%", tr("Translating:"), tongue::language(code).map_or("", |m| m.2), far * 100.0);
                    let far = if st.tongue.waits { format!("{far} · {}", tr("Gemini is busy, asking again")) } else { far };
                    let _ = l.row(tr("Language"), &far, 0.0);
                }
                None => {
                    let sub = if english { "" } else { tr("Like Windows. Gemini translates all but English and Polish") };
                    let set = |code: &'static str| Rc::new(move |c: &mut Config| c.general.language = code.into()) as Change;
                    l.pick(tr("Language"), sub, &[(tr("Windows default"), !english, set("auto")), (tr("English"), english, set("en"))]);
                }
            }
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, "24 h" => Clock::H24, "12 h" => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), tr("Before the desktop comes into view"), st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides everything while a game is full screen, until the Windows key"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
            l.section(tr("In the style of Styled"));
            l.toggle(tr("File explorer"), tr("Opens wherever a folder is opened, and where apps let you choose a file. When off, you get the one of Windows"), cfg.general.files, |c| c.general.files ^= true);
            l.toggle(tr("Run window"), tr("Win + R, and wherever Windows would show its own. When off, you get the one of Windows"), cfg.general.run, |c| c.general.run ^= true);
            l.toggle(tr("Windows Settings"), tr("Glass, round cards and a slim side menu in the Settings app of Windows. Styled loads its style into that app only"), cfg.general.settings, |c| c.general.settings ^= true);
            l.toggle(tr("Right-click menu"), tr("On the desktop and in File Explorer: everything at once, as in Windows 10, in the style of Styled"), cfg.general.menus, |c| c.general.menus ^= true);
        }
        Page::Look => {
            l.section(tr("Share your look"));
            l.button(tr("My look as a code"), tr("Everything about how it looks, with Styled Mate, sizes and the wallpaper of Styled"), tr("Copy"), Act::LookCopy(false));
            if cfg.wall.picture.is_empty() {
                l.button(tr("With my own wallpaper"), tr("The picture goes along, a little less sharp. Such a code is very long"), tr("Copy"), Act::LookCopy(true));
            }
            l.button(tr("The look of somebody else"), tr("Copy their code, then click here. It works without the internet"), tr("Use it"), Act::LookPaste);
            if st.look_before {
                l.button(tr("My look from before"), tr("As it was before you used a code"), tr("Restore"), Act::LookBack);
            }
            setups(l, st);
            l.section(tr("Style"));
            styles(l);
            if let Some(q) = l.row(tr("Corners"), tr("Drag from square to round"), 290.0) {
                let v = cfg.look.corners;
                l.ui.slider(rect(q.right() - 278.0, q.cy() - 15.0, 220.0, 30.0), v / Look::CORNERS_MAX, None, tr("Corners"), Slide::Corners);
                l.ui.right(&format!("{} px", v as u32), rect(q.right() - 50.0, q.y, 50.0, q.h), 12.5, 400, l.ui.c.text);
            }
            if let Some(q) = l.row(tr("Corners of the volume"), tr("Only the bar that shows how loud it is"), 290.0) {
                let v = cfg.look.volume_radius();
                l.ui.slider(rect(q.right() - 278.0, q.cy() - 15.0, 220.0, 30.0), v / Look::VOLUME_CORNERS_MAX, None, tr("Corners of the volume"), Slide::VolumeCorners);
                l.ui.right(&format!("{} px", v as u32), rect(q.right() - 50.0, q.y, 50.0, q.h), 12.5, 400, l.ui.c.text);
            }
            if let Some(q) = cfg.island.on.then(|| l.row(tr("Corners of the dynamic island"), tr("The pill at the top, small and open"), 290.0)).flatten() {
                let v = cfg.island.corners;
                l.ui.slider(rect(q.right() - 278.0, q.cy() - 15.0, 220.0, 30.0), v / Dynamic::CORNERS_MAX, None, tr("Corners of the dynamic island"), Slide::IslandCorners);
                l.ui.right(&format!("{} px", v as u32), rect(q.right() - 50.0, q.y, 50.0, q.h), 12.5, 400, l.ui.c.text);
            }
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if cfg.look.glass == Glass::Live && !st.look.transparency {
                l.note(tr("Transparency is off in Windows, or the battery is being saved, so the wallpaper shines through instead of what is behind."));
            }
            // On a plain colour it would do nothing.
            if cfg.look.finish.clear() && cfg.look.glass != Glass::Solid {
                if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                    let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                    l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
                }
            }
            accent(l);
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.section(tr("Motion"));
            l.pick(
                tr("Animations"),
                tr("On shows them even when Windows has its own switched off"),
                picks!(cfg.look.animate, look.animate; tr("On") => Animate::Always, tr("Like Windows") => Animate::LikeWindows, tr("Off") => Animate::Never),
            );
            l.switch(tr("Animations of Windows"), tr("In apps, and when windows open and close. The same switch as in the settings of Windows"), st.look.animations, Act::WindowsMoves(!st.look.animations));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if cfg.look.animate == Animate::LikeWindows && !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Bar => {
            if cfg.top_height() > 0.0 {
                l.note(tr("The bar at the top of the screen has a page of its own: Top bar."));
            }
            l.section(tr("Position"));
            let at = |e: Edge| {
                let put: Change = Rc::new(move |c: &mut Config| (c.bar.edge, c.bar.place) = (e, None));
                (cfg.bar.place.is_none() && cfg.bar.edge == e, put)
            };
            let (bottom, top) = (at(Edge::Bottom), at(Edge::Top));
            l.pick(tr("Place on the screen"), "", &[(tr("Bottom"), bottom.0, bottom.1), (tr("Top"), top.0, top.1)]);
            l.switch(tr("Move with the mouse"), tr("Drag the taskbar or the dynamic island anywhere, then turn this off"), st.moving, Act::Moving);
            let (x, y) = cfg.bar.place.unwrap_or((0.5, if cfg.bar.edge == Edge::Bottom { 1.0 } else { 0.0 }));
            l.percent(tr("Taskbar: left to right"), tr("A taskbar as wide as the screen has no room to move"), x, x, Slide::BarX);
            l.percent(tr("Taskbar: top to bottom"), "", y, y, Slide::BarY);
            if cfg.bar.place.is_some() {
                l.note(tr("Away from the edge the taskbar lies over the windows."));
            }
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            if cfg.bar.all_screens {
                l.pick(
                    tr("Open apps"),
                    tr("On the taskbar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the taskbar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            l.section(tr("Hiding"));
            l.toggle(tr("Hide the taskbar automatically"), tr("Touch the edge of the screen to bring it back"), cfg.bar.hide == Hide::Always, |c| {
                c.bar.hide = if c.bar.hide == Hide::Always { Hide::Never } else { Hide::Always }
            });
            if cfg.bar.hide != Hide::Always {
                l.toggle(tr("Hide only when a window reaches it"), tr("Touch the edge of the screen to bring it back"), cfg.bar.hide == Hide::Covered, |c| {
                    c.bar.hide = if c.bar.hide == Hide::Covered { Hide::Never } else { Hide::Covered }
                });
            }
            if cfg.bar.hide != Hide::Never && cfg.general.win_key {
                l.toggle(tr("The edge works over maximised windows too"), tr("Off, only the Windows key brings the taskbar there"), cfg.bar.over_maximized, |c| c.bar.over_maximized ^= true);
            }
            if cfg.bar.hide == Hide::Never {
                l.toggle(tr("Keep space for the taskbar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true);
            } else {
                l.note(tr("The pill still comes out for notifications and codes."));
            }
            l.note(if cfg.general.win_key {
                tr("Over full-screen apps and games only the Windows key brings the taskbar.")
            } else {
                tr("Over full-screen apps and games only the Windows key brings the taskbar. Turn that key on under Shortcuts.")
            });
            l.section(tr("Parts of the taskbar"));
            l.note(tr("Drag the parts along the taskbar to arrange them."));
            l.toggle(tr("Greeting"), tr("Off, it only comes out for messages, codes and timers. The clock opens Home."), cfg.bar.greeting, |c| c.bar.greeting ^= true);
            l.note(tr("Each part can be here, on the top bar, or on both."));
            for p in Piece::ALL.into_iter().rev().filter(|p| *p != Piece::App && (*p != Piece::Battery || st.battery.is_some())) {
                let on = cfg.on_bar(p);
                let sub = if cfg.on_top(p) { tr("On the top bar now") } else { "" };
                l.switch(piece_name(p), sub, on, Act::Set(Rc::new(move |c| c.put_on_bar(p, !on))));
            }
            if cfg.bar.order.contains(&Island::Tray) {
                l.button(tr("Pin icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            }
            if cfg.bar.order.contains(&Island::Disk) {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
            l.section(tr("Apps"));
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            l.toggle(tr("Scroll over an app to set its volume"), tr("Only that app gets louder or quieter"), cfg.bar.scroll_volume, |c| c.bar.scroll_volume ^= true);
            if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                let size = cfg.bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            marks(l);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the taskbar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Top => {
            l.section(tr("Top bar"));
            let t = &cfg.top;
            let sub = if cfg.bar.edge == Edge::Top { tr("There is room for one bar at the top, and yours is there already") } else { tr("A second bar at the top: the app in front, weather, sound, notifications and the clock") };
            l.toggle(tr("Show the top bar"), sub, t.on, |c| c.top.on ^= true);
            if cfg.top_height() > 0.0 {
                l.toggle(tr("Island in the top bar"), tr("The dynamic island in the middle of it. Off, there is none"), cfg.island.on, |c| c.island.on ^= true);
                if cfg.island.on {
                    l.toggle(tr("Attach the dynamic island"), tr("The border of the bar goes around it. Needs the background of the bar"), cfg.island.attached, |c| c.island.attached ^= true);
                }
                l.toggle(tr("Background"), tr("Off, only the signs and the words are left"), t.background, |c| c.top.background ^= true);
                l.toggle(tr("Hide it when a window reaches it"), tr("It comes back when the window is gone"), t.hides, |c| c.top.hides ^= true);
                l.toggle(tr("Hide it when a window fills the screen"), tr("Only for maximised windows"), t.hides_full, |c| c.top.hides_full ^= true);
                if !t.leaves() {
                    l.toggle(tr("Stay over games and full-screen apps"), tr("In a game it is only there to look at, until the Windows key"), t.over_full, |c| c.top.over_full ^= true);
                }
                let share = |v: f32, r: (f32, f32)| (v - r.0) / (r.1 - r.0);
                for (name, sub, at, says, slide) in [
                    (tr("Height"), tr("Everything in it grows along"), share(t.height, Top::HEIGHT), format!("{} px", t.height as u32), Slide::TopHeight),
                    (tr("Width"), tr("Less than all of it, and it floats with round ends"), share(t.width, Top::WIDTH), format!("{:.0} %", t.width * 100.0), Slide::TopWidth),
                    (tr("Gap from the top"), tr("How far below the edge of the screen it is"), t.begins() / Top::GAP, format!("{} px", t.begins() as u32), Slide::TopGap),
                ] {
                    if let Some(q) = l.row(name, sub, 290.0) {
                        l.ui.slider(rect(q.right() - 278.0, q.cy() - 15.0, 220.0, 30.0), at, None, name, slide);
                        l.ui.right(&says, rect(q.right() - 50.0, q.y, 50.0, q.h), 12.5, 400, l.ui.c.text);
                    }
                }
                l.button(tr("The usual place and size"), tr("Height, width and gap of the top bar"), tr("Reset to default"), Act::Set(Rc::new(|c| c.top.settle())));
                l.section(tr("In games"));
                l.toggle(tr("Frames per second"), tr("How smoothly the game runs. Only there while one is running"), t.frames, |c| c.top.frames ^= true);
                if t.frames {
                    l.pick(tr("What it looks like"), "", picks!(cfg.top.fps, top.fps; tr("Number") => FpsLook::Plain, tr("With colour") => FpsLook::Colour, tr("With curve") => FpsLook::Curve));
                    if t.leaves() || !t.over_full {
                        l.note(tr("In a full-screen game the top bar is hidden now. Turn on Stay over games, and off both switches for hiding, to see it there."));
                    }
                }
                l.section(tr("On the top bar"));
                l.note(tr("What you turn on here leaves the taskbar. To have it on both, turn it on under Taskbar as well."));
                for p in Piece::ALL.into_iter().rev().filter(|p| *p != Piece::Battery || l.ui.st.battery.is_some()) {
                    let on = t.items.contains(&p);
                    l.switch(piece_name(p), "", on, Act::Set(Rc::new(move |c| if on { c.top.items.retain(|x| *x != p) } else { c.top.items.push(p) })));
                }
            }
        }
        Page::Isle => {
            l.section(tr("Dynamic island"));
            l.toggle(tr("Dynamic island"), tr("A pill at the top of the screen that grows for music and timers"), cfg.island.on, |c| c.island.on ^= true);
            if cfg.island.on {
                l.toggle(tr("Always there"), tr("Shows what is paused, or else the weather and the time"), cfg.island.always, |c| c.island.always ^= true);
                l.toggle(tr("Hide it when a window is maximised"), tr("Calls are still shown"), cfg.island.yields, |c| c.island.yields ^= true);
                if cfg.island.always {
                    l.toggle(tr("Stay over games and full-screen apps"), tr("In a game it is only there to look at. When off, only messages and calls come there"), cfg.island.over_full, |c| c.island.over_full ^= true);
                }
                l.pick(tr("Opens"), "", picks!(cfg.island.hover, island.hover; tr("On click") => false, tr("On hover") => true));
                if cfg.docked() {
                    l.note(tr("It is in the middle of the top bar."));
                } else {
                    l.switch(tr("Move with the mouse"), tr("Drag the taskbar or the dynamic island anywhere, then turn this off"), st.moving, Act::Moving);
                    let (x, y) = cfg.island.place.unwrap_or((0.5, 0.0));
                    l.percent(tr("Island: left to right"), "", x, x, Slide::IsleX);
                    l.percent(tr("Island: top to bottom"), "", y, y, Slide::IsleY);
                }
                let part = |v: f32, r: (f32, f32)| (v - r.0) / (r.1 - r.0);
                l.percent(tr("Size of everything in it"), "", part(cfg.island.size, Dynamic::SIZE), cfg.island.size, Slide::IsleSize);
                l.percent(tr("Width"), "", part(cfg.island.width, Dynamic::WIDTH), cfg.island.width, Slide::IsleWidth);
                let high = if cfg.docked() && cfg.top.background { tr("While the top bar is there, as high as fits in it") } else { "" };
                l.percent(tr("Height"), high, part(cfg.island.height, Dynamic::HEIGHT), cfg.island.height, Slide::IsleHeight);
                let (now, usual) = (&cfg.island, Dynamic::default());
                if now.place.is_some() || (now.size, now.width, now.height) != (usual.size, usual.width, usual.height) {
                    l.button(tr("The usual place and size"), "", tr("Restore"), Act::Set(Rc::new(|c| c.island = Dynamic { place: None, size: 1.0, width: 1.0, height: 1.0, ..c.island.clone() })));
                }
                l.section(tr("What the island shows"));
                l.toggle(tr("Microphone and camera"), tr("Which app is using them, in calls too. A click on the sign mutes the microphone"), cfg.island.signs, |c| c.island.signs ^= true);
                l.toggle(tr("Pages"), tr("Weather, computer, clipboard and more. Turn the wheel over the open island"), cfg.island.pages, |c| c.island.pages ^= true);
                l.toggle(tr("Downloads"), tr("What is on its way, and what has arrived"), cfg.island.downloads, |c| c.island.downloads ^= true);
                l.toggle(tr("Devices"), tr("Bluetooth, USB sticks and memory cards as they come and go"), cfg.island.devices, |c| c.island.devices ^= true);
                if st.battery.is_some() {
                    l.toggle(tr("Battery"), tr("When it is plugged in or nearly empty"), cfg.island.battery, |c| c.island.battery ^= true);
                }
                l.toggle(tr("Caps Lock and Num Lock"), "", cfg.island.locks, |c| c.island.locks ^= true);
                l.toggle(tr("Do not disturb"), tr("When it is turned on or off"), cfg.island.quiet, |c| c.island.quiet ^= true);
                if cfg.feeds.clipboard {
                    l.toggle(tr("What was copied"), "", cfg.island.copied, |c| c.island.copied ^= true);
                }
                l.toggle(tr("Lyrics"), tr("Sends the title and artist of each song to lrclib.net"), cfg.island.lyrics, |c| c.island.lyrics ^= true);
                l.toggle(tr("Breaks after focus"), tr("5 minutes, every fourth time 15, then the next focus starts by itself"), cfg.island.rounds, |c| c.island.rounds ^= true);
            }
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Asks the index of Windows, then looks into the folders of every disk"), cfg.search.files, |c| c.search.files ^= true);
            if cfg.search.place.is_some() {
                l.button(tr("Place of the search"), tr("Drag it by its sign or an empty part"), tr("Back to the middle"), Act::Set(Rc::new(|c| c.search.place = None)));
            }
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            let words = if l.ui.st.windows_quiet.is_some() { tr("New ones wait quietly under the bell, in Windows too") } else { tr("New ones wait quietly under the bell") };
            l.toggle(tr("Do not disturb"), words, cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.pick(tr("On the bell"), tr("While there are notifications"), picks!(cfg.alerts.badge, alerts.badge; tr("Number") => Badge::Number, tr("Dot") => Badge::Dot));
            swatches(l, tr("Colour on the bell"), tr("A takes the accent"), &["", Alerts::RED, "#fb923c", "#facc15", "#4ade80", "#2dd4bf", "#7aa2f7", "#a78bfa", "#f472b6"], &cfg.alerts.badge_colour, |c, v| c.alerts.badge_colour = v);
            any_colour(l, Dye::Bell, tr("Colour on the bell"));
            l.toggle(if cfg.island.on { tr("Show in the dynamic island") } else { tr("Show in the pill") }, "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; "4 s" => 4, "6 s" => 6, "10 s" => 10, "20 s" => 20));
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section(tr("Notification sound"));
            l.toggle(tr("Play a sound"), "", cfg.alerts.sound, |c| c.alerts.sound ^= true);
            tunes(l, &cfg.alerts);
            let own = styled_platform::util::file_stem(&cfg.alerts.own_sound);
            l.button(tr("Your own sound"), if own.is_empty() { tr("MP3, WAV, M4A and others; at most 12 seconds are played") } else { &own }, tr("Choose a file"), Act::ChooseSound);
            l.percent(tr("Volume of the notifications"), tr("Beside everything else you hear"), cfg.alerts.volume, cfg.alerts.volume, Slide::Ring);
            if cfg.island.on {
                l.toggle(tr("Sounds of the island"), tr("When it opens or closes, for screenshots, and when a timer is over"), cfg.alerts.island_sounds, |c| c.alerts.island_sounds ^= true);
            }
            l.toggle(tr("Turn off the notification sound of Windows"), tr("It comes back when Styled ends or is uninstalled"), cfg.alerts.hush_windows, |c| c.alerts.hush_windows ^= true);
            l.toggle(tr("Also for messages of Discord"), tr("Turn its own off there: Settings, Notifications, Message"), cfg.alerts.discord, |c| c.alerts.discord ^= true);
            l.toggle(tr("Also instead of the sounds apps bring along"), tr("WhatsApp for one. Its calls may no longer ring then"), cfg.alerts.hush_apps, |c| c.alerts.hush_apps ^= true);
            l.section("T3 Code");
            l.pick(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            if cfg.island.on && cfg.alerts.in_pill {
                l.toggle(tr("Hide the pop-ups of Windows"), tr("The island shows the same. Alarms and reminders still pop up"), cfg.alerts.hide_banners, |c| c.alerts.hide_banners ^= true);
            } else {
                l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
            }
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("Your shortcuts"));
            for s in Shortcut::ALL {
                shortcut(l, st, s);
            }
            if cfg.keys != Keys::default() {
                l.button(tr("The usual keys"), tr("Undoes every change above"), tr("Restore"), Act::Set(Rc::new(|c| c.keys = Keys::default())));
            }
            l.note(tr("Click one and press the keys you want. Esc leaves it as it is."));
            corners(l, st);
            l.section(tr("Other shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Speech => speech(l),
        Page::Wall => walls(l, st),
        Page::Cursor => cursors(l, st),
        Page::Mate => mates(l, st),
        Page::Widgets => gadgets(l, st),
        Page::Windows => layouts(l, st),
        Page::Ai => {
            l.section(tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits", ["konto z limitami", "konta z limitami", "kont z limitami"]));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            account(l, st, "Claude", Maker::Claude, cfg.ai.claude, st.found.claude);
            account(l, st, "Codex", Maker::Codex, cfg.ai.codex, st.found.codex);
            account(l, st, "Antigravity", Maker::Antigravity, cfg.ai.antigravity, st.found.antigravity);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { styled_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits", ["konto z limitami", "konta z limitami", "kont z limitami"]),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(super::widgets::waiting(st, &p.id).into(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            let on = cfg.bar.order.contains(&Island::Ai);
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.order.push(Island::Ai) })));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
            if cfg.feeds.giphy.is_empty() {
                l.field("GIPHY", tr("A free key brings GIFs to the clipboard panel"), Field::Giphy, tr("Key"));
            } else {
                l.button("GIPHY", tr("Brings GIFs to the clipboard panel"), tr("Remove"), Act::ForgetGiphy);
            }
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, codes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(tr("GitHub is asked for a new version when you press Check for updates. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub, GIFs from GIPHY, which gets what you search for there, and languages from Gemini, which gets the texts of this program and nothing of yours. Web searches open in your browser."));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(styled_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(styled_core::APP);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| format!("{} {}", tr("looked at"), st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(part), _) => drop(l.row(&title, &format!("{} · {:.0}%", tr("Fetching the new version"), part * 100.0), 0.0)),
                (Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (stage, Some(r)) => {
                    let (sub, label) = match stage {
                        Stage::Failed(e) => (e.clone(), tr("Try again")),
                        _ => (tr("Styled {} is here").replace("{}", &r.version.to_string()), tr("Update")),
                    };
                    l.button(&title, &sub, label, Act::Update);
                    l.button(tr("What is new"), "", tr("Show"), Act::Open(What::Update));
                }
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Check for updates"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Check for updates"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Check for updates"), Act::LookForUpdate),
            }
            l.note(tr("© 2026 Masum. Free software under the GPL 3.0 licence, and not connected with Microsoft. Based on Smooth by its contributors; the look of the Settings app comes from Windows 11 Settings Styler by m417z."));
            l.button(tr("Source code"), tr("Everything this program is made of, with its licences"), tr("Open"), Act::Url(format!("https://github.com/{REPO}")));
            if st.installed {
                l.button(tr("Installed on this computer"), tr("Asks before it deletes your settings, notes and lists"), tr("Uninstall"), Act::SetUp(false));
            } else {
                l.button(tr("Not installed yet"), tr("Puts Styled among your programs, with a shortcut in Start"), tr("Install"), Act::SetUp(true));
            }
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Speaking any language and having it typed in English.
/// The widgets on the desktop.
fn wall_name(s: &str) -> &'static str {
    match s {
        "pulse" => tr("Pulse"),
        "ribbons" => tr("Ribbons"),
        "skyline" => tr("Skyline"),
        "keys" => tr("Glass keys"),
        "orbit" => tr("Orbit"),
        "bloom" => tr("Bloom"),
        "panes" => tr("Panes"),
        "aurora" => tr("Aurora"),
        "ember" => tr("Ember"),
        "graphite" => tr("Graphite"),
        "dunes" => tr("Dunes"),
        "tide" => tr("Tide"),
        "halo" => tr("Halo"),
        "midnight" => tr("Midnight"),
        "obsidian" => tr("Obsidian"),
        "eclipse" => tr("Eclipse"),
        "onyx" => tr("Onyx"),
        "abyss" => tr("Abyss"),
        "neon" => tr("Neon"),
        "smoke" => tr("Smoke"),
        "meadow" => tr("Meadow"),
        "orchid" => tr("Orchid"),
        "lagoon" => tr("Lagoon"),
        "frost" => tr("Frost"),
        "citrus" => tr("Citrus"),
        "blossom" => tr("Blossom"),
        _ => tr("Dawn"),
    }
}
fn walls(l: &mut List, st: &State) {
    use styled_core::scene;
    let w = &st.cfg.wall;
    l.section(tr("Wallpapers of Styled"));
    l.pick(tr("Kind"), tr("Animated ones rest while a window fills the screen"), picks!(w.moves, wall.moves; tr("Animated") => true, tr("Still") => false));
    l.section(tr("Your own"));
    let name = std::path::Path::new(&w.file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    l.button(tr("Picture or video"), tr("A picture, a GIF or a video from this computer. Videos play without sound"), tr("Choose a file"), Act::ChooseWall);
    if !name.is_empty() {
        wall_row(l, st, &[(format!("{}{}", crate::icons::OWN, w.file), &name, w.own().is_some(), Rc::new(|c: &mut Config| c.wall.picture = styled_core::config::Wall::OWN.into()))]);
    }
    let (heard, silent) = scene::ALL.split_at(scene::ALL.iter().take_while(|s| s.sound()).count());
    l.section(tr("Made for sound"));
    l.toggle(tr("React to sound"), tr("These six move with the music, a film or a game, and with its beat. Nothing is recorded, and the microphone is not used"), w.sound, |c| c.wall.sound ^= true);
    wall_pictures(l, st, heard);
    l.section(tr("Calm ones"));
    wall_pictures(l, st, silent);
    l.toggle(tr("On the lock screen too"), tr("The still picture. Turned off, the lock screen gets back the one it had"), w.lock, |c| c.wall.lock ^= true);
    if !w.picture.is_empty() && !w.before.is_empty() {
        l.button(tr("My own picture"), tr("The one that was there before"), tr("Restore"), Act::Set(Rc::new(|c| c.wall.picture.clear())));
    }
}
fn wall_pictures(l: &mut List, st: &State, of: &'static [styled_core::scene::Scene]) {
    for row in of.chunks(3) {
        let all: Vec<_> = row.iter().map(|s| (format!("{}{}", crate::icons::SCENE, s.name), wall_name(s.name), st.cfg.wall.picture == s.name, Rc::new(|c: &mut Config| c.wall.picture = s.name.into()) as Change)).collect();
        wall_row(l, st, &all);
    }
}
/// Up to three beside each other: the key of the picture, its name, whether it is the one, and what a click does.
fn wall_row(l: &mut List, st: &State, row: &[(String, &str, bool, Change)]) {
    // Not among what was searched for: there it is about rows.
    if l.words.is_empty() {
        const HIGH: f32 = 134.0;
        {
            for ((key, name, on, act), r) in row.iter().zip(l.a.cut_top(HIGH).columns(3, 10.0)) {
                if l.dry {
                    continue;
                }
                let on = *on;
                let c = l.ui.c;
                let p = rect(r.x, r.y + 4.0, r.w, HIGH - 32.0);
                match st.icon(key) {
                    Some(b) => l.ui.p.image(&b, p, ROW_RADIUS, 1.0),
                    None => l.ui.p.fill(p, ROW_RADIUS, c.card),
                }
                if on {
                    l.ui.p.stroke(p, ROW_RADIUS, 2.5, c.accent);
                }
                l.ui.center(name, rect(r.x, p.bottom() + 3.0, r.w, 20.0), 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
                l.ui.spot(p, name, ROW_RADIUS, Act::Set(act.clone())).role = Role::Radio(on);
            }
        }
    }
}
fn cursor_name(r: styled_core::cursors::Role) -> &'static str {
    use styled_core::cursors::Role;
    match r {
        Role::Normal => tr("Normal"),
        Role::Link => tr("Link"),
        Role::Text => tr("Text"),
        Role::Loading => tr("Loading"),
        Role::Working => tr("In the background"),
        Role::Help => tr("Help"),
        Role::No => tr("Not allowed"),
        Role::Move => tr("Move"),
        Role::Across => tr("Across"),
        Role::UpDown => tr("Up and down"),
        Role::Corner => tr("Resize corner"),
        Role::OtherCorner => tr("Other corner"),
        Role::Precision => tr("Precision"),
        Role::Pen => tr("Handwriting"),
        Role::Alternate => tr("Alternate"),
        Role::Place => tr("Place"),
        Role::Person => tr("Person"),
        Role::Grab => tr("Grabbing"),
    }
}
/// The arrow and the hand in every style, to choose from.
fn cursor_styles(l: &mut List, st: &State) {
    use styled_core::cursors::Role as Kind;
    const HIGH: f32 = 84.0;
    if !l.fits(tr("Style of the cursors"), &Finish::ALL.map(finish_name).join(" ")) {
        return;
    }
    for row in Finish::ALL.chunks(5) {
        for (f, a) in row.iter().copied().zip(l.a.cut_top(HIGH).columns(5, 8.0)) {
            if l.dry {
                continue;
            }
            let c = l.ui.c;
            let on = st.cfg.cursor.finish == Some(f);
            let r = rect(a.x, a.y + 4.0, a.w, HIGH - 8.0);
            l.ui.p.fill(r, ROW_RADIUS, c.card);
            let look = st.cursor_in(f);
            for (i, kind) in [Kind::Normal, Kind::Link].into_iter().enumerate() {
                if let Some(b) = st.icon(&crate::cursor::key(kind, &look)) {
                    l.ui.p.image(&b, rect(r.cx() - 40.0 + 42.0 * i as f32, r.y + 8.0, 40.0, 40.0), 0.0, 1.0);
                }
            }
            l.ui.center(finish_name(f), rect(r.x, r.bottom() - 24.0, r.w, 18.0), 11.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
            if on {
                l.ui.p.stroke(r, ROW_RADIUS, 2.0, c.accent);
            }
            let s = l.ui.spot(r, finish_name(f), ROW_RADIUS, Act::Set(Rc::new(move |c| c.cursor.finish = Some(f))));
            (s.role, s.detail) = (Role::Radio(on), tr("Style of the cursors").into());
        }
    }
}
fn cursors(l: &mut List, st: &State) {
    use styled_core::cursors::Role;
    let k = &st.cfg.cursor;
    l.section(tr("Cursors of Styled"));
    l.toggle(tr("Glass cursors"), tr("In place of those of Windows, in your style and accent. Turned off, yours come back"), k.on, |c| c.cursor.on ^= true);
    let now = st.cfg.look.finish;
    let kinds: [(&str, bool, Change); 2] = [(tr("Like Styled"), k.finish.is_none(), Rc::new(|c| c.cursor.finish = None)), (tr("Own choice"), k.finish.is_some(), Rc::new(move |c| c.cursor.finish = c.cursor.finish.or(Some(now))))];
    l.pick(tr("Style of the cursors"), tr("Like Styled, they change with its style. Or pick one just for them"), &kinds);
    if k.finish.is_some() {
        cursor_styles(l, st);
    }
    l.pick(tr("Movement"), tr("Light runs through the arrow, the ring turns, small arrows reach out"), picks!(k.moves, cursor.moves; tr("Animated") => true, tr("Still") => false));
    if k.moves {
        l.toggle(tr("Movement of the arrow"), tr("Off, the usual arrow is still while the others move"), k.arrow_moves, |c| c.cursor.arrow_moves ^= true);
    }
    l.toggle(tr("See-through"), tr("What is behind shines through the glass. Off, they are solid"), k.clear, |c| c.cursor.clear ^= true);
    l.pick(tr("Arrow"), "", picks!(k.tail, cursor.tail; tr("With a tail") => true, tr("Without") => false));
    l.toggle(tr("Border"), tr("The line around them and the bright edge"), k.border, |c| c.cursor.border ^= true);
    if let Some(q) = l.row(tr("Size of the cursor"), tr("Those of Windows are 32"), 290.0) {
        let (from, to) = Pointer::SIZE;
        l.ui.slider(rect(q.right() - 278.0, q.cy() - 15.0, 220.0, 30.0), (k.size - from) / (to - from), None, tr("Size of the cursor"), Slide::CursorSize);
        l.ui.right(&format!("{} px", k.size as u32), rect(q.right() - 50.0, q.y, 50.0, q.h), 12.5, 400, l.ui.c.text);
    }
    if k.size != 32.0 {
        l.button(tr("Usual size"), "", tr("Reset"), Act::Set(Rc::new(|c| c.cursor.size = 32.0)));
    }
    // Not among what was searched for: there it is about rows.
    if l.words.is_empty() {
        const HIGH: f32 = 96.0;
        l.section(tr("How they look"));
        let look = st.cursor_look();
        for row in Role::ALL.chunks(6) {
            for (r, a) in row.iter().zip(l.a.cut_top(HIGH).columns(6, 8.0)) {
                if l.dry {
                    continue;
                }
                let c = l.ui.c;
                let p = rect(a.x, a.y + 3.0, a.w, HIGH - 28.0);
                l.ui.p.fill(p, ROW_RADIUS, c.card);
                if let Some(b) = st.icon(&crate::cursor::key(*r, &look)) {
                    l.ui.p.image(&b, p.center(48.0, 48.0), 0.0, 1.0);
                }
                l.ui.center(cursor_name(*r), rect(a.x, p.bottom() + 2.0, a.w, 18.0), 11.5, 400, c.dim);
            }
        }
    }
    l.note(tr("Games and programs that draw a cursor of their own keep it. When Styled ends, yours come back."));
}
fn look_name(n: &str) -> &'static str {
    match n {
        "glass" => tr("Glass"),
        "ruby" => tr("Ruby"),
        "sakura" => "Sakura",
        "lagoon" => tr("Lagoon"),
        "ivory" => tr("Ivory"),
        "terminal" => "Terminal",
        "neon" => "Neon",
        "contrast" => tr("High contrast"),
        "sunset" => tr("Sunset"),
        "aurora" => tr("Aurora"),
        "gold" => tr("Gold"),
        "midnight" => tr("Midnight"),
        "mint" => tr("Mint"),
        "candy" => tr("Candy"),
        "grape" => tr("Grape"),
        _ => tr("Coal"),
    }
}
/// Characters side by side, one of which can be chosen: the name, who and in which look, and whether it is the one now.
fn mate_grid(l: &mut List, st: &State, what: &'static str, all: &[(&'static str, styled_mate::cast::Who, String, bool, Change)]) {
    const HIGH: f32 = 108.0;
    if !l.fits(what, &all.iter().map(|a| a.0).collect::<Vec<_>>().join(" ")) {
        return;
    }
    for row in all.chunks(5) {
        for ((name, who, look, on, to), a) in row.iter().zip(l.a.cut_top(HIGH).columns(5, 8.0)) {
            if l.dry {
                continue;
            }
            let c = l.ui.c;
            let r = rect(a.x, a.y + 4.0, a.w, HIGH - 8.0);
            l.ui.p.fill(r, ROW_RADIUS, c.card);
            if let Some(b) = st.icon(&crate::mate::key(*who, look)) {
                l.ui.p.image(&b, rect(r.cx() - 32.0, r.y + 8.0, 64.0, 64.0), 0.0, 1.0);
            }
            l.ui.center(name, rect(r.x, r.bottom() - 24.0, r.w, 18.0), 11.5, if *on { 600 } else { 400 }, if *on { c.text } else { c.dim });
            if *on {
                l.ui.p.stroke(r, ROW_RADIUS, 2.0, c.accent);
            }
            let s = l.ui.spot(r, name, ROW_RADIUS, Act::Set(to.clone()));
            (s.role, s.detail) = (Role::Radio(*on), what.into());
        }
    }
}
fn mates(l: &mut List, st: &State) {
    use styled_core::config::Mate;
    let m = &st.cfg.mate;
    let who = styled_mate::cast::Who::named(&m.who);
    l.section(tr("Mate on the desktop"));
    l.toggle(tr("Show the mate"), tr("Walks, sits on windows, dances and sleeps. Drag to move"), m.on, |c| c.mate.on ^= true);
    if let Some(q) = l.row(tr("Size of the mate"), tr("Or hold Ctrl and scroll over the mate"), 290.0) {
        let (from, to) = Mate::SIZE;
        l.ui.slider(rect(q.right() - 278.0, q.cy() - 15.0, 214.0, 30.0), (m.size - from) / (to - from), None, tr("Size of the mate"), Slide::MateSize);
        l.ui.right(&format!("{} px", styled_mate::life::height(m.size) as u32), rect(q.right() - 56.0, q.y, 56.0, q.h), 12.5, 400, l.ui.c.text);
    }
    if m.size != Mate::USUAL {
        l.button(tr("Usual size"), "", tr("Reset"), Act::Set(Rc::new(|c| c.mate.size = Mate::USUAL)));
    }
    l.section(tr("Character"));
    let look = st.mate_look();
    mate_grid(l, st, tr("Character"), &styled_mate::cast::ALL.map(|w| (w.name(), w, look.clone(), w == who, Rc::new(move |c: &mut Config| c.mate.who = w.name().into()) as Change)));
    // One of the looks to begin with that is most like the one now.
    let first = look.split(' ').next().filter(|l| *l != "accent").unwrap_or("glass").to_string();
    let kinds: [(&str, bool, Change); 2] = [(tr("Like Styled"), m.look.is_empty(), Rc::new(|c| c.mate.look.clear())), (tr("Own choice"), !m.look.is_empty(), Rc::new(move |c| if c.mate.look.is_empty() { c.mate.look = first.clone() }))];
    l.pick(tr("Style of the character"), tr("Like Styled, it changes with its style and accent. Or pick one just for it"), &kinds);
    if !m.look.is_empty() {
        let all: Vec<_> = styled_mate::coat::NAMES.iter().map(|n| (look_name(n), who, n.to_string(), m.look == *n, Rc::new(move |c: &mut Config| c.mate.look = n.to_string()) as Change)).collect();
        mate_grid(l, st, tr("Style of the character"), &all);
    }
    l.section(tr("What it does"));
    l.toggle(tr("Messages and calls"), tr("It shows them too, each character in its own way, with buttons to answer and decline"), m.tells, |c| c.mate.tells ^= true);
    l.note(tr("Click it for a hop, click twice for a trick, and wake it with a click when it sleeps. Double right-click opens its menu with the time, the weather, a timer and more. It hides while a game or film fills the screen."));
}
fn gadgets(l: &mut List, st: &State) {
    use super::cards::{name, size_name, tidy};
    use styled_core::config::{Extent, Gadget, Widgets};
    let w = &st.cfg.widgets;
    l.section(tr("On the desktop"));
    l.toggle(tr("Widgets on the desktop"), tr("They lie behind your windows. Right-click one for more"), w.on, |c| c.widgets.on ^= true);
    l.toggle(tr("Allow dragging"), tr("Off, they stay where they are. The menu of a widget has this too"), w.drag, |c| c.widgets.drag ^= true);
    for card in &w.list {
        let id = card.id;
        let Some(mut q) = l.row(name(card.kind), "", 300.0) else { continue };
        let gone = Act::Set(Rc::new(move |c| c.widgets.list.retain(|c| c.id != id)));
        l.ui.icon_button(q.cut_right(32.0).center(32.0, 32.0), g::CLOSE, tr("Remove"), gone).detail = name(card.kind).into();
        q.cut_right(8.0);
        let sizes: Vec<_> = Extent::ALL
            .iter()
            .map(|e| {
                let to: Change = Rc::new(move |c| c.widgets.list.iter_mut().filter(|c| c.id == id).for_each(|c| crate::app::App::resized(c, *e)));
                (size_name(*e).to_string(), card.size == *e, Act::Set(to))
            })
            .collect();
        l.ui.segments(q.cut_right(252.0).center(252.0, 34.0), &sizes);
    }
    if !w.list.is_empty() {
        let now = (w.scale * 100.0).round();
        const SIZES: [(&str, f32); 5] = [("80 %", 0.8), ("90 %", 0.9), ("100 %", 1.0), ("120 %", 1.2), ("140 %", 1.4)];
        let sizes = SIZES.map(|(s, v)| (s, now == (v * 100.0).round(), Rc::new(move |c: &mut Config| c.widgets.scale = v) as Change));
        l.pick(tr("Size of all widgets"), tr("Next to small, medium and large"), &sizes);
    }
    if w.list.iter().any(|c| c.at.is_some()) {
        l.button(tr("Line them up"), tr("Side by side at the right edge of the screen"), tr("Line up"), Act::Set(tidy()));
    }
    if w.has(Gadget::Dial) {
        l.toggle(tr("Second hand"), "", w.seconds, |c| c.widgets.seconds ^= true);
    }
    if w.has(Gadget::Computer) {
        rings(l);
    }
    if w.has(Gadget::World) {
        cities(l, st);
    }
    if w.has(Gadget::Photo) {
        photos(l, st);
    }
    l.section(tr("Add a widget"));
    if w.list.len() >= Widgets::MOST {
        return l.note(tr("There is no room for more."));
    }
    for k in Gadget::ALL {
        let sub = match k {
            Gadget::Clock => tr("The time and the date, the larger ones also what comes next"),
            Gadget::Dial => tr("As it hangs on a wall"),
            Gadget::Calendar => tr("This month, and what is planned today"),
            Gadget::Weather => tr("Now, the next hours and the next days"),
            Gadget::Music => tr("What is playing, with buttons for it"),
            Gadget::Computer => tr("Processor, memory, disk and network"),
            Gadget::Limits => tr("How much of your AI accounts is left"),
            Gadget::Screen => tr("How long you were here today, and with what"),
            Gadget::Sound => tr("The volume, what it plays through, and silence"),
            Gadget::World => tr("What time it is in other cities, light by day and dark by night"),
            Gadget::Focus => tr("Time to work without a break, with a ring that runs out"),
            Gadget::Photo => tr("Your own pictures, one after the other"),
        };
        let wide: Vec<f32> = Extent::ALL.iter().map(|e| l.ui.p.measure(size_name(*e), 13.0, 600) + 26.0).collect();
        let all = wide.iter().sum::<f32>() + 12.0;
        let Some(mut q) = l.row(name(*k), sub, all) else { continue };
        q.x = q.right() - all;
        q.w = all;
        for (e, wide) in Extent::ALL.iter().zip(wide) {
            let add: Change = Rc::new(move |c| {
                c.widgets.on = true;
                c.widgets.add(*k, *e);
            });
            let r = q.cut_left(wide);
            q.cut_left(6.0);
            l.ui.button(r.center(r.w, 32.0), None, size_name(*e), Kind::Normal, Act::Set(add)).detail = format!("{}, {}", tr("Add"), name(*k));
        }
    }
}

/// Choices beside each other in as many lines as they need: the name, whether it is on, and what a click does.
fn chips(l: &mut List, title: &str, sub: &str, cols: usize, all: Vec<(String, bool, bool, Act)>) {
    if !l.fits(title, &format!("{sub} {}", all.iter().map(|n| n.0.as_str()).collect::<Vec<_>>().join(" "))) {
        return;
    }
    let lines = all.len().div_ceil(cols) as f32;
    let r = l.a.cut_top(60.0 + 40.0 * lines).inset(0.0, 3.0);
    if l.dry {
        return;
    }
    let c = l.ui.c;
    l.ui.p.fill(r, ROW_RADIUS, c.card);
    let q = r.inset(ROW_PAD, 0.0);
    l.ui.text(title, rect(q.x, q.y + 9.0, q.w, 20.0), 13.5, 400, c.text);
    l.ui.text(sub, rect(q.x, q.y + 29.0, q.w, 18.0), 12.0, 400, c.faint);
    let w = (q.w - 8.0 * (cols - 1) as f32) / cols as f32;
    for (i, (name, on, one, act)) in all.into_iter().enumerate() {
        let at = rect(q.x + (i % cols) as f32 * (w + 8.0), q.y + 54.0 + (i / cols) as f32 * 40.0, w, 32.0);
        let s = l.ui.button(at, None, &name, if on { Kind::Primary } else { Kind::Normal }, act);
        s.role = if one { Role::Radio(on) } else { Role::Toggle(on) };
        s.detail = title.into();
    }
}
fn cities(l: &mut List, st: &State) {
    use styled_core::cities;
    l.section(tr("World clocks"));
    let now = &st.cfg.widgets.cities;
    let all = cities::ALL.iter().map(|c| (tr(c.0).to_string(), now.iter().any(|n| n == c.0), false, Act::Set(Rc::new(move |x: &mut Config| cities::toggle(&mut x.widgets.cities, c.0))))).collect();
    chips(l, tr("Cities"), tr("Up to six. The small one shows two of them, the medium one four"), 5, all);
}
fn photos(l: &mut List, st: &State) {
    let w = &st.cfg.widgets;
    l.section(tr("Photos"));
    l.button(tr("Pictures to show"), tr("They stay where they are and are only shown. Widgets of different sizes show different ones"), tr("Add a picture"), Act::AddPhoto);
    l.pick(tr("The next one after"), tr("A click on the widget shows it at once"), picks!(w.photo_minutes, widgets.photo_minutes; "1 min" => 1, "10 min" => 10, "1 h" => 60, tr("Never") => 0));
    if l.words.is_empty() {
        for row in w.photos.chunks(4) {
            for (p, r) in row.iter().zip(l.a.cut_top(104.0).columns(4, 10.0)) {
                if l.dry {
                    continue;
                }
                let r = rect(r.x, r.y + 4.0, r.w, 96.0);
                match st.icon(&format!("{}{p}", crate::icons::PHOTO)) {
                    Some(b) => l.ui.p.image(&b, r, ROW_RADIUS, 1.0),
                    None => l.ui.p.fill(r, ROW_RADIUS, l.ui.c.card),
                }
                let x = rect(r.right() - 32.0, r.y + 6.0, 26.0, 26.0);
                l.ui.p.circle(x.cx(), x.cy(), 13.0, styled_core::color::Color::BLACK.alpha(0.55));
                l.ui.p.icon(g::CLOSE, x, 10.0, styled_core::color::Color::WHITE);
                let gone = p.clone();
                l.ui.spot(x, tr("Remove"), 13.0, Act::Set(Rc::new(move |c| c.widgets.photos.retain(|p| *p != gone)))).detail = styled_platform::util::file_stem(p);
            }
        }
    }
}

fn corner_name(c: styled_core::config::Corner) -> &'static str {
    use styled_core::config::Corner::*;
    match c {
        Nothing => tr("Nothing"),
        Search => tr("Search"),
        Start => tr("Start"),
        Quick => tr("Quick settings"),
        Notifications => tr("Notifications"),
        Clips => tr("Clipboard"),
        Desktop => tr("Show desktop"),
        Windows => tr("All open windows"),
        Lock => tr("Lock"),
    }
}
/// A small screen with its corners: first which one, then what it does.
fn corners(l: &mut List, st: &State) {
    use styled_core::config::Corner;
    l.section(tr("Hot corners"));
    let names = [tr("Top left"), tr("Top right"), tr("Bottom left"), tr("Bottom right")];
    let at = st.cfg.corners.at;
    if l.words.is_empty() {
        let r = l.a.cut_top(176.0).inset(0.0, 3.0);
        if !l.dry {
            let c = l.ui.c;
            l.ui.p.fill(r, ROW_RADIUS, c.card);
            let s = r.center(208.0, 124.0);
            l.ui.p.fill(s, 12.0, c.track);
            l.ui.p.stroke(s, 12.0, 1.0, c.line);
            l.ui.p.fill(rect(s.cx() - 34.0, s.bottom() - 15.0, 68.0, 8.0), 4.0, c.raised);
            for (i, name) in names.iter().enumerate() {
                let (left, top) = (i % 2 == 0, i < 2);
                let (x, y) = (if left { s.x } else { s.right() }, if top { s.y } else { s.bottom() });
                let (on, here) = (at[i] != Corner::Nothing, st.corner == i);
                l.ui.p.circle(x, y, 9.0, if on { c.accent } else { c.raised });
                l.ui.p.arc(x, y, if here { 12.5 } else { 9.0 }, if here { 2.0 } else { 1.0 }, 0.0, 1.0, if here { c.text } else { c.line });
                let w = (r.w - s.w) / 2.0 - ROW_PAD - 22.0;
                let q = rect(if left { r.x + ROW_PAD } else { s.right() + 22.0 }, y - 21.0, w, 42.0);
                let say = |ui: &mut Ui, s: &str, q: Rect, size, weight, col| if left { ui.right(s, q, size, weight, col) } else { ui.text(s, q, size, weight, col) };
                say(l.ui, name, rect(q.x, q.y + 3.0, q.w, 18.0), 12.0, 400, c.dim);
                say(l.ui, corner_name(at[i]), rect(q.x, q.y + 20.0, q.w, 19.0), 13.5, 600, if on { c.text } else { c.faint });
                let hit = if left { rect(q.x, q.y, q.w + 34.0, q.h) } else { rect(q.x - 34.0, q.y, q.w + 34.0, q.h) };
                let s = l.ui.spot(hit, name, 12.0, Act::PickCorner(i));
                (s.role, s.detail) = (Role::Radio(here), corner_name(at[i]).into());
            }
        }
    }
    let i = st.corner.min(3);
    let all = Corner::ALL.iter().map(|k| (corner_name(*k).to_string(), at[i] == *k, true, Act::Set(Rc::new(move |c: &mut Config| c.corners.at[i] = *k)))).collect();
    chips(l, names[i], tr("Push the pointer into this corner and hold it there for a moment"), 3, all);
    l.note(tr("Nothing happens while a game or a film fills the screen, while a mouse button is down, or where another screen begins."));
}

/// Whole looks: ours, and those of the user.
fn setups(l: &mut List, st: &State) {
    use styled_core::setups::READY;
    let own = &st.cfg.setups.list;
    l.section(tr("Setups"));
    let ready: Vec<Tile> = READY.iter().enumerate().map(|(i, r)| Tile { name: tr(r.name), wall: (!r.wall.is_empty()).then(|| format!("{}{}", crate::icons::SCENE, r.wall)), finish: r.finish, dark: r.dark, act: Act::ReadySetup(i), gone: None }).collect();
    tiles(l, st, &ready);
    let mine: Vec<Tile> = own
        .iter()
        .map(|s| {
            let look = styled_core::share::read(&s.look).ok();
            let mut c = Config::default();
            if let Some(k) = &look {
                k.put(&mut c);
            }
            let file = if s.file.is_empty() { &s.desk } else { &s.file };
            let wall = look.and_then(|k| k.wall).map(|w| format!("{}{}", crate::icons::SCENE, w.0)).or((!file.is_empty()).then(|| format!("{}{file}", crate::icons::OWN)));
            let name = s.name.clone();
            let gone = Act::Set(Rc::new(move |c: &mut Config| c.setups.list.retain(|s| s.name != name)));
            Tile { name: &s.name, wall, finish: c.look.finish, dark: c.look.theme != Theme::Light, act: Act::Setup(s.name.clone()), gone: Some(gone) }
        })
        .collect();
    tiles(l, st, &mine);
    l.field(tr("Name"), tr("For your own; without one it gets a number"), Field::Setup, tr("My setup"));
    l.button(tr("Save it as it is now"), tr("Wallpaper, colours, bars, widgets and everything else about the look"), tr("Save"), Act::KeepSetup);
}
struct Tile<'t> {
    name: &'t str,
    /// The key of its wallpaper; without one that stays as it is.
    wall: Option<String>,
    finish: Finish,
    dark: bool,
    act: Act,
    gone: Option<Act>,
}
fn tiles(l: &mut List, st: &State, all: &[Tile]) {
    if !l.words.is_empty() {
        return;
    }
    const HIGH: f32 = 134.0;
    for row in all.chunks(3) {
        for (t, r) in row.iter().zip(l.a.cut_top(HIGH).columns(3, 10.0)) {
            if l.dry {
                continue;
            }
            let c = l.ui.c;
            let p = rect(r.x, r.y + 4.0, r.w, HIGH - 32.0);
            // One without a wallpaper leaves the one that is there.
            let w = &st.cfg.wall;
            let there = match (w.own(), w.picture.as_str()) {
                (Some(f), _) => Some(format!("{}{f}", crate::icons::OWN)),
                (_, "") => None,
                (_, s) => Some(format!("{}{s}", crate::icons::SCENE)),
            };
            match t.wall.as_ref().or(there.as_ref()).and_then(|w| st.icon(w)) {
                Some(b) => l.ui.p.image(&b, p, ROW_RADIUS, 1.0),
                None => l.ui.p.fill(p, ROW_RADIUS, c.track),
            }
            // A small bar in its colours, so that it can be told what it is like.
            let look = Palette::new(t.dark, t.finish.own().unwrap_or(st.accent), 0.7).finish(t.finish);
            let b = rect(p.cx() - 46.0, p.bottom() - 25.0, 92.0, 17.0);
            l.ui.p.fill(b, 8.5, look.solid.alpha(0.55));
            l.ui.p.fill_gradient(b, 8.5, &look.stops(), false);
            let (edge, slant) = look.edge();
            l.ui.p.edge(b, 8.5, &edge, slant);
            for i in 0..5 {
                l.ui.p.circle(b.x + 14.0 + i as f32 * 16.0, b.cy(), 4.0, if i == 0 { look.accent } else { look.dim });
            }
            l.ui.center(t.name, rect(r.x, p.bottom() + 3.0, r.w, 20.0), 12.5, 400, c.text);
            l.ui.spot(p, t.name, ROW_RADIUS, t.act.clone()).detail = tr("Setups").into();
            if let Some(gone) = &t.gone {
                let x = rect(p.right() - 32.0, p.y + 6.0, 26.0, 26.0);
                l.ui.p.circle(x.cx(), x.cy(), 13.0, styled_core::color::Color::BLACK.alpha(0.55));
                l.ui.p.icon(g::CLOSE, x, 10.0, styled_core::color::Color::WHITE);
                l.ui.spot(x, tr("Remove"), 13.0, gone.clone()).detail = t.name.into();
            }
        }
    }
}

/// What is around the icons of the apps.
fn marks(l: &mut List) {
    let cfg = &l.ui.st.cfg;
    let m = &cfg.bar.marks;
    l.section(tr("Marks of open apps"));
    macro_rules! of {
        ($f:ident; $($label:expr => $val:expr),+ $(,)?) => {
            &[$(($label, m.$f == $val, Rc::new(|c: &mut Config| c.bar.marks.$f = $val) as Change)),+]
        };
    }
    l.pick(tr("Show what is open with"), "", of!(style; tr("A line below") => MarkStyle::Line, tr("A frame around") => MarkStyle::Frame, tr("Nothing") => MarkStyle::Nothing));
    if m.style != MarkStyle::Frame {
        l.note(tr("The frame tells open, maximised and minimised windows apart, and has room for signs."));
        return;
    }
    l.pick(tr("An open window"), tr("The corners below the icon"), of!(joined; tr("One line") => true, tr("Two corners") => false));
    l.pick(tr("A maximised window"), "", of!(full; tr("The same") => FullMark::Same, tr("All corners") => FullMark::Corners, tr("Whole frame") => FullMark::Frame));
    l.pick(tr("A minimised app"), tr("Shows a short line in the middle"), of!(any_down; tr("All windows are") => false, tr("One window is") => true));
    l.pick(tr("Corners"), "", of!(bend; tr("Round") => Bend::Round, tr("Slanted") => Bend::Slant, tr("Square") => Bend::Square));
    l.mark(tr("Distance from the icon"), tr("Smaller icons leave more room"), MarkSize::Distance);
    l.mark(tr("Size of the corners"), "", MarkSize::Radius);
    l.mark(tr("Thickness"), "", MarkSize::Thick);
    l.mark(tr("Length beyond the corners"), "", MarkSize::Leg);
    l.mark(tr("Line of a minimised app"), "", MarkSize::Line);
    l.toggle(tr("Show the other corners faintly"), tr("Those above, while the window is not maximised"), m.faint, |c| c.bar.marks.faint ^= true);
    l.toggle(tr("Thicker for the app in front"), "", m.bold, |c| c.bar.marks.bold ^= true);
    macro_rules! signs {
        ($f:ident $(, $label:expr => $val:expr)*) => {
            of!($f; tr("None") => Sign::Nothing, tr("Dot") => Sign::Dot, tr("Square") => Sign::Square, tr("Diamond") => Sign::Diamond, tr("Plus") => Sign::Plus $(, $label => $val)*)
        };
    }
    l.pick(tr("Several windows"), tr("On the left"), signs!(several, tr("Number") => Sign::Number));
    l.pick(tr("Notifications"), tr("On the right"), signs!(news, tr("Number") => Sign::Number));
    l.pick(tr("Pinned, not open"), tr("Above the icon"), signs!(pinned));
    l.pick(tr("The app in front"), tr("Below the icon"), signs!(front));
    let choices = ["", "#ffffff", "#7aa2f7", "#a78bfa", "#f472b6", "#ef4444", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    swatches(l, tr("Colour of the app in front"), tr("A follows the accent"), &choices, &m.colour, |c, v| c.bar.marks.colour = v);
    swatches(l, tr("Colour of the other apps"), tr("A is grey"), &choices, &m.others, |c, v| c.bar.marks.others = v);
    l.button(tr("Marks as they were made"), "", tr("Reset"), Act::Set(Rc::new(|c| c.bar.marks = Marks { style: MarkStyle::Frame, ..Marks::default() })));
}

/// The colour of each ring of the computer: first which one, then any colour for it.
fn rings(l: &mut List) {
    let st = l.ui.st;
    let i = st.ring;
    let title = tr("Colours of the rings");
    let names = [tr("Processor"), tr("Memory"), tr("Disk"), tr("Network")];
    l.section(tr("Computer"));
    let wide = l.ui.p.measure(&names.concat(), 12.5, 600) + 104.0;
    if let Some(q) = l.row(title, tr("From the outside to the inside"), wide) {
        let which: Vec<_> = names.iter().enumerate().map(|(k, n)| (n.to_string(), k == i, Act::PickRing(k))).collect();
        l.ui.segments(rect(q.right() - wide, q.cy() - 17.0, wide, 34.0), &which);
    }
    const SET: [fn(&mut Config, String); 4] = [|c, v| c.widgets.rings[0] = v, |c, v| c.widgets.rings[1] = v, |c, v| c.widgets.rings[2] = v, |c, v| c.widgets.rings[3] = v];
    let choices = ["#ffffff", "#7aa2f7", "#a78bfa", "#f472b6", "#ef4444", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    swatches(l, names[i], "", &choices, &st.dye(Dye::RINGS[i]).hex(), SET[i]);
    any_colour(l, Dye::RINGS[i], names[i]);
}

/// Windows side by side, and sets of them.
fn layouts(l: &mut List, st: &State) {
    let w = &st.cfg.windows;
    l.section(tr("While you drag a window"));
    l.toggle(tr("Offer layouts at the top"), tr("Drag a window to the top of the screen and let it go on a part. Replaces the bar of Windows"), w.panel, |c| c.windows.panel ^= true);
    l.toggle(tr("Space between windows"), tr("Leaves a little of the wallpaper in sight"), w.gap, |c| c.windows.gap ^= true);
    l.toggle(tr("Keep the other parts empty"), tr("Minimises what is open there, so that you choose what goes in"), w.clear, |c| c.windows.clear ^= true);
    l.section(tr("Windows that belong together"));
    l.field(tr("Name"), tr("Without one it gets the names of the apps"), Field::Layout, tr("Work"));
    l.button(tr("Save these windows"), tr("All that you can see now, each with its place"), tr("Save"), Act::KeepSet);
    for s in &w.sets {
        let mut apps: Vec<String> = s.windows.iter().map(|m| st.app_name(&m.app)).collect();
        apps.dedup();
        let open = tr("Open");
        let wide = l.ui.p.measure(open, 13.0, 600) + 32.0;
        let Some(mut q) = l.row(&s.name, &apps.join(", "), wide + 40.0) else { continue };
        let name = s.name.clone();
        let gone = Act::Set(Rc::new(move |c| c.windows.sets.retain(|s| s.name != name)));
        l.ui.icon_button(q.cut_right(32.0).center(32.0, 32.0), g::CLOSE, tr("Remove"), gone).detail = s.name.clone();
        q.cut_right(8.0);
        l.ui.button(q.cut_right(wide).center(wide, 32.0), None, open, Kind::Normal, Act::OpenSet(s.name.clone())).detail = s.name.clone();
    }
    l.note(tr("A right click on the bar and the search open them too. What is not running is started."));
}

fn speech(l: &mut List) {
    let st = l.ui.st;
    let now = &st.speech;
    l.section(tr("Voice typing"));
    l.note(tr("Click into any field, press the keys and speak your language. The English is typed there while you speak. Press them again to stop."));
    shortcut(l, st, Shortcut::Dictate);
    let mine = live::language(&st.cfg.speech.language);
    let (label, sub) = match mine {
        Some(m) => (tr(m.1), tr("Gemini is told to expect it")),
        None => (tr("Automatic"), tr("Gemini finds it out by itself. Choose yours if it mixes languages up")),
    };
    l.button(tr("The language you speak"), sub, label, Act::Languages);
    if now.choose && l.words.is_empty() {
        languages(l, live::LANGUAGES.iter(), mine.map_or("", |m| m.0), tr("The language you speak"), Act::Language);
    }
    l.section("Gemini");
    let name = tr("Your key");
    if now.has_key {
        let sub = match now.good {
            Some(true) => tr("It works. It is encrypted and stays on this PC"),
            Some(false) => tr("Gemini does not accept this key"),
            None => tr("It is encrypted and stays on this PC"),
        };
        l.button(name, sub, tr("Remove"), Act::ForgetKey);
    } else {
        l.field(name, tr("Paste it and press Enter. It is encrypted and stays on this PC"), Field::Gemini, tr("Key"));
        l.button(tr("No key yet?"), tr("You make one for free on the website of Google"), tr("Open"), Act::Url("https://aistudio.google.com/apikey".into()));
    }
    l.note(tr("While it listens, your voice goes to Google, and only then. With a free key Google may use it to improve its products; with a paid one it does not."));
    l.note(tr("It stops by itself after a minute without a word. It never presses Enter."));
}

/// A search, and below it every language, three next to each other; first of all none in particular.
fn languages(l: &mut List, all: impl Iterator<Item = &'static tongue::Named>, now: &str, what: &'static str, act: fn(&'static str) -> Act) {
    const LINE: f32 = 36.0;
    const SEARCH: f32 = 44.0;
    let words = l.ui.st.draft(Field::Tongue).trim().to_string();
    let none = words.is_empty().then(|| ("", tr("Automatic"), ""));
    let all: Vec<_> = none.into_iter().chain(all.filter(|x| tongue::found(x, tr(x.1), &words)).map(|x| (x.0, tr(x.1), x.2))).collect();
    let n = all.len().div_ceil(3);
    let mut r = l.a.cut_top(n.max(1) as f32 * LINE + 18.0 + SEARCH).inset(0.0, 3.0);
    if l.dry {
        return;
    }
    let c = l.ui.c;
    l.ui.p.fill(r, ROW_RADIUS, c.card);
    l.ui.field(r.cut_top(SEARCH).inset(8.0, 0.0).cut_bottom(SEARCH - 8.0), Field::Tongue, tr("Search languages"), Some(g::SEARCH), 13.0);
    if all.is_empty() {
        return l.ui.text(tr("Nothing found"), r.inset(16.0, 0.0), 13.0, 400, c.dim);
    }
    for (x, col) in r.inset(6.0, 6.0).columns(3, 4.0).into_iter().enumerate() {
        // Down first, then to the right, as in a dictionary.
        for (y, (code, name, own)) in all.iter().skip(x * n).take(n).enumerate() {
            let cell = rect(col.x, col.y + y as f32 * LINE, col.w, LINE).inset(0.0, 1.0);
            let on = *code == now;
            if on {
                l.ui.p.fill(cell, 9.5, c.raised);
            }
            let mut q = cell.inset(10.0, 0.0);
            let w = l.ui.p.measure(name, 13.0, if on { 600 } else { 400 }) + 2.0;
            l.ui.text(name, q.cut_left(w.min(q.w)), 13.0, if on { 600 } else { 400 }, c.text);
            q.cut_left(8.0);
            if own != name && q.w > 24.0 {
                l.ui.text(own, q, 12.0, 400, c.faint);
            }
            let s = l.ui.spot(cell, name, 9.5, act(code));
            s.role = Role::Radio(on);
            s.detail = what.into();
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

/// An account that its maker's own program tells about.
fn account(l: &mut List, st: &State, name: &'static str, m: Maker, on: bool, access: Access) {
    let off: fn(&mut Config) = match m {
        Maker::Claude => |c| c.ai.claude = false,
        Maker::Codex => |c| c.ai.codex = false,
        Maker::Antigravity => |c| c.ai.antigravity = false,
    };
    let app = st.apps.iter().any(|a| m.apps().contains(&a.name.as_str()));
    let connect = |l: &mut List, sub: &str| l.button(name, sub, tr("Connect"), Act::UseAccount(m));
    let sub = match access {
        Access::Coming => return l.row(name, tr("Installing… This can take a few minutes"), 0.0).map_or((), drop),
        Access::Missing if !app => return l.button(name, &tr("Installs the {} app. Sign in there, then connect").replace("{}", m.apps()[0]), tr("Install"), Act::InstallAi(m)),
        Access::Missing => return connect(l, &tr("The app keeps its limits to itself. Adds {} to read them").replace("{}", m.program())),
        _ if !on => tr("Shows the limits of your account, wherever you use it"),
        Access::Unknown => tr("Asking for the limits…"),
        Access::SignedOut => return connect(l, tr("Opens your browser once. Styled never sees your password")),
        Access::Silent => tr("Signed in, but no limits came back. Styled keeps asking"),
        Access::Open if m == Maker::Claude => tr("Signed in: browser, phone, app and terminal all count"),
        Access::Open if m == Maker::Antigravity => tr("Signed in. Asked only while you look at the limits"),
        Access::Open => tr("Signed in: Codex counts wherever you use it"),
    };
    if on {
        l.switch(name, sub, true, Act::Set(Rc::new(off)));
    } else {
        connect(l, sub);
    }
}

fn finish_name(f: Finish) -> &'static str {
    match f {
        Finish::Smooth => "Styled",
        Finish::FluentGlass => "Fluent Glass",
        Finish::LiquidGlass => "Liquid Glass",
        Finish::IosGlass => "iOS Glass",
        Finish::Flipside => "Flipside",
        Finish::Frosted => tr("Frosted"),
        Finish::Mica => "Mica",
        Finish::Neon => "Neon",
        Finish::Aero => "Aero",
        Finish::Ruby => tr("Ruby"),
        Finish::Sakura => "Sakura",
        Finish::Lagoon => tr("Lagoon"),
        Finish::Ivory => tr("Ivory"),
        Finish::Terminal => "Terminal",
        Finish::Minimal => tr("Minimal"),
        Finish::Contrast => tr("High contrast"),
    }
}

/// Every style as a small pane of itself, in front of the same colours.
fn styles(l: &mut List) {
    const TALL: f32 = 104.0;
    const GAP: f32 = 8.0;
    if !l.fits(tr("Style"), &Finish::ALL.map(finish_name).join(" ")) {
        return;
    }
    let st = l.ui.st;
    for three in Finish::ALL.chunks(3) {
        let line = l.a.cut_top(TALL + GAP);
        if l.dry {
            continue;
        }
        for (f, r) in three.iter().copied().zip(rect(line.x, line.y + GAP / 2.0, line.w, TALL).columns(3, GAP)) {
            let c = l.ui.c;
            let ui = &mut *l.ui;
            let on = st.cfg.look.finish == f;
            ui.p.fill(r, ROW_RADIUS, c.card);
            let mut a = r.inset(7.0, 7.0);
            let scene = a.cut_top(66.0);
            let (h, _, _) = f.own().unwrap_or(st.pal.accent).hsl();
            let sky = |turn: f32, light: f32| Color::from_hsl(h + turn, 0.6, light);
            ui.p.fill_gradient(scene, 9.0, &[(0.0, sky(-30.0, 0.42)), (0.55, sky(20.0, 0.62)), (1.0, sky(75.0, 0.55))], true);
            let pane = scene.inset(14.0, 11.0);
            let windows = st.look.accent.map(|c| styled_core::color::readable(styled_core::color::rgb(c)));
            let p = Palette::new(c.dark, st.cfg.look.accent_in(f, windows, st.accent), st.cfg.look.tint).finish(f);
            for i in 1..=5 {
                let g = i as f32 * 1.4;
                ui.p.fill(pane.inset(-g, -g).offset(0.0, 1.0), 10.0 + g, p.shadow.alpha(p.shadow.a * 0.07));
            }
            ui.p.fill_gradient(pane, 10.0, &p.stops(), false);
            let (edge, slant) = p.edge();
            ui.p.edge(pane, 10.0, &edge, slant);
            ui.p.circle(pane.x + 15.0, pane.cy(), 6.0, p.accent);
            for (y, w, col) in [(-6.5, 0.46, p.text), (2.5, 0.32, p.dim)] {
                ui.p.fill(rect(pane.x + 28.0, pane.cy() + y, pane.w * w, 4.0), 2.0, col);
            }
            ui.center(finish_name(f), a, 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
            if on {
                ui.p.stroke(r, ROW_RADIUS, 2.0, c.accent);
            }
            let s = ui.spot(r, finish_name(f), ROW_RADIUS, Act::Set(Rc::new(move |c| c.look.finish = f)));
            (s.role, s.detail) = (Role::Radio(on), tr("Style").into());
        }
    }
}

fn accent(l: &mut List) {
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    swatches(l, tr("Accent"), if l.ui.st.cfg.look.finish.own().is_some() { tr("Automatic is the colour of this style") } else { tr("Automatic follows the wallpaper") }, &choices, &l.ui.st.cfg.look.accent, |c, v| c.look.accent = v);
    let choices = ["", Look::ICON, "#14b8a6", "#22c55e", "#facc15", "#f97316", "#ef4444", "#ec4899", "#8b5cf6", "#94a3b8"];
    swatches(l, tr("Colour of the icon"), tr("A takes the accent"), &choices, &l.ui.st.cfg.look.icon, |c, v| c.look.icon = v);
    any_colour(l, Dye::Icon, tr("Colour of the icon"));
}
/// The sounds to choose from. A click also plays one.
fn tunes(l: &mut List, a: &Alerts) {
    let title = tr("Which one");
    let names = [("chime", tr("Chime")), ("drop", tr("Drop")), ("glass", tr("Glass")), ("marimba", tr("Marimba")), ("pulse", tr("Pulse")), ("bell", tr("Bell")), ("ripple", tr("Ripple")), ("sparkle", tr("Sparkle")), ("knock", tr("Knock")), ("bubble", tr("Bubble")), ("harp", tr("Harp")), ("own", tr("My own"))];
    let all: Vec<_> = names.into_iter().filter(|n| n.0 != "own" || !a.own_sound.is_empty()).collect();
    let sub = tr("Click one to hear it");
    if !l.fits(title, &format!("{sub} {}", all.iter().map(|n| n.1).collect::<Vec<_>>().join(" "))) {
        return;
    }
    let lines = all.len().div_ceil(4) as f32;
    let r = l.a.cut_top(60.0 + 42.0 * lines).inset(0.0, 3.0);
    if l.dry {
        return;
    }
    let c = l.ui.c;
    l.ui.p.fill(r, ROW_RADIUS, c.card);
    let q = r.inset(ROW_PAD, 0.0);
    l.ui.text(title, rect(q.x, q.y + 9.0, q.w, 20.0), 13.5, 400, c.text);
    l.ui.text(sub, rect(q.x, q.y + 29.0, q.w, 18.0), 12.0, 400, c.faint);
    let w = (q.w - 24.0) / 4.0;
    for (i, (id, name)) in all.into_iter().enumerate() {
        let at = rect(q.x + (i % 4) as f32 * (w + 8.0), q.y + 54.0 + (i / 4) as f32 * 42.0, w, 34.0);
        let on = a.tune == id;
        let s = l.ui.button(at, None, name, if on { Kind::Primary } else { Kind::Normal }, Act::Tune(id));
        s.role = Role::Radio(on);
        s.detail = title.into();
    }
}
/// A row of colours to choose from. Empty stands for the accent the wallpaper gives.
fn swatches(l: &mut List, title: &str, sub: &str, choices: &[&'static str], cur: &str, set: fn(&mut Config, String)) {
    let st = l.ui.st;
    let Some(q) = l.row(title, sub, choices.len() as f32 * 31.0 + 11.0) else { return };
    let c = l.ui.c;
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| styled_core::color::readable(styled_core::color::rgb(c)));
        let grey = (hex.is_empty() && title == tr("Colour of the other apps")).then(|| styled_core::color::rgb(0x9a9a9a));
        let col = own.or(grey).or(styled_core::color::Color::parse(hex)).or(st.cfg.look.finish.own().filter(|_| title == tr("Accent"))).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, styled_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        let s = l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| set(c, v.clone()))));
        s.role = Role::Radio(*hex == cur);
        s.detail = title.into();
    }
}

/// Any colour at all for something: three sliders, and the code for whoever knows it.
fn any_colour(l: &mut List, of: Dye, what: &str) {
    use styled_core::color::Color;
    if !l.fits(tr("Any colour"), what) {
        return;
    }
    let r = l.a.cut_top(134.0).inset(0.0, 3.0);
    if l.dry {
        return;
    }
    let (st, c) = (l.ui.st, l.ui.c);
    let [h, s, v] = st.hsv(of);
    l.ui.p.fill(r, ROW_RADIUS, c.card);
    let q = r.inset(ROW_PAD, 14.0);
    l.ui.text(tr("Any colour"), rect(q.x, q.y - 2.0, 170.0, 20.0), 13.5, 400, c.text);
    l.ui.text(tr("Slide, or type its code"), rect(q.x, q.y + 18.0, 170.0, 18.0), 12.0, 400, c.faint);
    l.ui.p.circle(q.x + 15.0, q.bottom() - 17.0, 14.0, st.dye(of));
    l.ui.field(rect(q.x + 40.0, q.bottom() - 34.0, 112.0, 34.0), Field::Colour(of), match of {
            Dye::Bell => Alerts::RED,
            Dye::Icon => Look::ICON,
            _ => "#ffffff",
        }, None, 13.0);
    if let Some(f) = l.ui.out.spots.last_mut() {
        f.detail = tr("Any colour").into();
    }
    let hsv = |h, s, v| Color::from_hsv((h, s, v));
    let hues: Vec<_> = (0..=6).map(|i| (i as f32 / 6.0, hsv(i as f32 * 60.0, 1.0, 1.0))).collect();
    let rows = [
        (tr("Hue"), h / 360.0, hues),
        (tr("Saturation"), s, vec![(0.0, hsv(h, 0.0, v)), (1.0, hsv(h, 1.0, v))]),
        (tr("Brightness"), v, vec![(0.0, Color::BLACK), (1.0, hsv(h, s, 1.0))]),
    ];
    let right = rect(q.x + 190.0, q.y, q.w - 190.0, q.h);
    for (i, (name, at, stops)) in rows.into_iter().enumerate() {
        let line = rect(right.x, right.y + i as f32 * 36.0, right.w, 28.0);
        l.ui.text(name, rect(line.x, line.y, 84.0, line.h), 12.0, 400, c.dim);
        let t = rect(line.x + 88.0, line.cy() - 10.0, line.w - 88.0, 20.0);
        l.ui.p.fill_gradient(t, 10.0, &stops, true);
        l.ui.p.stroke(t, 10.0, 1.0, c.line);
        // Sliders of this height count from half of it to half of it, so that the knob is where it was let go.
        let hit = rect(t.x, line.y, t.w, line.h);
        let x = hit.x + hit.h / 2.0 + (hit.w - hit.h) * at;
        l.ui.p.circle(x, t.cy(), 11.0, Color::BLACK.alpha(0.35));
        l.ui.p.circle(x, t.cy(), 10.0, Color::WHITE);
        l.ui.p.circle(x, t.cy(), 7.0, if i == 0 { hsv(h, 1.0, 1.0) } else { st.dye(of) });
        let spot = l.ui.spot(hit, name, 10.0, Act::Slide(Slide::Hue(of, i)));
        spot.role = Role::Slider;
        spot.glow = None;
        spot.value = at;
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}

#[cfg(test)]
mod tests {
    /// Every setting that can be switched here has to be asked for somewhere else, or it is shown and does nothing.
    #[test]
    fn no_setting_is_only_for_show() {
        fn read(dir: &std::path::Path, out: &mut String) {
            for f in std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()) {
                if f.is_dir() {
                    read(&f, out);
                } else if f.extension().is_some_and(|e| e == "rs") && !["settings.rs", "render.rs", "looks.rs", "share.rs"].iter().any(|n| f.ends_with(n)) {
                    let t = std::fs::read_to_string(&f).unwrap().replace("\r\n", "\n");
                    out.push_str(t.split("\nmod tests {").next().unwrap());
                }
            }
        }
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut rest = String::new();
        read(&src, &mut rest);
        read(&src.join("../../core/src"), &mut rest);
        let here = std::fs::read_to_string(src.join("views/settings.rs")).unwrap();
        let word = |t: &str| t.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<String>();
        let mut names: Vec<String> = here.split("|c| c.").skip(1).filter_map(|t| Some(word(&t[t.find('.')? + 1..]))).collect();
        names.extend(here.split("picks!(").skip(1).filter_map(|t| t.split(';').next()?.rsplit('.').next().map(word)));
        names.retain(|n| !n.is_empty());
        assert!(names.len() > 80, "{}", names.len());
        let asked = |n: &str| rest.match_indices(&format!(".{n}")).any(|(i, m)| !rest[i + m.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'));
        let idle: Vec<_> = names.iter().filter(|n| !asked(n)).collect();
        assert!(idle.is_empty(), "shown, but nothing asks for them: {idle:?}");
    }
}
