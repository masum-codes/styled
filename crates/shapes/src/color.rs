//! Colours: the accent taken from the wallpaper and the palettes built from it.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

pub const fn rgb(hex: u32) -> Color {
    Color { r: ((hex >> 16) & 255) as f32 / 255.0, g: ((hex >> 8) & 255) as f32 / 255.0, b: (hex & 255) as f32 / 255.0, a: 1.0 }
}

impl Color {
    pub const WHITE: Color = rgb(0xffffff);
    pub const BLACK: Color = rgb(0);
    pub const fn alpha(self, a: f32) -> Color {
        Color { a, ..self }
    }
    pub fn mix(self, o: Color, t: f32) -> Color {
        let m = |a: f32, b: f32| a + (b - a) * t;
        Color { r: m(self.r, o.r), g: m(self.g, o.g), b: m(self.b, o.b), a: m(self.a, o.a) }
    }
    pub fn luminance(self) -> f32 {
        let f = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(self.r) + 0.7152 * f(self.g) + 0.0722 * f(self.b)
    }
    pub fn contrast(self, o: Color) -> f32 {
        let (a, b) = (self.luminance(), o.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    pub fn hsl(self) -> (f32, f32, f32) {
        let (mx, mn) = (self.r.max(self.g).max(self.b), self.r.min(self.g).min(self.b));
        let (l, d) = ((mx + mn) / 2.0, mx - mn);
        if d < 1e-5 {
            return (0.0, 0.0, l);
        }
        let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-5);
        let h = if mx == self.r {
            ((self.g - self.b) / d).rem_euclid(6.0)
        } else if mx == self.g {
            (self.b - self.r) / d + 2.0
        } else {
            (self.r - self.g) / d + 4.0
        };
        (h * 60.0, s.min(1.0), l)
    }
    pub fn from_hsl(h: f32, s: f32, l: f32) -> Color {
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let hp = h.rem_euclid(360.0) / 60.0;
        let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
        let (r, g, b) = match hp as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = l - c / 2.0;
        Color { r: r + m, g: g + m, b: b + m, a: 1.0 }
    }
    /// Hue in degrees, saturation and brightness, as colour pickers have them.
    pub fn hsv(self) -> (f32, f32, f32) {
        let (mx, mn) = (self.r.max(self.g).max(self.b), self.r.min(self.g).min(self.b));
        (self.hsl().0, if mx > 0.0 { (mx - mn) / mx } else { 0.0 }, mx)
    }
    pub fn from_hsv((h, s, v): (f32, f32, f32)) -> Color {
        let l = v * (1.0 - s / 2.0);
        let m = l.min(1.0 - l);
        Color::from_hsl(h, if m > 1e-5 { (v - l) / m } else { 0.0 }, l)
    }
    pub fn hex(self) -> String {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{:02x}{:02x}{:02x}", q(self.r), q(self.g), q(self.b))
    }
    pub fn parse(s: &str) -> Option<Color> {
        let h = s.trim().trim_start_matches('#');
        (h.len() == 6).then(|| u32::from_str_radix(h, 16).ok()).flatten().map(rgb)
    }
}

/// The hue covering the most of an image, weighted towards colours that read as colours.
/// `None` for a grey image.
pub fn accent(rgba: &[u8]) -> Option<Color> {
    let mut w = [0f32; 36];
    let mut sum = [(0f32, 0f32, 0f32); 36];
    let mut n = 0f32;
    for p in rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 128) {
        let c = Color { r: p[0] as f32 / 255.0, g: p[1] as f32 / 255.0, b: p[2] as f32 / 255.0, a: 1.0 };
        let (h, s, l) = c.hsl();
        n += 1.0;
        let k = s * (1.0 - (2.0 * l - 1.0).abs()).powf(0.7);
        if k < 0.06 {
            continue;
        }
        let i = (h / 10.0) as usize % 36;
        w[i] += k;
        sum[i].0 += c.r * k;
        sum[i].1 += c.g * k;
        sum[i].2 += c.b * k;
    }
    let smooth = |i: usize| w[i] + 0.6 * (w[(i + 1) % 36] + w[(i + 35) % 36]);
    let i = (0..36).max_by(|&a, &b| smooth(a).total_cmp(&smooth(b)))?;
    if w[i] < n * 0.004 || w[i] == 0.0 {
        return None;
    }
    let c = Color { r: sum[i].0 / w[i], g: sum[i].1 / w[i], b: sum[i].2 / w[i], a: 1.0 };
    Some(vivid(c))
}

