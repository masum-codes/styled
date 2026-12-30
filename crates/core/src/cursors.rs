//! The cursors of Styled, drawn as glass in its own style. Everything is on a square of 32 units. A shape is known by
//! how far a point is from its edge; the body, the edge that catches the light and the glow within follow from that.
use crate::color::{rgb, Color, Finish};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Normal,
    Link,
    Text,
    Loading,
    Working,
    Help,
    No,
    Move,
    Across,
    UpDown,
    Corner,
    OtherCorner,
    Precision,
    Pen,
    Alternate,
    Place,
    Person,
    /// While something is dragged. Windows has none of these: it takes the place of the arrow for that long.
    Grab,
}
impl Role {
    pub const ALL: [Role; 18] = [
        Role::Normal,
        Role::Link,
        Role::Text,
        Role::Loading,
        Role::Working,
        Role::Help,
        Role::No,
        Role::Move,
        Role::Across,
        Role::UpDown,
        Role::Corner,
        Role::OtherCorner,
        Role::Precision,
        Role::Pen,
        Role::Alternate,
        Role::Place,
        Role::Person,
        Role::Grab,
    ];
    /// How many pictures a moving one has, and how long each is seen, in sixtieths of a second.
    pub fn frames(self) -> (usize, u32) {
        match self {
            Role::Loading => (36, 2),
            // One after another as long as the light takes through the arrow.
            Role::Normal | Role::Help => (40, 3),
            Role::Working => (36, 2),
            Role::Link | Role::Pen | Role::Move | Role::Across | Role::UpDown | Role::Corner | Role::OtherCorner | Role::Alternate => (24, 3),
            _ => (16, 6),
        }
    }
    /// The point that points, in units.
    pub fn tip(self) -> (f32, f32) {
        match self {
            Role::Normal | Role::Working | Role::Help => (5.0, 4.4),
            Role::Link | Role::Place | Role::Person => (12.6, 5.0),
            Role::Pen => (5.2, 5.0),
            Role::Alternate => (16.0, 4.8),
            Role::Grab => (15.4, 16.0),
            _ => (16.0, 16.0),
        }
    }
}

/// What decides how they look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub finish: Finish,
    pub dark: bool,
    pub accent: Color,
    pub tail: bool,
    /// The line around it and the edge that catches the light.
    pub border: bool,
    /// What is behind shines through the glass.
    pub clear: bool,
}

type P = (f32, f32);

