//! The colours of the characters: those of a style of Styled, or of a look of their own.

/// Red, green, blue and how much of it is seen.
pub type Col = [f32; 4];
pub const WHITE: Col = [1.0; 4];
pub const fn rgb(v: u32) -> Col {
    [((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0, 1.0]
}
pub const fn white(a: f32) -> Col {
    [1.0, 1.0, 1.0, a]
}
pub fn fade(c: Col, a: f32) -> Col {
    [c[0], c[1], c[2], c[3] * a]
}
/// Degrees, and two shares of a hundred.
pub fn hsl(h: f32, s: f32, l: f32) -> Col {
    let (h, s, l) = (h.rem_euclid(360.0) / 30.0, (s / 100.0).clamp(0.0, 1.0), (l / 100.0).clamp(0.0, 1.0));
    let a = s * l.min(1.0 - l);
    let f = |n: f32| {
        let k = (n + h) % 12.0;
        l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    [f(0.0), f(8.0), f(4.0), 1.0]
}
/// One set of colours: the main ones from light to dark, those that go with them, the eyes and the cheeks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coat {
    pub h: f32,
    pub h2: f32,
    pub r: [Col; 6],
    pub q: [Col; 6],
    pub ink: Col,
    pub rose: Col,
    pub dark: bool,
}
const LIGHTS: [f32; 6] = [86.0, 76.0, 67.0, 59.0, 51.0, 42.0];
fn run(a: f32, b: f32, s: f32, l: [f32; 6]) -> [Col; 6] {
    std::array::from_fn(|i| hsl(a + (b - a) * i as f32 / 5.0, s, l[i]))
}
fn seconds(h: f32) -> [Col; 6] {
    [hsl(h, 85.0, 84.0), hsl(h, 82.0, 72.0), hsl(h, 78.0, 62.0), hsl(h + 4.0, 72.0, 52.0), hsl(h + 6.0, 70.0, 43.0), hsl(h + 8.0, 70.0, 34.0)]
}
fn light(h: f32, h2: f32, s: f32) -> Coat {
    let r = [hsl(h - 8.0, s, 86.0), hsl(h - 5.0, s, 76.0), hsl(h, s, 66.0), hsl(h + 4.0, s * 0.9, 56.0), hsl(h + 8.0, s * 0.88, 47.0), hsl(h + 10.0, s * 0.88, 39.0)];
    Coat { h, h2, r, q: seconds(h2), ink: hsl(h + 10.0, 60.0, 13.0), rose: hsl(345.0, 95.0, 78.0), dark: false }
}
fn night(h: f32, h2: f32, s: f32) -> Coat {
    let r = [hsl(h, s, 70.0), hsl(h, 40.0, 34.0), hsl(h, 38.0, 25.0), hsl(h, 38.0, 19.0), hsl(h, 40.0, 14.0), hsl(h, 45.0, 9.0)];
    Coat { h, h2, r, q: seconds(h2), ink: hsl(h, 100.0, 76.0), rose: hsl(h2, 95.0, 78.0), dark: true }
}
/// The looks one can pick, in the order of the settings.
pub const NAMES: [&str; 16] = ["glass", "ruby", "sakura", "lagoon", "ivory", "terminal", "neon", "contrast", "sunset", "aurora", "gold", "midnight", "mint", "candy", "grape", "coal"];
/// `t` is the time, for one of them never stands still.
pub fn named(name: &str, t: f32) -> Coat {
    match name {
        "ruby" => light(352.0, 28.0, 88.0),
        "sakura" => light(328.0, 280.0, 88.0),
        "lagoon" => light(176.0, 215.0, 68.0),
        "ivory" => light(40.0, 16.0, 72.0),
        "terminal" => night(140.0, 85.0, 90.0),
        "neon" => night(312.0, 190.0, 95.0),
        "contrast" => Coat { r: [WHITE, WHITE, WHITE, rgb(0xeeeeee), rgb(0xcccccc), rgb(0x888888)], ..light(220.0, 45.0, 0.0) },
        "sunset" => Coat { r: run(48.0, -25.0, 95.0, [82.0, 74.0, 66.0, 60.0, 53.0, 44.0]), q: run(330.0, 270.0, 75.0, LIGHTS), ..light(18.0, 330.0, 90.0) },
        "aurora" => {
            let w = t * 12.0 % 360.0;
            Coat { r: run(w + 150.0, w + 300.0, 80.0, LIGHTS), q: run(w + 300.0, w + 400.0, 80.0, LIGHTS), ..light(w + 200.0, w + 320.0, 80.0) }
        }
        "gold" => Coat { r: run(50.0, 28.0, 82.0, [91.0, 76.0, 59.0, 47.0, 37.0, 27.0]), ..light(42.0, 210.0, 80.0) },
        "midnight" => night(232.0, 46.0, 60.0),
        "mint" => Coat { r: run(150.0, 168.0, 58.0, [93.0, 86.0, 78.0, 68.0, 58.0, 48.0]), ..light(156.0, 345.0, 58.0) },
        "candy" => Coat { r: run(325.0, 345.0, 92.0, [95.0, 89.0, 83.0, 76.0, 68.0, 58.0]), q: run(180.0, 192.0, 75.0, [90.0, 80.0, 70.0, 60.0, 50.0, 42.0]), ..light(335.0, 188.0, 92.0) },
        "grape" => light(276.0, 88.0, 72.0),
        "coal" => Coat { r: [0xf2f4f8, 0x5b6069, 0x40444c, 0x2e3138, 0x212329, 0x15171b].map(rgb), ink: WHITE, ..night(220.0, 8.0, 6.0) },
        _ => light(205.0, 262.0, 92.0),
    }
}
/// How it is said which colours to wear: the name of a look, or `accent` with the hue and the saturation of one.
pub fn told(s: &str, t: f32) -> Coat {
    let mut w = s.split(' ');
    if w.next() != Some("accent") {
        return named(s, t);
    }
    let mut n = || w.next().and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite());
    let (h, sat) = (n().unwrap_or(205.0), n().unwrap_or(92.0));
    light(h, h + 57.0, sat.clamp(0.0, 95.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_is_one_of_its_own() {
        let all = NAMES.map(|n| named(n, 0.0));
        for (i, a) in all.iter().enumerate() {
            assert!(all[..i].iter().all(|b| a.r != b.r), "{}", NAMES[i]);
            assert!(a.r.iter().chain(&a.q).all(|c| c.iter().all(|v| (0.0..=1.0).contains(v))));
        }
        assert_ne!(named("aurora", 0.0), named("aurora", 5.0));
        assert_eq!(told("ruby", 0.0), named("ruby", 0.0));
        assert_eq!(told("accent 120 80", 0.0).h, 120.0);
        assert_eq!(told("accent what", 0.0).h, 205.0);
    }
    #[test]
    fn colours_are_mixed_right() {
        let near = |a: Col, b: u32| a.iter().zip(rgb(b)).all(|(x, y)| (x - y).abs() < 0.01);
        assert!(near(hsl(0.0, 100.0, 50.0), 0xff0000) && near(hsl(480.0, 100.0, 50.0), 0x00ff00) && near(hsl(210.0, 50.0, 40.0), 0x336699));
    }
}
