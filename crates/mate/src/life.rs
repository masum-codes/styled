//! What a character does, and when: it reacts to the mouse, to music and to what Styled tells it, sleeps when nobody is there,
//! and now and then has a moment of its own.
use crate::body::{Body, Moment, Wish};
use crate::cast::{Act, Art, Cue, Who, ALL, DOT};
use crate::climb::{ease, Build};
use crate::coat::told;
use crate::dots::Dots;
use crate::pen::{Pen, P};
use crate::tell::{Sky, Tell};
use crate::ui::{Card, Icon, Ring, CARD, KEY, ROUND};
use crate::{draw, eyes};
use std::collections::VecDeque;
use windows::core::Result;
use windows::Win32::Foundation::HWND;

/// From the soles of Pixel to its top, in dots.
const TALL: f32 = 39.0;
/// So long nobody touches anything before it falls asleep, so long after somebody came back it wakes up by itself, and so
/// long a nap is.
const NAPS: f32 = 120.0;
const BACK: f32 = 180.0;
const NAP: f32 = 1200.0;
/// How long a card and what is told are shown.
const CARDS: f32 = 6.4;
const TELLS: f32 = 6.5;
const SHUTS: f32 = 0.4;
/// How far around its feet there is always room: to both sides, above and below.
const ROOM: (f32, f32, f32) = (220.0, 285.0, 116.0);
const TIMES: [u32; 7] = [1, 3, 5, 10, 15, 30, 60];

/// How high it is when it is asked to be so large: its dots are all of the same size, a whole number of pixels.
pub fn height(size: f32) -> f32 {
    (size / 78.0).round().max(2.0) * TALL
}

struct Menu {
    ring: Ring,
    all: Vec<(Icon, String)>,
    at: f32,
    /// Since when it closes.
    shuts: Option<f32>,
    /// When the mouse was on it last.
    used: f32,
}
struct Note {
    id: u32,
    card: Card,
}
struct Call {
    who: String,
    /// Can it be answered and declined, or ended, from here?
    keys: bool,
    since: f32,
    talks: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Time,
    Weather,
    Battery,
    Timer,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Button {
    Menu(usize),
    Card,
    Answer,
    Decline,
    HangUp,
}
/// The words it needs, in the language of Styled, in the order in which it is told them.
#[derive(Clone, Copy)]
enum Word {
    Time,
    Weather,
    Battery,
    Timer,
    Dance,
    Trick,
    Nap,
    Change,
    Minutes,
    Stop,
    Calling,
    Missed,
    TimeIsUp,
    NoWeather,
}
pub const WORDS: [&str; 14] = ["Time", "Weather", "Battery", "Timer", "Dance", "Trick", "Nap", "Change", "min", "Stop the timer", "is calling", "Missed", "Time is up", "No weather"];

pub struct Mate {
    pub who: Who,
    look: String,
    pen: Pen,
    dots: Dots,
    show: Option<draw::Sheet>,
    px: Vec<u8>,
    before: Vec<u8>,
    size: (u32, u32),
    under: bool,
    dice: u32,
    words: Vec<String>,
    weather: Option<Tell>,

    /// Where its feet were in the last picture, and how many pixels a unit had.
    origin: P,
    unit: f32,
    room: [f32; 4],
    on: Option<Button>,
    wishes: Vec<Wish>,

    act: Act,
    since: f32,
    /// What it does once, and since when.
    once: Option<(Act, f32)>,
    /// When it has the next moment of its own, and which it had last.
    next: f32,
    last: usize,
    clicked: f32,
    speed: P,
    /// A player plays, and how far its headphones are on.
    music: bool,
    wear: f32,
    /// Until when it dances because it was asked to.
    dances: f32,
    beats: u32,
    /// When the last beat was that was really heard.
    heard: f32,
    /// How much the music moves it.
    force: f32,
    high: bool,
    hit: f32,
    gap: f32,
    /// Until when it sleeps, if it does.
    naps: Option<f32>,
    back: f32,
    menu: Option<Menu>,
    tells: Option<(Kind, f32, Tell)>,
    /// When the timer ends, and how long it was set to.
    timer: Option<(f32, f32)>,
    alarm: Option<f32>,
    notes: VecDeque<Note>,
    note: Option<(Note, f32)>,
    call: Option<Call>,
    /// Who called in vain; since when that is shown, and when it was read.
    missed: Option<(String, f32, Option<f32>)>,
    changes: Option<(Who, f32)>,
}
impl Mate {
    pub fn new(who: Who, look: &str, seed: u32) -> Result<Self> {
        let p = told(look, 0.0);
        Ok(Self {
            who, look: look.into(), pen: Pen::new(p)?, dots: Dots::new(p), show: None, px: vec![], before: vec![], size: (0, 0), under: false, dice: seed | 1, words: vec![], weather: None,
            origin: (0.0, 0.0), unit: 1.0, room: [9999.0; 4], on: None, wishes: vec![], act: Act::Idle, since: 0.0, once: None, next: 14.0, last: 1, clicked: -9.0, speed: (0.0, 0.0), force: 0.7, heard: -9.0, music: false, wear: 0.0, dances: -1.0, beats: 0,
            high: false, hit: -9.0, gap: 0.5, naps: None, back: 0.0, menu: None, tells: None, timer: None, alarm: None, notes: VecDeque::new(), note: None, call: None, missed: None, changes: None,
        })
    }
    fn roll(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 8) as f32 / (1u32 << 24) as f32
    }
    fn word(&self, w: Word) -> String {
        self.words.get(w as usize).filter(|w| !w.is_empty()).cloned().unwrap_or_else(|| WORDS[w as usize].into())
    }