/// What each style makes of the glass.
struct Glass {
    body: (Color, Color),
    rim: Color,
    accent: Color,
    /// How little is seen through it.
    solid: f32,
    sheen: f32,
    /// The thin line around it that keeps it apart from what is behind, its strength and its outer end.
    line: Color,
    line_a: f32,
    line_w: f32,
    /// The edge that catches the light: how wide, its two colours, how strong at the corners and between them.
    edge_w: f32,
    edge: (Color, Color),
    lit: (f32, f32),
    inner: f32,
    wash: f32,
    glow: Option<Color>,
    shadow: f32,
}
impl Glass {
    fn new(l: &Look) -> Glass {
        use Finish::*;
        let (d, ac, f) = (l.dark, l.accent.alpha(1.0), l.finish);
        let (h, s, _) = ac.hsl();
        let h = if s < 0.01 { 220.0 } else { h };
        // Some have colours of their own.
        let hues = f.hues();
        let white = Color::WHITE;
        let hsl = Color::from_hsl;
        let by = |a: u32, b: u32| rgb(if d { a } else { b });
        let flat = matches!(f, Minimal | Contrast);
        let own = if d { (hsl(h, 0.24, 0.26), hsl(h, 0.28, 0.065)) } else { (white, hsl(h, 0.42, 0.90)) };
        let body = match f {
            FluentGlass => (by(0x4a4a4a, 0xfdfdfd), by(0x1e1e1e, 0xe3e3e3)),
            IosGlass => (by(0x55555c, 0xffffff), by(0x1c1c20, 0xe6e6ec)),
            Flipside => (by(0x4c4f56, 0xfafafc), by(0x1f2126, 0xe4e5ea)),
            Frosted => (own.0.mix(white, if d { 0.3 } else { 0.5 }), own.1.mix(white, if d { 0.22 } else { 0.4 })),
            Mica if d => (hsl(h, 0.3, 0.2), hsl(h, 0.32, 0.12)),
            Mica => (hsl(h, 0.42, 0.95), hsl(h, 0.42, 0.86)),
            Neon => (hsl(h, 0.5, if d { 0.14 } else { 0.98 }), hsl(h, 0.5, if d { 0.05 } else { 0.93 })),
            Minimal => (by(0x0e0e10, 0xfdfdfd), by(0x0e0e10, 0xfdfdfd)),
            Contrast => (by(0, 0xffffff), by(0, 0xffffff)),
            Terminal => (hsl(140.0, 0.35, if d { 0.09 } else { 0.97 }), hsl(150.0, 0.4, if d { 0.03 } else { 0.9 })),
            _ => match hues {
                Some((from, to, vivid)) if d => (hsl(from, vivid, 0.34), hsl(to, vivid, 0.10)),
                Some((from, to, vivid)) => (hsl(from, vivid, 0.97), hsl(to, vivid, 0.86)),
                None => own,
            },
        };
        let see = match f {
            Smooth | Neon => 0.5,
            Aero => 0.42,
            Ruby | Sakura | Lagoon => 0.6,
            Ivory => 0.72,
            Terminal => 0.8,
            FluentGlass => 0.62,
            LiquidGlass => 0.2,
            IosGlass => 0.42,
            Flipside => 0.5,
            Frosted => 0.66,
            Mica => 0.86,
            Minimal | Contrast => 1.0,
        };
        let other = hsl(h + 70.0, 0.85, if d { 0.66 } else { 0.5 });
        let g = Glass {
            body,
            rim: match f {
                Neon => ac,
                Contrast => by(0xffffff, 0),
                _ => by(0xffffff, 0x171b2a),
            },
            accent: ac,
            solid: if d { see } else { (see + 0.06f32).min(1.0) },
            sheen: match f {
                FluentGlass => 0.3,
                LiquidGlass => 0.95,
                Aero => 0.85,
                IosGlass => 0.7,
                Flipside => 0.45,
                Terminal => 0.0,
                Frosted => 0.25,
                Neon => 0.2,
                Mica | Minimal | Contrast => 0.0,
                Smooth | Ruby | Sakura | Lagoon | Ivory => 0.5,
            },
            line: match f {
                Contrast => by(0xffffff, 0),
                // White around dark ones and dark around white ones: seen on everything.
                _ => by(0xffffff, 0x1a2036),
            },
            line_a: match f {
                Contrast => 1.0,
                _ => if d { 0.9 } else { 0.82 },
            },
            line_w: if f == Contrast { 1.25 } else { 0.75 },
            edge_w: if f == LiquidGlass { 0.5 } else { 0.35 },
            edge: match f {
                Neon => (ac, other),
                Terminal => (ac, ac),
                Ivory => (ac.mix(white, 0.35), ac),
                _ if flat => body,
                _ => (white, white),
            },
            lit: match f {
                Neon => (1.0, 1.0),
                Mica => (0.7, 0.3),
                Frosted => (0.8, 0.3),
                _ if flat => (1.0, 1.0),
                _ => (1.0, 0.3),
            },
            inner: match f {
                LiquidGlass => 0.95,
                Mica => 0.3,
                _ if flat => 0.0,
                _ => 0.7,
            },
            wash: match f {
                Mica => 0.12,
                Frosted => 0.3,
                LiquidGlass => 0.62,
                Aero => 0.6,
                Terminal => 0.1,
                _ if flat => 0.0,
                _ => 0.46,
            },
            glow: (f == Neon).then_some(ac),
            shadow: if flat { 0.0 } else if f == Neon { 0.9 } else { 0.3 },
        };
        let g = if l.border { g } else { g.bare(flat) };
        if l.clear { g } else { Glass { solid: 1.0, ..g } }
    }
    /// Without a border. There is a little more of the rest then, so that it is not lost on something of its colour.
    fn bare(mut self, flat: bool) -> Glass {
        (self.line_a, self.lit) = (0.0, (0.0, 0.0));
        if flat {
            // A plain one has nothing else: a soft light around it.
            (self.glow, self.shadow) = (Some(self.rim), 0.6);
        } else {
            self.solid = self.solid.max(0.45);
            self.inner = self.inner.max(0.85);
            self.shadow = self.shadow.max(0.42);
        }
        self
    }
    fn bordered(&self) -> bool {
        self.lit.0 > 0.0
    }
}

/// A gradient along a line, or one colour.
#[derive(Clone)]
struct Paint {
    from: P,
    to: P,
    stops: Vec<(f32, Color)>,
}
impl Paint {
    fn one(c: Color) -> Paint {
        Paint { from: (0.0, 0.0), to: (1.0, 0.0), stops: vec![(0.0, c)] }
    }
    fn at(&self, p: P) -> Color {
        let (dx, dy) = (self.to.0 - self.from.0, self.to.1 - self.from.1);
        let t = ((p.0 - self.from.0) * dx + (p.1 - self.from.1) * dy) / (dx * dx + dy * dy);
        let s = &self.stops;
        if t <= s[0].0 {
            return s[0].1;
        }
        for w in s.windows(2) {
            if t < w[1].0 {
                let k = (t - w[0].0) / (w[1].0 - w[0].0);
                return mix(w[0].1, w[1].1, k);
            }
        }
        s[s.len() - 1].1
    }
}
fn mix(a: Color, b: Color, t: f32) -> Color {
    let m = |a: f32, b: f32| a + (b - a) * t;
    Color { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: m(a.a, b.a) }
}

