//! Our own wallpapers: a ground of two colours with soft lights, panes of glass, rings and hills on it.
//! The moving one begins as exactly the picture that stands still, so one goes over into the other.
use crate::color::{rgb, Color};
use std::f32::consts::TAU;

/// Seconds until a moving one is where it began.
pub const LOOP: f32 = 150.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Glow,
    /// A pane of glass with its shadow.
    Pane,
    Ring,
    /// Solid, with a sharp edge.
    Disc,
    /// Everything below a wavy line, as wide as the screen.
    Hill,
}

/// Places are parts of the screen, sizes and ways are parts of its height.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub kind: Kind,
    pub at: (f32, f32),
    pub size: (f32, f32),
    pub colour: u32,
    pub alpha: f32,
    /// How far it goes to each side, and how often in one loop. Whole numbers, or the end would not fit the beginning.
    pub sway: (f32, f32),
    pub turns: (u8, u8),
    pub phase: f32,
    /// How much of it goes and comes back.
    pub breathe: f32,
}

pub struct Scene {
    pub name: &'static str,
    /// The upper left corner and the lower right one.
    pub ground: (u32, u32),
    pub parts: &'static [Part],
}

const fn glow(at: (f32, f32), size: (f32, f32), colour: u32, alpha: f32, sway: (f32, f32), turns: (u8, u8), phase: f32) -> Part {
    Part { kind: Kind::Glow, at, size, colour, alpha, sway, turns, phase, breathe: 0.25 }
}
const fn pane(at: (f32, f32), size: (f32, f32), colour: u32, alpha: f32, phase: f32) -> Part {
    Part { kind: Kind::Pane, at, size, colour, alpha, sway: (0.012, 0.02), turns: (2, 3), phase, breathe: 0.0 }
}
const fn ring(at: (f32, f32), size: f32, colour: u32, alpha: f32, sway: f32, phase: f32) -> Part {
    Part { kind: Kind::Ring, at, size: (size, size), colour, alpha, sway: (sway, sway), turns: (1, 2), phase, breathe: 0.2 }
}
const fn hill(y: f32, colour: u32, alpha: f32, sway: f32, turns: u8, phase: f32) -> Part {
    Part { kind: Kind::Hill, at: (0.5, y), size: (0.0, 0.9), colour, alpha, sway: (sway, 0.012), turns: (turns, 2), phase, breathe: 0.0 }
}