    // ---------- the menu
    fn main_menu(&self) -> Vec<(Icon, String)> {
        let mut all = vec![(Icon::Time, Word::Time), (Icon::Weather, Word::Weather)];
        // Only where there is one.
        if Tell::battery().is_some() {
            all.push((Icon::Battery, Word::Battery));
        }
        all.extend([(Icon::Timer, Word::Timer), (Icon::Dance, Word::Dance), (Icon::Trick, Word::Trick), (Icon::Nap, Word::Nap), (Icon::Change, Word::Change)]);
        all.into_iter().map(|(i, w)| (i, self.word(w))).collect()
    }
    fn timers(&self) -> Vec<(Icon, String)> {
        let min = self.word(Word::Minutes);
        let mut all: Vec<_> = TIMES.iter().map(|n| (Icon::Words(n.to_string()), format!("{n} {min}"))).collect();
        if self.timer.is_some() {
            all.push((Icon::Stop, self.word(Word::Stop)));
        }
        all
    }
    fn open(&mut self, all: Vec<(Icon, String)>, t: f32) {
        let ring = Ring::new(all.len(), -self.who.middle(), self.room);
        self.menu = Some(Menu { ring, all, at: t, shuts: None, used: t });
    }
    fn shut(&mut self, t: f32) {
        if let Some(m) = &mut self.menu {
            m.shuts.get_or_insert(t);
        }
    }
    fn opened(&self) -> bool {
        self.menu.as_ref().is_some_and(|m| m.shuts.is_none())
    }
    fn chosen(&mut self, i: usize, t: f32) {
        let Some(icon) = self.menu.as_ref().and_then(|m| m.all.get(i)).map(|a| a.0.clone()) else { return };
        (self.once, self.tells, self.dances) = (None, None, -1.0);
        match icon {
            Icon::Time => self.tells = Some((Kind::Time, t, Tell::default())),
            Icon::Weather => self.tells = Some((Kind::Weather, t, Tell::default())),
            Icon::Battery => self.tells = Some((Kind::Battery, t, Tell::default())),
            Icon::Timer => {
                let all = self.timers();
                return self.open(all, t);
            }
            Icon::Words(n) => {
                let secs = n.parse::<f32>().unwrap_or(1.0) * 60.0;
                self.timer = Some((t + secs, secs));
                self.tells = Some((Kind::Timer, t, Tell::default()));
            }
            Icon::Stop => self.timer = None,
            Icon::Dance => self.dances = t + 20.0,
            Icon::Trick => self.trick(t),
            Icon::Nap => self.naps = Some(t + NAP),
            Icon::Change => {
                // It stays open, for one may want yet another.
                let next = ALL[(self.changes.map_or(self.who, |c| c.0) as usize + 1) % ALL.len()];
                self.becomes(next, t);
                return self.wishes.push(Wish::Change(next));
            }
        }
        self.shut(t);
    }
    fn trick(&mut self, t: f32) {
        self.last = 1 - self.last;
        self.once = Some((Act::Own(self.last), t));
    }
    fn becomes(&mut self, who: Who, t: f32) {
        if self.changes.map_or(self.who, |c| c.0) != who {
            self.changes = Some((who, t));
        }
    }

    // ---------- the buttons
    /// How far a thing that is `half` wide to each side has to go to be on the screen.
    fn aside(&self, half: f32) -> f32 {
        let (l, r) = (half - self.room[0], self.room[2] - half);
        if l > r { 0.0 } else { 0f32.clamp(l, r) }
    }
    fn above(&self, y: f32) -> f32 {
        y.max(-self.room[1] + 46.0)
    }
    /// Where one takes a call, and where one does not.
    fn keys(&self) -> (P, P) {
        const FAR: f32 = 150.0;
        let (l, r) = (self.room[0] > FAR + KEY + 8.0, self.room[2] > FAR + KEY + 8.0);
        match (l, r) {
            (true, false) => ((-FAR, -112.0), (-FAR, -36.0)),
            (false, true) => ((FAR, -112.0), (FAR, -36.0)),
            _ => ((FAR, -60.0), (-FAR, -60.0)),
        }
    }
    fn button(&self, p: P, t: f32) -> Option<Button> {
        let near = |a: P, r: f32| (a.0 - p.0).hypot(a.1 - p.1) <= r;
        if let Some(c) = self.call.as_ref().filter(|c| c.keys && t - c.since > 0.3) {
            let (yes, no) = self.keys();
            if !c.talks && near(yes, KEY + 2.0) {
                return Some(Button::Answer);
            }
            if near(no, KEY + 2.0) {
                return Some(if c.talks { Button::HangUp } else { Button::Decline });
            }
        }
        if let Some(m) = self.menu.as_ref().filter(|m| m.shuts.is_none() && t - m.at > 0.2) {
            return (0..m.all.len()).find(|i| near(m.ring.at(*i), ROUND + 3.0)).map(Button::Menu);
        }
        let (x, y) = (self.aside(CARD / 2.0 + 6.0), self.above(-275.0));
        let shown = self.note.as_ref().is_some_and(|n| (1.2..CARDS - 0.4).contains(&(t - n.1)));
        (shown && (p.0 - x).abs() < CARD / 2.0 && (p.1 - y).abs() < 37.0).then_some(Button::Card)
    }
    fn pressed(&mut self, b: Button, t: f32) {
        match b {
            Button::Menu(i) => self.chosen(i, t),
            Button::Card => {
                if let Some((n, at)) = &mut self.note {
                    if n.id != 0 {
                        self.wishes.push(Wish::Open(n.id));
                    }
                    *at = t - CARDS + 0.4;
                }
                self.alarm = None;
            }
            Button::Answer => self.wishes.push(Wish::Answer),
            Button::Decline => self.wishes.push(Wish::Decline),
            Button::HangUp => self.wishes.push(Wish::HangUp),
        }
    }