/// A line through points or an area within them, as thick as twice `r`.
#[derive(Clone)]
struct Shape {
    pts: Vec<P>,
    area: bool,
    r: f32,
}
impl Shape {
    /// How far the point is outside; less than nothing within.
    fn far(&self, p: P) -> f32 {
        let n = self.pts.len();
        let mut least = f32::MAX;
        let mut within = false;
        let ends = if self.area { n } else { n.max(2) - 1 };
        for i in 0..ends {
            let (a, b) = (self.pts[i], self.pts[(i + 1) % n]);
            let (ex, ey, wx, wy) = (b.0 - a.0, b.1 - a.1, p.0 - a.0, p.1 - a.1);
            let l = ex * ex + ey * ey;
            let t = if l > 0.0 { ((wx * ex + wy * ey) / l).clamp(0.0, 1.0) } else { 0.0 };
            let (x, y) = (wx - ex * t, wy - ey * t);
            least = least.min(x * x + y * y);
            if self.area && (a.1 > p.1) != (b.1 > p.1) && p.0 < ex * (p.1 - a.1) / ey + a.0 {
                within = !within;
            }
        }
        (if within { -least.sqrt() } else { least.sqrt() }) - self.r
    }
}
/// The points of a path as pictures write them: M, L, H, V, Q and Z.
fn points(d: &str) -> Vec<P> {
    let mut v: Vec<P> = vec![];
    let mut words = d.split_whitespace().peekable();
    let mut cmd = 'M';
    while let Some(w) = words.peek() {
        if w.chars().all(char::is_alphabetic) {
            cmd = w.chars().next().unwrap_or('M');
            words.next();
            continue;
        }
        let mut num = || words.next().and_then(|w| w.parse::<f32>().ok()).unwrap_or(0.0);
        let last = v.last().copied().unwrap_or_default();
        match cmd {
            'H' => v.push((num(), last.1)),
            'V' => v.push((last.0, num())),
            'Q' => {
                let (c, e) = ((num(), num()), (num(), num()));
                for i in 1..=6 {
                    let t = i as f32 / 6.0;
                    let q = |a: f32, b: f32, c: f32| (1.0 - t) * (1.0 - t) * a + 2.0 * t * (1.0 - t) * b + t * t * c;
                    v.push((q(last.0, c.0, e.0), q(last.1, c.1, e.1)));
                }
            }
            _ => v.push((num(), num())),
        }
    }
    v
}
fn line(d: &str, wide: f32) -> Shape {
    Shape { pts: points(d), area: false, r: wide / 2.0 }
}
/// An area with that wide a line around it.
fn area(d: &str, wide: f32) -> Shape {
    Shape { pts: points(d), area: true, r: wide / 2.0 }
}
fn disc(x: f32, y: f32, r: f32) -> Shape {
    Shape { pts: vec![(x, y), (x, y)], area: false, r }
}
fn arc(x: f32, y: f32, r: f32, from: f32, to: f32, wide: f32) -> Shape {
    let pts = (0..=32).map(|i| (from + (to - from) * i as f32 / 32.0).to_radians().sin_cos()).map(|(s, c)| (x + r * c, y + r * s)).collect();
    Shape { pts, area: false, r: wide / 2.0 }
}

/// Turned around a point, made larger from there, and then moved.
#[derive(Clone, Copy)]
struct Turn {
    at: P,
    angle: f32,
    scale: f32,
    by: P,
}
impl Turn {
    const NONE: Turn = Turn { at: (16.0, 16.0), angle: 0.0, scale: 1.0, by: (0.0, 0.0) };
    fn by(x: f32, y: f32) -> Turn {
        Turn { by: (x, y), ..Turn::NONE }
    }
    /// Where the point was before.
    fn back(&self, p: P) -> P {
        let (s, c) = (-self.angle.to_radians()).sin_cos();
        let (x, y) = (p.0 - self.at.0 - self.by.0, p.1 - self.at.1 - self.by.1);
        ((x * c - y * s) / self.scale + self.at.0, (x * s + y * c) / self.scale + self.at.1)
    }
    /// Along the direction it points to.
    fn out(angle: f32, by: f32) -> Turn {
        let (s, c) = angle.to_radians().sin_cos();
        Turn { angle, by: (c * by, s * by), ..Turn::NONE }
    }
}

enum What {
    Glass,
    /// Plain paint, and only that wide a line along the edge if there is a number.
    Plain(Paint, Option<f32>, f32),
}
struct Layer {
    shapes: Vec<Shape>,
    turn: Turn,
    what: What,
    /// It has no shadow, for it lies on something that has.
    on_top: bool,
}

