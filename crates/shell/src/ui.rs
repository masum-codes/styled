//! The controls. A view is a function that draws itself and says what can be clicked;
//! anything that has to move is declared here and carried out by the compositor.
use styled_platform::audio::Of;
use crate::state::*;
use styled_compose::parts::Busy;
use styled_compose::{Align, Bitmap, Painter, TextStyle};
use styled_core::around::Around;
use styled_core::color::{rgb, Color, Palette};
use styled_core::config::Sign;
use styled_core::{rect, Rect};
use std::rc::Rc;

pub mod g {
    //! Glyphs of Segoe Fluent Icons.
    pub const SETTINGS: char = '\u{E713}';
    pub const SEARCH: char = '\u{E721}';
    pub const WIFI: [char; 5] = ['\u{EB5E}', '\u{E872}', '\u{E873}', '\u{E874}', '\u{E701}'];
    pub const ETHERNET: char = '\u{E839}';
    pub const OFFLINE: char = '\u{F384}';
    pub const BLUETOOTH: char = '\u{E702}';
    pub const VOLUME: [char; 4] = ['\u{E992}', '\u{E993}', '\u{E994}', '\u{E995}'];
    pub const MUTE: char = '\u{E74F}';
    pub const POWER: char = '\u{E7E8}';
    pub const LOCK: char = '\u{E72E}';
    /// A cup of coffee: awake.
    pub const CUP: char = '\u{EC32}';
    pub const MOON: char = '\u{E708}';
    pub const RESTART: char = '\u{E777}';
    pub const SIGN_OUT: char = '\u{F3B1}';
    pub const PLAY: char = '\u{F5B0}';
    pub const PAUSE: char = '\u{F8AE}';
    pub const NEXT: char = '\u{F8AD}';
    pub const PREV: char = '\u{F8AC}';
    pub const BELL: char = '\u{EA8F}';
    pub const CALENDAR: char = '\u{E787}';
    pub const ADD: char = '\u{E710}';
    pub const DOWNLOAD: char = '\u{E896}';
    pub const DELETE: char = '\u{E74D}';
    pub const PIN: char = '\u{E718}';
    pub const UNPIN: char = '\u{E77A}';
    pub const CLOSE: char = '\u{E711}';
    pub const MINIMIZE: char = '\u{E921}';
    pub const MAXIMIZE: char = '\u{E922}';
    pub const EYE: char = '\u{E890}';
    pub const MOVE: char = '\u{E8DE}';
    pub const GRID: char = '\u{F0E2}';
    pub const LAYOUT: char = '\u{E7C4}';
    pub const LIST: char = '\u{E8FD}';
    pub const HANG_UP: char = '\u{E778}';
    pub const CHECK: char = '\u{E73E}';
    pub const RIGHT: char = '\u{E76C}';
    pub const LEFT: char = '\u{E76B}';
    pub const DOWN: char = '\u{E70D}';
    pub const UP: char = '\u{E70E}';
    pub const BACK: char = '\u{E72B}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const FILE: char = '\u{E8A5}';
    pub const GLOBE: char = '\u{E774}';
    pub const CALC: char = '\u{E8EF}';
    pub const COPY: char = '\u{E8C8}';
    pub const PASTE: char = '\u{E77F}';
    pub const CAMERA: char = '\u{E722}';
    pub const MIC: char = '\u{E720}';
    pub const MIC_OFF: char = '\u{EC54}';
    pub const USB: char = '\u{E88E}';
    pub const SUN: char = '\u{E706}';
    pub const NIGHT: char = '\u{F08C}';
    pub const TIMER: char = '\u{E916}';
    pub const CLOCK: char = '\u{E823}';
    pub const CPU: char = '\u{E950}';
    pub const MEMORY: char = '\u{EEA0}';
    pub const DISK: char = '\u{EDA2}';
    pub const NETWORK: char = '\u{E968}';
    pub const HEADPHONES: char = '\u{E7F6}';
    pub const SPEAKER: char = '\u{E7F5}';
    pub const KEYBOARD: char = '\u{E765}';
    pub const PERSON: char = '\u{E77B}';
    pub const BRUSH: char = '\u{E771}';
    pub const APPS: char = '\u{E71D}';
    pub const INFO: char = '\u{E946}';
    pub const LINK: char = '\u{E71B}';
    pub const SHIELD: char = '\u{EA18}';
    pub const PICTURE: char = '\u{E8B9}';
    pub const TEXT: char = '\u{E8D2}';
    pub const MORE: char = '\u{E712}';
    pub const LEAF: char = '\u{EC0A}';
    pub const SPEED: char = '\u{EC4A}';
    pub const CODE: char = '\u{E943}';
    pub const HOME: char = '\u{E80F}';
    pub const HIDE: char = '\u{ED1A}';
    pub const WINDOW: char = '\u{E8A7}';
    pub const FOCUS: char = '\u{F272}';
    pub const TODO: char = '\u{E9D5}';
    pub const STASH: char = '\u{F0E3}';
    pub const EMOJI: char = '\u{E76E}';
    pub const BOLT: char = '\u{E945}';
    pub const SCREEN: char = '\u{E7F4}';
    pub const PLACE: char = '\u{E707}';
    pub const CAST: char = '\u{EC15}';
    pub const PICKER: char = '\u{EF3C}';
    pub const ACCESS: char = '\u{E776}';
    pub const EDIT: char = '\u{E70F}';
    pub const KEY: char = '\u{E8D7}';
    pub const MOUSE: char = '\u{E962}';
pub const STOP: char = '\u{E71A}';
    pub const BATTERY: [char; 11] = ['\u{E850}', '\u{E851}', '\u{E852}', '\u{E853}', '\u{E854}', '\u{E855}', '\u{E856}', '\u{E857}', '\u{E858}', '\u{E859}', '\u{E83F}'];
    pub const CHARGING: [char; 11] = ['\u{E85A}', '\u{E85B}', '\u{E85C}', '\u{E85D}', '\u{E85E}', '\u{E85F}', '\u{E860}', '\u{E861}', '\u{E862}', '\u{E83E}', '\u{EA93}'];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Button,
    Toggle(bool),
    Radio(bool),
    Slider,
    Field,
}