pub static ALL: [Scene; 21] = [
    // Black ones, for a screen that is dark all over.
    Scene {
        name: "obsidian",
        ground: (0x000000, 0x08080b),
        parts: &[
            glow((0.66, 0.40), (1.3, 1.1), 0x55607a, 0.34, (0.14, 0.10), (1, 2), 0.0),
            glow((0.22, 0.88), (1.2, 0.8), 0x3c4258, 0.26, (0.18, 0.08), (2, 1), 0.5),
            pane((0.560, 0.380), (0.34, 0.34), 0xdfe6f5, 0.10, 0.0),
            pane((0.745, 0.340), (0.28, 0.26), 0xdfe6f5, 0.08, 0.3),
            pane((0.605, 0.690), (0.50, 0.22), 0xdfe6f5, 0.09, 0.6),
            pane((0.795, 0.635), (0.14, 0.28), 0xdfe6f5, 0.07, 0.85),
        ],
    },
    // The sun behind a black moon.
    Scene {
        name: "eclipse",
        ground: (0x000000, 0x050507),
        parts: &[
            glow((0.50, 0.46), (1.25, 1.25), 0xff9a4a, 0.42, (0.0, 0.0), (1, 1), 0.0),
            glow((0.50, 0.46), (0.86, 0.86), 0xffe2bd, 0.75, (0.0, 0.0), (1, 1), 0.3),
            Part { kind: Kind::Disc, at: (0.50, 0.46), size: (0.50, 0.50), colour: 0x020203, alpha: 1.0, sway: (0.006, 0.004), turns: (1, 1), phase: 0.0, breathe: 0.0 },
        ],
    },
    Scene {
        name: "onyx",
        ground: (0x000000, 0x101014),
        parts: &[
            glow((0.30, 0.42), (1.5, 0.9), 0x8b93a8, 0.30, (0.10, 0.05), (1, 1), 0.2),
            hill(0.92, 0x24262d, 0.80, 0.07, 1, 0.35),
            hill(1.02, 0x17181d, 0.92, 0.09, 1, 0.70),
            hill(1.12, 0x0d0e11, 0.97, 0.11, 2, 0.10),
            hill(1.22, 0x040405, 1.00, 0.13, 2, 0.50),
        ],
    },
    Scene {
        name: "abyss",
        ground: (0x000000, 0x010812),
        parts: &[
            glow((0.50, 1.02), (2.2, 1.0), 0x0e5cff, 0.46, (0.12, 0.06), (1, 2), 0.1),
            glow((0.76, 0.88), (1.1, 0.7), 0x12c8e0, 0.32, (0.20, 0.06), (2, 1), 0.6),
            hill(1.04, 0x041a3a, 0.70, 0.12, 1, 0.25),
            hill(1.14, 0x020d20, 0.88, 0.14, 2, 0.60),
            hill(1.23, 0x01040b, 1.00, 0.12, 1, 0.90),
        ],
    },
    Scene {
        name: "neon",
        ground: (0x000000, 0x060209),
        parts: &[
            glow((0.36, 0.52), (0.95, 0.95), 0xff2d9b, 0.36, (0.08, 0.06), (1, 2), 0.0),
            glow((0.64, 0.48), (0.95, 0.95), 0x2d7bff, 0.38, (0.08, 0.06), (2, 1), 0.5),
            ring((0.41, 0.50), 0.62, 0xff7cc4, 0.55, 0.016, 0.1),
            ring((0.59, 0.50), 0.62, 0x7cb2ff, 0.55, 0.016, 0.6),
        ],
    },
    Scene {
        name: "smoke",
        ground: (0x000000, 0x040405),
        parts: &[
            glow((0.24, 0.62), (1.7, 0.60), 0x7d8494, 0.30, (0.30, 0.08), (1, 2), 0.1),
            glow((0.58, 0.44), (1.9, 0.52), 0x646b7a, 0.32, (0.26, 0.10), (2, 1), 0.4),
            glow((0.86, 0.60), (1.5, 0.66), 0x8a8f9c, 0.24, (0.30, 0.08), (1, 1), 0.7),
            glow((0.48, 0.78), (1.4, 0.40), 0x4d5260, 0.30, (0.34, 0.06), (2, 3), 0.9),
        ],
    },
    // The colourful ones.
    // The uneven panes of our icon.
    Scene {
        name: "panes",
        ground: (0x0b1022, 0x161a36),
        parts: &[
            glow((0.62, 0.30), (1.5, 1.3), 0x3b6cff, 0.62, (0.16, 0.10), (1, 2), 0.0),
            glow((0.86, 0.78), (1.3, 1.2), 0x8a4dff, 0.55, (0.14, 0.12), (2, 1), 0.3),
            glow((0.40, 0.86), (1.1, 0.9), 0x19b8d6, 0.34, (0.20, 0.08), (1, 1), 0.6),
            pane((0.6047, 0.385), (0.40, 0.40), 0xcfdcff, 0.30, 0.0),
            pane((0.7875, 0.435), (0.20, 0.30), 0xcfdcff, 0.22, 0.25),
            pane((0.6539, 0.705), (0.225, 0.19), 0xdccfff, 0.22, 0.5),
            pane((0.8269, 0.740), (0.34, 0.26), 0xdccfff, 0.28, 0.75),
        ],
    },
    Scene {
        name: "aurora",
        ground: (0x060a14, 0x0b1a2a),
        parts: &[
            glow((0.22, 0.34), (1.7, 0.62), 0x1fd6a4, 0.55, (0.30, 0.08), (1, 2), 0.1),
            glow((0.52, 0.24), (1.9, 0.55), 0x2f8cff, 0.58, (0.26, 0.10), (2, 1), 0.45),
            glow((0.80, 0.42), (1.6, 0.70), 0x8757ff, 0.52, (0.30, 0.10), (1, 2), 0.75),
            glow((0.46, 0.52), (1.4, 0.40), 0x35f0c8, 0.26, (0.34, 0.06), (2, 3), 0.9),
            hill(1.10, 0x0a1220, 0.92, 0.03, 1, 0.2),
        ],
    },
    Scene {
        name: "ember",
        ground: (0x170b12, 0x2a1018),
        parts: &[
            glow((0.72, 0.72), (1.6, 1.4), 0xff6a3a, 0.66, (0.16, 0.12), (1, 2), 0.0),
            glow((0.40, 0.92), (1.5, 1.0), 0xff3d72, 0.54, (0.22, 0.08), (2, 1), 0.35),
            glow((0.92, 0.36), (1.0, 0.9), 0xffb04a, 0.42, (0.12, 0.14), (1, 1), 0.65),
            glow((0.14, 0.24), (1.2, 1.0), 0x7a2bff, 0.30, (0.18, 0.10), (1, 2), 0.8),
            ring((0.70, 0.62), 0.62, 0xffd9c2, 0.34, 0.03, 0.1),
        ],
    },
    // Without a colour of its own, for whoever wants the windows to have it all.
    Scene {
        name: "graphite",
        ground: (0x0d0e11, 0x1d1f25),
        parts: &[
            glow((0.30, 0.22), (1.6, 1.2), 0x8d95a6, 0.34, (0.18, 0.10), (1, 2), 0.2),
            glow((0.82, 0.80), (1.5, 1.2), 0x6b7486, 0.36, (0.16, 0.12), (2, 1), 0.6),
            pane((0.300, 0.440), (0.30, 0.52), 0xe8ecf5, 0.17, 0.1),
            pane((0.470, 0.330), (0.26, 0.30), 0xe8ecf5, 0.14, 0.4),
            pane((0.498, 0.615), (0.36, 0.22), 0xe8ecf5, 0.18, 0.7),
        ],
    },
    Scene {
        name: "dunes",
        ground: (0x232a57, 0xd77c74),
        parts: &[
            glow((0.68, 0.44), (1.3, 1.1), 0xffc79a, 0.72, (0.05, 0.03), (1, 1), 0.0),
            glow((0.68, 0.44), (0.30, 0.30), 0xfff1dc, 0.90, (0.05, 0.03), (1, 1), 0.0),
            hill(0.96, 0x9a5a86, 0.80, 0.05, 1, 0.10),
            hill(1.05, 0x6a4180, 0.90, 0.07, 1, 0.42),
            hill(1.14, 0x3f2c66, 0.95, 0.09, 2, 0.71),
            hill(1.23, 0x211a42, 1.00, 0.12, 2, 0.95),
        ],
    },
    Scene {
        name: "tide",
        ground: (0x071521, 0x0c3247),
        parts: &[
            glow((0.30, 0.20), (1.6, 1.0), 0x2aa6d8, 0.46, (0.18, 0.08), (1, 1), 0.2),
            glow((0.84, 0.36), (1.1, 0.9), 0x4de0c4, 0.30, (0.14, 0.10), (1, 2), 0.7),
            hill(0.86, 0x2b9fc4, 0.34, 0.14, 1, 0.05),
            hill(0.95, 0x1f86b4, 0.42, 0.12, 2, 0.35),
            hill(1.05, 0x14668f, 0.55, 0.15, 1, 0.60),
            hill(1.16, 0x0b3f60, 0.80, 0.13, 2, 0.85),
        ],
    },
    Scene {
        name: "halo",
        ground: (0x0e0a1c, 0x1a1233),
        parts: &[
            glow((0.50, 0.50), (1.5, 1.5), 0x7b3dff, 0.52, (0.06, 0.06), (1, 1), 0.0),
            glow((0.34, 0.66), (1.0, 0.9), 0xff4fa3, 0.40, (0.18, 0.10), (1, 2), 0.4),
            glow((0.68, 0.32), (1.0, 0.9), 0x37a2ff, 0.42, (0.18, 0.10), (2, 1), 0.8),
            ring((0.50, 0.50), 0.86, 0xd9ccff, 0.34, 0.012, 0.0),
            ring((0.50, 0.50), 0.58, 0xffd0ea, 0.40, 0.020, 0.3),
            ring((0.50, 0.50), 0.32, 0xcfe6ff, 0.48, 0.028, 0.6),
        ],
    },
    // For the light look.
    Scene {
        name: "dawn",
        ground: (0xe6edfb, 0xfbe8e2),
        parts: &[
            glow((0.24, 0.26), (1.5, 1.2), 0xa9c8ff, 0.80, (0.16, 0.10), (1, 2), 0.1),
            glow((0.80, 0.34), (1.3, 1.1), 0xffc9b0, 0.75, (0.14, 0.12), (2, 1), 0.5),
            glow((0.58, 0.88), (1.6, 1.0), 0xd9c2ff, 0.72, (0.20, 0.08), (1, 1), 0.8),
            pane((0.625, 0.360), (0.36, 0.28), 0xffffff, 0.50, 0.2),
            pane((0.549, 0.625), (0.22, 0.20), 0xffffff, 0.42, 0.55),
            pane((0.7037, 0.655), (0.28, 0.26), 0xffffff, 0.48, 0.85),
        ],
    },
    // A moon over dark hills.
    Scene {
        name: "midnight",
        ground: (0x070b1c, 0x1b2a5c),
        parts: &[
            glow((0.70, 0.30), (1.4, 1.2), 0x5f86ff, 0.50, (0.05, 0.03), (1, 1), 0.0),
            glow((0.70, 0.30), (0.26, 0.26), 0xf3f6ff, 0.95, (0.05, 0.03), (1, 1), 0.0),
            ring((0.70, 0.30), 0.46, 0xc9d6ff, 0.22, 0.010, 0.2),
            hill(0.98, 0x24357a, 0.72, 0.06, 1, 0.55),
            hill(1.08, 0x172456, 0.90, 0.08, 1, 0.15),
            hill(1.18, 0x0b1230, 1.00, 0.10, 2, 0.80),
        ],
    },
    Scene {
        name: "meadow",
        ground: (0x0b2a2c, 0x8cc7a0),
        parts: &[
            glow((0.26, 0.36), (1.4, 1.1), 0xf4ffd0, 0.58, (0.08, 0.05), (1, 1), 0.3),
            glow((0.78, 0.26), (1.3, 1.0), 0x3fc7b4, 0.44, (0.16, 0.08), (1, 2), 0.7),
            hill(0.92, 0x5fae86, 0.72, 0.06, 1, 0.30),
            hill(1.02, 0x2f8068, 0.88, 0.09, 1, 0.65),
            hill(1.12, 0x17574f, 0.96, 0.10, 2, 0.05),
            hill(1.22, 0x0a3134, 1.00, 0.12, 2, 0.45),
        ],
    },
    Scene {
        name: "orchid",
        ground: (0x1d0a26, 0x3a1140),
        parts: &[
            glow((0.30, 0.34), (1.5, 1.3), 0xff4fb8, 0.55, (0.16, 0.10), (1, 2), 0.2),
            glow((0.80, 0.70), (1.5, 1.2), 0xa24bff, 0.55, (0.18, 0.10), (2, 1), 0.6),
            glow((0.62, 0.16), (1.1, 0.8), 0xff9a7a, 0.34, (0.20, 0.08), (1, 1), 0.9),
            pane((0.270, 0.400), (0.24, 0.46), 0xffe0f4, 0.24, 0.0),
            pane((0.420, 0.520), (0.24, 0.62), 0xffe0f4, 0.28, 0.3),
            pane((0.570, 0.440), (0.24, 0.50), 0xf0dcff, 0.25, 0.6),
            pane((0.720, 0.560), (0.24, 0.38), 0xf0dcff, 0.22, 0.9),
        ],
    },
    // Rings on still water.
    Scene {
        name: "lagoon",
        ground: (0x04222a, 0x0a4a4e),
        parts: &[
            glow((0.28, 0.70), (1.6, 1.3), 0x18d0b8, 0.50, (0.14, 0.10), (1, 1), 0.1),
            glow((0.82, 0.24), (1.4, 1.1), 0x2f9bff, 0.44, (0.16, 0.10), (1, 2), 0.5),
            ring((0.30, 0.66), 1.30, 0xbafff2, 0.18, 0.012, 0.0),
            ring((0.30, 0.66), 0.90, 0xbafff2, 0.26, 0.016, 0.2),
            ring((0.30, 0.66), 0.52, 0xd6fff8, 0.36, 0.020, 0.4),
            ring((0.78, 0.30), 0.44, 0xcfe8ff, 0.30, 0.020, 0.7),
        ],
    },
    // And for the light look.
    Scene {
        name: "frost",
        ground: (0xeaf4fb, 0xcfe0f2),
        parts: &[
            glow((0.74, 0.28), (1.5, 1.2), 0xffffff, 0.85, (0.12, 0.08), (1, 1), 0.2),
            glow((0.22, 0.74), (1.4, 1.1), 0x8fc4ee, 0.60, (0.18, 0.10), (1, 2), 0.6),
            glow((0.86, 0.86), (1.2, 0.9), 0xb3bdf5, 0.55, (0.16, 0.08), (2, 1), 0.9),
            pane((0.330, 0.430), (0.42, 0.42), 0xffffff, 0.46, 0.1),
            pane((0.510, 0.330), (0.18, 0.22), 0xffffff, 0.40, 0.4),
            pane((0.530, 0.590), (0.26, 0.26), 0xffffff, 0.50, 0.7),
        ],
    },
    Scene {
        name: "citrus",
        ground: (0xfff3d6, 0xffc48a),
        parts: &[
            glow((0.30, 0.24), (1.4, 1.2), 0xffffff, 0.80, (0.10, 0.08), (1, 1), 0.0),
            glow((0.82, 0.70), (1.5, 1.3), 0xff8f5a, 0.62, (0.16, 0.10), (1, 2), 0.4),
            glow((0.20, 0.88), (1.2, 0.9), 0xffd84a, 0.60, (0.18, 0.08), (2, 1), 0.7),
            ring((0.72, 0.54), 0.96, 0xffffff, 0.46, 0.012, 0.1),
            ring((0.72, 0.54), 0.64, 0xffffff, 0.54, 0.018, 0.4),
            ring((0.72, 0.54), 0.34, 0xffffff, 0.62, 0.024, 0.7),
        ],
    },
    Scene {
        name: "blossom",
        ground: (0xfdeaf1, 0xf7c9dc),
        parts: &[
            glow((0.66, 0.36), (1.2, 1.0), 0xffffff, 0.80, (0.06, 0.04), (1, 1), 0.0),
            glow((0.18, 0.30), (1.3, 1.0), 0xd9c6ff, 0.60, (0.16, 0.08), (1, 2), 0.5),
            hill(0.94, 0xf5b3cd, 0.62, 0.06, 1, 0.20),
            hill(1.04, 0xe793bb, 0.74, 0.08, 1, 0.52),
            hill(1.14, 0xc878b0, 0.84, 0.10, 2, 0.81),
            hill(1.23, 0x9a5fa0, 0.94, 0.12, 2, 0.02),
        ],
    },
];

