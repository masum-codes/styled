//! The large square pixels some of the characters are made of.
use crate::coat::{Coat, Col, WHITE};
use crate::cast::{Face, Mood};

pub const W: usize = 110;
pub const H: usize = 118;
/// Where the middle of the soles is.
pub const AT: (i32, i32) = (55, 90);
pub const HEART: [&str; 5] = [".#.#.", "#####", "#####", ".###.", "..#.."];
pub const NOTE: [&str; 5] = ["..##", "..#.", "..#.", "###.", "###."];
pub const ZED: [&str; 4] = ["####", "..#.", ".#..", "####"];

pub struct Dots {
    pub px: Vec<u32>,
    pub p: Coat,
    /// How far its headphones for music are on: it takes them out behind its back up to a half, and then puts them on.
    pub wear: f32,
}
/// Where headphones are on the way there: whether before the head, how much smaller, and how far up of `high`.
pub fn put_on(wear: f32) -> Option<(bool, f32, f32)> {
    if wear <= 0.0 {
        None
    } else if wear < 0.5 {
        let q = crate::climb::ease(wear * 2.0);
        Some((false, 0.55 + 0.45 * q, -0.45 + 1.45 * q))
    } else {
        // They give a little as they land.
        let q = wear * 2.0 - 1.0;
        Some((true, 1.0, if q < 0.7 { 1.0 - crate::climb::ease(q / 0.7) } else { -0.08 * ((q - 0.7) / 0.3 * std::f32::consts::PI).sin() }))
    }
}
fn pack(c: Col) -> u32 {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    0xff00_0000 | b(c[0]) << 16 | b(c[1]) << 8 | b(c[2])
}
impl Dots {
    pub fn new(p: Coat) -> Self {
        Self { px: vec![0; W * H], p, wear: 0.0 }
    }
    pub fn clear(&mut self) {
        self.px.fill(0);
    }
    pub fn dot(&mut self, x: f32, y: f32, c: Col) {
        self.at(x.round() as i32, y.round() as i32, c);
    }
    pub fn at(&mut self, x: i32, y: i32, c: Col) {
        let (x, y) = (x + AT.0, y + AT.1);
        if (0..W as i32).contains(&x) && (0..H as i32).contains(&y) {
            self.px[y as usize * W + x as usize] = pack(c);
        }
    }
    /// Takes away the upper rows, down to `y`.
    pub fn below(&mut self, y: i32) {
        let n = (y + AT.1).clamp(0, H as i32) as usize * W;
        self.px[..n].fill(0);
    }
    /// A tile of glass: bands from light to dark across it, a light upper left and a dark lower right edge.
    pub fn tile(&mut self, t: Tile, ramp: [Col; 6]) {
        let [x, y, w, h] = [t.x, t.y, t.w, t.h].map(|v| v.round() as i32);
        for j in 0..h {
            for i in 0..w {
                let o = i.min(w - 1 - i) + j.min(h - 1 - j);
                if o < t.round {
                    continue;
                }
                let v = t.from + (i as f32 / w as f32 + j as f32 / h as f32) / 2.0 * t.span;
                let q = v % 1.0;
                let mut n = (v + if (i + j) % 2 == 1 && q > 0.35 && q < 0.65 { 0.5 } else { 0.0 }).floor() as i32;
                let corner = o == t.round;
                n -= (i == 0 || j == 0 || corner && i * 2 < w && j * 2 < h) as i32;
                n += (i == w - 1 || j == h - 1 || corner && i * 2 > w && j * 2 > h) as i32;
                self.at(x + i, y + j + ((x + i) as f32 * t.tilt).round() as i32, ramp[n.clamp(0, 5) as usize]);
            }
        }
    }
    pub fn stamp(&mut self, x: f32, y: f32, what: &[&str], c: Col) {
        for (j, row) in what.iter().enumerate() {
            for (i, _) in row.bytes().enumerate().filter(|b| b.1 == b'#') {
                self.dot(x + i as f32, y + j as f32, c);
            }
        }
    }
    pub fn face(&mut self, x: f32, y: f32, o: Face, gap: i32, big: bool) {
        let (x, y) = (x.round() as i32, y.round() as i32);
        let (lx, ly) = (o.look.0.round() as i32, o.look.1.round() as i32);
        let (ink, rose) = (self.p.ink, self.p.rose);
        for e in [-gap + lx, gap - 3 + lx] {
            if o.mood == Mood::Happy {
                [(0, 0), (1, -1), (2, -1), (3, 0)].iter().for_each(|a| self.at(x + e + a.0, y + a.1 + ly, ink));
            } else if o.shut {
                (0..4).for_each(|i| self.at(x + e + i, y + 1 + ly, ink));
            } else {
                let (t, b) = if big { (-3, 2) } else { (-2, 1) };
                for j in t..=b {
                    (0..4).filter(|i| !((*i == 0 || *i == 3) && (j == t || j == b))).for_each(|i| self.at(x + e + i, y + j + ly, ink));
                }
                [(1, t + 1), (2, t + 1), (1, t + 2)].iter().for_each(|a| self.at(x + e + a.0, y + a.1 + ly, WHITE));
            }
        }
        let mouth: &[(i32, i32)] = match o.mood {
            Mood::Oh => &[(-1, 4), (0, 4), (-1, 5), (0, 5)],
            Mood::Calm if o.shut => &[(-1, 5), (0, 5)],
            _ => &[(-2, 4), (-1, 5), (0, 5), (1, 4)],
        };
        mouth.iter().for_each(|a| self.at(x + a.0 + lx, y + a.1 + ly - !big as i32, ink));
        let (l, r) = if big { (-12, 11) } else { (-9, 8) };
        [-gap - 3, -gap - 2, gap + 1, gap + 2].iter().for_each(|i| self.at(x + (i + lx).clamp(l, r), y + 3 + ly, rose));
    }
    /// A telephone, that lights up as it rings.
    pub fn phone(&mut self, x: f32, y: f32, on: bool) {
        let (x, y) = (x.round() as i32, y.round() as i32);
        for j in 0..12 {
            for i in 0..8 {
                if (i == 0 || i == 7) && (j == 0 || j == 11) {
                    continue;
                }
                let edge = i == 0 || i == 7 || j == 0 || j == 11;
                self.at(x + i - 4, y + j - 6, crate::coat::rgb(if edge { 0xe8eefc } else if on { 0x30c85e } else { 0x22304f }));
            }
        }
        [(-2, -2), (-1, -2), (-2, -1), (-2, 0), (-1, 1), (0, 2), (1, 2), (1, 1)].iter().for_each(|a| self.at(x + a.0, y + a.1, WHITE));
    }
    pub fn letter(&mut self, x: f32, y: f32) {
        let (x, y) = (x.round() as i32, y.round() as i32);
        let (edge, rose) = (self.p.q[3], self.p.rose);
        for j in 0..8 {
            for i in 0..12 {
                let line = i == 0 || i == 11 || j == 0 || j == 7 || j < 5 && (i == j + 1 || i == 10 - j);
                self.at(x + i - 6, y + j, if line { edge } else { WHITE });
            }
        }
        [(5, -1), (6, -1), (5, 0), (6, 0)].iter().for_each(|a| self.at(x + a.0, y + a.1, rose));
    }
    /// Headphones with a microphone, `k` of the way on: around a head of the half width `rx`, with the cups at `cy`.
    pub fn headset(&mut self, k: f32, rx: i32, cy: i32, top: i32, cups: bool) {
        if k <= 0.0 {
            return;
        }
        self.cans(0, ((1.0 - crate::climb::ease(k)) * -9.0).round() as i32, rx, cy, top, cups, true);
    }
    /// Those for music, behind the head or before it.
    pub fn phones(&mut self, front: bool, x: f32, y: f32, rx: i32, cy: i32, top: i32) {
        if let Some((_, small, up)) = put_on(self.wear).filter(|w| w.0 == front) {
            let u = (y - up * (cy - top + 8) as f32).round() as i32;
            self.cans(x.round() as i32, u, (rx as f32 * small).round() as i32, cy, top, true, false);
        }
    }
    fn cans(&mut self, x: i32, u: i32, rx: i32, cy: i32, top: i32, cups: bool, mic: bool) {
        let (lit, band) = (self.p.q[2], if self.p.dark { self.p.r[1] } else { self.p.q[4] });
        if cups {
            for i in -rx..rx {
                let c = (i as f32 + 0.5).abs() / rx as f32;
                let h = top + if c > 0.6 { ((c - 0.6) / 0.4).powi(2) * 6.0 } else { 0.0 }.round() as i32;
                self.at(x + i, h + u, lit);
                self.at(x + i, h + 1 + u, band);
            }
            for j in top + 6..cy {
                [(-rx - 1, lit), (-rx, band), (rx - 1, band), (rx, band)].iter().for_each(|a| self.at(x + a.0, j + u, a.1));
            }
            for c in [-rx - 4, rx - 1] {
                self.tile(Tile::new((x + c) as f32, (cy - 4 + u) as f32, 5.0, 9.0, 1, 0.0, 4.0), self.p.q);
            }
        }
        if mic {
            [(0, 5), (0, 6), (1, 7), (2, 7), (3, 7), (4, 7), (5, 6)].iter().enumerate().for_each(|(i, a)| self.at(x - rx - 1 + a.0, cy + a.1 + u, if i > 3 { self.p.q[0] } else { band }));
        }
    }
    /// Little lights that rise.
    pub fn sparks(&mut self, x: f32, y: f32, t: f32, n: usize, far: f32) {
        for i in 0..n {
            let q = (t + i as f32 / n as f32).rem_euclid(1.0);
            self.dot(x + (i as f32 * 37.0).sin() * far * q, y - q * 22.0, self.p.r[if i % 2 == 1 { 1 } else { 0 }]);
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Tile {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub round: i32,
    pub from: f32,
    pub span: f32,
    pub tilt: f32,
}
impl Tile {
    pub const fn new(x: f32, y: f32, w: f32, h: f32, round: i32, from: f32, span: f32) -> Self {
        Self { x, y, w, h, round, from, span, tilt: 0.0 }
    }
    pub const fn tilt(self, tilt: f32) -> Self {
        Self { tilt, ..self }
    }
    pub fn to(self, o: Tile, k: f32) -> Tile {
        let m = |a: f32, b: f32| a + (b - a) * k;
        Tile { x: m(self.x, o.x), y: m(self.y, o.y), w: m(self.w, o.w), h: m(self.h, o.h), round: if k > 0.5 { o.round } else { self.round }, from: m(self.from, o.from), span: m(self.span, o.span), tilt: 0.0 }
    }
}
/// The figures of the clock, three wide and five high.
fn glyph(c: char) -> (i32, &'static [u8]) {
    match c {
        '0' => (3, b"111101101101111"),
        '1' => (3, b"010110010010111"),
        '2' => (3, b"111001111100111"),
        '3' => (3, b"111001011001111"),
        '4' => (3, b"101101111001001"),
        '5' => (3, b"111100111001111"),
        '6' => (3, b"111100111101111"),
        '7' => (3, b"111001010010010"),
        '8' => (3, b"111101111101111"),
        '9' => (3, b"111101111001111"),
        ':' => (1, b"01010"),
        '-' => (2, b"0000110000"),
        '%' => (3, b"101001010100101"),
        '°' => (2, b"1111000000"),
        // Sun, moon, cloud, rain, snow, fog and storm.
        's' => (5, b"1010101110111110111010101"),
        'm' => (5, b"0111011000110001110001110"),
        'c' => (5, b"0000001100111101111111111"),
        'r' => (5, b"0111011111000001010101010"),
        'n' => (5, b"1010101010101010101010101"),
        'f' => (5, b"1111100000111110000011111"),
        't' => (5, b"0011001100111110011001100"),
        _ => (1, b"00000"),
    }
}
/// Every lit point of such figures, around the middle, with its number; and how many there are.
pub fn figures(s: &str) -> Vec<(f32, f32)> {
    let wide: i32 = s.chars().map(|c| glyph(c).0 + 1).sum::<i32>() - 1;
    let (mut x, mut out) = (-(wide / 2), vec![]);
    for c in s.chars() {
        let (w, b) = glyph(c);
        b.iter().enumerate().filter(|b| *b.1 == b'1').for_each(|(i, _)| out.push(((x + i as i32 % w) as f32, (i as i32 / w - 2) as f32)));
        x += w + 1;
    }
    out
}