    // ---------- what it does
    /// What happened since the last picture.
    fn live(&mut self, m: &Moment) {
        let t = m.t;
        let u = m.tall / TALL / DOT;
        self.room = m.room.map(|v| v / u);
        let busy = m.drags || m.edge.is_some() || m.step.own.is_some() || m.step.air > 0.0 || m.step.walks != 0.0;
        for (s, d) in [(&mut self.speed.0, m.moved.0), (&mut self.speed.1, -m.moved.1)] {
            let to = if m.gone > 0.0 { d / m.gone / (m.tall * 5.0) } else { 0.0 };
            *s += (to.clamp(-1.4, 1.4) - *s) * (m.gone * 9.0).min(1.0);
        }
        // Somebody presses a button, or somewhere else.
        let at = |p: (i32, i32), o: P, k: f32| ((p.0 as f32 - o.0) / k, (p.1 as f32 - o.1) / k);
        if let Some(b) = m.press.and_then(|p| self.button(at(p, self.origin, self.unit), t)) {
            self.pressed(b, t);
        }
        if m.out || m.drags || m.clicks > 0 {
            self.shut(t);
        }
        if m.doubles % 2 == 1 {
            if self.opened() {
                self.shut(t);
            } else if !busy && self.call.is_none() {
                (self.naps, self.tells, self.once, self.alarm) = (None, None, None, None);
                let all = self.main_menu();
                self.open(all, t);
            }
        }
        self.on = m.look.and_then(|(x, y)| self.button(at((x as i32, y as i32), self.origin, self.unit), t));
        let here = matches!(self.on, Some(Button::Menu(_)));
        if let Some(menu) = &mut self.menu {
            if here {
                menu.used = t;
            }
            if t - menu.used > 14.0 {
                menu.shuts.get_or_insert(t);
            }
            if menu.shuts.is_some_and(|s| t - s > SHUTS) {
                self.menu = None;
            }
        }
        if m.clicks > 0 {
            self.touched(m, busy);
        }
        if m.drags && self.naps.take().is_some() {
            self.once = None;
        }

        // Music: what a player plays is some from the first moment to the last, quiet or not. Nothing else is.
        self.music = m.heard.plays;
        // Strong music moves it more than a quiet part.
        self.force += (0.4 + 0.6 * m.heard.force.clamp(0.0, 1.0) - self.force) * (m.gone * 2.5).min(1.0);
        // They come out before it dances, and go away again when it is quiet.
        let on = self.music && self.naps.is_none();
        self.wear = if self.call.as_ref().is_some_and(|c| c.talks) { 0.0 } else { (self.wear + if on { m.gone } else { -m.gone } / 1.5).clamp(0.0, 1.0) };
        let high = m.heard.hit > 0.5;
        if high && !self.high {
            if (0.28..1.2).contains(&(t - self.hit)) {
                self.gap += ((t - self.hit) - self.gap) * 0.3;
            }
            (self.beats, self.hit, self.heard) = (self.beats + 1, t, t);
        } else if t - self.hit > if t - self.heard < 1.3 { 1.3 } else { self.gap.max(0.5) } {
            // Without a beat to be heard it keeps one of its own.
            (self.beats, self.hit) = (self.beats + 1, t);
        }
        self.high = high;

        // Sleep. The mouse alone does not wake it: a click does, or a while with somebody there.
        self.back = if m.idle > 5.0 { t } else { self.back };
        match self.naps {
            None if m.idle > NAPS && !self.music && !busy && self.once.is_none() && self.menu.is_none() && self.call.is_none() && self.alarm.is_none() && self.note.is_none() => self.naps = Some(f32::MAX),
            Some(until) if until == f32::MAX && (self.music || m.idle < 5.0 && t - self.back > BACK) || t > until => self.wakes(t),
            _ => (),
        }

        // What it tells is always of now.
        if let Some((kind, since, _)) = self.tells.take().filter(|s| t - s.1 < TELLS && !busy) {
            let now = match kind {
                Kind::Time => Some(Tell::time()),
                Kind::Battery => Tell::battery(),
                Kind::Timer => self.timer.map(|(end, long)| Tell::left(end - t, long)),
                Kind::Weather => Some(self.weather.clone().unwrap_or_else(|| Tell { words: self.word(Word::NoWeather), dots: "--°".into(), halves: (String::new(), "–".into()), ..Default::default() })),
            };
            self.tells = now.map(|n| (kind, since, n));
        }
        if self.timer.is_some_and(|x| t >= x.0) {
            (self.timer, self.tells, self.naps, self.alarm) = (None, None, None, Some(t));
            self.shut(t);
            self.notes.push_front(Note { id: 0, card: Card { from: "⏱".into(), title: self.word(Word::TimeIsUp), body: String::new() } });
            self.wishes.push(Wish::Sound);
        }
        self.alarm = self.alarm.filter(|a| t - a < 20.0);
        if self.note.as_ref().is_some_and(|n| t - n.1 > CARDS) {
            self.note = None;
        }
        if self.note.is_none() && self.call.is_none() && !busy && self.menu.is_none() {
            self.note = self.notes.pop_front().map(|n| (n, t));
        }
        if self.missed.as_ref().is_some_and(|x| x.2.is_some_and(|r| t - r > 0.4)) {
            self.missed = None;
        }
        if let Some((who, at)) = self.changes {
            if t - at > 0.22 && self.who != who {
                self.who = who;
            }
            if t - at > 0.8 {
                self.changes = None;
            }
        }
        // Now and then something of its own.
        if t > self.next {
            if !busy && self.calm() && !self.music && self.naps.is_none() && self.once.is_none() {
                self.trick(t);
                // On a window there is no way to roll along.
                if self.who == Who::Shelly && m.sits > 0.5 {
                    self.once = Some((Act::Own(1), t));
                }
            }
            self.next = t + 18.0 + 26.0 * self.roll();
        }
        let who = self.who;
        self.once = self.once.filter(|(a, at)| !busy && a.long(who).is_some_and(|l| t - at < l));
    }
    fn touched(&mut self, m: &Moment, busy: bool) {
        let t = m.t;
        if let Some(x) = self.missed.as_mut().filter(|x| x.2.is_none()) {
            x.2 = Some(t);
        } else if self.alarm.take().is_some() || busy || self.call.is_some() {
        } else if self.naps.is_some() {
            self.wakes(t);
        } else if self.once.is_some_and(|o| o.0 == Act::Wake) {
            // It is still at it.
        } else if m.clicks > 1 || t - self.clicked < 0.45 {
            // Twice quickly, and it shows what it can do. Pixel becomes the logo.
            self.clicked = -9.0;
            match self.who {
                Who::Pixel => self.once = Some((Act::Own(1), t)),
                _ => self.trick(t),
            }
        } else {
            (self.clicked, self.tells) = (t, None);
            self.once = Some((Act::Click, t));
        }
    }
    fn wakes(&mut self, t: f32) {
        if self.naps.take().is_some() {
            self.once = Some((Act::Wake, t));
            // Not straight into the next thing.
            self.next = self.next.max(t + 10.0);
        }
    }
    /// Nobody wants anything of it.
    fn calm(&self) -> bool {
        self.menu.is_none() && self.tells.is_none() && self.note.is_none() && self.call.is_none() && self.alarm.is_none() && self.changes.is_none() && self.missed.is_none()
    }
    /// What it does now, for how long, and how far something is shown.
    fn does(&mut self, m: &Moment) -> (Act, f32, f32) {
        let t = m.t;
        let fades = |from: f32, long: f32, a: f32, b: f32| ease((t - from) / a) * (1.0 - ease((t - from - long + b) / b));
        let timed = |a: Act, from: f32, k: f32| (a, t - from, k);
        let s = &m.step;
        if let Some(own) = s.own {
            return (Act::Climb, own, 1.0);
        }
        let act = if m.drags || s.air > 0.3 {
            Act::Drag
        } else if m.edge.is_some() && self.who == Who::Pixel {
            Act::Climb
        } else if s.walks != 0.0 {
            Act::Walk
        } else if let Some(c) = &self.call {
            return if c.talks { timed(Act::Talk, c.since, ((t - c.since) / 0.45).clamp(0.0, 1.0)) } else { timed(Act::Ring, c.since, 1.0) };
        } else if let Some(o) = self.once.filter(|o| o.0 == Act::Bye) {
            return timed(o.0, o.1, 1.0);
        } else if let Some(x) = &self.menu {
            return timed(Act::Opens, x.at, ease((t - x.at) / 0.45) * x.shuts.map_or(1.0, |s| 1.0 - ease((t - s) / SHUTS)));
        } else if let Some(a) = self.alarm {
            return timed(Act::Ring, a, 1.0);
        } else if let Some((_, from)) = &self.note {
            return timed(Act::Note, *from, fades(*from, CARDS, 0.8, 0.5));
        } else if let Some((_, from, _)) = &self.tells {
            return timed(Act::Tell, *from, fades(*from, TELLS, 1.0, 0.5));
        } else if let Some(o) = self.once {
            return timed(o.0, o.1, 1.0);
        } else if self.naps.is_some() {
            Act::Sleep
        } else if self.missed.is_none() && (self.music && self.wear >= 1.0 || t < self.dances) {
            Act::Dance
        } else if m.sits > 0.5 {
            Act::Sit
        } else {
            Act::Idle
        };
        if act != self.act {
            self.since = t;
        }
        if act == Act::Dance {
            // Its own time, in which there are two beats in a second, whatever the music has.
            return (act, (self.beats as f32 + ((t - self.hit) / self.gap).min(0.98)) / 2.0, self.force);
        }
        (act, t - self.since, 1.0)
    }