pub fn find(name: &str) -> Option<&'static Scene> {
    ALL.iter().find(|s| s.name == name)
}

/// Room for the shadow of a pane, in parts of the height of the screen.
const SHADE: f32 = 0.05;

impl Part {
    /// How large its picture is, on a screen of that size.
    pub fn extent(&self, w: f32, h: f32) -> (f32, f32) {
        match self.kind {
            Kind::Hill => (w + 2.2 * self.sway.0 * h, self.size.1 * h),
            Kind::Pane => ((self.size.0 + 2.0 * SHADE) * h, (self.size.1 + 2.0 * SHADE) * h),
            _ => (self.size.0 * h, self.size.1 * h),
        }
    }
    /// The upper left corner of its picture and how much of it is there; `t` goes from 0 to 1.
    pub fn place(&self, w: f32, h: f32, t: f32) -> (f32, f32, f32) {
        let (pw, ph) = self.extent(w, h);
        let turn = |n: u8| TAU * (n as f32 * t + self.phase);
        // Panes and rings keep their distance to each other on wide and on narrow screens.
        let at = if matches!(self.kind, Kind::Pane | Kind::Ring | Kind::Disc) { w / 2.0 + (self.at.0 - 0.5) * h * 16.0 / 9.0 } else { self.at.0 * w };
        let x = at - pw / 2.0 + self.sway.0 * h * turn(self.turns.0).sin();
        let y = self.at.1 * h - ph / 2.0 + self.sway.1 * h * turn(self.turns.1).cos();
        (x, y, 1.0 - self.breathe * (0.5 + 0.5 * turn(1).sin()))
    }
    /// The colour of one point of it, `x`, `y` in pixels of its picture: red, green, blue and how solid, multiplied already.
    fn shade(&self, x: f32, y: f32, (pw, ph): (f32, f32), h: f32) -> [f32; 4] {
        let c = rgb(self.colour);
        let (u, v) = (x / pw, y / ph);
        let of = |c: Color, a: f32| {
            let a = a.clamp(0.0, 1.0);
            [c.r * a, c.g * a, c.b * a, a]
        };
        match self.kind {
            Kind::Glow => {
                let d = (2.0 * u - 1.0).powi(2) + (2.0 * v - 1.0).powi(2);
                of(c, self.alpha * (1.0 - d).max(0.0).powi(2))
            }
            Kind::Pane => {
                let (m, r) = (SHADE * h, 0.042 * h);
                let (qx, qy) = ((x - pw / 2.0).abs() - (pw / 2.0 - m) + r, (y - ph / 2.0).abs() - (ph / 2.0 - m) + r);
                let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
                let inside = (0.5 - d).clamp(0.0, 1.0);
                let slant = (u + v) / 2.0;
                let line = (1.0 - (d + 1.2).abs() / 1.2).clamp(0.0, 1.0) * (0.55 - 0.45 * slant);
                let glass = of(c, self.alpha * (1.35 - slant) + line);
                let shadow = 0.34 * (1.0 - 1.3 * self.alpha) * (1.0 - d.max(0.0) / m).max(0.0).powi(3) * (1.0 - inside);
                [glass[0] * inside, glass[1] * inside, glass[2] * inside, glass[3] * inside + shadow]
            }
            Kind::Ring => {
                let (dx, dy) = (2.0 * u - 1.0, 2.0 * v - 1.0);
                // From the inner edge to the outer one, which is the brighter.
                let at = (dx.hypot(dy) - 0.80) / 0.18;
                let soft = 2.5 / (0.09 * pw);
                let cover = (at / soft).clamp(0.0, 1.0) * ((1.0 - at) / soft).clamp(0.0, 1.0);
                let light = 0.55 - 0.45 * (dx + dy) / 1.4;
                of(c, self.alpha * cover * light * (0.35 + 0.65 * at.clamp(0.0, 1.0).powi(2)))
            }
            Kind::Disc => of(c, self.alpha * ((1.0 - (2.0 * u - 1.0).hypot(2.0 * v - 1.0)) * pw / 2.0).clamp(0.0, 1.0)),
            Kind::Hill => {
                let line = 0.20 + 0.11 * (TAU * (u * 1.1 + self.phase)).sin() + 0.05 * (TAU * (u * 2.3 + self.phase * 2.0)).sin();
                let below = (v - line) * ph;
                let depth = (below / (0.45 * h)).clamp(0.0, 1.0);
                let crest = 0.16 * (1.0 - below / (0.05 * h)).clamp(0.0, 1.0);
                of(c.mix(rgb(0), 0.42 * depth).mix(rgb(0xffffff), crest), self.alpha * (below + 0.5).clamp(0.0, 1.0))
            }
        }
    }
    /// Its picture, blue first. Soft lights need no more than a small one.
    pub fn picture(&self, w: f32, h: f32) -> (u32, u32, Vec<u8>) {
        let full = self.extent(w, h);
        let k = if self.kind == Kind::Glow { (384.0 / full.0.max(full.1)).min(1.0) } else { 1.0 };
        let (pw, ph) = ((full.0 * k).round().max(1.0) as u32, (full.1 * k).round().max(1.0) as u32);
        let step = (full.0 / pw as f32, full.1 / ph as f32);
        let px = rows(pw, ph, |x, y| self.shade((x as f32 + 0.5) * step.0, (y as f32 + 0.5) * step.1, full, h));
        (pw, ph, px)
    }
}