#[derive(Clone)]
pub struct Spot {
    pub r: Rect,
    pub act: Act,
    /// Right click.
    pub alt: Act,
    /// For screen readers.
    pub label: String,
    /// What it shows at the moment, also for them; may change while the button is held.
    pub detail: String,
    pub role: Role,
    /// Corner radius of the hover highlight; `None`: no highlight.
    pub glow: Option<f32>,
    /// A slider's value.
    pub value: f32,
    /// Shown in a bubble while hovering.
    pub tip: Option<String>,
    /// Only the circle in it counts, not its corners.
    pub round: bool,
    /// Can be dragged along the bar.
    pub drag: Option<String>,
    /// Something of the stash that can be dragged into other programs.
    pub take: Option<u64>,
    /// The sprite that gives way when this is pressed.
    pub pic: Option<String>,
}

impl Spot {
    pub fn holds(&self, x: f32, y: f32) -> bool {
        self.r.contains(x, y) && (!self.round || (x - self.r.cx()).hypot(y - self.r.cy()) <= self.r.w / 2.0)
    }
}

/// A picture that keeps its identity between redraws, so it can glide to its new place.
#[derive(Clone)]
pub struct Sprite {
    pub key: String,
    pub r: Rect,
    pub draw: Drawn,
    /// Grows when the pointer comes near.
    pub magnify: bool,
    /// So far beyond the picture it belongs to it reaches, above and below: both grow from the same place.
    pub over: f32,
}
/// A sign that says something about an app: where it is from the middle of the icon, how large, and its number.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub sign: Sign,
    pub at: (f32, f32),
    pub size: f32,
    pub n: usize,
    pub col: Color,
}
impl Mark {
    fn draw(&self, p: &Painter, r: Rect) {
        let (x, y, h) = (r.cx() + self.at.0, r.cy() + self.at.1, self.size / 2.0);
        match self.sign {
            Sign::Nothing => {}
            Sign::Dot => p.circle(x, y, h, self.col),
            Sign::Square => p.fill(rect(x - h, y - h, 2.0 * h, 2.0 * h), h * 0.3, self.col),
            Sign::Diamond => {
                let d = h * 0.8;
                p.along(&[(x, y - d), (x + d, y), (x, y + d), (x - d, y), (x, y - d), (x + d, y)], h * 0.5, self.col);
                p.along(&[(x - d * 0.4, y), (x + d * 0.4, y)], h * 0.9, self.col);
            }
            Sign::Plus => {
                p.line((x - h, y), (x + h, y), h * 0.65, self.col);
                p.line((x, y - h), (x, y + h), h * 0.65, self.col);
            }
            Sign::Number => {
                let t = if self.n > 9 { "9+".to_string() } else { self.n.to_string() };
                let w = if self.n > 9 { 15.0 } else { 11.0 };
                // On the side it is on it stays where it is; it grows towards the icon.
                let x = x - self.at.0.signum() * (w - 11.0) / 2.0;
                p.fill(rect(x - w / 2.0, y - 5.5, w, 11.0), 5.5, self.col);
                let ink = [Color::WHITE, rgb(0x101014)].into_iter().max_by(|a, b| a.contrast(self.col).total_cmp(&b.contrast(self.col))).unwrap_or(Color::WHITE);
                p.text(&t, rect(x - w / 2.0 - 2.0, y - 5.5, w + 4.0, 11.0), TextStyle { size: 8.5, weight: 700, color: ink, align: Align::Center, wrap: false });
            }
        }
    }
}
#[derive(Clone)]
pub enum Drawn {
    Icon(Rc<Bitmap>, f32),
    /// Name to take a letter from while there is no icon.
    Letter(String),
    Dot(Color),
    /// What lies around an icon and tells about its windows, and the little signs at its sides.
    Around(Around),
    Signs(Vec<Mark>),
    /// The first ones of what is in it, on a tile.
    Folder(Vec<Rc<Bitmap>>),
    /// The mark of Start, in its colour.
    Mark(Color),
    /// The same of clear glass, on the bar at the top.
    Clear(Color),
    /// Turns over while what it opens is open.
    Arrow(char),
}
impl Drawn {
    /// What lies over the panes, if it is a mark.
    pub fn light(&self) -> Option<[(f32, Color); 3]> {
        match self {
            Drawn::Mark(col) => Some(shine(*col)),
            Drawn::Clear(col) => Some(clear(*col)),
            _ => None,
        }
    }
}
impl PartialEq for Drawn {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Drawn::Icon(a, x), Drawn::Icon(b, y)) => Rc::ptr_eq(a, b) && x == y,
            (Drawn::Letter(a), Drawn::Letter(b)) => a == b,
            (Drawn::Dot(a), Drawn::Dot(b)) => a == b,
            (Drawn::Around(a), Drawn::Around(b)) => a == b,
            (Drawn::Signs(a), Drawn::Signs(b)) => a == b,
            (Drawn::Mark(a), Drawn::Mark(b)) | (Drawn::Clear(a), Drawn::Clear(b)) => a == b,
            (Drawn::Arrow(a), Drawn::Arrow(b)) => a == b,
            _ => false,
        }
    }
}

