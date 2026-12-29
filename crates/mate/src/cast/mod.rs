//! The ten characters: what they look like and how each one moves.
//!
//! Lengths are in units of which a dot of the pixelated ones has four. The middle of the soles is at 0, 0 and `y` counts
//! downwards; on a window its upper edge is at 0, except for the one that sits on it with its legs hanging down.
mod soft;
mod tiles;

use crate::climb::Step;
use crate::coat::{fade, hsl, rgb, white, Col};
use crate::dots::{Dots, AT, NOTE, W, ZED};
use crate::pen::{Fill, Path, Pen, Side, P};
use crate::tell::Tell;
use std::f32::consts::{PI, TAU};

/// A dot in units, and how much larger than theirs the units of the smooth ones are.
pub const DOT: f32 = 4.0;
const Z: f32 = 1.62;
pub const GREEN: Col = rgb(0x30c85e);
pub const RED: Col = rgb(0xf2453d);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Calm,
    Happy,
    Oh,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Face {
    pub mood: Mood,
    pub shut: bool,
    pub look: P,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Pixel,
    Sprout,
    Drop,
    Puff,
    Fold,
    Byte,
    Ember,
    Orbit,
    Inky,
    Shelly,
}
pub const ALL: [Who; 10] = [Who::Pixel, Who::Sprout, Who::Drop, Who::Puff, Who::Fold, Who::Byte, Who::Ember, Who::Orbit, Who::Inky, Who::Shelly];
impl Who {
    pub fn name(self) -> &'static str {
        ["Pixel", "Sprout", "Drop", "Puff", "Fold", "Byte", "Ember", "Orbit", "Inky", "Shelly"][self as usize]
    }
    /// The one of that name, whatever it is written like; Pixel if there is none.
    pub fn named(s: &str) -> Self {
        ALL.into_iter().find(|w| w.name().eq_ignore_ascii_case(s)).unwrap_or(Who::Pixel)
    }
    pub fn dotted(self) -> bool {
        matches!(self, Who::Pixel | Who::Sprout | Who::Byte | Who::Ember)
    }
    /// How high over its feet the hand is that carries it.
    pub fn grip(self) -> f32 {
        [142.0, 174.0, 149.0, 96.0, 110.0, 168.0, 160.0, 110.0, 113.0, 100.0][self as usize]
    }
    /// The middle of it, from its feet.
    pub fn middle(self) -> f32 {
        [72.0, 80.0, 50.0, 78.0, 62.0, 78.0, 66.0, 66.0, 64.0, 50.0][self as usize]
    }
    /// How high it is, with what sticks out of it.
    pub fn top(self) -> f32 {
        [140.0, 190.0, 104.0, 134.0, 160.0, 170.0, 158.0, 112.0, 126.0, 116.0][self as usize]
    }
    /// How fast it goes, against the others.
    pub fn speed(self) -> f32 {
        match self {
            Who::Shelly => 0.3,
            Who::Inky | Who::Sprout => 0.8,
            _ => 1.0,
        }
    }
    /// The lower end of the stick with the note of a missed call, and how long that is.
    pub fn sign(self) -> (f32, f32, f32) {
        [(82.0, -34.0, 112.0), (80.0, 12.0, 110.0), (34.0, -58.0, 70.0), (40.0, -78.0, 70.0), (66.0, -4.0, 150.0), (64.0, -34.0, 140.0), (66.0, -4.0, 130.0), (36.0, -58.0, 80.0), (70.0, -40.0, 98.0), (62.0, -34.0, 100.0)][self as usize]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Idle,
    Walk,
    Sit,
    Climb,
    Dance,
    Click,
    Drag,
    Sleep,
    Wake,
    /// One of its two moments of its own.
    Own(usize),
    /// Sends out the buttons of the menu.
    Opens,
    Tell,
    Note,
    Ring,
    Talk,
    Bye,
}
impl Act {
    /// How long it takes; nothing for what goes on until something else happens.
    pub fn long(self, who: Who) -> Option<f32> {
        Some(match self {
            Act::Click => [1.6, 2.4, 2.2, 2.7, 2.2, 1.8, 1.8, 1.9, 2.4, 2.7][who as usize],
            Act::Wake => 1.9,
            Act::Own(_) => 5.0,
            Act::Climb => 2.8,
            Act::Bye => 1.5,
            _ => return None,
        })
    }
}
/// What it is about just now.
pub struct Cue<'a> {
    /// How long it has been doing this, and a clock that never jumps.
    pub t: f32,
    pub now: f32,
    /// To which side it walks.
    pub dir: f32,
    /// How fast it is carried, to the right and down, from -1 to 1.
    pub v: P,
    /// In a hand, and not just falling.
    pub held: bool,
    /// On a window.
    pub sits: bool,
    pub shut: bool,
    /// Where the mouse is if it is looked at, from -1 to 1.
    pub eyes: Option<P>,
    /// How far something is shown.
    pub k: f32,
    pub tell: &'a Tell,
    pub step: Step,
    /// How high the edge is that Pixel climbs over, in units from its feet.
    pub edge: Option<f32>,
    /// How far it holds up a note.
    pub holds: f32,
    /// How far its headphones for music are on.
    pub wear: f32,
}
impl<'a> Cue<'a> {
    /// Nothing happens.
    pub fn still(tell: &'a Tell) -> Self {
        Cue { t: 0.0, now: 0.0, dir: 1.0, v: (0.0, 0.0), held: false, sits: false, shut: false, eyes: None, k: 1.0, tell, step: Default::default(), edge: None, holds: 0.0, wear: 0.0 }
    }
}
impl Cue<'_> {
    fn look(&self, far: P, usual: P) -> P {
        self.eyes.map_or(usual, |e| (e.0 * far.0, e.1 * far.1))
    }
}