/// Same hue, in the range where it works as an accent on dark and light glass.
pub fn vivid(c: Color) -> Color {
    let (h, s, l) = c.hsl();
    readable(Color::from_hsl(h, s.clamp(0.55, 0.85), l.clamp(0.58, 0.68)))
}
/// Same colour, only lighter where it would be lost on dark glass. A grey one stays grey.
pub fn readable(mut out: Color) -> Color {
    // Blues and violets look darker than their lightness says.
    for _ in 0..8 {
        if out.contrast(rgb(0x131318)) >= 5.0 {
            break;
        }
        out = out.mix(Color::WHITE, 0.08);
    }
    out
}

/// What the surfaces are made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Finish {
    #[default]
    Smooth,
    FluentGlass,
    LiquidGlass,
    IosGlass,
    Frosted,
    Mica,
    Neon,
    Aero,
    Ruby,
    Sakura,
    Lagoon,
    Ivory,
    Terminal,
    Minimal,
    Contrast,
    Flipside,
}

impl Finish {
    pub const ALL: [Finish; 16] = [
        Finish::Smooth,
        Finish::FluentGlass,
        Finish::LiquidGlass,
        Finish::IosGlass,
        Finish::Flipside,
        Finish::Frosted,
        Finish::Mica,
        Finish::Neon,
        Finish::Aero,
        Finish::Ruby,
        Finish::Sakura,
        Finish::Lagoon,
        Finish::Ivory,
        Finish::Terminal,
        Finish::Minimal,
        Finish::Contrast,
    ];
    /// The accent that belongs to a style with colours of its own.
    pub fn own(self) -> Option<Color> {
        Some(rgb(match self {
            Finish::Aero => 0x5cb6f2,
            Finish::Ruby => 0xf25a76,
            Finish::Sakura => 0xf07cb0,
            Finish::Lagoon => 0x34cdbd,
            Finish::Ivory => 0xd3a64f,
            Finish::Terminal => 0x52d681,
            _ => return None,
        }))
    }
    /// Its glass goes from one hue to another, this vivid.
    pub fn hues(self) -> Option<(f32, f32, f32)> {
        Some(match self {
            Finish::Aero => (204.0, 216.0, 0.50),
            Finish::Ruby => (350.0, 340.0, 0.62),
            Finish::Sakura => (334.0, 276.0, 0.34),
            Finish::Lagoon => (170.0, 212.0, 0.58),
            Finish::Ivory => (43.0, 32.0, 0.20),
            Finish::Terminal => (140.0, 150.0, 0.30),
            _ => return None,
        })
    }
    /// Whether anything shines through, so that the strength of the tint matters.
    pub fn clear(self) -> bool {
        !matches!(self, Finish::Minimal | Finish::Contrast)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub text: Color,
    pub dim: Color,
    pub faint: Color,
    pub card: Color,
    /// Buttons and the empty part of sliders, rings and switches.
    pub track: Color,
    /// What fields and pickers sit in, and what lies on top there: the chosen item.
    pub well: Color,
    pub raised: Color,
    /// Under the pointer.
    pub glow: Color,
    pub line: Color,
    pub accent: Color,
    pub on_accent: Color,
    /// Glass tint, top and bottom.
    pub tint: (Color, Color),
    /// The opaque fallback when Windows' transparency effects are off.
    pub solid: Color,
    /// The edge of the glass, top and bottom.
    pub rim: Color,
    pub rim_low: Color,
    /// Light that catches two opposite corners of the edge; what is between them has this share of it. 1 for an even edge.
    pub glint: f32,
    /// How much light lies on the upper part of the glass, 0–1.
    pub sheen: f32,
    /// How vivid what is behind the glass becomes; 1 leaves it as it is.
    pub saturation: f32,
    /// Its opacity is the strength of the shadow.
    pub shadow: Color,
    pub good: Color,
    pub warn: Color,
    pub bad: Color,
}

impl Palette {
    pub fn new(dark: bool, accent: Color, strength: f32) -> Self {
        let (h, _, _) = accent.hsl();
        let strength = strength.clamp(0.3, 0.95);
        let on_accent = if accent.contrast(rgb(0x101014)) >= accent.contrast(Color::WHITE) { rgb(0x101014) } else { Color::WHITE };
        if dark {
            let base = Color::from_hsl(h, 0.16, 0.075);
            let deep = Color::from_hsl(h, 0.20, 0.055);
            Self {
                dark,
                text: rgb(0xf6f6f8),
                dim: Color::WHITE.alpha(0.66),
                faint: Color::WHITE.alpha(0.42),
                card: Color::WHITE.alpha(0.065),
                track: Color::WHITE.alpha(0.12),
                well: Color::WHITE.alpha(0.065),
                raised: Color::WHITE.alpha(0.17),
                glow: Color::WHITE.alpha(0.065),
                line: Color::WHITE.alpha(0.09),
                accent,
                on_accent,
                tint: (base.alpha(strength), deep.alpha((strength + 0.08).min(0.97))),
                solid: Color::from_hsl(h, 0.10, 0.09),
                rim: Color::WHITE.alpha(0.16),
                rim_low: Color::WHITE.alpha(0.048),
                glint: 1.0,
                sheen: 0.0,
                saturation: 1.55,
                shadow: Color::BLACK,
                good: rgb(0x4ade80),
                warn: rgb(0xfbbf24),
                bad: rgb(0xf87171),
            }
        } else {
            // White glass needs more body than black, or a dark wallpaper makes it look dirty.
            let strength = 1.0 - (1.0 - strength) * 0.62;
            let base = Color::from_hsl(h, 0.30, 0.97);
            let mut accent = accent;
            while accent.contrast(Color::WHITE) < 4.5 {
                accent = accent.mix(Color::BLACK, 0.06);
            }
            Self {
                dark,
                text: rgb(0x16161a),
                dim: Color::BLACK.alpha(0.62),
                faint: Color::BLACK.alpha(0.44),
                card: Color::WHITE.alpha(0.46),
                track: Color::BLACK.alpha(0.08),
                well: Color::BLACK.alpha(0.055),
                raised: Color::WHITE.alpha(0.88),
                glow: Color::BLACK.alpha(0.045),
                line: Color::BLACK.alpha(0.08),
                accent,
                on_accent: Color::WHITE,
                tint: (base.alpha(strength), base.mix(Color::from_hsl(h, 0.35, 0.9), 0.6).alpha((strength + 0.06).min(0.97))),
                solid: Color::from_hsl(h, 0.16, 0.95),
                rim: Color::WHITE.alpha(0.7),
                rim_low: Color::WHITE.alpha(0.21),
                glint: 1.0,
                sheen: 0.0,
                saturation: 1.35,
                shadow: Color::BLACK.alpha(0.55),
                good: rgb(0x16a34a),
                warn: rgb(0xb45309),
                bad: rgb(0xdc2626),
            }
        }
    }