struct Scene<'a> {
    g: &'a Glass,
    v: Vec<Layer>,
    /// How far through its movement it is; nothing for one that is still.
    t: Option<f32>,
    turn: Turn,
}
impl Scene<'_> {
    fn glass(&mut self, shapes: Vec<Shape>) {
        self.v.push(Layer { shapes, turn: self.turn, what: What::Glass, on_top: false });
    }
    fn plain(&mut self, shapes: Vec<Shape>, p: Paint, a: f32) {
        self.v.push(Layer { shapes, turn: self.turn, what: What::Plain(p, None, a), on_top: true });
    }
    fn stroke(&mut self, shape: Shape, wide: f32, p: Paint, a: f32) {
        self.v.push(Layer { shapes: vec![shape], turn: self.turn, what: What::Plain(p, Some(wide / 2.0), a), on_top: true });
    }
    fn white(&mut self, d: &str, wide: f32, a: f32) {
        if a > 0.0 {
            self.plain(vec![line(d, wide)], Paint::one(Color::WHITE), a);
        }
    }
    /// 0 to 1 and back again; `rest` if it does not move.
    fn wave(&self, rest: f32) -> f32 {
        self.t.map_or(rest, |t| 0.5 - 0.5 * (t * TAU).cos())
    }
    fn shine(&self) -> f32 {
        0.35 + 0.65 * self.wave(1.0)
    }
    /// The accent, lit from the upper left, for something that is there.
    fn accent(&self, x: f32, y: f32, w: f32, h: f32) -> Paint {
        let c = self.g.accent;
        Paint { from: (x, y), to: (x + w, y + h), stops: vec![(0.0, c.mix(Color::WHITE, 0.42)), (0.5, c), (1.0, c.mix(Color::BLACK, 0.42))] }
    }
    fn edge(&self) -> Paint {
        let (g, (a, b)) = (self.g, self.g.edge);
        Paint { from: (4.0, 3.0), to: (27.0, 28.0), stops: vec![(0.0, a.alpha(g.lit.0)), (0.45, a.alpha(g.lit.1)), (0.62, b.alpha(g.lit.1)), (1.0, b.alpha(g.lit.0 * 0.9))] }
    }

    fn arrow(&mut self, tail: bool) {
        const BODY: &str = "M 6 5.9 L 16.6 16.1 L 10.8 17.2 L 6 21.9";
        let shape = |less: f32| {
            let mut v = vec![area(BODY, 1.9 - less)];
            if tail {
                v.push(line("M 10.4 15.6 L 14.2 24", 2.7 - less));
            }
            v
        };
        self.glass(shape(0.0));
        self.white("M 6.9 9.2 L 6.9 17.2", 0.8, self.g.sheen * self.shine());
        let Some(t) = self.t else { return };
        // The edge breathes in the accent, and a band of light runs from the tip to the end. The tip stays where it is.
        let ac = self.g.accent;
        if self.g.bordered() {
            self.v.push(Layer { shapes: shape(0.5), turn: self.turn, what: What::Plain(Paint::one(ac), Some(0.45), 0.85 * self.wave(0.0)), on_top: true });
        }
        const RUNS: f32 = 0.62;
        if t < RUNS {
            const HALF: f32 = 6.5;
            let way = |far: f32| (5.0 + 0.55 * far, 4.4 + 0.835 * far);
            let at = -HALF + (24.0 + 2.0 * HALF) * t / RUNS;
            let stops = vec![(0.0, ac.alpha(0.0)), (0.3, ac.alpha(0.85)), (0.5, Color::WHITE), (0.7, ac.alpha(0.85)), (1.0, ac.alpha(0.0))];
            self.plain(shape(0.8), Paint { from: way(at - HALF), to: way(at + HALF), stops }, 0.95);
        }
    }
    /// One finger that points, the rest of the hand in one piece.
    fn hand(&mut self) {
        self.glass(vec![
            line("M 12.6 6.6 L 12.6 19", 3.1),
            line("M 8 17.6 L 12.4 22", 2.8),
            area("M 12.6 14 L 18.8 14.9 Q 21.4 15.5 21.4 18 L 21.4 20.4 Q 21 25.6 16.8 25.6 Q 13.6 25.6 12 22.6", 1.2),
        ]);
        self.white("M 12.1 6.8 V 13.6", 0.7, self.g.sheen);
    }
    /// In the accent, with the line of the glass around it.
    fn dyed(&mut self, shapes: Vec<Shape>, at: (f32, f32, f32, f32)) {
        let g = self.g;
        let wide = shapes.iter().cloned().map(|s| Shape { r: s.r + g.line_w, ..s }).collect();
        self.v.push(Layer { shapes: wide, turn: self.turn, what: What::Plain(Paint::one(g.line), None, g.line_a), on_top: false });
        let p = self.accent(at.0, at.1, at.2, at.3);
        self.v.push(Layer { shapes, turn: self.turn, what: What::Plain(p, None, 1.0), on_top: false });
    }
    /// A part of a ring that turns, and gets longer and shorter while it does.
    fn ring(&mut self, x: f32, y: f32, r: f32, wide: f32) {
        let long = 50.0 + 210.0 * self.wave(1.0);
        let middle = 270.0 + 360.0 * self.t.unwrap_or(0.0);
        let q = r + wide / 2.0;
        self.dyed(vec![arc(x, y, r, middle - long / 2.0, middle + long / 2.0, wide)], (x - q, y - q, 2.0 * q, 2.0 * q));
    }
    /// A small arrow that points away from the middle.
    fn small(&mut self, angle: f32, by: f32) {
        self.turn = Turn::out(angle, by);
        self.glass(vec![line("M 23.2 12.8 L 26.4 16 L 23.2 19.2", 1.7), line("M 26 16 L 20 16", 1.7)]);
        self.turn = Turn::NONE;
    }
    /// How far those reach out. A thicker line needs some of the room.
    fn reach(&self) -> f32 {
        let far = if self.g.line_w > 1.0 { 0.9 } else { 1.6 };
        far * self.wave(0.0)
    }

    fn draw(&mut self, role: Role, tail: bool) {
        let g = self.g;
        let white = || Paint::one(Color::WHITE);
        let by = self.reach();
        match role {
            Role::Normal => self.arrow(tail),
            Role::Working => {
                self.arrow(tail);
                self.ring(23.4, 9.0, 4.0, 1.9);
            }
            Role::Loading => self.ring(16.0, 16.0, 8.2, 2.9),
            Role::Help => {
                self.arrow(tail);
                let angle = self.t.map_or(0.0, |t| -7.0 * (t * TAU).cos());
                self.turn = Turn { at: (24.4, 12.0), angle, ..Turn::NONE };
                self.glass(vec![line("M 21.4 8.4 Q 21.5 5.4 24.5 5.4 Q 27.4 5.6 27.3 8.4 Q 27 10.4 24.5 11.8 L 24.5 13.2", 1.6), disc(24.5, 16.8, 1.0)]);
            }
            Role::Place => {
                self.hand();
                self.turn = Turn::by(0.0, 0.4 - 0.9 * self.wave(0.4));
                self.dyed(vec![disc(22.8, 8.2, 3.2), area("M 20.5 10.2 L 25.1 10.2 L 22.8 13.2", 0.6)], (19.6, 5.0, 6.4, 8.5));
                self.plain(vec![disc(22.8, 8.2, 1.2)], white(), 1.0);
            }
            Role::Person => {
                self.hand();
                self.turn = Turn::by(0.0, 0.3 - 0.6 * self.wave(0.5));
                self.dyed(vec![disc(22.8, 6.2, 2.0), area("M 19.9 10.7 L 25.7 10.7 Q 25.5 13.4 22.8 13.4 Q 20.1 13.4 19.9 10.7", 0.8)], (19.1, 3.7, 8.2, 11.6));
            }
            Role::Link => {
                // A ripple where it touches.
                if let Some(t) = self.t.map(|t| t / 0.7).filter(|t| *t < 1.0) {
                    let t1 = 1.0 - (1.0 - t) * (1.0 - t);
                    self.stroke(disc(12.6, 6.6, 1.6 + 3.9 * t1), 1.2, Paint::one(g.accent), 0.9 * (1.0 - t));
                }
                self.hand();
            }
            Role::Grab => {
                // A hand that is closed: the fingers are bent, the thumb lies beside them.
                self.glass(vec![
                    line("M 10.8 12.6 V 18", 3.0),
                    line("M 13.9 11.4 V 18", 3.0),
                    line("M 17 11.6 V 18", 3.0),
                    line("M 20.1 12.8 V 18", 3.0),
                    line("M 8 17 L 11 20.2", 2.8),
                    area("M 10.2 16 L 20.8 16 L 20.8 19.6 Q 20.4 24.6 16.4 24.6 L 14.8 24.6 Q 11.6 24.2 9.8 20.4", 1.6),
                ]);
                let p = Paint::one(if g.solid < 1.0 { g.accent.mix(Color::WHITE, 0.3) } else { g.line.mix(g.accent, 0.5) });
                self.plain(vec![line("M 12.35 12.6 V 16", 0.6), line("M 15.45 12.2 V 16", 0.6), line("M 18.55 12.8 V 16", 0.6)], p, self.shine());
            }
            Role::Text => {
                self.glass(vec![line("M 12.6 6 Q 16 6 16 8.4 Q 16 6 19.4 6", 1.3), line("M 16 8 L 16 24", 1.3), line("M 12.6 26 Q 16 26 16 23.6 Q 16 26 19.4 26", 1.3)]);
                let p = self.accent(15.0, 11.0, 2.0, 10.0);
                self.plain(vec![line("M 16 12 V 20", 1.1)], p, self.shine() * if self.t.is_some() { 1.0 } else { 0.6 });
            }
            Role::No => {
                self.glass(vec![disc(16.0, 16.0, 9.6)]);
                let sign = || vec![arc(16.0, 16.0, 8.2, 0.0, 360.0, 2.0), line("M 10.2 10.2 L 21.8 21.8", 2.0)];
                self.plain(sign(), Paint::one(rgb(0xd92f45)), 1.0);
                self.plain(sign(), Paint::one(rgb(0xff6b72)), self.shine());
            }
            Role::Move => [0.0, 90.0, 180.0, 270.0].into_iter().for_each(|a| self.small(a, by)),
            Role::Across => [180.0, 0.0].into_iter().for_each(|a| self.small(a, by)),
            Role::UpDown => [270.0, 90.0].into_iter().for_each(|a| self.small(a, by)),
            Role::Corner => [225.0, 45.0].into_iter().for_each(|a| self.small(a, by)),
            Role::OtherCorner => [135.0, -45.0].into_iter().for_each(|a| self.small(a, by)),
            Role::Precision => {
                self.glass(vec![arc(16.0, 16.0, 7.6, 0.0, 360.0, 1.4), line("M 16 4.8 V 10", 1.4), line("M 16 22 V 27.2", 1.4), line("M 4.8 16 H 10", 1.4), line("M 22 16 H 27.2", 1.4)]);
                self.plain(vec![disc(16.0, 16.0, 1.6)], Paint::one(g.line), g.line_a);
                self.plain(vec![disc(16.0, 16.0, 1.1)], Paint::one(g.accent), self.shine());
            }
            Role::Pen => {
                if let Some(t) = self.t {
                    self.turn = Turn::by(0.9 * (t * TAU).sin(), 0.4 * (t * TAU * 2.0).sin().abs());
                }
                self.glass(vec![area("M 5.8 5.6 L 11.6 8.4 L 25.2 22 Q 26.2 23.4 24.9 24.7 Q 23.6 26 22.2 25 L 8.6 11.4", 1.0)]);
                self.stroke_line("M 19.6 13.6 L 24 18 Q 25 19.2 24.8 20.4", 0.9);
                let p = self.accent(5.4, 5.2, 4.0, 4.0);
                self.plain(vec![area("M 5.8 5.6 L 9 7.1 L 7.3 8.8", 0.4)], p, 1.0);
                self.white("M 12.4 10.8 L 20.8 19.2", 0.7, g.sheen);
            }
            Role::Alternate => {
                self.turn = Turn::by(0.0, if g.line_w > 1.0 { -0.5 } else { -1.2 } * self.wave(0.0));
                self.glass(vec![line("M 11.8 10.2 L 16 6 L 20.2 10.2", 1.8), line("M 16 6.6 V 26", 1.8)]);
            }
        }
    }
    /// A thin line of the accent beside the glass.
    fn stroke_line(&mut self, d: &str, wide: f32) {
        self.plain(vec![line(d, wide)], Paint::one(self.g.accent), 1.0);
    }
}