fn si(x: f32) -> f32 {
    x.sin()
}
fn co(x: f32) -> f32 {
    x.cos()
}
fn cl(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}
use crate::climb::ease;
fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}
fn seg(t: f32, a: f32, b: f32) -> f32 {
    ease((t - a) / (b - a))
}
fn fr(x: f32) -> f32 {
    x.rem_euclid(1.0)
}
/// 1 on every beat, with two of them in a second of the dance, and to which side that one goes.
fn beat(t: f32) -> f32 {
    (-fr(t * 2.0) * 5.0).exp()
}
fn side(t: f32) -> f32 {
    if (t * 2.0).floor() as i64 % 2 != 0 { 1.0 } else { -1.0 }
}
fn happy(on: bool) -> Mood {
    if on { Mood::Happy } else { Mood::Calm }
}
/// Rings for a second, and is quiet for half a one.
fn rings(t: f32) -> f32 {
    let q = t % 1.5;
    seg(q, 0.0, 0.08) * (1.0 - seg(q, 0.95, 1.05))
}
fn shakes(t: f32, b: f32) -> f32 {
    si(t * 62.0) * b
}

/// Everything to draw one of them with.
pub struct Art<'a> {
    pub g: &'a mut Pen,
    pub l: &'a mut Dots,
    /// How many pixels a dot has.
    pub dot: f32,
    /// What of the picture a window hides that it is still behind.
    pub cut: Option<[f32; 4]>,
}
impl Art<'_> {
    fn put(&mut self, x: f32, y: f32, flip: bool, f: impl FnOnce(&mut Dots)) {
        self.l.clear();
        f(self.l);
        let (x, y) = self.g.spot(x, y);
        self.g.blocks(&self.l.px, W as u32, x.round() - AT.0 as f32 * self.dot, y.round() - AT.1 as f32 * self.dot, self.dot, flip);
    }
    fn px(&mut self, x: f32, y: f32, f: impl FnOnce(&mut Dots)) {
        self.put(x, y, false, f);
    }
    fn sm(&mut self, x: f32, y: f32, f: impl FnOnce(&mut Self)) {
        self.g.save();
        self.g.mv(x, y);
        self.g.size(Z, Z);
        f(self);
        self.g.restore();
    }
    /// The window it is behind hides what was drawn until now.
    fn win(&mut self) {
        if let Some(c) = self.cut {
            self.g.wipe(c);
        }
    }
    fn shade(&mut self, c: &Cue, x: f32, w: f32, k: f32) {
        if !c.sits {
            self.g.el(x, 2.0, w, 6.0, [0.0, 0.0, 0.0, 0.28 * k]);
        }
    }
    fn zs(&mut self, t: f32, x: f32, y: f32) {
        let r = self.g.p.r;
        for i in 0..3 {
            let q = fr(t / 3.0 + i as f32 / 3.0);
            self.g.a = 1.0 - q;
            self.g.text("z", x + q * 34.0, y - 6.0 - q * 56.0, 16.0 + q * 14.0, r[0], Side::Middle, 600, 60.0);
        }
        self.g.a = 1.0;
    }
    fn notes(&mut self, t: f32, x: f32, y: f32) {
        let c = self.g.p.q[1];
        for i in 0..2 {
            let (q, i) = (fr(t * 0.5 + i as f32 * 0.5), i as f32);
            self.g.a = si(q * PI).max(0.0);
            self.g.text(if i > 0.0 { "♪" } else { "♫" }, (i * 2.0 - 1.0) * x + si(q * TAU) * 6.0, y - 10.0 - q * 60.0, 28.0, c, Side::Middle, 600, 80.0);
        }
        self.g.a = 1.0;
    }
    /// Rings of sound to both sides of a telephone.
    fn waves(&mut self, x: f32, y: f32, r: f32, t: f32, b: f32) {
        let p = self.g.p;
        for i in 0..2 {
            let q = fr(t * 1.7 + i as f32 / 2.0);
            self.g.a = b * (1.0 - q);
            for d in [0.0, PI] {
                self.g.stroke(&Path::new().arc(x, y, r + q * r * 0.55, d - 0.5, d + 0.5), 3.2, if p.dark { p.r[0] } else { p.r[1] });
            }
        }
        self.g.a = 1.0;
    }
    /// Words on a dark pill, `k` of its size.
    fn pill(&mut self, x: f32, y: f32, k: f32, s: &str) {
        if k <= 0.0 {
            return;
        }
        self.g.save();
        self.g.mv(x, y);
        self.g.size(k, k);
        let w = self.g.wide(s, 24.0, 600).max(60.0) + 28.0;
        self.g.flat(&Path::rr(-w / 2.0, -20.0, w, 34.0, 17.0), [0.04, 0.055, 0.11, 0.84]);
        self.g.text(s, 0.0, -3.5, 24.0, white(1.0), Side::Middle, 600, 300.0);
        self.g.restore();
    }
    /// What it tells, on a round face: the hands of a clock, how much there is of something, or the sky.
    fn dial(&mut self, r: f32, t: f32, tell: &Tell) {
        let p = self.g.p;
        self.g.el(0.0, 0.0, r, r, rgb(0xfffdf4));
        if let Some((h, m)) = tell.hands {
            for i in 0..12 {
                let a = i as f32 / 12.0 * TAU;
                let from = if i % 3 == 0 { 0.7 } else { 0.79 };
                self.g.line(&[(si(a) * r * 0.85, -co(a) * r * 0.85), (si(a) * r * from, -co(a) * r * from)], r * 0.06, p.q[3]);
            }
            for (a, l, w) in [(h, 0.45, 0.12), (m, 0.68, 0.09)] {
                let a = a * TAU;
                self.g.line(&[(0.0, 0.0), (si(a) * r * l, -co(a) * r * l)], r * w, rgb(0x10182e));
            }
        } else if let Some(k) = tell.part {
            self.g.stroke(&Path::ring(0.0, 0.0, r * 0.7), r * 0.2, fade(p.q[3], 0.2));
            if k > 0.01 {
                self.g.stroke(&Path::new().arc(0.0, 0.0, r * 0.7, -PI / 2.0, -PI / 2.0 + TAU * k.min(0.999)), r * 0.2, if k < 0.2 { RED } else { p.q[2] });
            }
        } else {
            self.sky(r * 0.72, t, tell);
        }
    }
    /// The weather as a picture that is about `r` large to every side.
    fn sky(&mut self, r: f32, t: f32, tell: &Tell) {
        use crate::tell::Sky;
        self.g.save();
        self.g.size(r / 20.0, r / 20.0);
        let sun = if tell.night { rgb(0x9fb2e8) } else { rgb(0xffb52e) };
        if matches!(tell.sky, Sky::Clear | Sky::Partly) {
            let (x, y, s) = if tell.sky == Sky::Clear { (0.0, 0.0, 9.0) } else { (-6.0, -5.0, 7.0) };
            self.g.el(x, y, s, s, sun);
            if tell.night {
                self.g.el(x + s * 0.5, y - s * 0.35, s * 0.8, s * 0.8, rgb(0xfffdf4));
            } else {
                for i in 0..8 {
                    let a = i as f32 * PI / 4.0 + t * 0.4;
                    self.g.line(&[(x + co(a) * s * 1.4, y + si(a) * s * 1.4), (x + co(a) * s * 1.9, y + si(a) * s * 1.9)], 2.4, sun);
                }
            }
        }
        if tell.sky != Sky::Clear {
            let c = rgb(if matches!(tell.sky, Sky::Rain | Sky::Storm) { 0x7d8db0 } else { 0xa9b8d6 });
            for (x, y, s) in [(-8.0, 2.0, 7.0), (1.0, -3.0, 9.5), (10.0, 2.5, 6.5)] {
                self.g.el(x, y, s, s, c);
            }
            self.g.flat(&Path::rr(-14.0, 1.0, 30.0, 8.5, 4.0), c);
        }
        for i in 0..3 {
            let (x, q) = (-7.0 + i as f32 * 8.0, fr(t * 0.9 + i as f32 * 0.37));
            match tell.sky {
                Sky::Rain => self.g.line(&[(x, 11.0 + q * 6.0), (x - 1.5, 15.0 + q * 6.0)], 2.2, rgb(0x3f8cf0)),
                Sky::Snow => self.g.el(x, 12.0 + q * 7.0, 1.9, 1.9, rgb(0x86b6f2)),
                Sky::Fog => self.g.line(&[(-12.0 + i as f32 * 2.0, 12.0 + i as f32 * 3.4), (12.0 - i as f32 * 2.0, 12.0 + i as f32 * 3.4)], 1.8, rgb(0xa9b8d6)),
                Sky::Storm if i == 0 => self.g.poly(&[(2.0, 7.0), (-4.0, 15.0), (0.0, 15.0), (-2.0, 21.0), (6.0, 12.0), (2.0, 12.0), (5.0, 7.0)], rgb(0xffb52e)),
                _ => (),
            }
        }
        self.g.restore();
    }
    /// A receiver, as it is on the buttons of a call.
    pub fn handset(&mut self, x: f32, y: f32, s: f32, r: f32, c: Col) {
        self.g.save();
        self.g.mv(x, y);
        self.g.turn(r);
        self.g.size(s, s);
        self.g.cut(&Path::new().arc(0.0, 11.0, 14.0, PI * 1.2, PI * 1.8), 6.0, c);
        for d in [-1.0, 1.0] {
            self.g.save();
            self.g.mv(d * 11.5, 4.0);
            self.g.turn(d * 0.28);
            self.g.flat(&Path::rr(-4.8, -5.0, 9.6, 10.0, 3.0), c);
            self.g.restore();
        }
        self.g.restore();
    }
    pub fn star(&mut self, x: f32, y: f32, r: f32, c: Col) {
        let p: Vec<P> = (0..8).map(|i| (i as f32 * PI / 4.0, if i % 2 == 1 { r * 0.35 } else { r })).map(|(a, k)| (x + si(a) * k, y - co(a) * k)).collect();
        self.g.flat(&Path::of(&p).z(), c);
    }
    /// The light a fire gives.
    fn glow(&mut self, x: f32, y: f32, r: f32, a: f32) {
        let c = self.g.p.r[1];
        self.g.fill(&Path::ring(x, y, r), Fill::Round { from: (x, y), at: (x, y), r, to: &[(0.0, fade(c, a)), (1.0, fade(c, 0.0))] });
    }

    pub fn does(&mut self, who: Who, act: Act, c: &Cue) {
        // On the phone it wears another pair; only Pixel takes the same.
        self.l.wear = match act {
            Act::Talk => if who == Who::Pixel { c.wear.max(c.k) } else { 0.0 },
            _ => c.wear,
        };
        match who {
            Who::Pixel => tiles::pixel(self, act, c),
            Who::Sprout => tiles::sprout(self, act, c),
            Who::Byte => tiles::byte(self, act, c),
            Who::Ember => tiles::ember(self, act, c),
            Who::Drop => soft::drop(self, act, c),
            Who::Puff => soft::puff(self, act, c),
            Who::Fold => soft::fold(self, act, c),
            Who::Orbit => soft::orbit(self, act, c),
            Who::Inky => soft::inky(self, act, c),
            Who::Shelly => soft::shelly(self, act, c),
        }
    }
}
/// Letters z made of dots, rising.
fn zeds(l: &mut Dots, t: f32, x: f32, y: f32) {
    for i in 0..3 {
        let q = fr(t / 3.0 + i as f32 / 3.0);
        l.stamp(x + q * 13.0, y - q * 22.0, &ZED, l.p.r[if q < 0.7 { 0 } else { 3 }]);
    }
}
fn tunes(l: &mut Dots, t: f32, x: f32, y: f32) {
    for i in 0..2 {
        let q = fr(t * 0.6 + i as f32 * 0.5);
        l.stamp((i as f32 * 2.0 - 1.0) * x - 2.0 + si(q * TAU) * 3.0, y - q * 20.0, &NOTE, l.p.q[i]);
    }
}
/// Little lights in the dark of a night sky.
fn twinkle(a: &mut Art, t: f32, at: &[P], r: f32) {
    let c = a.g.p.q[0];
    for (i, s) in at.iter().enumerate() {
        a.g.a = 0.35 + 0.65 * si(t * 1.4 + i as f32 * 1.7).abs();
        a.star(s.0, s.1, r, c);
    }
    a.g.a = 1.0;
}
fn gray(h: f32, s: f32, l: f32) -> Col {
    hsl(h, s, l)
}