    /// The same palette on another material.
    pub fn finish(mut self, f: Finish) -> Self {
        let d = self.dark;
        let by = |dark: f32, light: f32| if d { dark } else { light };
        let ink = if d { Color::WHITE } else { Color::BLACK };
        let (h, _, _) = self.accent.hsl();
        let (top, low) = (self.tint.0.a, self.tint.1.a);
        match f {
            Finish::Smooth => return self,
            // Neutral grey with a crisp edge, as in the acrylic of Windows.
            Finish::FluentGlass => {
                let (a, b) = if d { (rgb(0x2b2b2b), rgb(0x202020)) } else { (rgb(0xfcfcfc), rgb(0xf0f0f0)) };
                self.tint = (a.alpha(top * 0.95), b.alpha(low));
                (self.sheen, self.saturation) = (by(0.03, 0.10), 1.25);
                (self.rim, self.rim_low) = (Color::WHITE.alpha(by(0.24, 0.85)), ink.alpha(0.09));
                self.shadow = Color::BLACK.alpha(by(0.7, 0.4));
            }
            // Hardly any colour, light on the upper edge.
            Finish::LiquidGlass => {
                self.tint = (self.tint.0.alpha(top * by(0.62, 0.72)), self.tint.1.alpha(low * by(0.72, 0.78)));
                (self.sheen, self.saturation) = (by(0.14, 0.32), 1.9);
                (self.rim, self.rim_low) = (Color::WHITE.alpha(by(0.55, 0.95)), Color::WHITE.alpha(by(0.24, 0.55)));
                self.card = Color::WHITE.alpha(by(0.10, 0.36));
                self.shadow = Color::BLACK.alpha(by(0.85, 0.45));
            }
            // As on a phone: thin neutral glass that lets the colours through, white cards, and corners that catch the light.
            Finish::IosGlass => {
                let (a, b) = if d { (rgb(0x1c1c1e), rgb(0x161618)) } else { (rgb(0xf7f7fa), rgb(0xececf1)) };
                self.tint = (a.alpha(top * by(0.58, 0.60)), b.alpha(low * by(0.62, 0.64)));
                (self.sheen, self.saturation) = (by(0.08, 0.22), 2.0);
                (self.rim, self.rim_low) = (Color::WHITE.alpha(by(0.72, 1.0)), Color::WHITE.alpha(by(0.52, 0.9)));
                self.glint = by(0.18, 0.4);
                (self.dim, self.faint) = (ink.alpha(by(0.76, 0.68)), ink.alpha(by(0.54, 0.50)));
                (self.card, self.well) = (Color::WHITE.alpha(by(0.13, 0.42)), ink.alpha(by(0.11, 0.07)));
                (self.track, self.raised) = (ink.alpha(by(0.20, 0.11)), Color::WHITE.alpha(by(0.28, 0.92)));
                self.line = ink.alpha(by(0.12, 0.09));
                self.shadow = Color::BLACK.alpha(by(0.55, 0.32));
                if d {
                    (self.good, self.warn, self.bad) = (rgb(0x30d158), rgb(0xffb340), rgb(0xff6961));
                }
            }
            // That of Flipside (MIT): thin neutral glass, cool in the dark, whose edge is lit above and below.
            Finish::Flipside => {
                let base = if d { Color { r: 0.12, g: 0.13, b: 0.15, a: 1.0 } } else { Color { r: 0.97, g: 0.97, b: 0.98, a: 1.0 } };
                self.tint = (base.alpha(top * by(0.70, 0.74)), base.alpha(low * by(0.72, 0.76)));
                (self.sheen, self.saturation) = (by(0.02, 0.06), 1.25);
                (self.rim, self.rim_low) = (Color::WHITE.alpha(by(0.42, 0.95)), Color::WHITE.alpha(by(0.30, 0.7)));
                self.card = if d { Color::WHITE.alpha(0.07) } else { Color::WHITE.alpha(0.42) };
                (self.track, self.glow) = (ink.alpha(by(0.10, 0.07)), ink.alpha(by(0.07, 0.05)));
                self.raised = if d { Color::WHITE.alpha(0.18) } else { Color::WHITE.alpha(0.9) };
                (self.dim, self.line) = (ink.alpha(by(0.62, 0.58)), ink.alpha(by(0.15, 0.12)));
                self.shadow = Color::BLACK.alpha(by(0.5, 0.3));
            }
            // Milky: what is behind loses its colour.
            Finish::Frosted => {
                let milk = |c: Color, a: f32| c.mix(Color::WHITE, by(0.14, 0.5)).alpha((a * 1.08).min(0.95));
                self.tint = (milk(self.tint.0, top), milk(self.tint.1, low));
                (self.sheen, self.saturation) = (by(0.05, 0.12), 0.7);
                (self.rim, self.rim_low) = (Color::WHITE.alpha(by(0.12, 0.6)), Color::WHITE.alpha(by(0.06, 0.3)));
                self.shadow = Color::BLACK.alpha(by(0.6, 0.35));
            }
            // Nearly solid, in the colour of the wallpaper.
            Finish::Mica => {
                let base = Color::from_hsl(h, by(0.24, 0.38), by(0.11, 0.95));
                self.tint = (base.alpha(0.82 + 0.17 * top), base.alpha(0.82 + 0.17 * low));
                (self.rim, self.rim_low) = (ink.alpha(by(0.10, 0.07)), ink.alpha(by(0.05, 0.10)));
                self.shadow = Color::BLACK.alpha(by(0.45, 0.3));
            }
            // The accent runs along the edge and glows around it.
            Finish::Neon => {
                let base = Color::from_hsl(h, by(0.45, 0.5), by(0.055, 0.97));
                self.tint = (base.alpha((top * 1.15).min(0.96)), base.alpha((low * 1.15).min(0.97)));
                let other = Color::from_hsl(h + 70.0, 0.85, by(0.66, 0.5));
                (self.rim, self.rim_low) = (self.accent, other.alpha(0.85));
                self.card = self.accent.alpha(by(0.09, 0.07));
                self.line = self.accent.alpha(0.24);
                self.shadow = self.accent.alpha(by(0.8, 0.5));
            }
            // Those with colours of their own, whatever the wallpaper is.
            Finish::Aero | Finish::Ruby | Finish::Sakura | Finish::Lagoon | Finish::Ivory | Finish::Terminal => {
                let (from, to, vivid) = f.hues().unwrap_or_default();
                let tones = |up: f32, down: f32| (Color::from_hsl(from, vivid, up), Color::from_hsl(to, vivid, down));
                let (a, b) = match f {
                    Finish::Aero => tones(by(0.21, 0.94), by(0.10, 0.87)),
                    Finish::Terminal => tones(by(0.035, 0.96), by(0.022, 0.93)),
                    Finish::Ivory => tones(by(0.13, 0.955), by(0.075, 0.90)),
                    _ => tones(by(0.155, 0.96), by(0.075, 0.91)),
                };
                let body = match f {
                    Finish::Aero => 0.78,
                    Finish::Terminal => 1.12,
                    _ => 1.0,
                };
                self.tint = (a.alpha((top * body).min(0.96)), b.alpha((low * body).min(0.97)));
                (self.sheen, self.saturation) = match f {
                    Finish::Aero => (by(0.20, 0.42), 1.6),
                    Finish::Terminal => (0.0, 0.8),
                    Finish::Ruby => (by(0.08, 0.20), 1.5),
                    _ => (by(0.05, 0.16), 1.45),
                };
                // The edge is lit in the colour of the style.
                let lit = self.accent.mix(Color::WHITE, by(0.45, 0.7));
                (self.rim, self.rim_low) = match f {
                    Finish::Aero => (Color::WHITE.alpha(by(0.50, 0.95)), lit.alpha(by(0.26, 0.6))),
                    Finish::Terminal => (self.accent.alpha(0.55), self.accent.alpha(0.28)),
                    Finish::Ivory => (self.accent.alpha(0.50), self.accent.alpha(0.22)),
                    _ => (lit.alpha(by(0.34, 0.9)), lit.alpha(by(0.12, 0.5))),
                };
                self.card = if d { lit.alpha(0.075) } else { Color::WHITE.alpha(0.46) };
                self.line = self.accent.alpha(by(0.16, 0.20));
                self.shadow = Color::from_hsl(to, 0.6, 0.05).alpha(by(0.8, 0.4));
                if f == Finish::Terminal {
                    let ink = Color::from_hsl(from, by(0.45, 0.5), by(0.90, 0.09));
                    (self.text, self.dim, self.faint) = (ink, ink.alpha(0.68), ink.alpha(0.46));
                }
            }
            Finish::Minimal => {
                let base = if d { rgb(0x0e0e10) } else { rgb(0xfdfdfd) };
                self.tint = (base, base);
                (self.rim, self.rim_low) = (ink.alpha(0.08), ink.alpha(0.08));
                self.card = ink.alpha(by(0.05, 0.04));
                (self.saturation, self.shadow) = (1.0, Color::BLACK.alpha(0.0));
            }
            // For those who need to see where everything ends.
            Finish::Contrast => {
                let base = if d { Color::BLACK } else { Color::WHITE };
                self.tint = (base, base);
                (self.rim, self.rim_low) = (ink.alpha(0.95), ink.alpha(0.95));
                (self.text, self.dim, self.faint) = (ink, ink.alpha(0.88), ink.alpha(0.72));
                (self.card, self.well) = (ink.alpha(0.10), ink.alpha(0.12));
                (self.track, self.line) = (ink.alpha(0.28), ink.alpha(0.55));
                self.raised = if d { Color::WHITE.alpha(0.32) } else { Color::WHITE };
                self.glow = ink.alpha(0.14);
                (self.saturation, self.shadow) = (1.0, Color::BLACK.alpha(0.0));
            }
        }
        self.solid = self.tint.0.alpha(1.0);
        self
    }