    fn draw(&mut self, m: &Moment) -> Result<()> {
        let t = m.t;
        let (act, long, k) = self.does(m);
        self.act = act;
        let coat = told(&self.look, t);
        (self.pen.p, self.dots.p) = (coat, coat);
        self.unit = m.tall / TALL / DOT;
        self.origin = ((m.size.0 / 2) as f32, (m.size.1 as f32 - m.lift).round());
        let (o, u) = (self.origin, self.unit);
        self.pen.begin(m.size, o, u)?;
        let ring = self.menu.is_some();
        let eyes = if ring { m.look.map(|(x, y)| ((x as f32 - o.0) / u / 160.0, ((y as f32 - o.1) / u + self.who.middle()) / 160.0)) } else { None }
            .or_else(|| m.sees.map(|(x, y)| (x / u / 250.0, (self.who.middle() - y / u) / 250.0)))
            .map(|e| (e.0.clamp(-1.0, 1.0), e.1.clamp(-1.0, 1.0)));
        let none = Tell::default();
        let cue = Cue {
            t: long, now: t, dir: if m.step.walks < 0.0 { -1.0 } else { 1.0 }, v: (self.speed.0.clamp(-1.0, 1.0), self.speed.1.clamp(-1.0, 1.0)), held: m.drags, sits: m.sits > 0.5 || m.step.own.is_some(), shut: eyes::blink(t) > 0.5,
            eyes, k, tell: self.tells.as_ref().map_or(&none, |x| &x.2), step: m.step, edge: m.edge.map(|e| e / u), wear: self.wear, holds: self.missed.as_ref().map_or(0.0, |x| ease((t - x.1) / 0.4) * x.2.map_or(1.0, |r| 1.0 - ease((t - r) / 0.3))),
        };
        let mut a = Art { g: &mut self.pen, l: &mut self.dots, dot: m.tall / TALL, cut: m.cut };
        let who = self.who;
        // The one that is on its way up behind a window is hidden by it.
        a.does(who, act, &cue);
        if m.step.own.is_none() && (m.edge.is_none() || who != Who::Pixel) {
            if let Some(c) = m.cut {
                a.g.wipe(c);
            }
        }
        if let Some(y) = m.floor {
            a.g.wipe([0.0, y, 99999.0, 99999.0]);
        }
        if let Some((name, _, _)) = self.missed.as_ref().filter(|_| matches!(act, Act::Idle | Act::Sit | Act::Sleep)) {
            let what = self.words.get(Word::Missed as usize).map_or(WORDS[Word::Missed as usize], |w| w);
            a.missed(who, cue.holds, t, what, name);
        }
        if let Some((_, at)) = self.changes {
            a.poof((t - at) / 0.8, -who.middle());
        }
        if let Some(x) = &self.menu {
            let on = match self.on {
                Some(Button::Menu(i)) => Some(i),
                _ => None,
            };
            a.menu(who, &x.ring, &x.all, t - x.at, x.shuts.map_or(0.0, |s| ease((t - s) / SHUTS)), on);
        }
        // Drawn from outside of `a`, which has the pen.
        let (side, up) = (self.aside(CARD / 2.0 + 6.0), self.above(-275.0));
        let (yes, no) = self.keys();
        let calling = self.word(Word::Calling);
        let mut a = Art { g: &mut self.pen, l: &mut self.dots, dot: m.tall / TALL, cut: None };
        if let Some((n, at)) = &self.note {
            let q = t - at;
            a.card(side, up, ((q - 0.8) / 0.4).clamp(0.0, 1.0) * (1.0 - ease((q - CARDS + 0.4) / 0.4)), &n.card);
        }
        if let Some(c) = &self.call {
            let q = t - c.since;
            let says = if c.talks { format!("{}:{:02}", q as u32 / 60, q as u32 % 60) } else { calling };
            a.caller(side, up.max(-262.0), if c.talks { 1.0 } else { q / 0.4 }, &c.who, &says, c.talks);
            if c.keys {
                let k = if c.talks { 1.0 } else { ease((q - 0.1) / 0.4) };
                a.key(no, k, false, matches!(self.on, Some(Button::Decline | Button::HangUp)), None);
                if !c.talks {
                    a.key(yes, k, true, self.on == Some(Button::Answer), Some(t));
                }
            }
        }
        self.pen.end(&mut self.px)
    }
    /// One picture as BGRA, without a window. For previews and tests.
    pub fn picture(&mut self, m: &Moment) -> &[u8] {
        self.live(m);
        let _ = self.draw(m);
        &self.px
    }
    /// Only what one act looks like. For the pictures in the settings and for tests.
    pub fn still(&mut self, act: Act, cue: &Cue, size: (u32, u32), at: P, dot: f32) -> &[u8] {
        let p = told(&self.look, cue.now);
        (self.pen.p, self.dots.p) = (p, p);
        if self.pen.begin(size, at, dot / DOT).is_ok() {
            Art { g: &mut self.pen, l: &mut self.dots, dot, cut: None }.does(self.who, act, cue);
            let _ = self.pen.end(&mut self.px);
        }
        &self.px
    }
    /// Tells something at once. For previews.
    pub fn telling(&mut self, what: &str, t: f32) {
        self.timer = Some((t + 272.0, 300.0));
        self.tells = Some((match what { "time" => Kind::Time, "weather" => Kind::Weather, _ => Kind::Timer }, t, Tell::default()));
    }
    pub fn act(&self) -> Act {
        self.act
    }
}
impl Body for Mate {
    fn tall(&self, size: f32) -> f32 {
        height(size)
    }
    fn frame(&self, tall: f32) -> (u32, u32, f32) {
        let u = tall / TALL / DOT;
        let (mut half, mut up, mut down) = ROOM;
        if let Some(m) = &self.menu {
            let far = m.ring.r + 56.0;
            (half, up, down) = (half.max(far), up.max(far - m.ring.y), down.max(far + m.ring.y));
        }
        if self.note.is_some() || self.call.is_some() {
            half = half.max(CARD / 2.0 + 8.0 + self.aside(CARD / 2.0 + 6.0).abs());
            up = 330.0;
        }
        // Fireworks and shooting stars go far.
        if matches!(self.once, Some((Act::Own(_), _))) {
            (half, up) = (half.max(300.0), up.max(350.0));
        }
        if self.tells.is_some() || self.act == Act::Tell {
            up = up.max(300.0);
        }
        let floor = (down * u).round();
        ((half * u).ceil() as u32 * 2, (up * u).ceil() as u32 + floor as u32, floor)
    }
    fn build(&self, tall: f32) -> Build {
        let k = tall / TALL;
        match self.who {
            Who::Pixel => Build { seat: 8.0 * k, knee: 7.0 * k, eyes: 19.0 * k, push: 10.0 * k, ..Default::default() },
            w => Build { own: Act::Climb.long(w), top: w.top() * k / DOT, ..Default::default() },
        }
    }
    fn ready(&mut self, window: HWND, size: (u32, u32)) -> Result<()> {
        if self.show.is_none() {
            self.show = Some(draw::Sheet::new(window, size)?);
            self.before.clear();
        }
        Ok(())
    }
    fn lost(&mut self) {
        self.show = None;
    }
    fn paint(&mut self, m: &Moment) -> Result<()> {
        self.live(m);
        self.draw(m)?;
        self.under = m.look.filter(|l| l.0 < m.size.0 && l.1 < m.size.1).is_some_and(|(x, y)| self.px[(y * m.size.0 + x) as usize * 4 + 3] > 120);
        // As long as nothing changes there is nothing to show.
        if self.size == m.size && self.px == self.before {
            std::thread::sleep(std::time::Duration::from_millis(if m.every == 1 { 8 } else { 25 }));
            return Ok(());
        }
        if let Some(s) = &mut self.show {
            s.show(&self.px, m.size, m.every)?;
        }
        self.size = m.size;
        std::mem::swap(&mut self.px, &mut self.before);
        Ok(())
    }
    fn solid(&self) -> bool {
        self.under || self.on.is_some()
    }
    fn handle(&self, tall: f32) -> Option<f32> {
        Some(self.who.grip() * tall / TALL / DOT)
    }
    fn strolls(&self) -> bool {
        self.calm() && self.wear <= 0.0 && self.naps.is_none() && self.once.is_none() && self.act == Act::Idle
    }
    fn hurry(&self) -> f32 {
        self.who.speed()
    }
    fn hot(&self) -> bool {
        self.on.is_some()
    }
    fn shows(&self) -> bool {
        self.menu.is_some() || self.note.is_some() || self.call.is_some()
    }
    fn wishes(&mut self) -> Vec<Wish> {
        std::mem::take(&mut self.wishes)
    }
    /// One line of what Styled says, its parts divided by tabs.
    fn told(&mut self, line: &str, t: f32) {
        let mut w = line.split('\t');
        let what = w.next().unwrap_or("");
        let v: Vec<&str> = w.collect();
        let at = |i: usize| v.get(i).copied().unwrap_or("");
        match what {
            "who" => self.becomes(Who::named(at(0)), t),
            "look" => self.look = at(0).into(),
            "words" => self.words = v.iter().map(|s| s.to_string()).collect(),
            "weather" => {
                let sky = [Sky::Clear, Sky::Partly, Sky::Cloudy, Sky::Fog, Sky::Rain, Sky::Snow, Sky::Storm];
                self.weather = at(1).parse::<usize>().ok().and_then(|i| sky.get(i)).map(|s| Tell::weather(at(0), *s, at(2) == "1", at(3)));
            }
            "note" => {
                self.notes.push_back(Note { id: at(0).parse().unwrap_or(0), card: Card { from: at(1).into(), title: at(2).into(), body: at(3).into() } });
                // One who was away does not want to see them all again.
                while self.notes.len() > 3 {
                    self.notes.pop_front();
                }
            }
            "ring" | "talk" => {
                let talks = what == "talk";
                // The same call goes on.
                let since = self.call.as_ref().filter(|c| c.talks == talks).map_or(t, |c| c.since);
                if self.call.is_none() {
                    (self.menu, self.tells, self.note, self.missed, self.alarm) = (None, None, None, None, None);
                }
                self.call = Some(Call { who: at(0).into(), keys: at(1) == "1", since, talks });
            }
            "over" => {
                if let Some(c) = self.call.take() {
                    if c.talks {
                        self.once = Some((Act::Bye, t));
                    } else if at(0) == "missed" {
                        self.missed = Some((c.who, t, None));
                    }
                }
            }
            _ => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::Heard;
    use crate::climb::{Climb, Step};

    fn mate(who: Who) -> Mate {
        Mate::new(who, "glass", 7).unwrap()
    }
    fn moment(p: &Mate, t: f32) -> Moment {
        let tall = p.tall(160.0);
        let (w, h, floor) = p.frame(tall);
        Moment { t, gone: 1.0 / 60.0, tall, size: (w, h), lift: floor, every: 1, room: [900.0; 4], ..Default::default() }
    }
    /// How much of it is seen, and whether something is cut off at the border.
    fn seen(px: &[u8], (w, h): (u32, u32)) -> (usize, bool) {
        let at = |x: u32, y: u32| px[(y * w + x) as usize * 4 + 3] > 40;
        let border = (0..w).any(|x| at(x, 0) || at(x, h - 1)) || (0..h).any(|y| at(0, y) || at(w - 1, y));
        (px.chunks_exact(4).filter(|p| p[3] > 100).count(), border)
    }
    /// All of them side by side, so that one sees at once with whom something is wrong.
    fn each(what: impl Fn(Who) + Sync) {
        std::thread::scope(|s| ALL.map(|w| { let what = &what; s.spawn(move || what(w)) }).map(|t| t.join().is_ok())).iter().for_each(|ok| assert!(ok));
    }
    /// Lets it live for a while, in steps of a thirtieth of a second.
    fn after(p: &mut Mate, from: f32, secs: f32, how: impl Fn(&mut Moment)) {
        for i in 0..(secs * 30.0) as usize {
            let mut m = Moment { gone: 1.0 / 30.0, ..moment(p, from + i as f32 / 30.0) };
            how(&mut m);
            let size = m.size;
            let (n, border) = seen(p.picture(&m), size);
            // Fold is seen from the edge for a moment as it folds, and Inky can hide.
            assert!((n > 60 || matches!(p.who, Who::Fold | Who::Inky)) && !border, "{:?} {:?}: {n} at {} {border}", p.who, p.act, m.t - p.since);
        }
    }
    fn once(at: f32) -> impl Fn(&mut Moment) -> bool {
        move |m| (m.t - at).abs() < 0.012
    }

    #[test]
    fn whole_dots_in_every_size() {
        for s in [160.0, 300.0, 371.0, 420.0, 900.0] {
            assert_eq!(height(s) % TALL, 0.0);
        }
        assert!(height(160.0) < height(420.0) && height(420.0) < height(900.0));
    }
    #[test]
    fn music_is_music_without_a_beat() {
        let mut p = mate(Who::Pixel);
        after(&mut p, 0.0, 2.0, |_| ());
        // Something quiet from a player: the headphones come out at once.
        after(&mut p, 2.0, 0.5, |m| m.heard.plays = true);
        assert!(p.wear > 0.3 && p.act != Act::Dance);
        after(&mut p, 2.5, 6.0, |m| m.heard.plays = true);
        assert!(p.act == Act::Dance && p.wear == 1.0 && p.force < 0.45 && p.beats >= 8);
        // The same with a strong beat, which it follows.
        let was = p.beats;
        after(&mut p, 8.5, 6.0, |m| m.heard = Heard { plays: true, hit: (1.0 - m.t * 1.25 % 1.0).powi(2), force: 1.0 });
        assert!(p.force > 0.95 && (6..=9).contains(&(p.beats - was)) && (p.gap - 0.8).abs() < 0.1, "{} {}", p.beats - was, p.gap);
        // Paused: they go away again.
        after(&mut p, 14.5, 2.5, |_| ());
        assert!(p.act != Act::Dance && p.wear == 0.0);
    }
    #[test]
    fn nothing_they_do_is_cut_off() {
        each(|who| {
            let mut p = mate(who);
            after(&mut p, 0.0, 2.0, |_| ());
            after(&mut p, 2.0, 3.0, |m| m.clicks = once(2.0)(m) as u32);
            assert!(p.clicked > 0.0);
            after(&mut p, 5.0, 5.0, |m| m.heard = Heard { plays: true, hit: (1.0 - m.t * 2.0 % 1.0).powi(2), force: 1.0 });
            assert!(p.act == Act::Dance && p.beats > 8 && p.wear == 1.0, "{who:?}");
            after(&mut p, 10.0, 6.0, |m| m.idle = 500.0);
            assert!(p.act == Act::Sleep && p.wear == 0.0);
            for n in [0, 1] {
                p.once = Some((Act::Own(n), 16.0));
                p.naps = None;
                after(&mut p, 16.0, 5.0, |m| m.sits = n as f32);
            }
            after(&mut p, 21.0, 2.0, |m| (m.drags, m.moved) = (true, ((m.t * 9.0).sin() * 20.0, 0.0)));
            assert_eq!(p.act, Act::Drag);
            after(&mut p, 23.0, 1.0, |m| m.step.air = 1.0);
            after(&mut p, 24.0, 2.0, |m| m.step = Step { walks: -1.0, pace: m.t * 3.0, ..Default::default() });
            after(&mut p, 26.0, 2.0, |m| (m.sits, m.sees) = (1.0, Some((900.0, 500.0))));
        });
    }
    #[test]
    fn a_click_wakes_it() {
        each(|who| {
            let mut p = mate(who);
            after(&mut p, 0.0, 4.0, |m| m.idle = 500.0);
            assert_eq!(p.act, Act::Sleep);
            // Somebody is back, but lets it sleep.
            after(&mut p, 4.0, 3.0, |m| m.idle = 0.0);
            assert_eq!(p.act, Act::Sleep);
            after(&mut p, 7.0, 1.0, |m| m.clicks = once(7.0)(m) as u32);
            assert_eq!(p.act, Act::Wake);
            after(&mut p, 8.0, 1.4, |_| ());
            assert!(p.act == Act::Idle && p.naps.is_none());
        });
    }
    #[test]
    fn it_is_not_always_idle() {
        let mut p = mate(Who::Drop);
        let mut own = [0; 2];
        for i in 0..1200 {
            let m = Moment { gone: 0.1, ..moment(&p, i as f32 * 0.1) };
            p.live(&m);
            let a = p.does(&m).0;
            if let (Act::Own(n), true) = (a, a != p.act) {
                own[n] += 1;
            }
            p.act = a;
        }
        assert!(own[0] >= 1 && own[1] >= 1 && own[0] + own[1] <= 7, "{own:?}");
    }
    #[test]
    fn the_menu_does_what_it_says() {
        each(|who| {
            for room in [[900.0; 4], [900.0, 900.0, 60.0, 0.0]] {
                let mut p = mate(who);
                after(&mut p, 0.0, 1.0, |m| m.room = room);
                after(&mut p, 1.0, 1.5, |m| (m.room, m.doubles) = (room, once(1.0)(m) as u32));
                assert!(p.opened() && p.act == Act::Opens);
                let spot = |p: &Mate, icon: &Icon| {
                    let x = p.menu.as_ref().unwrap();
                    let q = x.ring.at(x.all.iter().position(|a| a.0 == *icon).unwrap());
                    ((p.origin.0 + q.0 * p.unit) as i32, (p.origin.1 + q.1 * p.unit) as i32)
                };
                let at = spot(&p, &Icon::Time);
                after(&mut p, 2.5, 3.0, |m| (m.room, m.press) = (room, once(2.5)(m).then_some(at)));
                assert!(p.act == Act::Tell && p.menu.is_none() && p.tells.as_ref().is_some_and(|x| x.0 == Kind::Time), "{who:?}");
                after(&mut p, 5.5, 5.0, |m| m.room = room);
                assert!(p.tells.is_none());
                // A timer needs one more choice.
                after(&mut p, 10.5, 1.5, |m| (m.room, m.doubles) = (room, once(10.5)(m) as u32));
                let at = spot(&p, &Icon::Timer);
                after(&mut p, 12.0, 1.5, |m| (m.room, m.press) = (room, once(12.0)(m).then_some(at)));
                let at = spot(&p, &Icon::Words("5".into()));
                after(&mut p, 13.5, 3.0, |m| (m.room, m.press) = (room, once(13.5)(m).then_some(at)));
                assert!(p.timer.is_some_and(|x| x.1 == 300.0) && p.act == Act::Tell);
                p.timer = Some((17.0, 300.0));
                after(&mut p, 16.5, 3.0, |_| ());
                assert!(p.alarm.is_some() && p.act == Act::Ring && p.wishes().contains(&Wish::Sound));
                after(&mut p, 19.5, 0.5, |m| m.clicks = once(19.5)(m) as u32);
                assert!(p.alarm.is_none());
            }
        });
    }
    #[test]
    fn weather_and_battery_are_told_by_all() {
        each(|who| {
            let mut p = mate(who);
            for (i, sky) in (0..7).enumerate() {
                p.told(&format!("weather\t-12°\t{sky}\t{}\tRain", i % 2), 0.0);
                p.tells = Some((Kind::Weather, i as f32 * 7.0, Tell::default()));
                after(&mut p, i as f32 * 7.0 + 1.0, 1.0, |_| ());
                assert_eq!(p.act, Act::Tell);
            }
        });
    }
    #[test]
    fn a_character_changes_into_the_next() {
        let mut p = mate(Who::Shelly);
        after(&mut p, 0.0, 1.0, |_| ());
        after(&mut p, 1.0, 1.0, |m| m.doubles = once(1.0)(m) as u32);
        p.chosen(p.menu.as_ref().unwrap().all.len() - 1, 2.0);
        after(&mut p, 2.0, 1.5, |_| ());
        assert!(p.who == Who::Pixel && p.opened() && p.wishes() == [Wish::Change(Who::Pixel)]);
        p.told("who\tFold", 3.5);
        after(&mut p, 3.5, 1.5, |_| ());
        assert_eq!(p.who, Who::Fold);
    }
    #[test]
    fn messages_and_calls() {
        each(|who| {
            let mut p = mate(who);
            after(&mut p, 0.0, 1.0, |_| ());
            p.told("note\t42\tMail\tAlex\tSee you at eight?", 1.0);
            after(&mut p, 1.0, 3.0, |_| ());
            assert_eq!(p.act, Act::Note);
            let at = ((p.origin.0) as i32, (p.origin.1 - 275.0 * p.unit) as i32);
            after(&mut p, 4.0, 2.0, |m| m.press = once(4.0)(m).then_some(at));
            assert!(p.wishes() == [Wish::Open(42)] && p.note.is_none());
            p.told("ring\tAlex\t1", 6.0);
            after(&mut p, 6.0, 3.0, |_| ());
            assert_eq!(p.act, Act::Ring);
            let (yes, no) = p.keys();
            let px = |p: &Mate, q: P| ((p.origin.0 + q.0 * p.unit) as i32, (p.origin.1 + q.1 * p.unit) as i32);
            let (yes, no) = (px(&p, yes), px(&p, no));
            after(&mut p, 9.0, 1.0, |m| m.press = once(9.0)(m).then_some(yes));
            p.told("talk\tAlex\t1", 10.0);
            after(&mut p, 10.0, 2.0, |m| (m.heard, m.press) = (Heard { plays: true, ..Default::default() }, once(11.0)(m).then_some(no)));
            // Whatever is heard, it does not dance.
            assert!(p.act == Act::Talk && p.wishes() == [Wish::Answer, Wish::HangUp]);
            p.told("over", 12.0);
            after(&mut p, 12.0, 1.0, |_| ());
            assert_eq!(p.act, Act::Bye);
            after(&mut p, 13.0, 1.0, |_| ());
            p.told("ring\tAlex\t1", 14.0);
            after(&mut p, 14.0, 1.0, |_| ());
            p.told("over\tmissed", 15.0);
            after(&mut p, 15.0, 2.0, |_| ());
            assert!(p.missed.is_some());
            after(&mut p, 17.0, 1.0, |m| m.clicks = once(17.0)(m) as u32);
            assert!(p.missed.is_none() && p.call.is_none());
        });
    }
    #[test]
    fn behind_a_window_until_it_is_up() {
        each(|who| {
            let mut p = mate(who);
            after(&mut p, 0.0, 0.5, |_| ());
            let tall = p.tall(160.0);
            for low in [60.0, 500.0] {
                let c = Climb { from: (0.0, 200.0 + low), sat: false, edge: 200.0, build: p.build(tall) };
                let (w, h, floor) = p.frame(tall);
                for i in 0..400 {
                    let t = i as f32 / 30.0;
                    let s = c.at(t, tall);
                    if s.done {
                        break;
                    }
                    let mut m = Moment { gone: 1.0 / 30.0, ..moment(&p, 1.0 + t) };
                    m.step = s;
                    m.lift = h as f32 - 200.0 - s.y.min(h as f32 - 200.0) + floor;
                    m.size = (w, h + 700);
                    let line = h as f32 + 700.0 - m.lift - (s.y - 200.0);
                    if !s.over {
                        m.cut = Some([0.0, line, 9999.0, 9999.0]);
                        m.edge = Some(s.y - 200.0);
                    }
                    let px = p.picture(&m);
                    // What is seen before the window is only what holds on to it.
                    let below = px[((line + 100.0 * tall / TALL / DOT) as usize).min(h as usize + 700) * w as usize * 4..].chunks_exact(4).any(|c| c[3] > 40);
                    assert!(!below, "{who:?} {t} {s:?}");
                }
            }
        });
    }
}