/// How much of a soft edge that wide is left at a distance.
fn soft(d: f32, wide: f32) -> f32 {
    let x = (d / wide * 1.7).clamp(-8.0, 8.0);
    1.0 / (1.0 + x.exp())
}

/// One picture, `size` by `size`: blue, green, red and opacity, the colours already multiplied by it. `t` is how far
/// through its movement it is, from 0 to 1; without it, it is still.
pub fn draw(role: Role, look: &Look, size: u32, t: Option<f32>) -> Vec<u8> {
    let g = Glass::new(look);
    let mut s = Scene { g: &g, v: vec![], t, turn: Turn::NONE };
    s.draw(role, look.tail);
    let edge = s.edge();
    let body = Paint { from: (6.0, 4.0), to: (24.0, 28.0), stops: vec![(0.0, g.body.0), (1.0, g.body.1)] };
    let inner = Paint { from: (6.0, 4.0), to: (24.0, 28.0), stops: vec![(0.0, g.accent.mix(Color::WHITE, 0.5).alpha(0.5)), (1.0, g.accent)] };
    let light = |a: f32| Color::WHITE.alpha(a);
    let wash = Paint { from: (7.0, 3.0), to: (17.0, 20.0), stops: vec![(0.0, light(g.wash)), (0.55, light(g.wash * 0.3)), (0.6, light(0.0))] };
    let px = size as f32 / 32.0;
    let cover = |d: f32| (0.5 - d * px).clamp(0.0, 1.0);
    let far = |l: &Layer, p: P| {
        let q = l.turn.back(p);
        (l.shapes.iter().map(|s| s.far(q)).fold(f32::MAX, f32::min) * l.turn.scale, q)
    };
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let p = ((x as f32 + 0.5) / px, (y as f32 + 0.5) / px);
            let mut c = [0.0f32; 4];
            let mut lay = |col: Color, a: f32| {
                let a = (a * col.a).clamp(0.0, 1.0);
                for (c, v) in c.iter_mut().zip([col.b, col.g, col.r, 1.0]) {
                    *c = *c * (1.0 - a) + v * a;
                }
            };
            if g.shadow > 0.0 {
                let from = if g.glow.is_some() { p } else { (p.0, p.1 - 1.0) };
                let d = s.v.iter().filter(|l| !l.on_top).map(|l| far(l, from).0).fold(f32::MAX, f32::min) - 0.8;
                // Nothing of it is cut off at the end of the picture.
                let end = p.0.min(p.1).min(32.0 - p.0).min(32.0 - p.1);
                lay(g.glow.unwrap_or(Color::BLACK), g.shadow * soft(d, if g.glow.is_some() { 1.5 } else { 1.0 }) * (end / 1.5).clamp(0.0, 1.0));
            }
            for l in &s.v {
                let (d, q) = far(l, p);
                if d > 4.0 {
                    continue;
                }
                match &l.what {
                    What::Glass => {
                        let whole = cover(d - 0.5);
                        lay(g.line, g.line_a * (cover(d - g.line_w) - cover(d - 0.45)).max(0.0));
                        lay(body.at(q), g.solid * whole);
                        lay(inner.at(q), g.inner * whole * (1.0 - soft(d + 1.3, 1.1)));
                        lay(wash.at(q), whole);
                        lay(edge.at(q), (whole - cover(d + g.edge_w)).max(0.0));
                    }
                    What::Plain(paint, None, a) => lay(paint.at(q), a * cover(d)),
                    What::Plain(paint, Some(half), a) => lay(paint.at(q), a * cover(d.abs() - half)),
                }
            }
            out.extend(c.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8));
        }
    }
    out
}