    /// Shadows for a wallpaper of that colour on average. Black ones are right on a dark one, on a light one they look
    /// like dirt: there they are weaker, and a dark shade of its own colour.
    pub fn over(mut self, wall: Color) -> Self {
        let (s, on) = (self.shadow, Self::black_over(wall));
        let own = if s.r.max(s.g).max(s.b) > 0.0 { s } else { on };
        self.shadow = own.alpha(s.a * on.a);
        self
    }
    /// What becomes of a black shadow there, and how much of its strength is left.
    pub fn black_over(wall: Color) -> Color {
        let light = ((0.2126 * wall.r + 0.7152 * wall.g + 0.0722 * wall.b - 0.2) / 0.55).clamp(0.0, 1.0);
        Color::BLACK.mix(wall.mix(Color::BLACK, 0.72), light).alpha(1.0 - 0.62 * light)
    }

    /// The edge of the glass: from top to bottom, or from corner to corner where those catch the light.
    pub fn edge(&self) -> ([(f32, Color); 4], bool) {
        let (a, b, g) = (self.rim, self.rim_low, self.glint);
        let at = |t: f32| {
            let c = a.mix(b, t);
            c.alpha(c.a * g)
        };
        ([(0.0, a), (0.34, at(0.34)), (0.66, at(0.66)), (1.0, b)], g < 1.0)
    }