/// Everything a view declares besides what it paints.
#[derive(Default, Clone)]
pub struct Out {
    pub spots: Vec<Spot>,
    /// Where the scrolled part goes and how tall it is.
    pub body: Option<(Rect, f32)>,
    pub caret: Option<Rect>,
    /// The selection frame; it glides between places.
    pub ring: Option<(Rect, f32)>,
    /// The highlight of the entry a menu is at, under everything that is painted. It glides too.
    pub here: Option<(Rect, f32, Color)>,
    /// From here down the page stays when another one comes in from the side.
    pub foot: Option<f32>,
    /// Only one picture is wanted: nothing will glide, so it is painted at once.
    pub still: bool,
    /// What must be in sight, where no frame says so.
    pub lead: Option<Rect>,
    pub sprites: Vec<Sprite>,
    /// Bars that move with the sound of one app.
    pub waves: Vec<(Of, Rect, Color)>,
    /// Signs that something is under way.
    pub loaders: Vec<(Busy, Rect, Color)>,
    pub thumbs: Vec<(isize, Rect)>,
    /// Text too long for its place: it scrolls by.
    pub marquee: Option<(Rect, String, TextStyle)>,
    /// Text fields: where the text starts, how wide it is, its size.
    pub edits: Vec<(Field, Rect, f32)>,
}