impl Scene {
    fn floor(&self, u: f32, v: f32) -> Color {
        rgb(self.ground.0).mix(rgb(self.ground.1), (0.3 * u + 0.7 * v).clamp(0.0, 1.0))
    }
    /// What lies below all parts.
    pub fn bottom(&self, w: u32, h: u32) -> Vec<u8> {
        rows(w, h, |x, y| {
            let c = self.floor(x as f32 / w as f32, y as f32 / h as f32);
            [c.r, c.g, c.b, 1.0]
        })
    }
    /// All of it, as it is at the beginning.
    pub fn still(&self, w: u32, h: u32) -> Vec<u8> {
        let (fw, fh) = (w as f32, h as f32);
        let parts: Vec<_> = self.parts.iter().map(|p| (p, p.extent(fw, fh), p.place(fw, fh, 0.0))).collect();
        rows(w, h, |x, y| {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            let c = self.floor(x / fw, y / fh);
            let mut out = [c.r, c.g, c.b, 1.0];
            for (p, size, (l, t, much)) in &parts {
                let (px, py) = (x - l, y - t);
                if px < 0.0 || py < 0.0 || px >= size.0 || py >= size.1 {
                    continue;
                }
                let s = p.shade(px, py, *size, fh);
                let rest = 1.0 - s[3] * much;
                (0..3).for_each(|i| out[i] = s[i] * much + out[i] * rest);
            }
            out
        })
    }
}