    /// The tint of the glass from top to bottom, with the light on it.
    pub fn stops(&self) -> [(f32, Color); 3] {
        const END: f32 = 0.3;
        let s = self.sheen;
        let c = self.tint.0;
        let a = s + c.a * (1.0 - s);
        let lit = if s > 0.0 { c.mix(Color::WHITE, s / a).alpha(a) } else { c };
        [(0.0, lit), (END, c.mix(self.tint.1, END)), (1.0, self.tint.1)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shadows_suit_the_wallpaper() {
        for dark in [true, false] {
            let p = Palette::new(dark, rgb(0x7aa2f7), 0.5);
            assert_eq!(p.clone().over(rgb(0x101418)).shadow, p.shadow, "nothing changes on a dark one");
            let (mid, light) = (p.clone().over(rgb(0x7a7090)).shadow, p.clone().over(rgb(0xf0e6f4)).shadow);
            assert!(mid.a < p.shadow.a && light.a < mid.a && light.a > 0.3 * p.shadow.a, "{mid:?} {light:?}");
            assert!(light.g < light.r && light.r < 0.4, "a dark shade of its colour: {light:?}");
        }
        let neon = Palette::new(true, rgb(0x7aa2f7), 0.5).finish(Finish::Neon);
        let on = neon.clone().over(Color::WHITE).shadow;
        assert_eq!((on.r, on.g, on.b), (neon.shadow.r, neon.shadow.g, neon.shadow.b), "that glows in its own colour");
    }
    #[test]
    fn hsl_round_trip() {
        for c in [0x336699, 0xffcc00, 0x10ff80, 0x7f7f7f, 0xd76689] {
            let (h, s, l) = rgb(c).hsl();
            assert_eq!(Color::from_hsl(h, s, l).hex(), rgb(c).hex());
            assert_eq!(Color::from_hsv(rgb(c).hsv()).hex(), rgb(c).hex());
        }
    }
    #[test]
    fn the_ends_of_a_colour_picker() {
        let hex = |h, s, v| Color::from_hsv((h, s, v)).hex();
        assert_eq!([hex(0.0, 1.0, 1.0), hex(360.0, 1.0, 1.0), hex(240.0, 1.0, 1.0)], ["#ff0000", "#ff0000", "#0000ff"]);
        assert_eq!([hex(90.0, 0.0, 1.0), hex(90.0, 1.0, 0.0), hex(90.0, 0.0, 0.0)], ["#ffffff", "#000000", "#000000"]);
    }
    #[test]
    fn a_dull_colour_becomes_readable_and_keeps_its_hue() {
        let c = readable(rgb(0x7b797d));
        assert!(c.contrast(rgb(0x131318)) >= 5.0);
        assert!(c.hsl().1 < 0.1, "grey stays grey");
        assert_eq!(readable(Color::WHITE), Color::WHITE);
    }
    #[test]
    fn accent_follows_the_image() {
        let img = |hex: u32, n: usize| [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255].repeat(n);
        let mut px = img(0x808080, 600);
        px.extend(img(0xd05070, 300));
        px.extend(img(0x3060c0, 100));
        let (h, ..) = accent(&px).unwrap().hsl();
        assert!(!(20.0..=330.0).contains(&h), "{h}");
        assert_eq!(accent(&img(0x404040, 100)), None);
        assert_eq!(accent(&[]), None);
    }
    #[test]
    fn text_is_readable_on_every_accent() {
        for h in (0..360).step_by(15) {
            for dark in [true, false] {
                for f in Finish::ALL {
                    let p = Palette::new(dark, vivid(Color::from_hsl(h as f32, 0.9, 0.4)), 0.7).finish(f);
                    assert!(p.text.contrast(p.solid) > 7.0, "{f:?} hue {h} dark {dark}: {}", p.text.contrast(p.solid));
                    assert!(p.on_accent.contrast(p.accent) > 3.0, "hue {h} dark {dark}: {}", p.on_accent.contrast(p.accent));
                }
            }
        }
    }
    #[test]
    fn styles_with_colours_of_their_own() {
        for f in Finish::ALL {
            assert_eq!(f.own().is_some(), f.hues().is_some(), "{f:?}");
            let Some(own) = f.own() else { continue };
            for dark in [true, false] {
                let glass = |accent| Palette::new(dark, accent, 0.7).finish(f);
                let p = glass(own);
                assert_eq!(p.tint, glass(rgb(0x7aa2f7)).tint, "{f:?} is the same on every wallpaper");
                assert!(p.text.contrast(p.solid) > 7.0 && p.accent.contrast(p.solid) > 3.0, "{f:?} {dark}: {}", p.accent.contrast(p.solid));
                assert!(p.on_accent.contrast(p.accent) > 3.0, "{f:?} {dark}");
            }
        }
    }
    #[test]
    fn every_finish_keeps_its_colours_in_range() {
        for (f, dark, t) in Finish::ALL.into_iter().flat_map(|f| [(f, true, 0.3), (f, true, 0.95), (f, false, 0.3), (f, false, 0.95)]) {
            let p = Palette::new(dark, rgb(0x7aa2f7), t).finish(f);
            for c in p.stops().map(|s| s.1).into_iter().chain(p.edge().0.map(|s| s.1)).chain([p.shadow, p.card]) {
                assert!([c.r, c.g, c.b, c.a].iter().all(|v| (0.0..=1.0).contains(v)), "{f:?} {c:?}");
            }
        }
    }
}
