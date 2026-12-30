//! Marks around a picture: pieces of a rounded frame that is not there itself. Each side of it is one line from the
//! middle below to the middle above, so that the marks can slide along it.
use crate::color::Color;
use serde::{Deserialize, Serialize};
use std::f32::consts::FRAC_PI_2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Bend {
    #[default]
    Round,
    Slant,
    Square,
}

/// How the frame is made. Everything in device-independent pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// From the middle of one line to that of the other.
    pub side: f32,
    pub radius: f32,
    pub bend: Bend,
    /// How far a mark goes on after the corner.
    pub leg: f32,
    /// The line of a window that is minimised.
    pub line: f32,
}
/// What the marks say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tells {
    /// Nothing is open.
    Nothing,
    Down,
    /// `joined`: the corners below are one line. `full`: also those above. `all`: all the way round.
    Open { joined: bool, full: bool, all: bool },
}
/// One look of the marks on one side; the other side is its reflection. Places are shares of the line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Around {
    pub shape: Shape,
    pub thick: f32,
    pub low: (f32, f32),
    pub high: (f32, f32),
    /// How much of the marks is seen, below and above.
    pub seen: (f32, f32),
    pub col: Color,
}

impl Shape {
    fn round(&self) -> f32 {
        if self.bend == Bend::Square { 0.0 } else { self.radius.clamp(0.0, self.side / 2.0) }
    }
    /// Where the corner below begins and ends, that above, and how long the line is.
    fn stops(&self) -> [f32; 5] {
        let r = self.round();
        let bend = r * if self.bend == Bend::Round { FRAC_PI_2 } else { std::f32::consts::SQRT_2 };
        let a = self.side / 2.0 - r;
        let b = a + bend;
        let c = b + self.side - 2.0 * r;
        [a, b, c, c + bend, c + bend + a]
    }
    /// The line on the right, in a box of `side`.
    pub fn half(&self) -> Vec<(f32, f32)> {
        let (s, r) = (self.side, self.round());
        let mut v = vec![(s / 2.0, s)];
        let mut corner = |x: f32, y: f32, from: f32| {
            // Straight across, or in steps too small to be seen.
            let n = if r == 0.0 {
                0
            } else if self.bend == Bend::Slant {
                1
            } else {
                16
            };
            v.extend((0..=n).map(|i| {
                let t = from - FRAC_PI_2 * i as f32 / n.max(1) as f32;
                (x + r * t.cos(), y + r * t.sin())
            }));
        };
        corner(s - r, s - r, FRAC_PI_2);
        corner(s - r, r, 0.0);
        v.push((s / 2.0, 0.0));
        v
    }
    pub fn marks(&self, tells: Tells, thick: f32, faint: bool, col: Color) -> Around {
        let [a, b, c, d, all] = self.stops();
        // A square corner has no way of its own: its legs make up for it.
        let leg = if self.bend == Bend::Square { self.leg + self.radius } else { self.leg };
        let half = |v: (f32, f32)| ((v.0 / all).clamp(0.0, 1.0), (v.1 / all).clamp(0.0, 1.0));
        let above = (c - leg, d + leg);
        let weak = if faint { 0.35 } else { 0.0 };
        let (low, high, seen) = match tells {
            Tells::Nothing => ((0.0, 0.0), above, (0.0, 0.0)),
            Tells::Down => ((0.0, self.line / 2.0), above, (1.0, 0.0)),
            Tells::Open { all: true, .. } => ((0.0, all / 2.0), (all / 2.0, all), (1.0, 1.0)),
            Tells::Open { joined, full, .. } => {
                let end = |v: (f32, f32)| if joined { (v.0, all) } else { v };
                ((if joined { 0.0 } else { a - leg }, b + leg), if full { end(above) } else { above }, (1.0, if full { 1.0 } else { weak }))
            }
        };
        Around { shape: *self, thick, low: half(low), high: half(high), seen, col }
    }
}

/// The part of a line between two shares of it.
pub fn part(line: &[(f32, f32)], (from, to): (f32, f32)) -> Vec<(f32, f32)> {
    let far = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
    let all: f32 = line.windows(2).map(|w| far(w[0], w[1])).sum();
    let (from, to) = (from * all, to * all);
    let (mut at, mut v) = (0.0, vec![]);
    if to - from <= 0.01 {
        return v;
    }
    for w in line.windows(2) {
        let n = far(w[0], w[1]);
        let on = |x: f32| {
            let t = ((x - at) / n).clamp(0.0, 1.0);
            (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t)
        };
        if n > 0.0 && at + n > from && at < to {
            if v.is_empty() {
                v.push(on(from));
            }
            v.push(on(to));
        }
        at += n;
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    const S: Shape = Shape { side: 30.0, radius: 4.0, bend: Bend::Round, leg: 5.0, line: 12.0 };
    fn near(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 0.1 && (a.1 - b.1).abs() < 0.1
    }
    #[test]
    fn the_line_is_as_long_as_it_says() {
        for bend in [Bend::Round, Bend::Slant, Bend::Square] {
            for radius in [0.0, 4.0, 15.0, 99.0] {
                let s = Shape { bend, radius, ..S };
                let v = s.half();
                let long: f32 = v.windows(2).map(|w| (w[0].0 - w[1].0).hypot(w[0].1 - w[1].1)).sum();
                assert!((long - s.stops()[4]).abs() < 0.1, "{bend:?} {radius}: {long}");
                assert!(near(v[0], (15.0, 30.0)) && near(*v.last().unwrap(), (15.0, 0.0)));
                assert!(v.iter().all(|p| p.0 >= 14.9 && p.0 <= 30.1 && p.1 >= -0.1 && p.1 <= 30.1));
            }
        }
    }
    #[test]
    fn marks_are_where_they_belong() {
        let v = S.half();
        let of = |t| S.marks(t, 2.0, false, Color::WHITE);
        let down = part(&v, of(Tells::Down).low);
        assert!(near(down[0], (15.0, 30.0)) && near(*down.last().unwrap(), (21.0, 30.0)), "half of the line, the other half is on the other side");
        let open = of(Tells::Open { joined: false, full: false, all: false });
        let l = part(&v, open.low);
        assert!(near(l[0], (21.0, 30.0)) && near(*l.last().unwrap(), (30.0, 21.0)), "a leg on both sides of the corner");
        assert_eq!(open.seen, (1.0, 0.0));
        let full = of(Tells::Open { joined: true, full: true, all: false });
        assert_eq!((full.low.0, full.high.1, full.seen), (0.0, 1.0, (1.0, 1.0)));
        assert!(full.low.1 < full.high.0);
        let all = of(Tells::Open { joined: false, full: true, all: true });
        assert_eq!((all.low, all.high), ((0.0, 0.5), (0.5, 1.0)));
        assert!(part(&v, (0.3, 0.3)).is_empty());
        assert_eq!(S.marks(Tells::Open { joined: true, full: false, all: false }, 2.0, true, Color::WHITE).seen, (1.0, 0.35));
    }
}