/// Every pixel, on as many threads as there are processors to spare. A grain finer than one step of brightness
/// keeps dark colours from showing in stripes.
fn rows(w: u32, h: u32, at: impl Fn(u32, u32) -> [f32; 4] + Sync) -> Vec<u8> {
    let mut out = vec![0u8; w as usize * h as usize * 4];
    let line = w as usize * 4;
    let n = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 8);
    let share = (h as usize).div_ceil(n).max(1);
    std::thread::scope(|s| {
        for (i, part) in out.chunks_mut(share * line).enumerate() {
            let at = &at;
            s.spawn(move || {
                for (r, row) in part.chunks_mut(line).enumerate() {
                    let y = (i * share + r) as u32;
                    for (x, p) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let c = at(x as u32, y);
                        let grain = grain(x as u32, y);
                        let a = (c[3] * 255.0 + grain).clamp(0.0, 255.0).floor();
                        let one = |v: f32| (v * 255.0 + grain).clamp(0.0, a).floor() as u8;
                        *p = [one(c[2]), one(c[1]), one(c[0]), a as u8];
                    }
                }
            });
        }
    });
    out
}
/// From 0 to 1, another one for every pixel, the same each time.
fn grain(x: u32, y: u32) -> f32 {
    let n = x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca77);
    let n = (n ^ n >> 15).wrapping_mul(0x2c1b_3c6d);
    ((n ^ n >> 12) & 0xffff) as f32 / 65536.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_end_fits_the_beginning() {
        for s in &ALL {
            for p in s.parts {
                let (a, b) = (p.place(1920.0, 1080.0, 0.0), p.place(1920.0, 1080.0, 1.0));
                assert!((a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.05 && (a.2 - b.2).abs() < 0.001, "{}", s.name);
            }
        }
    }
    #[test]
    fn hills_have_no_end_in_sight() {
        for (w, h) in [(1920.0, 1080.0), (1080.0, 1920.0), (3440.0, 1440.0)] {
            for (s, p) in ALL.iter().flat_map(|s| s.parts.iter().filter(|p| p.kind == Kind::Hill).map(move |p| (s, p))) {
                let (pw, ph) = p.extent(w, h);
                for t in 0..100 {
                    let (x, y, _) = p.place(w, h, t as f32 / 100.0);
                    assert!(x <= 0.0 && x + pw >= w && y + ph >= h, "{} at {t}", s.name);
                }
            }
        }
    }
    #[test]
    fn a_picture_is_solid_and_a_part_is_multiplied() {
        for s in &ALL {
            assert_eq!(find(s.name).unwrap().ground, s.ground);
            let p = s.still(64, 36);
            assert!(p.len() == 64 * 36 * 4 && p.as_chunks::<4>().0.iter().all(|p| p[3] == 255), "{}", s.name);
            for part in s.parts {
                let (w, h, px) = part.picture(160.0, 90.0);
                assert_eq!(px.len(), (w * h * 4) as usize);
                assert!(px.as_chunks::<4>().0.iter().all(|p| p[0].max(p[1]).max(p[2]) <= p[3]));
            }
        }
        assert!(find("").is_none());
    }
}