impl Ui<'_, '_> {
    /// Where one is in a menu at the side: its highlight, and the bar at its left edge.
    pub fn here(&mut self, r: Rect) {
        if self.out.still {
            self.p.fill(r, 12.0, self.c.card);
        } else {
            self.out.here = Some((r, 12.0, self.c.card));
        }
        self.out.ring = Some((rect(r.x, r.cy() - 9.0, 3.0, 18.0), 1.5));
    }
}

pub struct Ui<'a, 'p> {
    pub p: &'a mut Painter<'p>,
    pub st: &'a State,
    pub c: Palette,
    pub out: Out,
    pub ctx: Ctx,
}

/// What depends on the screen the view is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ctx {
    /// How many app buttons fit in the bar.
    pub apps: usize,
    pub monitor: isize,
    pub w: f32,
    pub h: f32,
}

/// Radius of the knob of a switch: just short of a circle, so that it follows the corners of its track.
const KNOB: f32 = 8.4;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Normal,
    Quiet,
}

impl<'a, 'p> Ui<'a, 'p> {
    pub fn new(p: &'a mut Painter<'p>, st: &'a State, ctx: Ctx) -> Self {
        p.corners = st.cfg.look.round();
        Ui { p, st, c: st.pal, out: Out::default(), ctx }
    }
    pub fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { size, weight, align, color, wrap: false }
    }
    pub fn text(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Left));
    }
    pub fn center(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Center));
    }
    pub fn right(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Right));
    }
    /// Wrapped text. Returns its height.
    pub fn para(&self, s: &str, r: Rect, size: f32, color: Color) -> f32 {
        let h = self.p.shared().measure(s, size, 400, Some(r.w)).1;
        self.p.text(s, rect(r.x, r.y, r.w, h.min(r.h) + 1.0), TextStyle { size, weight: 400, align: Align::Left, color, wrap: true });
        h
    }
    pub fn card(&self, r: Rect) {
        self.p.fill(r, 16.0, self.c.card);
    }
    /// Make an area clickable.
    pub fn spot(&mut self, r: Rect, label: &str, glow: f32, act: Act) -> &mut Spot {
        self.out.spots.push(Spot {
            r,
            act,
            alt: Act::None,
            label: label.into(),
            detail: String::new(),
            role: Role::Button,
            glow: Some(glow),
            value: 0.0,
            round: false, tip: None,
            drag: None,
            take: None,
            pic: None,
        });
        self.out.spots.last_mut().unwrap()
    }
    pub fn icon_button(&mut self, r: Rect, glyph: char, label: &str, act: Act) -> &mut Spot {
        self.p.icon(glyph, r, 15.0, self.c.dim);
        self.spot(r, label, r.h / 2.0, act)
    }
    pub fn button(&mut self, r: Rect, glyph: Option<char>, label: &str, kind: Kind, act: Act) -> &mut Spot {
        let (bg, fg) = match kind {
            Kind::Primary => (self.c.accent, self.c.on_accent),
            Kind::Normal => (self.c.track, self.c.text),
            Kind::Quiet => (Color::BLACK.alpha(0.0), self.c.dim),
        };
        let q = (r.h / 2.0).min(14.0);
        self.p.fill(r, q, bg);
        match glyph {
            Some(gl) if label.is_empty() => self.p.icon(gl, r, 14.0, fg),
            Some(gl) => {
                let w = self.p.measure(label, 13.0, 600) + 22.0;
                let mut row = r.center(w.min(r.w - 12.0), r.h);
                self.p.icon(gl, row.cut_left(16.0), 14.0, fg);
                row.cut_left(6.0);
                self.text(label, row, 13.0, 600, fg);
            }
            None => self.center(label, r.inset(8.0, 0.0), 13.0, 600, fg),
        }
        self.spot(r, label, q, act)
    }
    /// The whole row is interactive. Padding positions only the switch itself.
    pub fn toggle(&mut self, r: Rect, pad: f32, radius: f32, on: bool, label: &str, act: Act) {
        self.draw_toggle(r, pad, on);
        self.spot(r, label, radius, act).role = Role::Toggle(on);
    }
    fn draw_toggle(&self, r: Rect, pad: f32, on: bool) {
        let t = rect(r.right() - pad - 42.0, r.cy() - 12.0, 42.0, 24.0);
        self.p.fill(t, 12.0, if on { self.c.accent } else { self.c.track });
        let x = if on { t.right() - 12.0 } else { t.x + 12.0 };
        self.p.fill(rect(x - 8.5, t.cy() - 8.5, 17.0, 17.0), KNOB, if on { self.c.on_accent } else { self.c.dim });
    }
    /// A thick slider with an icon inside.
    pub fn slider(&mut self, r: Rect, value: f32, glyph: Option<char>, label: &str, slide: Slide) {
        let v = value.clamp(0.0, 1.0);
        // Not quite a circle even when empty, or that would stay round between square corners.
        let q = r.h / 2.0 - 0.1;
        self.p.fill(r, q, self.c.track);
        let fill = rect(r.x, r.y, (r.h + (r.w - r.h) * v).max(r.h), r.h);
        self.p.fill(fill, q, self.c.accent);
        if let Some(gl) = glyph {
            self.p.icon(gl, rect(r.x, r.y, r.h, r.h), (r.h * 0.44).min(17.0), self.c.on_accent);
        }
        let s = self.spot(r, label, q, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
    pub fn segments(&mut self, r: Rect, items: &[(String, bool, Act)]) {
        self.p.fill(r, 12.0, self.c.well);
        let cells = r.inset(3.0, 3.0).columns(items.len(), 3.0);
        for ((label, on, act), cell) in items.iter().zip(cells) {
            if *on {
                self.p.fill(cell, 9.5, self.c.raised);
            }
            self.center(label, cell.inset(4.0, 0.0), 12.5, if *on { 600 } else { 400 }, if *on { self.c.text } else { self.c.dim });
            let s = self.spot(cell, label, 9.5, act.clone());
            s.role = Role::Radio(*on);
        }
    }
    pub fn field(&mut self, r: Rect, f: Field, placeholder: &str, glyph: Option<char>, size: f32) {
        let on = self.st.field == Some(f);
        self.p.fill(r, (r.h / 2.0).min(14.0), if on { self.c.raised } else { self.c.well });
        let mut a = r.inset(14.0, 0.0);
        if let Some(gl) = glyph {
            self.p.icon(gl, a.cut_left(18.0), 15.0, self.c.dim);
            a.cut_left(8.0);
        }
        let s = self.spot(r, placeholder, 14.0, Act::Field(f));
        s.role = Role::Field;
        s.glow = None;
        self.edit(a, f, placeholder, size);
    }
    /// The text of a field, its selection and caret.
    pub fn edit(&mut self, a: Rect, f: Field, placeholder: &str, size: f32) {
        let empty = Default::default();
        let t = self.st.drafts.get(&f).unwrap_or(&empty);
        let on = self.st.field == Some(f);
        let secret = f.secret();
        let mask = |s: String| if secret { "•".repeat(s.chars().count()) } else { s };
        let shown = mask(t.text.clone());
        if shown.is_empty() {
            self.text(placeholder, a, size, 400, self.c.faint);
        }
        let x = |at: usize| self.p.measure(&mask(t.before(at)), size, 400);
        let caret = x(t.caret);
        let marked = t.selection();
        let marked = (marked.0 != marked.1).then(|| (x(marked.0), x(marked.1)));
        // Keep the caret in view.
        let shift = (caret - a.w + 4.0).max(0.0);
        self.out.edits.push((f, rect(a.x - shift, a.y, a.w + shift, a.h), size));
        self.p.clip(a.inset(-1.0, 0.0));
        if let Some((l, r)) = marked.filter(|_| on) {
            self.p.fill(rect(a.x + l - shift, a.cy() - size * 0.75, r - l, size * 1.5), 4.0, self.c.accent.alpha(0.35));
        }
        if !shown.is_empty() {
            self.text(&shown, rect(a.x - shift, a.y, a.w + shift + 1000.0, a.h), size, 400, self.c.text);
        }
        self.p.unclip();
        if on {
            self.out.caret = Some(rect(a.x + caret - shift, a.cy() - size * 0.7, 1.6, size * 1.4));
        }
    }
    /// Draw an app or file picture, or its first letter until it arrives.
    pub fn picture(&self, i: &IconRef, r: Rect) {
        // Out of sight there is no need to load anything either.
        if !self.p.sees(r) {
            return;
        }
        match i {
            IconRef::Glyph(gl) => self.p.icon(*gl, r, r.h * 0.56, self.c.text),
            IconRef::App(k) | IconRef::File(k) => match self.st.icon(k) {
                Some(b) => self.p.image_fit(&b, r, 1.0),
                None => letter(self.p, &self.c, &self.st.app_name(k), r),
            },
        }
    }
    /// Who a notification is from: their picture with the app in the corner, or just the app.
    pub fn sender(&self, n: &styled_platform::notify::Note, r: Rect) {
        let app = if n.aumid.is_empty() { IconRef::Glyph(g::BELL) } else { IconRef::App(self.st.sender(n)) };
        match n.face.as_ref().filter(|_| self.p.sees(r)).and_then(|f| Some((self.st.icon(&format!("{}{}", crate::icons::FACE, f.path))?, f.round))) {
            Some((b, round)) => {
                self.p.image(&b, r, if round { r.h / 2.0 } else { r.h * 0.26 }, 1.0);
                if !n.aumid.is_empty() {
                    let s = (r.h * 0.5).round();
                    self.picture(&app, rect(r.right() - s + 3.0, r.bottom() - s + 3.0, s, s));
                }
            }
            None => self.picture(&app, r),
        }
    }
    pub fn empty(&self, r: Rect, glyph: char, title: &str, sub: &str) {
        let a = r.center(r.w - 40.0, 78.0);
        self.p.icon(glyph, rect(a.x, a.y, a.w, 26.0), 22.0, self.c.faint);
        self.center(title, rect(a.x, a.y + 32.0, a.w, 20.0), 13.0, 600, self.c.dim);
        self.center(sub, rect(a.x, a.y + 52.0, a.w, 18.0), 12.0, 400, self.c.faint);
    }
}

pub fn letter(p: &Painter, c: &Palette, name: &str, r: Rect) {
    p.fill(r, r.h * 0.26, c.track);
    let l: String = name.chars().next().unwrap_or('?').to_uppercase().collect();
    p.text(&l, r, Ui::style(r.h * 0.5, 600, c.dim, Align::Center));
}

/// The light over the mark of the app, from the top left to the bottom right, when it is mostly `col`. The bright end leans
/// towards yellow or cyan and the dark one away from it, as colours do in light and shade.
pub fn shine(col: Color) -> [(f32, Color); 3] {
    let (h, s, v) = col.hsv();
    let lean = if (60.0..240.0).contains(&h) { 1.0 } else { -1.0 };
    let bright = Color::from_hsv((h - 9.0 * lean, s * 0.58, v + (1.0 - v) * 0.85));
    let dark = Color::from_hsv((h + 9.0 * lean, (s * 1.09).min(1.0), v * 0.85));
    [(0.0, bright), (0.5, col), (1.0, dark)]
}
/// The mark at the width `w`: the short side of its small panes, the gap between them and how round they are.
pub fn measure(w: f32) -> (f32, f32, f32) {
    let gap = (w * 0.079).max(1.5);
    ((w - gap) * 0.343, gap, w * 0.092)
}
/// The mark of the app, as its icon: a window split into four panes of different sizes.
pub fn panes(p: &Painter, r: Rect, col: Color) {
    split(p, r, &shine(col));
}
/// The same as a picture of so many pixels, for where an icon is wanted.
pub fn mark(col: Color, side: u32) -> styled_platform::image::Pixels {
    let edge = side as f32 * 0.05;
    let w = side as f32 - 2.0 * edge;
    let ((small, gap, round), light) = (measure(w), shine(col));
    let (big, far) = (w - gap - small, w - small);
    let of = [(0.0, 0.0, big, big), (far, 0.0, small, big), (0.0, far, small, small), (small + gap, far, big, small)];
    let mut bgra = Vec::with_capacity((side * side * 4) as usize);
    for n in 0..side * side {
        let (x, y) = ((n % side) as f32 + 0.5 - edge, (n / side) as f32 + 0.5 - edge);
        // How much of the pixel is inside: from its distance to the edge.
        let inside = |(l, t, pw, ph): (f32, f32, f32, f32)| {
            let (dx, dy) = ((x - l - pw / 2.0).abs() - pw / 2.0 + round, (y - t - ph / 2.0).abs() - ph / 2.0 + round);
            (0.5 + round - dx.max(0.0).hypot(dy.max(0.0)) - dx.max(dy).min(0.0)).clamp(0.0, 1.0)
        };
        let a = of.iter().map(|r| inside(*r)).fold(0.0, f32::max);
        let at = ((x + y) / (2.0 * w)).clamp(0.0, 1.0) * 2.0;
        let (c, d, k) = if at < 1.0 { (light[0].1, light[1].1, at) } else { (light[1].1, light[2].1, at - 1.0) };
        let v = |c: f32, d: f32| ((c + (d - c) * k) * a * 255.0).round() as u8;
        bgra.extend([v(c.b, d.b), v(c.g, d.g), v(c.r, d.r), (a * 255.0).round() as u8]);
    }
    styled_platform::image::Pixels { w: side, h: side, bgra }
}
/// The light of the mark of clear glass: what is behind shows through.
fn clear(col: Color) -> [(f32, Color); 3] {
    [(0.0, col.alpha(0.92)), (0.5, col.alpha(0.62)), (1.0, col.alpha(0.38))]
}
fn split(p: &Painter, r: Rect, light: &[(f32, Color)]) {
    let (small, gap, round) = measure(r.w);
    let big = r.w - gap - small;
    let (x, y) = (r.x + big + gap, r.y + big + gap);
    let of = [rect(r.x, r.y, big, big), rect(x, r.y, small, big), rect(r.x, y, small, small), rect(r.x + small + gap, y, big, small)];
    p.pieces(r, &of, round, light);
}
/// Where the mark is in its place on the bar.
pub fn marked(r: Rect) -> Rect {
    r.center(r.h * 0.6, r.h * 0.6)
}

pub fn draw_sprite(p: &Painter, c: &Palette, d: &Drawn, r: Rect) {
    match d {
        Drawn::Icon(b, o) => p.image_fit(b, r, *o),
        Drawn::Letter(n) => letter(p, c, n, r),
        Drawn::Dot(col) => p.fill(r, r.h / 2.0, *col),
        Drawn::Around(a) => p.around(a, r),
        Drawn::Signs(v) => v.iter().for_each(|m| m.draw(p, r)),
        Drawn::Folder(all) => {
            p.fill(r, r.w * 0.27, c.raised);
            p.stroke(r, r.w * 0.27, 1.0, c.line);
            let (gap, pad) = (r.w * 0.07, r.w * 0.13);
            let side = (r.w - 2.0 * pad - gap) / 2.0;
            for (i, b) in all.iter().take(4).enumerate() {
                let (x, y) = ((i % 2) as f32, (i / 2) as f32);
                // Two of them lie in the middle.
                let down = if all.len() <= 2 { (side + gap) / 2.0 } else { y * (side + gap) };
                p.image_fit(b, rect(r.x + pad + x * (side + gap), r.y + pad + down, side, side), 1.0);
            }
        }
        Drawn::Arrow(g) => p.icon(*g, r, 12.0, c.text),
        Drawn::Mark(col) => panes(p, marked(r), *col),
        Drawn::Clear(col) => split(p, marked(r), &clear(*col)),
    }
}

/// `1,5 GB` style, short.
pub fn bytes(n: u64) -> String {
    let n = n as f64;
    let (v, u) = match n {
        n if n >= 1e12 => (n / 1099511627776.0, "TB"),
        n if n >= 1e9 => (n / 1073741824.0, "GB"),
        n if n >= 1e6 => (n / 1048576.0, "MB"),
        _ => (n / 1024.0, "KB"),
    };
    let s = if v >= 100.0 || u == "KB" { format!("{v:.0}") } else { format!("{v:.1}") };
    format!("{} {u}", if styled_core::i18n::polish() { s.replace('.', ",") } else { s })
}
