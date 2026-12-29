//! Films all the characters side by side: 5 x 2 pictures, raw BGRA to the standard output, 10 a second. What they do is
//! told in a word, and the look may follow it.
use std::io::Write;
use styled_mate::body::{Body, Heard, Moment};
use styled_mate::cast::ALL;
use styled_mate::climb::{Climb, Step};
use styled_mate::life::Mate;
fn main() {
    let arg = |n: usize| std::env::args().nth(n).unwrap_or_default();
    let (what, look) = (arg(1), arg(2));
    let mut all: Vec<Mate> = ALL.iter().map(|w| Mate::new(*w, if look.is_empty() { "glass" } else { &look }, 77).unwrap()).collect();
    let tall = all[0].tall(234.0);
    // One frame for all of them, whatever each one needs.
    let (w, h, base) = (380u32, 400u32, 330.0f32);
    let mut out = std::io::stdout().lock();
    for f in 0..80 {
        let u = f as f32 / 10.0;
        let mut sheet = vec![0u8; (w * 5 * h * 2 * 4) as usize];
        for (n, p) in all.iter_mut().enumerate() {
            let ground = what == "corner" || what == "ground";
            let room = if what == "corner" { [900.0, 900.0, 80.0, 0.0] } else if ground { [900.0, 900.0, 900.0, 0.0] } else { [900.0; 4] };
            let mut m = Moment { t: 1.0 + u, gone: 0.1, tall, size: (w, h), lift: h as f32 - base, every: 1, room, ..Default::default() };
            let mut line = None;
            let first = f == 0;
            match what.as_str() {
                "sit" => (m.sits, line) = (1.0, Some(base - p.build(tall).seat)),
                "walk" => m.step = Step { walks: 1.0, pace: u * 2.0, ..Default::default() },
                "dance" => m.heard = Heard { plays: true, hit: (1.0 - u * 2.0 % 1.0).powi(2), force: 1.0 },
                "music" => m.heard = Heard { plays: u < 5.0, hit: (1.0 - u * 2.0 % 1.0).powi(2), force: 1.0 },
                "drag" => (m.drags, m.moved) = (u < 5.0, ((u * 4.0).cos() * 60.0, 0.0)),
                "click" => m.clicks = (f == 5) as u32,
                "sleep" => (m.idle, m.clicks) = (500.0, (f == 40) as u32),
                "own" => m.clicks = if f == 2 { 2 } else { 0 },
                "menu" | "ground" | "corner" => m.doubles = (f == 2) as u32,
                "time" if first => p.told("words", 1.0),
                "note" if first => p.told("note\t4\tMail\tAlex\tSee you at eight tonight?", 1.0),
                "call" if first => p.told("ring\tAlex\t1", 1.0),
                "call" if f == 30 => p.told("talk\tAlex\t1", 4.0),
                "call" if f == 60 => p.told("over", 7.0),
                "missed" if first => p.told("ring\tAlex\t1", 1.0),
                "missed" if f == 8 => p.told("over\tmissed", 1.8),
                "climb" => {
                    let c = Climb { from: (0.0, base + 40.0), sat: false, edge: base - 60.0, build: p.build(tall) };
                    let s = c.at(u * if n == 0 { 0.8 } else { 0.5 }, tall);
                    (m.step, m.sits, line) = (s, s.sits, Some(base - 60.0));
                    m.lift = h as f32 - s.y;
                    if !s.done {
                        m.edge = Some(s.y - (base - 60.0));
                    }
                    if !s.over {
                        m.cut = Some([0.0, base - 60.0, 9999.0, 9999.0]);
                    }
                }
                _ => (),
            }
            if what == "time" && f == 2 {
                p.telling("time", 1.2);
            } else if what == "weather" && f == 2 {
                p.told("weather\t-12°\t4\t0\tRain", 1.2);
                p.telling("weather", 1.2);
            } else if what == "battery" && f == 2 {
                p.telling("timer", 1.2);
            }
            let px = p.picture(&m);
            let (x0, y0) = ((n % 5) as u32 * w, (n / 5) as u32 * h);
            for y in 0..h {
                for x in 0..w {
                    let (i, o) = (((y * w + x) * 4) as usize, (((y0 + y) * w * 5 + x0 + x) * 4) as usize);
                    let back: [f32; 3] = if line.is_some_and(|l| y as f32 >= l) { [250.0, 243.0, 238.0] } else { [96.0, 66.0, 50.0] };
                    let a = 1.0 - px[i + 3] as f32 / 255.0;
                    for k in 0..3 {
                        sheet[o + k] = (px[i + k] as f32 + back[k] * a).min(255.0) as u8;
                    }
                    sheet[o + 3] = 255;
                }
            }
        }
        if out.write_all(&sheet).is_err() {
            return;
        }
    }
}
