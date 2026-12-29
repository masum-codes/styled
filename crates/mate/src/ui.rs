//! What appears around a character: the round menu, cards with messages, the buttons of a call and the note about a missed one.
use crate::cast::{Art, Who, GREEN, RED};
use crate::climb::ease;
use crate::coat::{fade, rgb, white, Col};
use crate::pen::{Fill, Path, Side, P};
use std::f32::consts::{PI, TAU};

/// How large a button of the menu is, and how far from the middle at least.
pub const ROUND: f32 = 26.0;
const NEAR: f32 = 164.0;
/// From a button to the end of the screen.
const EDGE: f32 = ROUND + 8.0;
pub const KEY: f32 = 31.0;

/// The buttons all around, or on a part of the way where the screen ends. `y` is the middle of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub y: f32,
    pub r: f32,
    from: f32,
    step: f32,
}
impl Ring {
    /// For `n` buttons around `y`, with so much room to the left, above, to the right and below.
    pub fn new(n: usize, y: f32, room: [f32; 4]) -> Self {
        let turn = TAU / n as f32;
        let gaps = (n - 1).max(1) as f32;
        let mut last = Ring { y, r: NEAR, from: -PI / 2.0, step: turn };
        for r in (0..24).map(|i| NEAR + i as f32 * 8.0) {
            let fits = |i: usize| {
                let a = (i % 360) as f32 * PI / 180.0;
                let (x, y) = (a.cos() * r, y + a.sin() * r);
                x - EDGE > -room[0] && x + EDGE < room[2] && y - EDGE > -room[1] && y + EDGE < room[3]
            };
            if (0..360).all(fits) {
                return Ring { y, r, from: -PI / 2.0, step: turn };
            }
            // The longest part of it that is on the screen.
            let (mut best, mut now) = ((0, 0), 0);
            for i in 0..720 {
                now = if fits(i) { (now + 1).min(360) } else { 0 };
                if now > best.1 {
                    best = (i + 1 - now, now);
                }
            }
            if best.1 < 30 {
                continue;
            }
            let (start, long) = (best.0 as f32 * PI / 180.0, (best.1 - 1) as f32 * PI / 180.0);
            let step = (long / gaps).min(turn);
            last = Ring { y, r, from: start + long / 2.0 - step * gaps / 2.0, step };
            if 2.0 * r * (step / 2.0).sin() >= ROUND * 2.0 + 8.0 {
                break;
            }
        }
        last
    }
    fn angle(&self, i: usize) -> f32 {
        self.from + self.step * i as f32
    }
    pub fn at(&self, i: usize) -> P {
        let a = self.angle(i);
        (a.cos() * self.r, self.y + a.sin() * self.r)
    }
}
/// How the buttons come, for each in another way: how far out, turned by how much, and how wide and high.
fn comes(who: Who, k: f32, i: usize) -> (f32, f32, f32, f32) {
    let mix = |a: f32, b: f32| a + (b - a) * k;
    match who {
        Who::Pixel => (k, 0.0, 1.0, 1.0),
        Who::Sprout => (1.0, 0.0, k, k),
        Who::Drop => (k, 0.0, k, k),
        Who::Puff => (1.0, 0.0, mix(1.8, 1.0), mix(1.8, 1.0)),
        Who::Fold => (1.0, 0.0, k, 1.0),
        Who::Byte => (1.0, 0.0, 1.0, k),
        Who::Ember => (k, -0.25 * (1.0 - k), 1.0, 1.0),
        Who::Orbit => (mix(0.45, 1.0), -(1.0 - k) * 4.0, 1.0, 1.0),
        Who::Inky => (k, 0.0, mix(0.6, 1.0), 1.0),
        Who::Shelly => (1.0, -(1.0 - k) * (1.2 + i as f32 * 0.0), k, k),
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Icon {
    Time,
    Weather,
    Battery,
    Timer,
    Dance,
    Trick,
    Nap,
    Change,
    Stop,
    Words(String),
}
#[derive(Clone, Debug, Default)]
pub struct Card {
    pub from: String,
    pub title: String,
    pub body: String,
}
fn first(s: &str) -> String {
    s.chars().find(|c| c.is_alphanumeric()).map_or("•".into(), |c| c.to_uppercase().collect())
}
const PANE: Col = [20.0 / 255.0, 26.0 / 255.0, 46.0 / 255.0, 0.94];

impl Art<'_> {
    fn icon(&mut self, n: &Icon, c: Col) {
        let g = &mut *self.g;
        let w = 2.6;
        match n {
            Icon::Time => {
                g.stroke(&Path::ring(0.0, 0.0, 10.0), w, c);
                g.line(&[(0.0, -6.0), (0.0, 0.0), (4.5, 3.0)], w, c);
            }
            Icon::Weather => {
                g.stroke(&Path::ring(-3.0, -4.0, 4.6), w, c);
                for i in 4..8 {
                    let (s, k) = (i as f32 * PI / 4.0 - 0.2).sin_cos();
                    g.line(&[(-3.0 + k * 7.5, -4.0 + s * 7.5), (-3.0 + k * 9.6, -4.0 + s * 9.6)], w, c);
                }
                g.flat(&Path::new().arc(0.0, 7.0, 4.0, PI / 2.0, PI * 1.4).arc(5.0, 4.0, 5.0, PI * 1.1, PI * 1.9).arc(9.0, 7.5, 3.5, -PI / 2.0, PI / 2.0).z(), c);
            }
            Icon::Battery => {
                g.stroke(&Path::rr(-11.0, -6.0, 19.0, 12.0, 3.0), w, c);
                g.flat(&Path::rr(-8.0, -3.0, 10.0, 6.0, 0.0), c);
                g.line(&[(11.0, -2.0), (11.0, 2.0)], w, c);
            }
            Icon::Timer => {
                g.line(&[(-7.0, -10.0), (7.0, -10.0)], w, c);
                g.line(&[(-7.0, 10.0), (7.0, 10.0)], w, c);
                g.line(&[(-5.0, -10.0), (-5.0, -6.0), (5.0, 6.0), (5.0, 10.0)], w, c);
                g.line(&[(5.0, -10.0), (5.0, -6.0), (-5.0, 6.0), (-5.0, 10.0)], w, c);
            }
            Icon::Dance => {
                g.line(&[(-4.0, 7.0), (-4.0, -8.0), (8.0, -10.0), (8.0, 5.0)], w, c);
                g.el(-7.0, 7.0, 3.4, 2.8, c);
                g.el(5.0, 5.0, 3.4, 2.8, c);
            }
            Icon::Trick => self.star(0.0, 0.0, 12.0, c),
            Icon::Nap => {
                // The rim of the moon, and back along the shadow in it.
                g.flat(&Path::new().arc(0.0, 0.0, 9.5, PI * 0.1, PI * 1.4).arc(5.0, -4.0, 8.2, PI * 1.2, PI * 0.65).z(), c);
            }
            Icon::Change => {
                g.line(&[(-9.0, -4.0), (8.0, -4.0), (4.0, -8.0)], w, c);
                g.line(&[(9.0, 4.0), (-8.0, 4.0), (-4.0, 8.0)], w, c);
            }
            Icon::Stop => {
                g.line(&[(-6.0, -6.0), (6.0, 6.0)], w, c);
                g.line(&[(6.0, -6.0), (-6.0, 6.0)], w, c);
            }
            Icon::Words(s) => g.text(s, 0.0, 0.0, 19.0, c, Side::Middle, 700, 60.0),
        }
    }
    /// `t` seconds after it was opened, and `shut` of the way closed again; the mouse is on the button `on`.
    pub fn menu(&mut self, who: Who, ring: &Ring, all: &[(Icon, String)], t: f32, shut: f32, on: Option<usize>) {
        let v = 1.0 - shut;
        if t <= 0.0 || v <= 0.0 {
            return;
        }
        let p = self.g.p;
        let k = ease(t / 0.4);
        let end = ring.step * (all.len().max(1) - 1) as f32;
        let whole = end + ring.step > TAU - 0.01;
        let to = if whole { TAU } else { end };
        self.g.save();
        self.g.mv(0.0, ring.y);
        self.g.a = k * v;
        self.g.stroke(&Path::new().arc(0.0, 0.0, ring.r, ring.from, ring.from + (to * k).max(0.01)), 66.0, [0.08, 0.1, 0.18, 0.34]);
        if whole {
            for d in [-33.0, 33.0] {
                self.g.stroke(&Path::ring(0.0, 0.0, ring.r + d), 1.3, white(0.28));
            }
        }
        for (i, (icon, _)) in all.iter().enumerate() {
            let k = ease((t - 0.05 - i as f32 * 0.055) / 0.42) * v;
            if k <= 0.0 {
                continue;
            }
            let ((far, turned, sx, sy), here) = (comes(who, k, i), on == Some(i));
            let (s, c) = (ring.angle(i) + turned).sin_cos();
            let big = if here { 1.14 } else { 1.0 };
            self.g.save();
            self.g.a = (k * 1.4).min(1.0) * v;
            self.g.mv(c * ring.r * far, s * ring.r * far);
            self.g.size(sx * big, sy * big);
            let (a, b) = if here { (p.q[1], p.q[3]) } else if p.dark { (p.r[1], p.r[3]) } else { (p.r[0], p.r[2]) };
            let disc = Path::ring(0.0, 0.0, ROUND);
            self.g.fill(&disc, Fill::Line((-ROUND, -ROUND), (ROUND, ROUND), &[(0.0, a), (1.0, b)]));
            self.g.stroke(&disc, 1.4, white(0.7));
            self.g.size(1.12, 1.12);
            self.icon(icon, if here { white(1.0) } else { p.ink });
            self.g.restore();
        }
        self.g.restore();
        if let Some((i, (_, name))) = on.and_then(|i| all.get(i).map(|a| (i, a))).filter(|a| !a.1 .1.is_empty()) {
            // Towards the middle, where there is room for certain.
            let a = ring.angle(i);
            let (s, c) = a.sin_cos();
            let far = ring.r - ROUND - 20.0;
            let w = self.g.wide(name, 17.0, 600) + 22.0;
            let (x, y) = (c * (far - w * 0.36 * c.abs()), ring.y + s * far);
            self.g.a = v;
            self.g.flat(&Path::rr(x - w / 2.0, y - 14.0, w, 28.0, 14.0), PANE);
            self.g.text(name, x, y, 17.0, white(1.0), Side::Middle, 600, 300.0);
            self.g.a = 1.0;
        }
    }
    fn pane(&mut self, w: f32, h: f32, r: f32, letter: &str, round: bool) {
        let p = self.g.p;
        let sheet = Path::rr(-w / 2.0, -h / 2.0, w, h, r);
        self.g.flat(&sheet, PANE);
        self.g.stroke(&sheet, 1.4, white(0.3));
        let x = -w / 2.0 + 36.0;
        let badge = if round { Path::ring(x, 0.0, 24.0) } else { Path::rr(x - 23.0, -23.0, 46.0, 46.0, 12.0) };
        self.g.fill(&badge, Fill::Line((x - 23.0, -23.0), (x + 23.0, 23.0), &[(0.0, p.r[1]), (1.0, p.q[2])]));
        self.g.text(letter, x, 0.0, 25.0, if p.dark { white(1.0) } else { p.ink }, Side::Middle, 700, 50.0);
    }
    /// A message, `k` of the way out of its hands.
    pub fn card(&mut self, x: f32, y: f32, k: f32, c: &Card) {
        if k <= 0.0 {
            return;
        }
        let k = ease(k);
        self.g.save();
        self.g.a = (k * 1.5).min(1.0);
        self.g.mv(x * k, y + (1.0 - k) * 130.0);
        self.g.size(k, k);
        self.pane(CARD, 74.0, 18.0, &first(if c.from.is_empty() { &c.title } else { &c.from }), false);
        let (x, wide) = (-CARD / 2.0 + 70.0, CARD - 84.0);
        let line = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        if c.body.is_empty() {
            self.g.text(&line(&c.title), x, 0.0, 19.0, white(1.0), Side::Left, 600, wide);
        } else {
            self.g.text(&line(&c.title), x, -12.0, 19.0, white(1.0), Side::Left, 600, wide);
            self.g.text(&line(&c.body), x, 13.0, 17.0, white(0.8), Side::Left, 400, wide);
        }
        self.g.restore();
    }
    /// Who is calling, and how long one has talked.
    pub fn caller(&mut self, x: f32, y: f32, k: f32, who: &str, says: &str, talks: bool) {
        if k <= 0.0 {
            return;
        }
        let k = ease(k);
        self.g.save();
        self.g.a = k;
        self.g.mv(x, y + (1.0 - k) * 40.0);
        self.g.size(k, k);
        self.pane(260.0, 74.0, 37.0, &first(who), true);
        self.g.text(who, -60.0, -12.0, 21.0, white(1.0), Side::Left, 600, 172.0);
        self.g.text(says, -60.0, 14.0, 18.0, if talks { rgb(0x7df0a2) } else { white(0.8) }, Side::Left, 400, 172.0);
        self.g.restore();
    }
    /// A button of a call: the green one takes it, the red one ends it.
    pub fn key(&mut self, at: P, k: f32, takes: bool, on: bool, rings: Option<f32>) {
        if k <= 0.0 {
            return;
        }
        let c = if takes { GREEN } else { RED };
        self.g.save();
        self.g.a = k;
        self.g.mv(at.0 * (0.45 + 0.55 * k), at.1);
        if let Some(t) = rings {
            let q = (t * 1.1).rem_euclid(1.0);
            self.g.el(0.0, 0.0, KEY + q * 15.0, KEY + q * 15.0, fade(c, (1.0 - q) * 0.5));
        }
        let big = if on { 1.14 } else { 1.0 };
        self.g.size(big, big);
        let (a, b) = if takes { (0x5fe389, 0x1da848) } else { (0xff7a70, 0xd92c2a) };
        let disc = Path::ring(0.0, 0.0, KEY);
        self.g.fill(&disc, Fill::Line((-22.0, -26.0), (22.0, 26.0), &[(0.0, rgb(a)), (1.0, rgb(b))]));
        self.g.stroke(&disc, 1.5, white(0.7));
        self.handset(0.0, if takes { 0.0 } else { -3.0 }, 1.1, if takes { -PI * 0.75 } else { 0.0 }, white(1.0));
        self.g.restore();
    }
    /// A note on a stick that somebody called.
    pub fn missed(&mut self, who: Who, k: f32, t: f32, what: &str, name: &str) {
        if k <= 0.0 {
            return;
        }
        let (p, (x, y, long), k) = (self.g.p, who.sign(), ease(k));
        self.g.save();
        self.g.mv(x, y + 26.0);
        self.g.turn((t * 2.4).sin() * 0.05 + (1.0 - k) * 0.5);
        self.g.size(k, k);
        self.g.line(&[(0.0, 0.0), (0.0, -long)], 7.0, if p.dark { p.r[3] } else { rgb(0xd9b98c) });
        self.g.mv(0.0, 64.0 - long);
        let sheet = Path::rr(-66.0, -124.0, 132.0, 66.0, 14.0);
        self.g.flat(&sheet, rgb(0xfffdf6));
        self.g.stroke(&sheet, 2.5, p.q[3]);
        self.g.el(-42.0, -91.0, 17.0, 17.0, RED);
        self.handset(-42.0, -93.0, 0.62, 0.0, white(1.0));
        self.g.text(what, -18.0, -102.0, 18.0, rgb(0x1a2340), Side::Left, 700, 80.0);
        self.g.text(name, -18.0, -80.0, 17.0, rgb(0x4a5678), Side::Left, 400, 80.0);
        self.g.restore();
    }
    /// Little clouds, behind which one becomes another; `k` from 0 to 1.
    pub fn poof(&mut self, k: f32, y: f32) {
        if !(0.0..1.0).contains(&k) {
            return;
        }
        let p = self.g.p;
        for i in 0..14 {
            let (s, c) = (i as f32 * 2.399 + k).sin_cos();
            let far = (0.35 + (i % 5) as f32 * 0.17) * (30.0 + 95.0 * ease(k * 1.4));
            let r = (22.0 + (i % 4) as f32 * 7.0) * (PI * (k * 0.86 + 0.14)).sin().max(0.0) * 1.2;
            self.g.el(c * far, y + s * far * 0.85, r, r, if i % 3 == 0 { p.r[0] } else if i % 3 == 1 { white(0.96) } else { p.q[0] });
        }
        for i in 0..6 {
            let (s, c) = (i as f32 / 6.0 * TAU + 0.4).sin_cos();
            self.g.a = 1.0 - k;
            self.star(c * (40.0 + 110.0 * k), y + s * (40.0 + 100.0 * k), 9.0, p.q[1]);
        }
        self.g.a = 1.0;
    }
}
pub const CARD: f32 = 290.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_is_all_on_the_screen() {
        const FAR: f32 = 900.0;
        for n in [7, 8] {
            // In the open, on the ground, at the sides, under the top, and in every corner.
            for room in [[FAR; 4], [FAR, FAR, FAR, 0.0], [30.0, FAR, FAR, 0.0], [FAR, FAR, 30.0, 0.0], [30.0, FAR, FAR, FAR], [FAR, 190.0, FAR, FAR], [FAR, 190.0, 40.0, FAR], [60.0, 190.0, FAR, FAR]] {
                let r = Ring::new(n, -72.0, room);
                let at: Vec<P> = (0..n).map(|i| r.at(i)).collect();
                for (i, a) in at.iter().enumerate() {
                    assert!(a.0 - ROUND > -room[0] && a.0 + ROUND < room[2] && a.1 - ROUND > -room[1] && a.1 + ROUND < room[3], "{room:?} {r:?} {a:?}");
                    assert!((a.0.hypot(a.1 + 72.0)) >= NEAR - 0.1);
                    assert!(at[..i].iter().all(|b| (a.0 - b.0).hypot(a.1 - b.1) > ROUND * 2.0), "{room:?} {r:?}");
                }
            }
        }
        assert_eq!(Ring::new(8, -72.0, [FAR; 4]).r, NEAR);
    }
}