/// Colours as files of cursors have them: not multiplied by the opacity.
fn plain(bgra: &[u8]) -> Vec<u8> {
    let part = |c: u8, a: u8| if a == 0 { 0 } else { ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8 };
    bgra.chunks_exact(4).flat_map(|p| [part(p[0], p[3]), part(p[1], p[3]), part(p[2], p[3]), p[3]]).collect()
}
/// A `.cur` file with one picture.
fn cur(bgra: &[u8], size: u32, tip: (u16, u16)) -> Vec<u8> {
    let mask = (size.div_ceil(32) * 4 * size) as usize;
    let long = 40 + bgra.len() + mask;
    let mut v = Vec::with_capacity(22 + long);
    for n in [0u16, 2, 1] {
        v.extend(n.to_le_bytes());
    }
    // 256 is written as nothing.
    v.extend([size as u8, size as u8, 0, 0]);
    v.extend(tip.0.to_le_bytes());
    v.extend(tip.1.to_le_bytes());
    v.extend((long as u32).to_le_bytes());
    v.extend(22u32.to_le_bytes());
    // Twice as high: the mask is below. With opacity it says nothing.
    for n in [40, size, size * 2, 1 | 32 << 16, 0, (bgra.len() + mask) as u32, 0, 0, 0, 0] {
        v.extend(n.to_le_bytes());
    }
    plain(bgra).chunks_exact(size as usize * 4).rev().for_each(|row| v.extend(row));
    v.extend(std::iter::repeat_n(0u8, mask));
    v
}
fn chunk(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = name.to_vec();
    v.extend((body.len() as u32).to_le_bytes());
    v.extend(body);
    v.extend(std::iter::repeat_n(0u8, body.len() % 2));
    v
}
/// A file for Windows: `.ani` if it moves, `.cur` if not.
pub fn file(role: Role, look: &Look, size: u32, moves: bool) -> Vec<u8> {
    let tip = role.tip();
    let tip = [tip.0, tip.1].map(|v| (v * size as f32 / 32.0).round() as u16);
    let one = |t: Option<f32>| cur(&draw(role, look, size, t), size, (tip[0], tip[1]));
    if !moves {
        return one(None);
    }
    let (n, each) = role.frames();
    let mut frames = b"fram".to_vec();
    (0..n).for_each(|i| frames.extend(chunk(b"icon", &one(Some(i as f32 / n as f32)))));
    // The last number says that the pictures are cursors.
    let head: Vec<u8> = [36, n as u32, n as u32, 0, 0, 0, 0, each, 1].iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
    let mut all = b"ACON".to_vec();
    all.extend(chunk(b"anih", &head));
    all.extend(chunk(b"LIST", &frames));
    chunk(b"RIFF", &all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(finish: Finish, dark: bool, tail: bool) -> Look {
        Look { finish, dark, accent: rgb(0x7aa2f7), tail, border: true, clear: true }
    }
    fn alpha(p: &[u8], size: u32, x: f32, y: f32) -> u8 {
        let at = |v: f32| (v * size as f32 / 32.0) as usize;
        p[(at(y) * size as usize + at(x)) * 4 + 3]
    }

    #[test]
    fn something_is_there_in_every_style() {
        for f in Finish::ALL {
            for dark in [true, false] {
                for r in Role::ALL {
                    let p = draw(r, &look(f, dark, true), 32, None);
                    assert_eq!(p.len(), 32 * 32 * 4);
                    let strong = p.chunks_exact(4).filter(|p| p[3] > 100).count();
                    assert!((28..700).contains(&strong), "{f:?} {r:?} {strong}");
                    assert!(p.chunks_exact(4).all(|p| p[0].max(p[1]).max(p[2]) <= p[3].saturating_add(1)), "{f:?} {r:?}");
                }
            }
        }
    }
    #[test]
    fn nothing_is_cut_off_at_the_end() {
        for f in Finish::ALL {
            for r in Role::ALL {
                for t in [None, Some(0.0), Some(0.25), Some(0.5), Some(0.75)] {
                    let p = draw(r, &look(f, true, false), 32, t);
                    let at = |x: usize, y: usize| p[(y * 32 + x) * 4 + 3];
                    let most = (0..32).flat_map(|i| [at(i, 0), at(i, 31), at(0, i), at(31, i)]).max();
                    assert!(most < Some(90), "{f:?} {r:?} {t:?} {most:?}");
                }
            }
        }
    }
    #[test]
    fn the_tip_is_where_it_points() {
        for tail in [true, false] {
            let p = draw(Role::Normal, &look(Finish::Contrast, true, tail), 96, None);
            assert!(alpha(&p, 96, 5.4, 5.2) > 200);
            assert_eq!(alpha(&p, 96, 3.0, 2.0), 0);
        }
        // Only the one with a tail has something there.
        let at = |tail| alpha(&draw(Role::Normal, &look(Finish::Contrast, true, tail), 96, None), 96, 15.0, 24.5);
        assert!(at(true) > 200 && at(false) == 0);
    }
    #[test]
    fn a_border_can_be_left_out() {
        for f in Finish::ALL {
            for dark in [true, false] {
                let with = look(f, dark, true);
                let bare = Look { border: false, ..with };
                for r in Role::ALL {
                    assert_ne!(draw(r, &with, 48, None), draw(r, &bare, 48, None), "{f:?} {r:?}");
                }
                // Still to be seen on black and on white.
                let p = draw(Role::Normal, &bare, 48, None);
                for under in [0.0, 255.0] {
                    let seen = p.chunks_exact(4).filter(|p| (p[1] as f32 + under * (1.0 - p[3] as f32 / 255.0) - under).abs() > 18.0).count();
                    assert!(seen > 120, "{f:?} {dark} {under} {seen}");
                }
            }
        }
    }
    #[test]
    fn glass_is_seen_through() {
        let middle = |f| alpha(&draw(Role::Normal, &look(f, true, false), 96, None), 96, 10.5, 15.0);
        assert!(middle(Finish::LiquidGlass) < middle(Finish::Smooth));
        assert!(middle(Finish::Smooth) < 235);
        assert_eq!(middle(Finish::Minimal), 255);
        for f in Finish::ALL {
            for border in [true, false] {
                let l = Look { clear: false, border, ..look(f, true, true) };
                assert_eq!(alpha(&draw(Role::Normal, &l, 96, None), 96, 10.5, 15.0), 255, "{f:?} is not seen through when that is not wanted");
            }
        }
    }
    #[test]
    fn the_accent_and_the_movement_are_seen() {
        let l = look(Finish::Smooth, true, true);
        let red = Look { accent: rgb(0xef4444), ..l };
        for r in Role::ALL {
            assert!(r == Role::No || draw(r, &l, 32, None) != draw(r, &red, 32, None), "{r:?}");
            assert_ne!(draw(r, &l, 48, Some(0.0)), draw(r, &l, 48, Some(0.4)), "{r:?}");
        }
    }
    #[test]
    fn the_arrow_is_seen_moving_in_every_style() {
        for f in Finish::ALL {
            for (dark, tail, border) in [(true, true, true), (false, true, true), (true, false, false), (false, false, false)] {
                let l = Look { border, ..look(f, dark, tail) };
                let (n, _) = Role::Normal.frames();
                let all: Vec<_> = (0..n).map(|i| draw(Role::Normal, &l, 32, Some(i as f32 / n as f32))).collect();
                let moved = |a: &[u8], b: &[u8]| a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 40)).count();
                let most = all.iter().map(|p| moved(p, &all[0])).max().unwrap();
                assert!(most > 25, "{f:?} {dark} {tail} {most}");
                // It starts where it ends, and what it points with stays.
                assert!(moved(&all[0], &all[n - 1]) < 12, "{f:?} {dark} {tail}");
                assert!(all.iter().all(|p| alpha(p, 32, 6.5, 7.5).abs_diff(alpha(&all[0], 32, 6.5, 7.5)) < 140));
            }
        }
    }
    #[test]
    fn files_are_what_windows_reads() {
        let l = look(Finish::Smooth, true, true);
        let c = file(Role::Normal, &l, 48, false);
        assert_eq!(&c[..8], [0, 0, 2, 0, 1, 0, 48, 48]);
        assert_eq!((c[10], c[12]), (8, 7));
        assert_eq!(c.len(), 22 + 40 + 48 * 48 * 4 + 8 * 48);
        let a = file(Role::Loading, &l, 32, true);
        assert_eq!((&a[..4], &a[8..12]), (&b"RIFF"[..], &b"ACON"[..]));
        assert_eq!(u32::from_le_bytes([a[4], a[5], a[6], a[7]]) as usize, a.len() - 8);
        assert_eq!(a.windows(4).filter(|w| w == b"icon").count(), Role::Loading.frames().0);
    }
}
