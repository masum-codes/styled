//! The six with a smooth outline. Their lengths are 1.62 units each.
use super::*;

/// Between a pixelated and a smooth line lies the same face.
fn face(a: &mut Art, x: f32, y: f32, s: f32, o: Face) {
    let p = a.g.p;
    a.g.save();
    a.g.mv(x, y);
    a.g.size(s, s);
    a.g.mv(o.look.0, o.look.1);
    a.g.el(-19.0, 6.0, 5.0, 3.0, fade(p.rose, 0.7));
    a.g.el(19.0, 6.0, 5.0, 3.0, fade(p.rose, 0.7));
    for e in [-11.0, 11.0] {
        if o.mood == Mood::Happy {
            a.g.stroke(&Path::new().arc(e, 2.0, 4.5, PI * 1.1, PI * 1.9), 3.0, p.ink);
        } else if o.shut {
            a.g.stroke(&Path::new().arc(e, -2.0, 4.5, PI * 0.12, PI * 0.88), 2.6, p.ink);
        } else {
            a.g.el(e, 0.0, 4.4, 6.0, p.ink);
            a.g.el(e - 1.4, -2.4, 1.7, 2.1, white(1.0));
            a.g.el(e + 1.5, 2.4, 0.9, 1.0, white(1.0));
        }
    }
    match o.mood {
        Mood::Oh => a.g.el(0.0, 8.0, 2.6, 3.4, p.ink),
        Mood::Happy => a.g.flat(&Path::new().arc(0.0, 5.0, 4.6, 0.0, PI).z(), p.ink),
        Mood::Calm => a.g.stroke(&Path::new().arc(0.0, 5.0, if o.shut { 2.0 } else { 3.6 }, PI * 0.15, PI * 0.85), 2.2, p.ink),
    }
    a.g.restore();
}
fn f(mood: Mood, look: P) -> Face {
    Face { mood, look, ..Default::default() }
}
fn talks(c: &Cue, look: P) -> Face {
    Face { mood: happy(si(c.now * 1.1) > 0.3), shut: c.shut, look }
}
/// An envelope with something new in it.
fn letter(a: &mut Art, x: f32, y: f32, w: f32, k: f32, r: f32) {
    if k <= 0.0 {
        return;
    }
    let p = a.g.p;
    a.g.save();
    a.g.mv(x, y);
    a.g.turn(r);
    a.g.size(k, k);
    let h = w * 0.68;
    let sheet = Path::rr(-w / 2.0, -h / 2.0, w, h, 4.0);
    a.g.flat(&sheet, rgb(0xfdfefe));
    a.g.stroke(&sheet, 2.0, p.q[3]);
    a.g.line(&[(-w / 2.0 + 2.0, -h / 2.0 + 2.0), (0.0, h * 0.1), (w / 2.0 - 2.0, -h / 2.0 + 2.0)], 2.0, p.q[3]);
    a.g.el(w / 2.0 - 1.0, -h / 2.0 + 1.0, 5.5, 5.5, p.rose);
    a.g.restore();
}
fn mobile(a: &mut Art, x: f32, y: f32, s: f32, r: f32, on: bool) {
    a.g.save();
    a.g.mv(x, y);
    a.g.turn(r);
    a.g.size(s, s);
    let case = Path::rr(-10.0, -17.0, 20.0, 34.0, 4.5);
    a.g.flat(&case, rgb(0x10182e));
    a.g.stroke(&case, 1.4, white(0.75));
    a.g.flat(&Path::rr(-7.5, -14.0, 15.0, 28.0, 2.5), if on { GREEN } else { rgb(0x22304f) });
    a.handset(0.0, 0.0, 0.45, -PI * 0.75, white(1.0));
    a.g.restore();
}
/// Half an ellipse, from the angle `from` on, `rx` and `ry` large.
fn bow(rx: f32, ry: f32, from: f32, to: f32) -> Path {
    let n = 32;
    Path::of(&(0..=n).map(|i| from + (to - from) * i as f32 / n as f32).map(|w| (co(w) * rx, si(w) * ry)).collect::<Vec<_>>())
}
/// Headphones with a microphone, `k` of the way on, around a head at `x`, `y`.
fn headset(a: &mut Art, k: f32, x: f32, y: f32, rx: f32, ry: f32, s: f32) {
    if k <= 0.0 {
        return;
    }
    a.g.save();
    a.g.a = cl(k * 2.0);
    a.g.mv(x, y - (1.0 - ease(k)) * 26.0);
    cans(a, rx, ry, s, true);
    a.g.restore();
}
/// Those for music, behind the head or before it.
fn phones(a: &mut Art, front: bool, x: f32, y: f32, rx: f32, ry: f32, s: f32) {
    if let Some((_, small, up)) = crate::dots::put_on(a.l.wear).filter(|w| w.0 == front) {
        a.g.save();
        a.g.mv(x, y - up * (ry + 14.0 * s));
        a.g.size(small, small);
        cans(a, rx, ry, s, false);
        a.g.restore();
    }
}
fn cans(a: &mut Art, rx: f32, ry: f32, s: f32, mic: bool) {
    let p = a.g.p;
    let band = if p.dark { p.r[1] } else { p.q[4] };
    a.g.stroke(&bow(rx, ry, PI, TAU), 5.0 * s, band);
    a.g.stroke(&bow(rx, ry, PI * 1.05, PI * 1.9), 1.8 * s, if p.dark { p.r[0] } else { p.q[2] });
    if mic {
        a.g.stroke(&Path::new().m(-rx, 6.0 * s).q(-rx + s, 17.0 * s, -rx + 15.0 * s, 17.0 * s), 2.4 * s, band);
        a.g.el(-rx + 16.0 * s, 17.0 * s, 3.6 * s, 2.8 * s, p.q[0]);
    }
    for d in [-1.0, 1.0] {
        a.g.fill(&Path::rr(d * rx - 5.5 * s, -9.0 * s, 11.0 * s, 20.0 * s, 5.0 * s), Fill::Line((0.0, -10.0 * s), (0.0, 11.0 * s), &[(0.0, p.q[1]), (1.0, p.q[3])]));
        a.g.el(d * rx - 2.0 * s, -4.0 * s, 1.5 * s, 3.0 * s, white(0.55));
    }
}
fn small(a: &mut Art, x: f32, y: f32, k: f32, s: &str) {
    a.g.save();
    a.g.mv(x, y);
    a.g.size(1.0 / Z, 1.0 / Z);
    a.pill(0.0, 0.0, k, s);
    a.g.restore();
}

// ---------- Drop, a bead of glass
struct Dr<'a> {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    lean: f32,
    wob: f32,
    bub: &'a [(f32, f32, f32)],
    f: Option<Face>,
}
impl Default for Dr<'_> {
    fn default() -> Self {
        Dr { x: 0.0, y: 0.0, w: 34.0, h: 62.0, lean: 0.0, wob: 0.0, bub: &[], f: Some(Face::default()) }
    }
}
fn bead(a: &mut Art, o: Dr) {
    let (x, y, w, h, n) = (o.x, o.y, o.w, o.h, o.lean);
    let set = |a: &mut Art, front: bool| {
        a.g.save();
        a.g.mv(x, y);
        a.g.turn(n * 0.012);
        phones(a, front, 0.0, -h * 0.39, w * 1.03, h * 0.68, (w / 34.0).min(1.0));
        a.g.restore();
    };
    set(a, false);
    glass(a, o);
    set(a, true);
}
fn glass(a: &mut Art, o: Dr) {
    let p = a.g.p;
    let (w, h, n, b) = (o.w, o.h, o.lean, o.wob);
    a.g.save();
    a.g.mv(o.x, o.y);
    let path = Path::new().m(-w * 0.55, 0.0).c(-w * 1.42, 0.0, -w * (1.02 - b) + n * 0.5, -h, n, -h).c(w * (1.02 + b) + n * 0.5, -h, w * 1.42, 0.0, w * 0.55, 0.0).z();
    let v = if p.dark { 0.92 } else { 0.86 };
    a.g.fill(&path, Fill::Line((-w, -h), (w * 0.6, 0.0), &[(0.0, fade(p.r[0], v)), (0.45, fade(p.r[2], v)), (1.0, fade(if p.dark { p.r[4] } else { p.q[2] }, v))]));
    a.g.clip(&path);
    let c = (n * 0.2 + w * 0.2, -h * 0.12);
    a.g.fill(&path, Fill::Round { from: c, at: c, r: w * 1.1, to: &[(0.0, white(0.55)), (1.0, white(0.0))] });
    for q in o.bub {
        a.g.el(q.0 * w, -q.1 * h, q.2, q.2, white(0.45));
    }
    a.g.unclip();
    a.g.stroke(&path, 1.6, if p.dark { p.r[0] } else { white(0.75) });
    a.g.elt(-w * 0.42 + n * 0.6, -h * 0.74, w * 0.17, h * 0.075, -0.7, white(0.85));
    a.g.elt(-w * 0.62 + n * 0.4, -h * 0.55, w * 0.06, h * 0.05, -0.3, white(0.85));
    if let Some(f) = o.f {
        face(a, n * 0.42, -h * 0.4, (w / 34.0).min((h / 50.0).max(0.55)).min(1.0), f);
    }
    a.g.restore();
}
pub fn drop(a: &mut Art, act: Act, c: &Cue) {
    let (t, n, k) = (c.t, c.now, c.k);
    let p = a.g.p;
    if !matches!(act, Act::Climb | Act::Drag | Act::Walk | Act::Sleep) {
        a.shade(c, 0.0, 58.0, 1.0);
    }
    // On a window some of it hangs down over the edge.
    if c.sits && act != Act::Drag {
        a.sm(0.0, 0.0, |a| {
            let (s, d) = (si(n * 2.0), fr(n / 2.0));
            let path = Path::new().m(-30.0, -3.0).c(-30.0, 16.0 + s * 2.0, -14.0, 14.0, -12.0, 2.0).c(-8.0, 4.0, 2.0, 4.0, 6.0, 2.0).c(8.0, 26.0 + s * 3.0, 24.0, 24.0 + s * 3.0, 24.0, -3.0);
            a.g.flat(&path, fade(p.r[2], 0.9));
            a.g.el(15.0, 20.0 + d * d * 30.0, 2.6, 3.6, fade(p.r[2], 1.0 - d));
        });
    }
    match act {
        Act::Idle | Act::Sit => a.sm(0.0, 0.0, |a| {
            let s = si(n * 2.4);
            let (w, h) = if c.sits { (37.0 + s, 54.0 - s * 2.0) } else { (34.0 + s * 1.6, 62.0 - s * 3.0) };
            bead(a, Dr { w, h, lean: si(n * 1.1) * 3.0, bub: &[(0.3, 0.2 + fr(n * 0.12) * 0.6, 2.4), (-0.4, 0.1 + fr(n * 0.17 + 0.3) * 0.6, 1.6)], f: Some(Face { shut: c.shut, look: c.look((5.0, 4.0), (si(n * 0.8) * 4.0, 0.0)), ..Default::default() }), ..Default::default() })
        }),
        // It hops along.
        Act::Walk => {
            let q = fr(c.step.pace.abs() * 0.8);
            let st = cl((q - 0.25) / 0.6);
            let j = si(PI * st);
            let s = if q < 0.25 { si(q / 0.25 * PI) } else if q > 0.85 { si((q - 0.85) / 0.15 * PI) } else { 0.0 } * 0.3;
            // It stays where it is on the ground and moves only in the air.
            let x = (ease(st) - q) * 52.0 * c.dir;
            a.shade(c, x, 58.0 - j * 20.0, 1.0);
            a.sm(x, -j * 52.0, |a| bead(a, Dr { w: 34.0 * (1.0 + s - 0.16 * j), h: 62.0 * (1.0 - s + 0.18 * j), lean: -c.dir * j * 9.0, f: Some(f(Mood::Calm, (c.dir * 6.0, 0.0))), ..Default::default() }))
        }
        // It creeps over the edge as a thin film and gathers on top.
        Act::Climb => {
            let u = seg(t, 0.1, 2.0);
            let j = if t > 2.0 { (-(t - 2.0) * 4.0).exp() * si((t - 2.0) * 16.0) } else { 0.0 };
            let (g, r) = (u.sqrt(), 1.0 - u);
            a.sm(0.0, 0.0, |a| {
                if u > 0.0 && u < 1.0 {
                    a.g.flat(&Path::new().m(-14.0 * r - 6.0, 30.0).q(-10.0 * r, 0.0, -30.6 * g, 0.0).l(30.6 * g, 0.0).q(10.0 * r, 0.0, 14.0 * r + 6.0, 30.0).z(), fade(p.r[1], 0.9));
                }
                if g > 0.03 {
                    bead(a, Dr { w: 34.0 * g * (1.0 + j * 0.2), h: 62.0 * (u * 0.9 + 0.1 * g) * (1.0 - j * 0.2), f: (u >= 0.45).then_some(f(if u < 1.0 { Mood::Oh } else { Mood::Happy }, (0.0, 0.0))), lean: si(t * 7.0) * 5.0 * r, ..Default::default() });
                }
            });
            a.win();
            if u > 0.0 && u < 1.0 {
                let r = si(PI * u);
                a.sm(0.0, 0.0, |a| a.g.flat(&Path::new().m(-26.0 * g, -1.0).c(-20.0 * g, 18.0 * r, -8.0, 10.0 * r, 0.0, 22.0 * r).c(8.0, 10.0 * r, 20.0 * g, 14.0 * r, 26.0 * g, -1.0).z(), fade(p.r[2], 0.8)));
            }
        }
        Act::Dance => {
            let b = c.k * beat(t);
            a.sm(0.0, 0.0, |a| {
                for x in [-52.0, 52.0] {
                    a.g.el(x, -6.0 - si(t * TAU + x).abs() * 34.0, 5.0, 6.0, fade(p.q[1], 0.9));
                }
                bead(a, Dr { w: 34.0 * (1.0 + 0.22 * b), h: 66.0 * (1.0 - 0.22 * b), wob: 0.28 * si(t * TAU), lean: 14.0 * si(t * TAU), f: Some(f(Mood::Happy, (0.0, 0.0))), ..Default::default() })
            });
            a.notes(n, 122.0, -80.0);
        }
        // It falls apart into three small ones that hop, and comes together again.
        Act::Click => {
            let q = t + 0.2;
            let s = seg(q, 0.35, 0.65) * (1.0 - seg(q, 1.5, 1.85));
            let j = if q > 1.85 { (-(q - 1.85) * 6.0).exp() * si((q - 1.85) * 22.0) } else { 0.0 };
            let hit = q < 0.35;
            a.sm(0.0, 0.0, |a| {
                if s > 0.0 {
                    for i in [-1.0, 0.0, 1.0] {
                        let h = s * si((q - 0.35) * 5.2 + i * 0.8).abs() * 30.0;
                        bead(a, Dr { x: i * 42.0 * s, y: -h, w: mix(34.0, 18.0, s), h: mix(62.0, 32.0, s), f: Some(f(Mood::Happy, (0.0, 0.0))), ..Default::default() });
                    }
                } else {
                    bead(a, Dr { w: 34.0 * (1.0 + j * 0.25) + if hit { 6.0 } else { 0.0 }, h: 62.0 * (1.0 - j * 0.25) - if hit { 14.0 } else { 0.0 }, f: Some(f(happy(q > 1.8), (0.0, 0.0))), ..Default::default() });
                }
            })
        }
        Act::Drag => {
            let m = c.v.0 * 18.0;
            a.sm(0.0, 0.0, |a| {
                let d = fr(n * 1.2);
                if c.held {
                    a.g.save();
                    a.g.mv(0.0, -92.0);
                    a.g.flat(&Path::new().m(-4.0, 0.0).c(-4.0, 22.0, -6.0 - m * 0.65, 30.0, -15.0 - m * 0.65, 46.0).q(-m * 0.65, 37.0, 15.0 - m * 0.65, 46.0).c(6.0 - m * 0.65, 30.0, 4.0, 22.0, 4.0, 0.0).z(), fade(p.r[1], 0.9));
                    a.g.elt(-3.0 - m * 0.3, 26.0, 1.6, 9.0, 0.15, white(0.7));
                    a.g.restore();
                    bead(a, Dr { x: -m, w: 29.0, h: 52.0, lean: m * 0.35, f: Some(f(Mood::Oh, (0.0, -2.0))), ..Default::default() });
                } else {
                    // In the air it is long and thin.
                    bead(a, Dr { w: 28.0, h: 72.0, f: Some(f(Mood::Oh, (0.0, 3.0))), ..Default::default() });
                }
                a.g.el(-m * 1.2, 2.0 + d * d * 34.0, 2.6, 4.0, fade(p.r[2], 1.0 - d));
            })
        }
        // A puddle.
        Act::Sleep => a.sm(0.0, 0.0, |a| {
            let s = si(n * 1.5);
            bead(a, Dr { w: if c.sits { 48.0 } else { 60.0 } + s * 2.0, h: 24.0 + s * 2.0, f: Some(Face { shut: true, ..Default::default() }), ..Default::default() });
            for i in 0..3 {
                let q = fr(n * 0.35 + i as f32 / 3.0);
                a.g.stroke(&Path::ring(26.0 + si(q * 7.0 + i as f32) * 6.0, -26.0 - q * 46.0, 2.0 + q * 5.0), 1.3, white((1.0 - q) * 0.8));
            }
        }),
        // The puddle draws together, shoots up, and wobbles itself into shape.
        Act::Wake => {
            let (g, u) = (seg(t, 0.0, 0.3), seg(t, 0.3, 0.55));
            let j = if t > 0.5 { (-(t - 0.5) * 3.4).exp() * si((t - 0.5) * 15.0) } else { 0.0 };
            let hop = si(PI * cl((t - 0.42) / 0.4)) * 22.0;
            a.sm(0.0, -hop, |a| bead(a, Dr { w: mix(60.0 + 6.0 * g, 34.0, u) * (1.0 - 0.32 * j), h: mix(24.0 - 6.0 * g, 62.0, u) * (1.0 + 0.4 * j), wob: 0.2 * j, f: Some(Face { mood: if t < 1.0 { Mood::Oh } else { Mood::Happy }, shut: t < 0.3, ..Default::default() }), ..Default::default() }));
            let e = cl((t - 0.5) / 0.7);
            if e > 0.0 && e < 1.0 {
                a.sm(0.0, 0.0, |a| {
                    for i in 0..6 {
                        let w = -PI * (i as f32 + 0.5) / 6.0;
                        a.g.el(co(w) * (34.0 + e * 34.0), si(w) * (18.0 + e * 30.0) + e * e * 34.0, 3.4, 4.2, fade(p.r[1], 1.0 - e));
                    }
                })
            }
        }
        // Blows a bubble.
        Act::Own(0) => {
            let (g, u, pop) = (seg(t, 0.4, 2.3), cl((t - 2.4) / 1.5), t > 3.9);
            let blows = if t < 2.4 { g } else { g * (1.0 - ease((t - 2.4) / 0.2)) };
            let mood = if (0.3..2.4).contains(&t) || (pop && t < 4.4) { Mood::Oh } else { happy(t > 4.4) };
            a.sm(0.0, 0.0, |a| {
                bead(a, Dr { w: 34.0 + 4.0 * blows, h: 62.0 - 7.0 * blows, f: Some(f(mood, (if t > 0.4 && t < 4.6 { 3.0 } else { 0.0 }, if t < 2.4 || t > 4.6 { 0.0 } else { -4.0 * u }))), ..Default::default() });
                let r = 3.0 + 19.0 * g;
                let (x, y) = (10.0 + r * 0.9 + u * 12.0 + si(t * 4.0) * 2.0 * u, -20.0 - r * 0.3 - u * 56.0);
                if !pop && t > 0.4 {
                    a.g.el(x, y, r, r, white(0.13));
                    a.g.stroke(&Path::ring(x, y, r), 1.6, p.r[0]);
                    a.g.elt(x - r * 0.4, y - r * 0.45, r * 0.2, r * 0.12, -0.7, white(0.85));
                } else if pop {
                    let e = cl((t - 3.9) / 0.45);
                    for i in 0..9 {
                        let w = i as f32 / 9.0 * TAU;
                        a.g.el(x + co(w) * (r + e * 16.0), y + si(w) * (r + e * 16.0), 2.2, 2.2, fade(p.r[0], 1.0 - e));
                    }
                }
            })
        }
        // Tries a somersault, twice.
        Act::Own(_) => {
            let q = t % 2.5;
            let (u, z) = (cl((q - 0.55) / 0.95), si(PI * cl((q - 0.15) / 0.4)));
            let j = si(PI * u);
            let w = if q > 1.5 { (-(q - 1.5) * 5.0).exp() * si((q - 1.5) * 17.0) } else { 0.0 };
            let (h, wide) = (62.0 * (1.0 - 0.3 * z - 0.28 * w), 34.0 * (1.0 + 0.24 * z + 0.25 * w));
            a.sm(0.0, -j * 130.0, |a| {
                a.g.mv(0.0, -h / 2.0);
                a.g.turn(ease(u) * TAU);
                a.g.mv(0.0, h / 2.0);
                bead(a, Dr { w: wide, h, f: Some(f(if u > 0.0 && u < 1.0 { Mood::Oh } else { happy(q > 1.5) }, (0.0, 0.0))), ..Default::default() });
            })
        }
        // Splashes the buttons out.
        Act::Opens => {
            let j = (-t * 3.2).exp() * si(t * 17.0);
            a.sm(0.0, 0.0, |a| {
                bead(a, Dr { w: 34.0 * (1.0 + 0.35 * j), h: 62.0 * (1.0 - 0.35 * j), f: Some(f(Mood::Happy, c.look((5.0, 4.0), (0.0, 0.0)))), ..Default::default() });
                if t < 0.9 {
                    for i in 0..8 {
                        let (w, d) = (-PI * (i as f32 + 0.5) / 8.0, 30.0 + t * 60.0);
                        a.g.el(co(w) * d, -30.0 + si(w) * d, 4.0, 5.0, fade(p.r[1], 1.0 - t / 0.9));
                    }
                }
            })
        }
        // Shows it inside the glass.
        Act::Tell => a.sm(0.0, 0.0, |a| {
            bead(a, Dr { w: 34.0 + 18.0 * k, h: 62.0 + 8.0 * k, f: (k <= 0.45).then(Face::default), ..Default::default() });
            if k > 0.45 {
                let dots = crate::dots::figures(&c.tell.dots);
                let wide = dots.iter().fold(8.0f32, |m, d| m.max(d.0.abs()));
                let step = (36.0 / wide).min(4.6);
                for (i, (x, y)) in dots.into_iter().enumerate() {
                    let w = si(t * 3.0 + i as f32 * 0.7) * 0.5;
                    a.g.el((x + 0.3) * step, -31.0 + y * step * 1.12 + w, step * 0.48, step * 0.48, white((k - 0.45) / 0.55));
                }
            }
        }),
        // Fishes the letter out of the glass.
        Act::Note => a.sm(0.0, 0.0, |a| {
            let j = (-t * 3.0).exp() * si(t * 16.0);
            bead(a, Dr { w: 36.0 * (1.0 + 0.2 * j), h: 64.0 * (1.0 - 0.2 * j), f: Some(f(if k > 0.8 { Mood::Happy } else { Mood::Oh }, (0.0, -3.0 * k))), ..Default::default() });
            letter(a, 0.0, mix(-20.0, -84.0, k) + si(t * 3.0) * 2.0, 38.0, k, si(t * 2.0) * 0.08);
        }),
        // Buzzes with a phone in the glass.
        Act::Ring => {
            let b = rings(t);
            let v = shakes(t, b);
            a.waves(0.0, -50.0, 66.0, t, b);
            a.sm(v * 2.4, 0.0, |a| {
                bead(a, Dr { w: 36.0 + v.abs() * 3.0, h: 66.0 - v.abs() * 3.0, wob: v * 0.09, f: Some(f(Mood::Oh, (0.0, 6.0))), ..Default::default() });
                mobile(a, 0.0, -49.0, 0.62, v * 0.2, b > 0.4);
            })
        }
        Act::Talk => a.sm(0.0, 0.0, |a| {
            let s = si(n * 2.2);
            bead(a, Dr { w: 34.0 + s, h: 62.0 - s * 2.0, f: Some(talks(c, (si(n * 0.8) * 3.0, 0.0))), ..Default::default() });
            headset(a, k, 0.0, -24.0, 35.0, 42.0, 1.0);
        }),
        Act::Bye => a.sm(0.0, 0.0, |a| bead(a, Dr { h: 64.0, lean: si(t * 8.0) * 15.0, f: Some(f(Mood::Happy, (0.0, 0.0))), ..Default::default() })),
    }
}

// ---------- Puff, a small cloud
struct Pu {
    t: f32,
    x: f32,
    y: f32,
    rot: f32,
    sx: f32,
    sy: f32,
    storm: f32,
    f: Face,
}
impl Default for Pu {
    fn default() -> Self {
        Pu { t: 0.0, x: 0.0, y: 0.0, rot: 0.0, sx: 1.0, sy: 1.0, storm: 0.0, f: Face::default() }
    }
}
fn cloud(a: &mut Art, o: Pu) {
    let (x, y, rot, sx, sy) = (o.x, o.y, o.rot, o.sx, o.sy);
    let set = |a: &mut Art, front: bool| {
        a.g.save();
        a.g.mv(x, y);
        a.g.turn(rot);
        a.g.size(sx, sy);
        phones(a, front, 0.0, -24.0, 44.0, 44.0, 1.0);
        a.g.restore();
    };
    set(a, false);
    mist(a, o);
    set(a, true);
}
fn mist(a: &mut Art, o: Pu) {
    let p = a.g.p;
    a.g.save();
    a.g.mv(o.x, o.y);
    a.g.turn(o.rot);
    a.g.size(o.sx, o.sy);
    let all: Vec<_> = [(-27.0, -20.0, 17.0), (27.0, -19.0, 16.0), (-14.0, -38.0, 20.0), (13.0, -42.0, 22.0), (0.0, -20.0, 24.0), (-15.0, -14.0, 14.0), (15.0, -13.0, 14.0f32)]
        .into_iter().enumerate().map(|(i, c)| (c.0 + si(o.t * 1.7 + i as f32) * 1.2, c.1 + co(o.t * 1.4 + i as f32 * 2.0) * 1.2, c.2)).collect();
    if p.dark {
        for c in &all {
            a.g.stroke(&Path::ring(c.0, c.1, c.2), 3.0, p.r[0]);
        }
    }
    let to = [(0.0, if p.dark { p.r[1] } else { white(1.0) }), (0.5, if p.dark { p.r[2] } else { p.r[0] }), (1.0, if p.dark { p.r[4] } else if o.storm > 0.5 { p.q[3] } else { p.r[2] })];
    for c in &all {
        a.g.fill(&Path::ring(c.0, c.1, c.2), Fill::Line((0.0, -64.0), (0.0, 2.0), &to));
    }
    let c = white(if p.dark { 0.10 } else { 0.75 });
    a.g.elt(-17.0, -46.0, 10.0, 7.0, -0.5, c);
    a.g.elt(9.0, -54.0, 11.0, 7.0, -0.2, c);
    face(a, 0.0, -26.0, 1.0, o.f);
    a.g.restore();
}
fn bolt(a: &mut Art, x: f32, long: f32) {
    let c = if a.g.p.dark { white(1.0) } else { hsl(48.0, 100.0, 72.0) };
    a.g.poly(&[(-4.0, 2.0), (8.0, 2.0), (2.0, 14.0), (9.0, 14.0), (-6.0, long), (-1.0, 19.0), (-8.0, 19.0)].map(|q| (q.0 + x, q.1 - 4.0)), c);
}
pub fn puff(a: &mut Art, act: Act, c: &Cue) {
    let (t, n, k) = (c.t, c.now, c.k);
    let p = a.g.p;
    let wisp = if p.dark { p.r[1] } else { p.r[0] };
    let calm = |look: P| Face { shut: c.shut, look, ..Default::default() };
    // Seated it lies on the edge, with two small legs; else it hovers.
    let up = |y: f32| if c.sits { 7.0 } else { y };
    if !matches!(act, Act::Climb | Act::Drag | Act::Sleep) {
        a.shade(c, 0.0, 46.0, 0.7);
    }
    let legs = |a: &mut Art| {
        if c.sits {
            for s in [-1.0, 1.0] {
                a.g.el(s * 15.0, 2.0 + si(n * 3.0 + s) * 1.5, 8.0, 9.0 + si(n * 3.0 + s) * 2.0, if p.dark { p.r[2] } else { p.r[1] });
            }
        }
    };
    match act {
        Act::Idle | Act::Sit => a.sm(0.0, up(-26.0 + si(n * 1.6) * 6.0), |a| {
            let look = c.look((5.0, 4.0), (si(n * 0.8) * 4.0, 0.0));
            let (sx, sy) = if c.sits { (1.12 + si(n * 1.7) * 0.02, 0.86 - si(n * 1.7) * 0.02) } else { (1.0, 1.0) };
            cloud(a, Pu { t: n, sx, sy, f: calm(look), ..Default::default() });
            legs(a);
        }),
        Act::Walk => {
            for i in 1..4 {
                let q = fr(n * 1.4 + i as f32 / 3.0);
                a.g.el(-c.dir * (60.0 + q * 60.0), -52.0 - si(q * 3.0 + i as f32) * 8.0, 9.0 * (1.0 - q * 0.6), 8.0 * (1.0 - q * 0.6), fade(wisp, (1.0 - q) * 0.8));
            }
            a.sm(0.0, -28.0 + si(n * 3.0) * 5.0, |a| cloud(a, Pu { t: n, rot: c.dir * 0.1, sx: 1.08, sy: 0.95, f: f(Mood::Calm, (c.dir * 6.0, 0.0)), ..Default::default() }))
        }
        // It floats up like a balloon and settles down.
        Act::Climb => {
            let u = seg(t, 0.1, 2.0);
            let l = if t > 2.0 { (-(t - 2.0) * 4.0).exp() * si((t - 2.0) * 13.0) } else { 0.0 };
            let b = si(PI * u);
            a.sm(si(u * TAU) * 26.0, mix(190.0, 7.0, u) - b * 26.0, |a| cloud(a, Pu { t: n, sx: 1.0 + l * 0.12, sy: 1.0 + 0.12 * b - l * 0.14, rot: si(u * TAU) * 0.14, f: f(if u < 1.0 { Mood::Oh } else { Mood::Happy }, (0.0, if u < 1.0 { -3.0 } else { 0.0 })), ..Default::default() }));
            a.win();
        }
        Act::Dance => {
            let (b, s) = (c.k * beat(t), c.k * side(t));
            a.sm(0.0, up(-34.0) - 14.0 * b, |a| {
                if b > 0.45 {
                    bolt(a, s * 14.0, 36.0);
                }
                cloud(a, Pu { t: n * 2.0, rot: s * 0.13 * (1.0 - b), sx: 1.0 + 0.12 * b, sy: 1.0 - 0.1 * b, storm: b, f: f(Mood::Happy, (0.0, 0.0)), ..Default::default() })
            });
            a.notes(n, 122.0, -90.0);
        }
        // A rainbow.
        Act::Click => {
            let q = t + 0.2;
            let (b, hit) = (seg(q, 0.35, 0.9) * (1.0 - seg(q, 2.3, 2.8)), q < 0.38);
            a.sm(0.0, up(-26.0), |a| {
                if b > 0.0 {
                    for i in 0..5 {
                        a.g.cut(&Path::new().arc(0.0, -14.0, 78.0 - i as f32 * 5.0, PI * 1.04, PI * (1.04 + 0.92 * b)), 5.2, fade(hsl([350.0, 35.0, 55.0, 160.0, 215.0][i], 90.0, 70.0), 0.95));
                    }
                }
                cloud(a, Pu { t: n, sx: if hit { 1.12 } else { 1.0 }, sy: if hit { 0.85 } else { 1.0 }, f: f(happy(q > 0.35 && q < 2.4), (0.0, 0.0)), ..Default::default() });
                legs(a);
            });
            if q > 0.4 && q < 2.0 {
                for i in 0..6 {
                    let e = fr((q - 0.4) * 1.6 + i as f32 * 0.17);
                    a.g.el(-50.0 + i as f32 * 20.0, -24.0 + e * 26.0, 2.4, 4.5, fade(p.q[1], 1.0 - e));
                }
            }
        }
        Act::Drag => {
            let v = c.v.0;
            for i in 0..3 {
                let q = fr(n * 1.3 + i as f32 / 3.0);
                a.g.el(-v * (50.0 + q * 60.0), -26.0 + si(i as f32 * 3.0) * 24.0, 8.0 * (1.0 - q * 0.5), 7.0 * (1.0 - q * 0.5), fade(wisp, (1.0 - q) * 0.7 * cl(v.abs() * 3.0)));
            }
            a.sm(-v * 14.0, 0.0, |a| cloud(a, Pu { t: n * 2.0, rot: v * 0.35, sx: 0.9, sy: 1.16, f: f(Mood::Oh, (0.0, if c.held { -3.0 } else { 3.0 })), ..Default::default() }))
        }
        Act::Sleep => {
            let s = si(n * 1.5);
            a.shade(c, 0.0, 74.0, 1.0);
            a.sm(0.0, if c.sits { 4.0 } else { 0.0 }, |a| {
                let moon = if p.dark { p.r[0] } else { hsl(48.0, 90.0, 82.0) };
                a.g.flat(&Path::new().arc(46.0, -72.0 + s * 2.0, 11.0, -0.9, PI * 1.15).q(48.0, -70.0 + s * 2.0, 53.0, -81.0 + s * 2.0).z(), moon);
                for (i, q) in [(-44.0, -66.0), (-18.0, -84.0), (18.0, -78.0f32)].into_iter().enumerate() {
                    a.g.el(q.0, q.1, 1.8, 1.8, fade(moon, 0.4 + 0.6 * si(n * 1.6 + i as f32 * 2.0).abs()));
                }
                cloud(a, Pu { t: n * 0.5, sx: 1.22 + s * 0.02, sy: 0.72 + s * 0.03, f: Face { shut: true, ..Default::default() }, ..Default::default() })
            })
        }
        // It shakes itself, breathes in and rises, and the sun looks out from behind it.
        Act::Wake => {
            let (u, w) = (seg(t, 0.45, 0.95), seg(t, 0.0, 0.15) * (1.0 - seg(t, 0.4, 0.6)));
            let sun = seg(t, 0.8, 1.2) * (1.0 - seg(t, 1.55, 1.9));
            a.sm(si(t * 40.0) * 3.0 * w, mix(0.0, up(-26.0), u), |a| {
                if sun > 0.0 {
                    let (x, y, c) = (24.0, -44.0 - 18.0 * sun, hsl(45.0, 100.0, 66.0));
                    a.g.el(x, y, 15.0, 15.0, fade(c, sun));
                    for i in 0..9 {
                        let q = i as f32 / 9.0 * TAU + t;
                        a.g.line(&[(x + co(q) * 20.0, y + si(q) * 20.0), (x + co(q) * 26.0, y + si(q) * 26.0)], 3.0, fade(c, sun));
                    }
                }
                let deep = si(PI * cl((t - 0.45) / 0.8)) * 0.12;
                cloud(a, Pu { t: n, rot: si(t * 30.0) * 0.07 * w, sx: mix(1.22, 1.0, u) + deep, sy: mix(0.72, 1.0, u) + deep, f: Face { mood: if t < 1.0 { Mood::Oh } else { Mood::Happy }, shut: t < 0.2, ..Default::default() }, ..Default::default() });
                legs(a);
            })
        }
        // Lets it snow.
        Act::Own(0) => {
            let (u, m) = (seg(t, 0.4, 1.0) * (1.0 - seg(t, 3.8, 4.4)), seg(t, 1.0, 4.0) * (1.0 - seg(t, 4.4, 5.0)));
            a.sm(0.0, 0.0, |a| {
                a.g.flat(&Path::new().m(-46.0, 1.0).q(0.0, 1.0 - 26.0 * m, 46.0, 1.0).z(), rgb(0xf4f9ff));
                for i in 0..14 {
                    let q = fr(t * 0.55 + i as f32 * 0.37);
                    a.g.el(-42.0 + (i * 29 % 84) as f32 + si(q * 7.0 + i as f32) * 4.0, -34.0 + q * 36.0, 2.1, 2.1, fade(rgb(0xf4f9ff), u * (1.0 - q * q)));
                }
            });
            let high = seg(t, 0.0, 0.5) * (1.0 - seg(t, 4.5, 5.0));
            a.sm(0.0, mix(up(-26.0), -52.0 + si(t * 1.6) * 4.0, high), |a| cloud(a, Pu { t: n, f: f(happy(t > 4.0), (si(t * 1.5) * 3.0, 3.0 * high)), ..Default::default() }))
        }
        // Has to sneeze.
        Act::Own(_) => {
            let (m, h) = (seg(t, 0.5, 2.1), if t > 2.2 { (-(t - 2.2) * 2.6).exp() } else { 0.0 });
            let (b, e) = (if t < 2.2 { m } else { 0.0 }, cl((t - 2.2) / 1.1));
            a.sm(-h * 24.0 + si(t * 42.0) * b * 1.4, up(-28.0), |a| {
                let mood = if (0.5..2.4).contains(&t) { Mood::Oh } else { happy(t > 3.2) };
                cloud(a, Pu { t: n, sx: 1.0 + 0.14 * b - 0.16 * h, sy: 1.0 + 0.12 * b - 0.1 * h, rot: -0.14 * b + 0.2 * h, f: Face { shut: (0.9..2.7).contains(&t), mood, ..Default::default() }, ..Default::default() });
                legs(a);
            });
            if e > 0.0 && e < 1.0 {
                a.sm(0.0, -50.0, |a| {
                    for i in 0..8 {
                        let i = i as f32;
                        a.g.el(30.0 + e * (34.0 + i * 7.0), (i - 3.5) * 7.0 * e * 1.4, 8.0 * (1.0 - e * 0.4), 7.0 * (1.0 - e * 0.4), fade(p.r[0], 1.0 - e));
                    }
                })
            }
        }
        // Blows the buttons out.
        Act::Opens => {
            let b = si(PI * cl(t / 0.8));
            a.sm(0.0, up(-20.0 + si(t * 2.0) * 3.0), |a| {
                cloud(a, Pu { t: n, sx: 1.0 + 0.2 * b, sy: 1.0 + 0.16 * b, f: f(if t < 0.7 { Mood::Oh } else { Mood::Happy }, c.look((5.0, 4.0), (0.0, 0.0))), ..Default::default() });
                legs(a);
            })
        }
        // Writes it with little clouds.
        Act::Tell => {
            a.sm(0.0, up(-22.0), |a| {
                cloud(a, Pu { t: n, f: f(if k < 0.95 && k > 0.05 { Mood::Oh } else { Mood::Happy }, (0.0, if k > 0.05 { -4.0 } else { 0.0 })), ..Default::default() });
                legs(a);
            });
            a.sm(0.0, -145.0, |a| {
                let dots = crate::dots::figures(&c.tell.dots);
                let wide = dots.iter().fold(8.0f32, |m, d| m.max(d.0.abs()));
                let step = (52.0 / wide).min(6.0);
                for (i, (x, y)) in dots.into_iter().enumerate() {
                    let q = cl(k * 2.0 - i as f32 / 34.0);
                    let e = ease(q);
                    let r = step / 6.0 * (0.5 + 0.5 * q);
                    a.g.el(mix(0.0, x * step, e), mix(40.0, y * step, e) + si(t * 2.0 + i as f32) * 0.7, 4.1 * r, 3.9 * r, fade(if i % 2 == 1 { white(1.0) } else { p.r[0] }, q));
                }
            })
        }
        // Rains the letter down.
        Act::Note => {
            a.sm(0.0, mix(up(-24.0), -46.0, k) + si(t * 2.0) * 3.0, |a| cloud(a, Pu { t: n, sx: 1.0 + 0.06 * k, f: f(if k > 0.8 { Mood::Happy } else { Mood::Oh }, (0.0, 3.0 * k)), ..Default::default() }));
            a.sm(0.0, 0.0, |a| {
                for i in 0..6 {
                    let q = fr(t * 1.1 + i as f32 / 6.0);
                    a.g.el(-32.0 + i as f32 * 13.0, -40.0 + q * 34.0, 1.8, 3.4, fade(p.q[1], k * (1.0 - q)));
                }
                letter(a, si(t * 2.4) * 3.0, mix(-40.0, -13.0, ease(t / 0.9)), 36.0, k, si(t * 2.4) * 0.1 * (1.0 - cl(t / 2.0)));
            })
        }
        // Rumbles and flashes.
        Act::Ring => {
            let b = rings(t);
            let v = shakes(t, b);
            a.sm(v * 2.5, up(-28.0), |a| {
                if b > 0.4 && si(t * 30.0) > -0.3 {
                    bolt(a, -22.0, 34.0);
                    bolt(a, 22.0, 34.0);
                }
                cloud(a, Pu { t: n * 2.0, sx: 1.0 + 0.06 * b, storm: b, f: f(Mood::Oh, (0.0, 0.0)), ..Default::default() })
            });
            a.waves(0.0, -90.0, 84.0, t, b);
        }
        Act::Talk => a.sm(0.0, up(-26.0 + si(n * 1.6) * 5.0), |a| {
            cloud(a, Pu { t: n, f: talks(c, (si(n * 0.8) * 3.0, 0.0)), ..Default::default() });
            legs(a);
            headset(a, k, 0.0, -24.0, 44.0, 44.0, 1.0);
        }),
        Act::Bye => a.sm(0.0, up(-28.0), |a| cloud(a, Pu { t: n, rot: si(t * 8.0) * 0.2, f: f(Mood::Happy, (0.0, 0.0)), ..Default::default() })),
    }
}

// ---------- Fold, a paper fox
fn paper(a: &Art) -> [Col; 4] {
    let p = a.g.p;
    if p.dark {
        [p.r[1], p.r[2], p.r[3], p.r[0]]
    } else if p.r[0] == white(1.0) {
        [rgb(0xf4f4f4), rgb(0xd2d2d2), rgb(0xa9a9a9), white(1.0)]
    } else {
        [p.r[2], p.r[3], p.r[4], white(1.0)]
    }
}
fn tail(a: &mut Art, r: f32) {
    let (c, p) = (paper(a), a.g.p);
    a.g.save();
    a.g.mv(13.0, -4.0);
    a.g.turn(r);
    a.g.poly(&[(0.0, 0.0), (16.0, -22.0), (30.0, -12.0)], c[2]);
    a.g.poly(&[(16.0, -22.0), (30.0, -12.0), (36.0, -40.0)], c[1]);
    a.g.poly(&[(16.0, -22.0), (36.0, -40.0), (24.0, -50.0)], c[3]);
    a.g.poly(&[(36.0, -40.0), (24.0, -50.0), (42.0, -58.0)], if p.dark { p.r[0] } else { hsl(p.h, 45.0, 82.0) });
    a.g.restore();
}
struct Fo {
    sx: f32,
    y: f32,
    rock: f32,
    tail: Option<f32>,
    legs: f32,
    hy: f32,
    nod: f32,
    ears: (f32, f32),
    f: Face,
}
impl Default for Fo {
    fn default() -> Self {
        Fo { sx: 1.0, y: 0.0, rock: 0.0, tail: Some(0.0), legs: 0.0, hy: 0.0, nod: 0.0, ears: (0.0, 0.0), f: Face::default() }
    }
}
fn head(a: &mut Art, o: Face, ears: (f32, f32)) {
    let (c, p) = (paper(a), a.g.p);
    let light = if p.dark { p.r[0] } else { rgb(0xe9edf6) };
    a.g.poly(&[(-28.0, -24.0 + ears.0 * 8.0), (-25.0, 8.0), (-7.0, -6.0)], c[1]);
    a.g.poly(&[(28.0, -24.0 + ears.1 * 8.0), (25.0, 8.0), (7.0, -6.0)], c[2]);
    a.g.poly(&[(-22.0, -12.0 + ears.0 * 6.0), (-20.0, 2.0), (-12.0, -4.0)], p.q[2]);
    a.g.poly(&[(22.0, -12.0 + ears.1 * 6.0), (20.0, 2.0), (12.0, -4.0)], p.q[3]);
    a.g.poly(&[(-7.0, -6.0), (-25.0, 8.0), (0.0, 32.0), (0.0, -4.0)], c[0]);
    a.g.poly(&[(7.0, -6.0), (25.0, 8.0), (0.0, 32.0), (0.0, -4.0)], c[1]);
    a.g.poly(&[(-7.0, -6.0), (7.0, -6.0), (0.0, 8.0)], c[0]);
    a.g.poly(&[(-25.0, 8.0), (0.0, 32.0), (-6.0, 14.0)], c[3]);
    a.g.poly(&[(25.0, 8.0), (0.0, 32.0), (6.0, 14.0)], light);
    a.g.poly(&[(-4.0, 28.0), (4.0, 28.0), (0.0, 33.0)], if p.dark { p.r[5] } else { p.ink });
    let ink = if p.dark { p.r[0] } else { p.ink };
    for s in [-11.0, 11.0] {
        if o.mood == Mood::Happy {
            a.g.stroke(&Path::new().arc(s, 11.0, 3.4, PI * 1.1, PI * 1.9), 2.2, ink);
        } else if o.shut {
            a.g.stroke(&Path::new().arc(s, 7.0, 3.4, PI * 0.1, PI * 0.9), 2.2, ink);
        } else {
            let big = if o.mood == Mood::Oh { 1.2 } else { 1.0 };
            a.g.el(s + o.look.0, 9.0 + o.look.1, 2.9 * big, 3.8 * big, ink);
            a.g.el(s - 1.0 + o.look.0, 7.6 + o.look.1, 1.1, 1.3, if p.dark { p.r[5] } else { white(1.0) });
        }
    }
}
fn fox(a: &mut Art, o: Fo) {
    let (y, sx, rock, hy, nod) = (o.y, o.sx, o.rock, o.hy, o.nod);
    let set = |a: &mut Art, front: bool| {
        a.g.save();
        a.g.mv(0.0, y);
        a.g.size(sx, 1.0);
        a.g.mv(si(rock) * 40.0, -74.0 + hy);
        a.g.turn(nod);
        phones(a, front, 0.0, 6.0, 28.0, 20.0, 0.85);
        a.g.restore();
    };
    set(a, false);
    folded(a, o);
    set(a, true);
}
fn folded(a: &mut Art, o: Fo) {
    let (c, p) = (paper(a), a.g.p);
    let light = if p.dark { p.r[0] } else { rgb(0xe9edf6) };
    a.g.save();
    a.g.mv(0.0, o.y);
    a.g.size(o.sx, 1.0);
    a.g.save();
    a.g.turn(o.rock);
    if let Some(r) = o.tail {
        tail(a, r);
    }
    let w = o.legs * 4.0;
    a.g.poly(&[(0.0, -54.0), (-21.0 - w, 0.0), (0.0, -2.0)], c[1]);
    a.g.poly(&[(0.0, -54.0), (21.0 + w, 0.0), (0.0, -2.0)], c[2]);
    a.g.poly(&[(0.0, -48.0), (-9.0, -26.0), (0.0, -8.0)], c[3]);
    a.g.poly(&[(0.0, -48.0), (9.0, -26.0), (0.0, -8.0)], light);
    a.g.poly(&[(-21.0 - w, 0.0), (-9.0, 0.0), (-14.0, -8.0)], c[0]);
    a.g.poly(&[(21.0 + w, 0.0), (9.0, 0.0), (14.0, -8.0)], c[1]);
    a.g.restore();
    a.g.mv(si(o.rock) * 40.0, -74.0 + o.hy);
    a.g.turn(o.nod);
    head(a, o.f, o.ears);
    a.g.restore();
}
fn plane(a: &mut Art, x: f32, y: f32, r: f32) {
    let c = paper(a);
    a.g.save();
    a.g.mv(x, y);
    a.g.turn(r);
    a.g.poly(&[(46.0, 0.0), (-34.0, -26.0), (-20.0, -4.0)], c[0]);
    a.g.poly(&[(46.0, 0.0), (-20.0, -4.0), (-26.0, 16.0)], c[2]);
    a.g.poly(&[(46.0, 0.0), (-20.0, -4.0), (-38.0, 6.0)], c[1]);
    a.g.poly(&[(46.0, 0.0), (30.0, -5.0), (28.0, 1.0)], c[3]);
    a.g.restore();
}
fn crane(a: &mut Art, x: f32, y: f32, v: f32, sx: f32, s: f32) {
    let (c, w) = (paper(a), -40.0 * si(v));
    a.g.save();
    a.g.mv(x, y);
    a.g.size(sx * s, s);
    a.g.poly(&[(-4.0, -2.0), (-34.0, w - 6.0), (12.0, 4.0)], c[2]);
    a.g.poly(&[(-16.0, 2.0), (-46.0, -22.0), (-4.0, 12.0)], c[1]);
    a.g.poly(&[(-18.0, 0.0), (16.0, 0.0), (0.0, 18.0)], c[1]);
    a.g.poly(&[(-18.0, 0.0), (0.0, 18.0), (-2.0, 4.0)], c[2]);
    a.g.poly(&[(6.0, 4.0), (36.0, -32.0), (14.0, 12.0)], c[0]);
    a.g.poly(&[(36.0, -34.0), (28.0, -22.0), (50.0, -22.0)], c[3]);
    a.g.poly(&[(-14.0, 2.0), (18.0, 2.0), (-10.0, w * 1.2 - 10.0)], c[0]);
    a.g.poly(&[(4.0, 2.0), (18.0, 2.0), (-10.0, w * 1.2 - 10.0)], c[3]);
    a.g.restore();
}
fn wheel(a: &mut Art, x: f32, y: f32, r: f32, s: f32) {
    let (c, p) = (paper(a), a.g.p);
    a.g.line(&[(x, y), (x, 0.0)], 4.0, if p.dark { p.r[1] } else { rgb(0xdfe6f5) });
    a.g.save();
    a.g.mv(x, y);
    a.g.turn(r);
    a.g.size(s, s);
    for i in 0..4 {
        a.g.turn(PI / 2.0);
        a.g.poly(&[(0.0, 0.0), (0.0, -42.0), (30.0, -30.0)], c[0]);
        a.g.poly(&[(0.0, 0.0), (30.0, -30.0), (16.0, -8.0)], if i % 2 == 1 { p.q[2] } else { c[2] });
    }
    a.g.el(0.0, 0.0, 5.0, 5.0, c[3]);
    a.g.restore();
}
fn heart(a: &mut Art, y: f32, s: f32) {
    let p = a.g.p;
    let h = if p.dark { p.h2 } else { 345.0 };
    a.g.save();
    a.g.mv(0.0, y);
    a.g.size(s, s);
    a.g.poly(&[(0.0, -14.0), (-16.0, -32.0), (-34.0, -16.0), (0.0, 26.0)], p.rose);
    a.g.poly(&[(0.0, -14.0), (16.0, -32.0), (34.0, -16.0), (0.0, 26.0)], hsl(h, 75.0, 66.0));
    a.g.poly(&[(-16.0, -32.0), (-34.0, -16.0), (-14.0, -10.0)], hsl(h, 100.0, 88.0));
    a.g.poly(&[(16.0, -32.0), (34.0, -16.0), (14.0, -10.0)], p.rose);
    a.g.restore();
}
pub fn fold(a: &mut Art, act: Act, c: &Cue) {
    let (t, n, k) = (c.t, c.now, c.k);
    let p = a.g.p;
    if !matches!(act, Act::Climb | Act::Drag | Act::Sleep) {
        a.shade(c, 0.0, 46.0, 1.0);
    }
    // Seated its tail hangs down behind the edge, and two feet before it.
    let seated = |a: &mut Art| {
        if c.sits {
            let v = paper(a);
            for s in [-1.0, 1.0] {
                a.g.poly(&[(s * 14.0 - 7.0, -3.0), (s * 14.0 + 7.0, -3.0), (s * 14.0 + si(n * 3.0 + s) * 3.0, 16.0)], v[(s > 0.0) as usize]);
            }
        }
    };
    match act {
        Act::Idle | Act::Sit => a.sm(0.0, 0.0, |a| {
            let q = n % 2.2;
            if c.sits {
                a.g.save();
                a.g.mv(12.0, -6.0);
                a.g.turn(2.2 + si(n * 2.0) * 0.2);
                a.g.mv(-13.0, 4.0);
                tail(a, 0.0);
                a.g.restore();
            }
            let ear = if q < 0.25 { si(q / 0.25 * PI) } else { 0.0 };
            fox(a, Fo { tail: (!c.sits).then_some(si(n * 2.2) * 0.18), ears: (ear, 0.0), hy: si(n * 2.0) * 0.8, nod: if c.sits { si(n * 1.1) * 0.12 } else { 0.0 }, f: Face { shut: c.shut, look: c.look((2.2, 1.8), (si(n * 0.8) * 1.6, 0.0)), ..Default::default() }, ..Default::default() });
            seated(a);
        }),
        Act::Walk => {
            let w = c.step.pace * PI;
            let s = si(w);
            a.sm(0.0, -s.abs() * 5.0, |a| fox(a, Fo { sx: c.dir, rock: s * 0.13, tail: Some(s * 0.2), nod: -s * 0.06, legs: co(w).abs() * 0.8, f: f(Mood::Calm, (1.6, 0.0)), ..Default::default() }))
        }
        // It folds into a crane, flies up and unfolds again.
        Act::Climb => {
            let (u, b) = (seg(t, 0.1, 1.8), seg(t, 1.85, 2.15));
            if b < 0.5 {
                a.sm(mix(-60.0, 0.0, u), mix(110.0, -46.0, u) - si(PI * u) * 22.0, |a| crane(a, 0.0, 0.0, t * 13.0, 1.0, 1.0 - b * 1.2))
            } else {
                a.sm(0.0, 0.0, |a| fox(a, Fo { sx: (b - 0.5) * 2.0, tail: Some(si(t * 6.0) * 0.25), f: f(Mood::Happy, (0.0, 0.0)), ..Default::default() }))
            }
            a.win();
        }
        // Now and then as a windmill.
        Act::Dance => {
            let q = t % 4.0;
            let (m, b, s) = (seg(q, 1.6, 1.9) * (1.0 - seg(q, 3.6, 3.9)), c.k * beat(t), c.k * side(t));
            a.notes(n, 118.0, -90.0);
            a.sm(0.0, 0.0, |a| {
                if m < 0.5 {
                    fox(a, Fo { sx: 1.0 - m * 2.0, rock: s * 0.12 * (1.0 - b), nod: -s * 0.2 * (1.0 - b), tail: Some(si(t * TAU) * 0.35), ears: (b, b), y: -8.0 * si(PI * b), f: f(Mood::Happy, (0.0, 0.0)), ..Default::default() })
                } else {
                    wheel(a, 0.0, -62.0, t * 5.0 + b * 0.8, (m - 0.5) * 2.0)
                }
            })
        }
        // It folds into a heart.
        Act::Click => {
            let q = t + 0.2;
            let m = seg(q, 0.35, 0.65) * (1.0 - seg(q, 1.9, 2.2));
            a.sm(0.0, 0.0, |a| {
                if m < 0.5 {
                    fox(a, Fo { sx: 1.0 - m * 2.0, tail: Some(si(t * 5.0) * 0.2), f: f(happy(q > 1.5), (0.0, 0.0)), ..Default::default() })
                } else {
                    heart(a, -48.0 + si(q * 6.0) * 3.0, (m - 0.5) * 2.0 * (1.15 + 0.1 * si(q * 14.0)))
                }
            })
        }
        // A paper plane, which turns to where it is carried.
        Act::Drag => {
            let sx = if c.v.0.abs() < 0.05 { 0.5 } else { c.v.0.signum() * (0.5 + c.v.0.abs() * 2.0).min(1.0) };
            a.g.save();
            a.g.mv(0.0, -72.0 + if c.held { 0.0 } else { si(n * 5.0) * 6.0 });
            a.g.size(sx, 1.0);
            a.sm(0.0, 0.0, |a| plane(a, 0.0, 0.0, if c.held { (c.v.1 * 0.9).clamp(-0.5, 0.5) } else { 0.42 }));
            a.g.restore();
        }
        Act::Sleep => {
            let (s, v) = (si(n * 1.5), paper(a));
            a.shade(c, 0.0, 70.0, 1.0);
            a.sm(0.0, 0.0, |a| {
                a.g.poly(&[(-44.0, 0.0), (44.0, 0.0), (30.0, -26.0 - s), (-8.0, -30.0 - s)], v[2]);
                a.g.poly(&[(-44.0, 0.0), (-8.0, -30.0 - s), (8.0, 0.0)], v[1]);
                a.g.poly(&[(44.0, 0.0), (30.0, -26.0 - s), (8.0, 0.0)], v[0]);
                a.g.save();
                a.g.mv(-24.0, -20.0 - s * 0.6);
                a.g.turn(-0.22);
                a.g.size(0.86, 0.7);
                head(a, Face { shut: true, ..Default::default() }, (0.5, 0.5));
                a.g.restore();
                a.g.poly(&[(46.0, 0.0), (30.0, -16.0), (-2.0, -9.0)], v[0]);
                a.g.poly(&[(-2.0, -9.0), (16.0, -13.0), (6.0, 0.0), (-16.0, 0.0)], v[3]);
            });
            a.zs(n, 20.0, -80.0);
        }
        // It opens up like a folded letter, stands, and shakes its ears and tail.
        Act::Wake => a.sm(0.0, 0.0, |a| {
            let (u, w) = (ease(t / 0.5), seg(t, 0.45, 0.6) * (1.0 - seg(t, 1.1, 1.35)));
            a.g.save();
            a.g.size(1.0, 0.25 + 0.75 * u + 0.12 * si(PI * cl((t - 0.3) / 0.35)));
            fox(a, Fo { sx: if u < 0.5 { 1.7 - 2.0 * u } else { 0.7 + (u - 0.5) * 0.6 }, tail: Some(si(t * 24.0) * 0.4 * w), ears: (w * (0.5 + 0.5 * si(t * 30.0)), w * (0.5 - 0.5 * si(t * 30.0))), nod: si(t * 26.0) * 0.16 * w, f: Face { shut: t < 0.35 || w > 0.3, mood: happy(t > 1.3), ..Default::default() }, ..Default::default() });
            a.g.restore();
        }),
        // Chases its own tail.
        Act::Own(0) => {
            let (m, z) = (seg(t, 0.5, 0.9) * (1.0 - seg(t, 2.9, 3.3)), t > 3.2);
            let w = if t < 0.5 { 0.0 } else { ease((t - 0.5) / 2.8) * 6.0 * PI };
            a.sm(si(w) * 10.0 * m, -si(w * 1.5).abs() * 5.0 * m, |a| fox(a, Fo { sx: co(w), tail: Some(0.3 * si(t * if m > 0.1 { 14.0 } else { 3.0 })), nod: if z { si(t * 7.0) * 0.12 * (1.0 - seg(t, 4.2, 4.8)) } else { 0.0 }, f: Face { shut: z && t < 4.3, look: (2.0 * m, 0.0), mood: happy(t >= 4.3) }, ..Default::default() }));
            if z && t < 4.4 {
                for i in 0..3 {
                    let w = t * 6.0 + i as f32 / 3.0 * TAU;
                    a.g.el(co(w) * 44.0, -178.0 + si(w) * 9.0, 4.0, 4.0, p.q[1]);
                }
            }
        }
        // Plays with a paper bird.
        Act::Own(_) => {
            let (l, w) = (seg(t, 3.0, 3.6), t * 2.6);
            let k = ease(t / 0.4) * (1.0 - seg(t, 4.7, 5.0));
            let (x, y) = (mix(co(w) * 56.0, -2.0, l), mix(-74.0 + si(w) * 24.0, -104.0, l));
            let bird = |a: &mut Art| crane(a, x, y, if l >= 1.0 { 0.35 + 0.1 * si(t * 3.0) } else { t * 15.0 }, if si(w) < 0.0 || l > 0.5 { 1.0 } else { -1.0 }, 0.42 * k);
            let back = si(w) < 0.0 && l < 0.2;
            a.sm(0.0, 0.0, |a| {
                if back {
                    bird(a);
                }
                fox(a, Fo { nod: k * if l >= 1.0 { si(t * 4.0) * 0.04 } else { co(w) * 0.07 }, tail: Some(si(t * 4.0) * 0.2), f: f(happy(l >= 1.0), if l >= 1.0 { (0.0, -1.6) } else { (co(w) * 2.0, si(w) * 1.4) }), ..Default::default() });
                if !back {
                    bird(a);
                }
            })
        }
        // Turns around once and unfolds the buttons.
        Act::Opens => a.sm(0.0, 0.0, |a| {
            fox(a, Fo { sx: if t < 0.7 { co(ease(t / 0.7) * TAU) } else { 1.0 }, tail: Some(si(t * 6.0) * 0.28), hy: -3.0 * k, f: f(Mood::Happy, (0.0, 0.0)), ..Default::default() });
            seated(a);
        }),
        // Folds into a clock with flaps.
        Act::Tell => a.sm(0.0, 0.0, |a| {
            if k < 0.5 {
                return fox(a, Fo { sx: 1.0 - k * 2.0, tail: Some(si(t * 4.0) * 0.2), ..Default::default() });
            }
            let v = paper(a);
            a.g.save();
            a.g.size((k - 0.5) * 2.0, 1.0);
            a.g.poly(&[(-52.0, 0.0), (52.0, 0.0), (44.0, -10.0), (-44.0, -10.0)], v[2]);
            for (s, words) in [(-1.0, &c.tell.halves.0), (1.0, &c.tell.halves.1)] {
                let x = s * 26.0;
                a.g.poly(&[(x - 23.0, -62.0), (x + 23.0, -62.0), (x + 23.0, -35.0), (x - 23.0, -35.0)], v[0]);
                a.g.poly(&[(x - 23.0, -34.0), (x + 23.0, -34.0), (x + 23.0, -8.0), (x - 23.0, -8.0)], v[1]);
                a.g.poly(&[(x + 23.0, -62.0), (x + 13.0, -62.0), (x + 23.0, -52.0)], v[3]);
                if words.is_empty() {
                    a.g.save();
                    a.g.mv(x, -35.0);
                    a.g.el(0.0, 0.0, 18.5, 18.5, rgb(0xfffdf4));
                    a.dial(18.0, t, c.tell);
                    a.g.restore();
                } else {
                    let size = if words.chars().count() > 2 { 23.0 } else { 34.0 };
                    a.g.text(words, x, -35.0, size, if p.dark { p.r[0] } else { white(1.0) }, Side::Middle, 600, 60.0);
                    if p.r[0] == white(1.0) {
                        a.g.text(words, x, -35.0, size, p.ink, Side::Middle, 600, 60.0);
                    }
                }
                let q = t % 1.4 / 0.4;
                if s > 0.0 && q < 1.0 {
                    let h = co(q * PI);
                    a.g.save();
                    a.g.mv(x, -35.0);
                    a.g.size(1.0, h.abs() * 0.98 + 0.02);
                    let (y0, y1) = if h > 0.0 { (-27.0, 0.0) } else { (0.0, 27.0) };
                    a.g.poly(&[(-23.0, y0), (23.0, y0), (23.0, y1), (-23.0, y1)], v[(h > 0.0) as usize]);
                    a.g.restore();
                }
            }
            a.g.poly(&[(-40.0, -64.0), (-34.0, -80.0), (-24.0, -64.0)], v[1]);
            a.g.poly(&[(40.0, -64.0), (34.0, -80.0), (24.0, -64.0)], v[2]);
            a.g.restore();
        }),
        // Folds itself into the letter.
        Act::Note => a.sm(0.0, 0.0, |a| {
            if k < 0.5 {
                fox(a, Fo { sx: 1.0 - 2.0 * k, tail: Some(si(t * 6.0) * 0.2), f: f(Mood::Oh, (0.0, 0.0)), ..Default::default() })
            } else {
                letter(a, 0.0, -42.0 + si(t * 3.0) * 2.0, 72.0, (k - 0.5) * 2.0, si(t * 9.0) * 0.05 * (-t).exp())
            }
        }),
        // Folds into a paper telephone.
        Act::Ring => {
            let (m, b) = (seg(t, 0.1, 0.5), rings(t));
            let (v, w) = (shakes(t, b), paper(a));
            a.waves(0.0, -110.0, 70.0, t, b);
            a.sm(v * 2.0, 0.0, |a| {
                if m < 0.5 {
                    return fox(a, Fo { sx: 1.0 - 2.0 * m, f: f(Mood::Oh, (0.0, 0.0)), ..Default::default() });
                }
                a.g.save();
                a.g.size((m - 0.5) * 2.0, 1.0);
                a.g.poly(&[(-34.0, 0.0), (34.0, 0.0), (24.0, -34.0), (-24.0, -34.0)], w[1]);
                a.g.poly(&[(-34.0, 0.0), (-24.0, -34.0), (0.0, -34.0), (-6.0, 0.0)], w[0]);
                a.g.poly(&[(34.0, 0.0), (24.0, -34.0), (10.0, -34.0)], w[2]);
                a.g.poly(&[(-16.0, -34.0), (-16.0, -42.0), (-8.0, -42.0), (-8.0, -34.0)], w[2]);
                a.g.poly(&[(16.0, -34.0), (16.0, -42.0), (8.0, -42.0), (8.0, -34.0)], w[2]);
                a.g.el(0.0, -17.0, 12.0, 12.0, w[3]);
                for i in 0..8 {
                    let q = i as f32 / 8.0 * TAU + 0.4;
                    a.g.el(co(q) * 7.8, -17.0 + si(q) * 7.8, 1.7, 1.7, p.q[3]);
                }
                a.g.mv(0.0, -45.0 - b * (5.0 + 3.0 * si(t * 40.0)));
                a.g.turn(v * 0.09);
                a.g.poly(&[(-40.0, 3.0), (-28.0, -12.0), (28.0, -12.0), (40.0, 3.0), (24.0, -3.0), (-24.0, -3.0)], w[0]);
                a.g.poly(&[(0.0, -12.0), (28.0, -12.0), (40.0, 3.0), (24.0, -3.0), (0.0, -3.0)], w[1]);
                a.g.poly(&[(-44.0, 6.0), (-24.0, 6.0), (-27.0, -5.0), (-38.0, -5.0)], w[2]);
                a.g.poly(&[(44.0, 6.0), (24.0, 6.0), (27.0, -5.0), (38.0, -5.0)], w[2]);
                a.g.poly(&[(-28.0, -12.0), (-33.0, -24.0), (-19.0, -12.0)], p.q[2]);
                a.g.poly(&[(28.0, -12.0), (33.0, -24.0), (19.0, -12.0)], p.q[3]);
                a.g.restore();
            })
        }
        Act::Talk => a.sm(0.0, 0.0, |a| {
            fox(a, Fo { tail: Some(si(n * 2.0) * 0.18), f: talks(c, (si(n * 0.8) * 1.4, 0.0)), ..Default::default() });
            seated(a);
            headset(a, k, 0.0, -68.0, 28.0, 20.0, 0.85);
        }),
        Act::Bye => a.sm(0.0, 0.0, |a| {
            let e = si(t * 6.0).abs();
            fox(a, Fo { tail: Some(si(t * 11.0) * 0.5), nod: si(t * 6.0) * 0.12, ears: (e, e), f: f(Mood::Happy, (0.0, 0.0)), ..Default::default() })
        }),
    }
}

// ---------- Orbit, a planet with a ring and a moon
struct Or {
    r: f32,
    x: f32,
    tilt: f32,
    ry: f32,
    ringy: f32,
    ring: bool,
    rot: f32,
    moon: Option<f32>,
    far: f32,
    mup: f32,
    night: f32,
    f: Face,
}
impl Default for Or {
    fn default() -> Self {
        Or { r: 27.0, x: 0.0, tilt: -0.28, ry: 0.26, ringy: 0.0, ring: true, rot: 0.0, moon: None, far: 54.0, mup: 0.0, night: 0.0, f: Face::default() }
    }
}
fn globe(a: &mut Art, o: Or) {
    let (x, r, rot) = (o.x, o.r, o.rot);
    let set = |a: &mut Art, front: bool| {
        a.g.save();
        a.g.mv(x, -r - 6.0);
        a.g.turn(rot);
        phones(a, front, 0.0, 0.0, r * 1.03, r * 1.18, r * 0.032);
        a.g.restore();
    };
    set(a, false);
    planet(a, o);
    set(a, true);
}
fn planet(a: &mut Art, o: Or) {
    let p = a.g.p;
    let r = o.r;
    let (rx, ry) = (r * 1.75, (o.ry * r * 1.75).abs());
    a.g.save();
    a.g.mv(o.x, -r - 6.0);
    let ring = |a: &mut Art, from: f32, to: f32| {
        if o.ring {
            a.g.save();
            a.g.mv(0.0, o.ringy);
            a.g.turn(o.tilt);
            let b = bow(rx, ry, from, to);
            a.g.cut(&b, 7.0, p.q[3]);
            a.g.cut(&b, 3.2, p.q[1]);
            a.g.restore();
        }
    };
    let moon = |a: &mut Art, front: bool| {
        if let Some(w) = o.moon.filter(|w| (si(*w) > 0.0) == front) {
            let (x, y) = (co(w) * o.far, si(w) * 14.0 - 6.0 - o.mup);
            a.g.fill(&Path::ring(x, y, 6.5), Fill::Round { from: (x - 2.0, y - 2.0), at: (x, y), r: 7.8, to: &[(0.0, white(1.0)), (1.0, if p.dark { p.r[0] } else { p.r[1] })] });
        }
    };
    moon(a, false);
    ring(a, PI, TAU);
    a.g.save();
    a.g.turn(o.rot);
    let disc = Path::ring(0.0, 0.0, r);
    let to = if p.dark { [(0.0, p.r[1]), (0.55, p.r[3]), (1.0, p.r[5])] } else { [(0.0, p.r[0]), (0.55, p.r[2]), (1.0, p.r[4])] };
    a.g.fill(&disc, Fill::Round { from: (-r * 0.4, -r * 0.5), at: (0.0, 0.0), r: r * 1.15, to: &to });
    a.g.clip(&disc);
    for (b, h) in [(-0.62, 0.13), (0.55, 0.16), (0.86, 0.12)] {
        a.g.el(0.0, b * r + 4.0, r * 1.1, h * r, fade(p.q[1], 0.32));
    }
    if o.night > 0.0 {
        // The other way round, so that what both have in common stays free.
        let dark = Path::new().m(r + 1.0, 0.0).arc(0.0, 0.0, r + 1.0, 0.0, TAU).z().m(-r * 0.55 + r * 1.02, -r * 0.35).arc(-r * 0.55, -r * 0.35, r * 1.02, 0.0, -TAU).z();
        a.g.flat(&dark, [8.0 / 255.0, 10.0 / 255.0, 30.0 / 255.0, 0.62 * o.night]);
    }
    a.g.elt(-r * 0.45, -r * 0.6, r * 0.2, r * 0.11, -0.6, white(0.5));
    a.g.unclip();
    a.g.restore();
    if p.dark {
        a.g.stroke(&disc, 1.6, p.r[0]);
    }
    a.g.save();
    a.g.turn(o.rot);
    face(a, 0.0, -3.0, r / 30.0, o.f);
    a.g.restore();
    ring(a, 0.0, PI);
    moon(a, true);
    a.g.restore();
}
pub fn orbit(a: &mut Art, act: Act, c: &Cue) {
    let (t, n, k) = (c.t, c.now, c.k);
    let p = a.g.p;
    let calm = |look: P| Face { shut: c.shut, look, ..Default::default() };
    // Seated its ring lies on the edge; else it hovers.
    let up = |y: f32| if c.sits { 7.0 } else { y };
    let sat = |o: Or| if c.sits { Or { tilt: si(n * 1.2) * 0.05, ry: 0.17, ringy: 18.0, mup: 14.0, ..o } } else { o };
    if !matches!(act, Act::Climb | Act::Drag) {
        a.shade(c, 0.0, 46.0, 0.7);
    }
    match act {
        Act::Idle | Act::Sit => a.sm(0.0, up(-10.0 + si(n * 1.5) * 5.0), |a| globe(a, sat(Or { moon: Some(n * 1.3), f: calm(c.look((4.5, 3.5), (si(n * 0.8) * 3.0, 0.0))), ..Default::default() }))),
        // It rolls, and its moon hops behind.
        Act::Walk => a.sm(0.0, 8.0, |a| {
            globe(a, Or { rot: c.step.pace * c.dir * 0.97, ry: 0.2, tilt: -0.2 + si(n * 4.0) * 0.06, ..Default::default() });
            a.g.el(-c.dir * 58.0, -9.0 - si(n * 6.0).abs() * 20.0, 6.5, 6.5, p.r[0]);
        }),
        // It rises like the sun.
        Act::Climb => {
            let u = seg(t, 0.1, 2.2);
            let y = mix(200.0, 4.0, u);
            a.g.save();
            a.g.mv(0.0, y - 52.0);
            for i in 0..14 {
                a.g.turn(TAU / 14.0);
                let l = -84.0 - 8.0 * si(t * 4.0 + i as f32 * 2.0);
                a.g.poly(&[(-5.0, -56.0), (5.0, -56.0), (2.0, l), (-2.0, l)], fade(p.q[1], 0.5 * si(PI * cl(u * 0.95 + 0.05))));
            }
            a.g.restore();
            a.sm(0.0, y, |a| globe(a, Or { moon: (u > 0.95).then_some(n * 1.3), f: f(happy(u >= 1.0), (0.0, if u < 1.0 { -2.0 } else { 0.0 })), ..Default::default() }));
            a.win();
        }
        Act::Dance => {
            let (b, s) = (c.k * beat(t), c.k * si(t * TAU));
            a.notes(n, 130.0, -80.0);
            a.sm(s * 7.0, up(-10.0) - 6.0 * b, |a| globe(a, Or { tilt: 0.34 * si(t * TAU + 1.2), ringy: 4.0 + 8.0 * si(t * PI), ry: 0.2 + 0.08 * co(t * TAU), moon: Some(t * 5.0), far: 62.0, rot: -s * 0.12, f: f(Mood::Happy, (0.0, 0.0)), ..Default::default() }))
        }
        Act::Click => {
            let q = t + 0.2;
            let e = cl((q - 0.32) / 1.3);
            a.sm(0.0, up(-10.0) - if q > 0.32 { 14.0 * si(PI * cl((q - 0.32) / 0.6)) } else { 0.0 }, |a| {
                if e > 0.0 && e < 1.0 {
                    for i in 0..7 {
                        let (w, d) = (-PI * (i as f32 + 0.5) / 7.0, 34.0 + e * 56.0);
                        a.g.a = 1.0 - e;
                        a.g.line(&[(co(w) * (d - 14.0), -34.0 + si(w) * (d - 14.0)), (co(w) * d, -34.0 + si(w) * d)], 2.0, p.q[1]);
                        a.star(co(w) * d, -34.0 + si(w) * d, 7.0, if i % 2 == 1 { p.q[0] } else { p.r[0] });
                    }
                    a.g.a = 1.0;
                }
                globe(a, Or { r: if q < 0.36 { 24.0 } else { 27.0 }, tilt: -0.28 + if q > 0.32 { ease((q - 0.32) / 1.1) * PI } else { 0.0 }, moon: Some(n * 1.3), f: f(happy(q > 0.32 && q < 1.9), (0.0, 0.0)), ..Default::default() })
            })
        }
        Act::Drag => {
            let v = c.v.0;
            a.sm(0.0, 0.0, |a| {
                globe(a, Or { tilt: -0.5 - v * 0.35, ringy: if c.held { -12.0 } else { -16.0 }, rot: v * 0.2, f: f(Mood::Oh, (0.0, if c.held { -3.0 } else { 3.0 })), ..Default::default() });
                let v = if v.abs() < 0.15 { 0.15 } else { v };
                for i in (0..4).rev() {
                    let i = i as f32;
                    a.g.el(-v * (52.0 + i * 9.0) - 6.0, 2.0 + co(n * 3.0) * 6.0 + i * 3.0, 6.5 - i, 6.5 - i, fade(p.r[0], if i > 0.0 { 0.25 / i } else { 1.0 }));
                }
            })
        }
        Act::Sleep => {
            let s = si(n * 1.5);
            a.sm(0.0, up(-2.0 + s * 1.5), |a| {
                twinkle(a, n, &[(-52.0, -70.0), (-30.0, -88.0), (2.0, -94.0), (34.0, -84.0), (58.0, -58.0)], 4.5);
                globe(a, Or { night: 1.0, rot: 0.12, moon: Some(-0.9 + s * 0.1), tilt: -0.12, f: Face { shut: true, ..Default::default() }, ..Default::default() })
            });
            a.zs(n, 60.0, -120.0);
        }
        // The night goes, its ring spins up, and it rises.
        Act::Wake => {
            let (d, u) = (seg(t, 0.0, 0.7), seg(t, 0.5, 1.1));
            a.sm(0.0, mix(up(-2.0), up(-10.0), u) - 12.0 * si(PI * cl((t - 0.6) / 0.6)), |a| {
                let shine = si(PI * cl((t - 0.45) / 1.1));
                if shine > 0.0 {
                    for i in 0..12 {
                        let w = i as f32 / 12.0 * TAU + t * 0.8;
                        a.g.line(&[(co(w) * 38.0, -33.0 + si(w) * 38.0), (co(w) * (40.0 + 12.0 * shine), -33.0 + si(w) * (40.0 + 12.0 * shine))], 3.4, fade(p.q[0], shine));
                    }
                }
                globe(a, Or { night: 1.0 - d, rot: 0.12 * (1.0 - u) + 0.1 * si(t * 18.0) * (1.0 - seg(t, 0.4, 1.0)) * d, tilt: -0.12 - 0.16 * u + ease((t - 0.45) / 1.0) * PI, moon: Some(-0.9 + 7.0 * ease((t - 0.3) / 1.5)), f: Face { mood: if t < 0.95 { Mood::Oh } else { Mood::Happy }, shut: t < 0.35, ..Default::default() }, ..Default::default() })
            })
        }
        // Watches a comet.
        Act::Own(0) => {
            let q = cl((t - 0.5) / 2.6);
            let (x, y) = (mix(-100.0, 100.0, q), -96.0 - si(PI * q) * 22.0);
            a.sm(0.0, 0.0, |a| {
                if q > 0.0 && q < 1.0 {
                    let e = cl(si(PI * q) * 4.0);
                    for i in (0..10).rev() {
                        let i = i as f32;
                        a.g.el(x - i * 7.0, y + co(PI * q) * i * 2.0, 6.0 - i * 0.5, 6.0 - i * 0.5, fade(if i > 0.0 { p.q[1] } else { white(1.0) }, (1.0 - i / 10.0) * 0.8 * e));
                    }
                }
            });
            let look = if q > 0.0 && q < 1.0 { (mix(-7.0, 7.0, q), -4.0) } else { (0.0, 0.0) };
            a.sm(0.0, up(-8.0 + si(n * 1.5) * 4.0), |a| globe(a, sat(Or { moon: Some(n * 1.3), f: f(happy(t > 3.2 && t < 4.6), look), ..Default::default() })))
        }
        // Has an eclipse.
        Act::Own(_) => {
            let q = cl((t - 0.5) / 3.2);
            let (x, d) = (mix(-78.0, 78.0, q), (-((q - 0.5) * 5.0).powi(2)).exp());
            a.sm(0.0, up(-8.0), |a| {
                if d > 0.5 {
                    a.g.el(0.0, -33.0, 36.0, 36.0, fade(p.q[0], (d - 0.5) * 1.4));
                }
                let mood = if t > 3.8 { Mood::Happy } else if t > 0.5 && (q - 0.5).abs() < 0.3 { Mood::Oh } else { Mood::Calm };
                globe(a, sat(Or { f: f(mood, if q > 0.0 && q < 1.0 { (mix(-7.0, 7.0, q), 0.0) } else { (0.0, 0.0) }), ..Default::default() }));
                if q > 0.0 && q < 1.0 {
                    a.g.a = cl(si(PI * q) * 5.0);
                    a.g.fill(&Path::ring(x, -34.0, 21.0), Fill::Round { from: (x - 6.0, -42.0), at: (x, -34.0), r: 24.0, to: &[(0.0, white(1.0)), (1.0, p.r[2])] });
                    for (i, j, r) in [(6.0, -28.0, 4.0), (-5.0, -42.0, 3.0), (8.0, -42.0, 2.4)] {
                        a.g.el(x + i, j, r, r, [0.0, 0.0, 0.0, 0.12]);
                    }
                    a.g.a = 1.0;
                }
            })
        }
        // Sends the buttons into orbit.
        Act::Opens => a.sm(0.0, up(-8.0), |a| globe(a, Or { tilt: -0.28 + ease(t / 1.1) * TAU, moon: Some(t * 4.0), far: 50.0, f: f(Mood::Happy, c.look((4.5, 3.5), (0.0, 0.0))), ..Default::default() })),
        // Its moons become the hands.
        Act::Tell => a.sm(0.0, up(-14.0), |a| {
            let cy = -33.0;
            let lit = c.tell.part.map(|v| (v * 12.0).round());
            for i in 0..12 {
                let i = i as f32;
                let (w, q) = (i / 12.0 * TAU, cl(k * 2.0 - i / 12.0));
                let on = lit.is_none_or(|l| i < l);
                let r = if lit.is_some() { if on { 4.2 } else { 1.8 } } else if i % 3.0 == 0.0 { 3.2 } else { 1.8 };
                a.g.el(si(w) * 60.0, cy - co(w) * 60.0, r, r, fade(if i % 3.0 == 0.0 || lit.is_some() && on { p.q[0] } else { p.r[1] }, q * if on { 1.0 } else { 0.5 }));
            }
            globe(a, Or { tilt: -0.28 * (1.0 - k), ry: 0.26 * (1.0 - k) + 0.02, ring: k <= 0.6, moon: (k < 0.05).then_some(n * 1.3), f: f(happy(k > 0.9), (0.0, 0.0)), ..Default::default() });
            if k >= 0.05 {
                if let Some((h, m)) = c.tell.hands {
                    for (w, l, r) in [(h * TAU, 40.0, 7.5), (m * TAU, 52.0, 5.5)] {
                        let w = w + (1.0 - k) * 4.0;
                        a.g.line(&[(si(w) * 28.0, cy - co(w) * 28.0), (si(w) * l, cy - co(w) * l)], 2.5, fade(p.q[1], k * 0.6));
                        a.g.el(si(w) * l, cy - co(w) * l, r, r, if p.dark { p.r[0] } else { white(1.0) });
                    }
                } else if c.tell.part.is_none() {
                    a.g.save();
                    a.g.mv(0.0, cy - 50.0 * k);
                    a.g.size(k, k);
                    a.sky(17.0, t, c.tell);
                    a.g.restore();
                }
            }
            small(a, 0.0, 14.0 - if c.sits { 28.0 } else { 0.0 }, (k - 0.5) * 2.0, &c.tell.words);
        }),
        // Its moon brings the letter.
        Act::Note => a.sm(0.0, up(-8.0), |a| {
            let w = mix(-5.2, PI / 2.0, ease(t / 1.1));
            globe(a, Or { tilt: -0.28 - 0.2 * k, f: f(if k > 0.8 { Mood::Happy } else { Mood::Oh }, (co(w) * 4.0, if k > 0.8 { 2.0 } else { si(w) * 3.0 })), ..Default::default() });
            let flies = t < 1.1;
            letter(a, if flies { co(w) * 64.0 } else { 0.0 }, if flies { -40.0 + si(w) * 22.0 } else { -18.0 + si(t * 3.0) * 1.5 }, 34.0, (0.3 + k).min(1.0) * cl(k * 4.0), if flies { -0.2 } else { 0.0 });
        }),
        // Its moon becomes a phone.
        Act::Ring => {
            let b = rings(t);
            let v = shakes(t, b);
            a.sm(v * 1.5, up(-8.0), |a| {
                let w = t * 5.2;
                let front = si(w) > 0.0;
                let phone = |a: &mut Art| mobile(a, co(w) * 56.0, -39.0 + si(w) * 16.0, 0.72, v * 0.35, b > 0.4);
                if !front {
                    phone(a);
                }
                globe(a, Or { tilt: -0.28 + v * 0.05, f: f(Mood::Oh, (co(w) * 4.0, si(w) * 3.0)), ..Default::default() });
                if front {
                    phone(a);
                }
            });
            a.waves(0.0, -68.0, 76.0, t, b);
        }
        Act::Talk => a.sm(0.0, up(-8.0), |a| {
            globe(a, sat(Or { moon: Some(n * 0.9), f: talks(c, (0.0, 0.0)), ..Default::default() }));
            headset(a, k, 0.0, -34.0, 29.0, 33.0, 0.9);
        }),
        Act::Bye => a.sm(0.0, up(-8.0), |a| globe(a, Or { tilt: -0.28 + si(t * 8.0) * 0.35, moon: Some(t * 6.0), f: f(Mood::Happy, (0.0, 0.0)), ..Default::default() })),
    }
}

// ---------- Inky, an octopus of soft glass
const TX: [f32; 6] = [-21.0, -13.0, -5.0, 5.0, 13.0, 21.0];
/// Where an arm ends, and how far it is bent.
type Arm = (f32, f32, f32);
fn tent(a: &mut Art, from: P, to: P, bend: f32, c: Col, w: f32) {
    let p = a.g.p;
    let m = ((from.0 + to.0) / 2.0 + bend, (from.1 + to.1) / 2.0 + bend.abs() * 0.25);
    for (more, c) in [(1.1, if p.dark { p.r[0] } else { p.r[4] }), (0.0, c)] {
        // From one circle to the next in one go, so that no edge is seen between them.
        let pts: Vec<(f32, f32, f32)> = (0..=22).map(|i| {
            let (q, u) = (i as f32 / 22.0, 1.0 - i as f32 / 22.0);
            (u * u * from.0 + 2.0 * u * q * m.0 + q * q * to.0, u * u * from.1 + 2.0 * u * q * m.1 + q * q * to.1, mix(w, 2.6, q) + more)
        }).collect();
        for s in pts.windows(2) {
            a.g.line(&[(s[0].0, s[0].1), (s[1].0, s[1].1)], s[0].2 * 2.0, c);
        }
    }
}
struct In<'a> {
    x: f32,
    hy: f32,
    sx: f32,
    sy: f32,
    rot: f32,
    arms: Option<[Arm; 6]>,
    skip: &'a [usize],
    f: Face,
}
impl Default for In<'_> {
    fn default() -> Self {
        In { x: 0.0, hy: 0.0, sx: 1.0, sy: 1.0, rot: 0.0, arms: Some(TX.map(|x| (x * 1.75, -3.0, x * 0.5))), skip: &[], f: Face::default() }
    }
}
fn arm(a: &Art, i: usize) -> Col {
    let p = a.g.p;
    p.r[if p.dark { 3 } else { 2 } + (i % 2 == 1) as usize]
}
fn arms(f: impl Fn(f32, f32) -> Arm) -> Option<[Arm; 6]> {
    Some(std::array::from_fn(|i| f(TX[i], i as f32)))
}
fn octopus(a: &mut Art, mut o: In) {
    let (x, hy, rot, sx, sy) = (o.x, o.hy - 46.0, o.rot, o.sx, o.sy);
    // Two of its arms put them on.
    if let (Some(all), Some((_, _, up))) = (&mut o.arms, crate::dots::put_on(a.l.wear)) {
        let with = seg(a.l.wear, 0.15, 0.45) * (1.0 - seg(a.l.wear, 0.85, 1.0));
        for (i, s) in [(0, -1.0), (5, 1.0)] {
            let to = (s * 37.0, hy + 4.0 - up * 46.0, s * 16.0);
            all[i] = (mix(all[i].0, to.0, with), mix(all[i].1, to.1, with), mix(all[i].2, to.2, with));
        }
    }
    let set = |a: &mut Art, front: bool| {
        a.g.save();
        a.g.mv(x, hy);
        a.g.turn(rot);
        a.g.size(sx, sy);
        phones(a, front, 0.0, 2.0, 31.0, 33.0, 0.95);
        a.g.restore();
    };
    set(a, false);
    eight(a, o);
    set(a, true);
}
fn eight(a: &mut Art, o: In) {
    let p = a.g.p;
    a.g.save();
    a.g.mv(o.x, 0.0);
    let hy = -46.0 + o.hy;
    if let Some(all) = o.arms {
        for i in [1, 4, 2, 3, 0, 5] {
            if !o.skip.contains(&i) {
                let c = arm(a, i);
                tent(a, (TX[i] * 0.8, hy + 18.0), (all[i].0, all[i].1), all[i].2, c, 6.5);
            }
        }
    }
    a.g.mv(0.0, hy);
    a.g.turn(o.rot);
    a.g.size(o.sx, o.sy);
    let head = Path::new().m(-23.0, 20.0).c(-34.0, 4.0, -32.0, -30.0, 0.0, -30.0).c(32.0, -30.0, 34.0, 4.0, 23.0, 20.0).q(0.0, 28.0, -23.0, 20.0).z();
    let to = [(0.0, if p.dark { p.r[1] } else { p.r[0] }), (0.6, arm(a, 0)), (1.0, if p.dark { p.r[4] } else { p.q[2] })];
    a.g.fill(&head, Fill::Round { from: (-9.0, -16.0), at: (0.0, 0.0), r: 34.0, to: &to });
    a.g.stroke(&head, 1.4, if p.dark { p.r[0] } else { white(0.55) });
    a.g.elt(-13.0, -17.0, 6.0, 3.6, -0.6, white(0.75));
    a.g.el(12.0, -19.0, 3.0, 2.4, fade(p.q[1], 0.7));
    a.g.el(18.0, -12.0, 2.2, 1.8, fade(p.q[1], 0.7));
    face(a, 0.0, 3.0, 0.95, o.f);
    a.g.restore();
}
pub fn inky(a: &mut Art, act: Act, c: &Cue) {
    let (t, n, k) = (c.t, c.now, c.k);
    let p = a.g.p;
    if !matches!(act, Act::Climb | Act::Drag) {
        a.shade(c, 0.0, 60.0, 1.0);
    }
    // Seated its arms hang down over the edge.
    let hang = arms(|x, i| (x * 1.5 + si(n * 2.0 + i) * 5.0, 17.0 + (i % 2.0) * 9.0, si(n * 2.0 + i * 1.3) * 9.0));
    let low = if c.sits { 21.0 } else { 0.0 };
    let rest = || if c.sits { hang } else { In::default().arms };
    match act {
        Act::Idle | Act::Sit => a.sm(0.0, 0.0, |a| {
            let mut all = if c.sits { hang } else { arms(|x, i| (x * 1.75 + si(n * 1.6 + i) * 2.0, -3.0 - if i == 0.0 || i == 5.0 { 6.0 + si(n * 2.0 + i) * 5.0 } else { 0.0 }, x * 0.55)) };
            // One of them holds the note.
            if let Some(a) = &mut all {
                a[5] = (mix(a[5].0, 43.0, c.holds), mix(a[5].1, -32.0, c.holds), mix(a[5].2, 12.0, c.holds));
            }
            octopus(a, In { hy: low + si(n * 2.0) * 2.0, arms: all, f: Face { shut: c.shut, look: c.look((5.0, 4.0), (si(n * 0.8) * 4.0, 0.0)), ..Default::default() }, ..Default::default() })
        }),
        Act::Walk => {
            let w = c.step.pace * PI;
            a.sm(0.0, 0.0, |a| octopus(a, In {
                hy: -3.0 * si(w).abs(), rot: c.dir * 0.08, f: f(Mood::Calm, (c.dir * 6.0, 0.0)),
                arms: arms(|x, i| (x * 1.6 + co(w + i * 2.1) * 8.0 * c.dir, -3.0 - si(w + i * 2.1).max(0.0) * 10.0, x * 0.5)), ..Default::default()
            }))
        }
        // One arm after the other comes over the edge, and then it pulls itself up.
        Act::Climb => {
            let (u, g) = (seg(t, 0.95, 2.0), seg(t, 2.0, 2.4));
            a.sm(0.0, mix(240.0, 0.0, u), |a| octopus(a, In { hy: (1.0 - g) * 20.0 * u, arms: if g < 0.5 { None } else { In::default().arms }, f: f(if u < 1.0 { Mood::Oh } else { Mood::Happy }, (0.0, if u < 1.0 { -3.0 } else { 0.0 })), ..Default::default() }));
            a.win();
            if g < 0.5 {
                a.sm(0.0, 0.0, |a| {
                    for (i, x) in TX.into_iter().enumerate() {
                        let from = 0.02 + [2.0, 0.0, 4.0, 1.0, 5.0, 3.0][i] * 0.13;
                        let s = seg(t, from, from + 0.25);
                        if s > 0.0 {
                            let col = arm(a, i);
                            tent(a, (x * 0.9, 2.0 - u * 22.0), (x * 1.7, mix(-10.0, 18.0 - (i % 2) as f32 * 6.0, s) - si(PI * s) * 14.0), x * 0.5, col, 5.5 * (s * 2.0).min(1.0));
                        }
                    }
                })
            }
        }
        Act::Dance => {
            let (b, s) = (c.k * beat(t), c.k * side(t));
            a.notes(n, 135.0, -90.0);
            a.sm(0.0, 0.0, |a| octopus(a, In {
                hy: -7.0 * si(PI * b), rot: s * 0.12 * (1.0 - b), sx: 1.0 + 0.06 * b, sy: 1.0 - 0.06 * b, f: f(Mood::Happy, (0.0, 0.0)),
                arms: arms(|x, i| if (if i % 2.0 > 0.0 { 1.0 } else { -1.0 }) == s && !(2.0..=3.0).contains(&i) { (x * 2.3, -52.0 - 10.0 * b, x * 0.9) } else { (x * 1.8, -3.0, x * 0.6) }), ..Default::default()
            }))
        }
        // A puff of ink.
        Act::Click => {
            let q = t + 0.2;
            let (e, z, j) = (cl((q - 0.32) / 0.35), 1.0 - seg(q, 1.3, 2.2), if q > 0.32 { si(PI * cl((q - 0.32) / 0.5)) } else { 0.0 });
            a.sm(0.0, 0.0, |a| {
                let mood = if (1.2..2.4).contains(&q) { Mood::Happy } else if q > 0.3 && q < 1.2 { Mood::Oh } else { Mood::Calm };
                octopus(a, In { hy: low - 10.0 * j, sx: 1.0 - 0.1 * j, sy: 1.0 + 0.12 * j, arms: rest(), f: f(mood, (0.0, 0.0)), ..Default::default() });
                if e > 0.0 && z > 0.0 {
                    let ink = if p.dark { p.q[3] } else { hsl(p.h + 30.0, 55.0, 22.0) };
                    a.g.veil(z * 0.93);
                    for (i, (x, y, r)) in [(-30.0, -20.0, 17.0), (30.0, -18.0, 17.0), (-14.0, -38.0, 20.0), (16.0, -42.0, 19.0), (0.0, -14.0, 20.0), (-40.0, -40.0, 10.0), (42.0, -44.0, 9.0)].into_iter().enumerate() {
                        let r = r * e * (1.2 - 0.2 * z);
                        a.g.el(x * e * (1.3 - 0.3 * z), y - (1.0 - z) * 18.0 + si(t * 3.0 + i as f32) * 1.5, r, r, ink);
                    }
                    a.g.unclip();
                }
            })
        }
        Act::Drag => {
            let v = c.v.0;
            a.sm(-v * 6.0, 0.0, |a| octopus(a, In {
                rot: v * 0.2, sx: 0.88, sy: 1.14, f: f(Mood::Oh, (0.0, if c.held { -3.0 } else { 3.0 })),
                arms: arms(|x, i| if c.held { (x * 0.9 - v * 26.0, 14.0 + (i % 2.0) * 7.0, -v * 8.0 + si(n * 5.0 + i) * 5.0) } else { (x * 2.0, -44.0 - (i % 2.0) * 10.0 + si(n * 9.0 + i) * 4.0, x * 0.8) }), ..Default::default()
            }))
        }
        // It covers its eyes.
        Act::Sleep => {
            let s = si(n * 1.5);
            a.sm(0.0, 0.0, |a| {
                octopus(a, In { hy: 20.0 + s * 1.4, sx: 1.08 + s * 0.01, sy: 0.86 + s * 0.02, arms: if c.sits { hang } else { arms(|x, i| (x * if i % 5.0 > 0.0 { 1.4 } else { 2.1 }, -4.0, -x * 0.2)) }, f: Face { shut: true, ..Default::default() }, ..Default::default() });
                let col = arm(a, 0);
                for d in [-1.0, 1.0] {
                    tent(a, (d * 22.0, -10.0), (d * 2.0, -7.0), d * 26.0, col, 6.0);
                }
            });
            a.zs(n, 60.0, -90.0);
        }
        // It looks out from under its arms, stretches all of them, and yawns.
        Act::Wake => {
            let (u, g, w) = (seg(t, 0.3, 0.7), seg(t, 0.55, 0.95) * (1.0 - seg(t, 1.35, 1.75)), seg(t, 0.0, 0.45));
            a.sm(0.0, 0.0, |a| {
                octopus(a, In {
                    hy: mix(20.0, low, u) - 9.0 * g, sx: mix(1.08, 1.0, u) - 0.06 * g, sy: mix(0.86, 1.0, u) + 0.1 * g,
                    f: Face { mood: if t < 1.35 { Mood::Oh } else { Mood::Happy }, shut: t < 0.2 || g > 0.5, ..Default::default() },
                    arms: arms(|x, i| if (2.0..=3.0).contains(&i) { (x * 1.8, -3.0, x * 0.6) } else { (mix(x * 1.75, x * 2.4, g), mix(-3.0, if i == 0.0 || i == 5.0 { -52.0 } else { -82.0 } + si(t * 26.0 + i) * 2.0, g), mix(x * 0.5, x * 0.9, g)) }), ..Default::default()
                });
                if w < 1.0 {
                    let col = arm(a, 0);
                    for d in [-1.0, 1.0] {
                        tent(a, (d * 22.0, -10.0), (d * mix(2.0, 37.0, w), mix(-7.0, -3.0, w)), d * mix(26.0, 10.0, w), col, 6.0);
                    }
                }
            })
        }
        // Turns invisible.
        Act::Own(0) => {
            let m = seg(t, 0.7, 1.5) * (1.0 - seg(t, 3.1, 3.6));
            a.g.veil(1.0 - m * 0.86);
            a.sm(0.0, 0.0, |a| octopus(a, In { hy: low, arms: rest(), f: Face { mood: happy(t > 3.6), shut: (0.45..0.8).contains(&t), look: (if m > 0.5 { si(t * 5.0) * 5.0 } else { 0.0 }, 0.0) }, ..Default::default() }));
            a.g.unclip();
        }
        // Builds the logo.
        Act::Own(_) => {
            let (x, gone) = (-40.0 * seg(t, 0.0, 0.2) * (1.0 - seg(t, 4.75, 5.0)), 1.0 - seg(t, 4.6, 4.9));
            a.sm(0.0, 0.0, |a| {
                octopus(a, In { x, skip: &[4, 5], f: f(happy(t > 3.8), (7.0 * gone, 1.0)), ..Default::default() });
                let (light, dark) = (arm(a, 0), arm(a, 1));
                for (i, (tx, ty, w, h)) in [(-17.0, -32.0, 18.0, 18.0), (4.0, -32.0, 9.0, 18.0), (-17.0, -11.0, 9.0, 9.0), (-5.0, -11.0, 18.0, 9.0)].into_iter().enumerate() {
                    let s = [2.0, 3.0, 0.0, 1.0][i] * 0.9;
                    let q = seg(t, 0.2 + s, 0.9 + s);
                    if q > 0.0 && gone > 0.0 {
                        let (x, y) = (36.0 + mix(-34.0, tx, q), mix(-26.0, ty, q) - si(PI * q) * 34.0);
                        a.g.flat(&Path::rr(x, y, w, h, 3.0), fade([p.r[0], p.r[1], p.r[2], p.q[1]][i], gone));
                        if q < 1.0 {
                            tent(a, (-22.0, -26.0), (x + 4.0, y + 5.0), -6.0, light, 6.0);
                        }
                    }
                }
                let up = t > 3.9 && t < 4.7;
                tent(a, (x + 14.0, -28.0), if up { (-2.0, -54.0 + si(t * 9.0) * 6.0) } else { (x + 28.0, -3.0) }, if up { -4.0 } else { 4.0 }, dark, 6.0);
            })
        }
        // Hands the buttons out with its arms.
        Act::Opens => a.sm(0.0, 0.0, |a| octopus(a, In {
            hy: -4.0 * k + si(t * 3.0), f: f(Mood::Happy, c.look((5.0, 4.0), (0.0, 0.0))),
            arms: arms(|x, i| if (2.0..=3.0).contains(&i) { (x * 1.8, -3.0, x * 0.6) } else {
                let far = i == 0.0 || i == 5.0;
                (mix(x * 1.75, x * if far { 2.5 } else { 3.0 }, k), mix(-3.0, if far { -26.0 } else { -58.0 } + si(t * 5.0 + i) * 3.0, k), x * 0.7)
            }), ..Default::default()
        })),
        // Points with two arms.
        Act::Tell => a.sm(0.0, 0.0, |a| {
            let cy = -44.0;
            let lit = c.tell.part.map(|v| (v * 12.0).round());
            for i in 0..12 {
                let i = i as f32;
                let (w, on) = (i / 12.0 * TAU, lit.is_none_or(|l| i < l));
                let r = if lit.is_some() { if on { 4.4 } else { 2.0 } } else if i % 3.0 == 0.0 { 3.4 } else { 2.0 };
                a.g.el(si(w) * 66.0, cy - co(w) * 62.7, r, r, fade(if i % 3.0 == 0.0 || lit.is_some() && on { p.q[0] } else { p.r[0] }, cl(k * 2.0 - i / 12.0) * if on { 1.0 } else { 0.5 }));
            }
            let (h, m) = c.tell.hands.unwrap_or(match c.tell.part {
                // To where it ends, and to where it begins.
                Some(v) => (0.0, v),
                None => (-0.12, 0.12),
            });
            octopus(a, In { skip: if k > 0.05 { &[0, 5] } else { &[] }, f: f(happy(k > 0.9), (0.0, 0.0)), ..Default::default() });
            if k > 0.05 {
                let (col, h, m) = (arm(a, 0), h * TAU, m * TAU);
                let far = if c.tell.hands.is_some() { 47.0 } else { 58.0 };
                tent(a, (-20.0, -34.0), (mix(-36.0, si(h) * far, k), mix(-3.0, cy - co(h) * far, k)), -5.0, col, 6.0);
                tent(a, (20.0, -32.0), (mix(36.0, si(m) * 60.0, k), mix(-3.0, cy - co(m) * 58.0, k)), 9.0, col, 6.0);
                if c.tell.hands.is_none() && c.tell.part.is_none() {
                    a.g.save();
                    a.g.mv(0.0, cy - 58.0 * k);
                    a.g.size(k, k);
                    a.sky(17.0, t, c.tell);
                    a.g.restore();
                }
            }
            small(a, 0.0, -124.0, (k - 0.5) * 2.0, &c.tell.words);
        }),
        // Holds the letter up with two arms.
        Act::Note => a.sm(0.0, 0.0, |a| {
            octopus(a, In { hy: -3.0 * k, skip: if k > 0.05 { &[1, 4] } else { &[] }, f: f(if k > 0.8 { Mood::Happy } else { Mood::Oh }, (0.0, -3.0 * k)), ..Default::default() });
            if k > 0.05 {
                let (y, col) = (-90.0 * k + si(t * 5.0) * 2.0, arm(a, 0));
                for d in [-1.0, 1.0] {
                    tent(a, (d * 15.0, -33.0), (d * (17.0 * k + (1.0 - k) * 22.0), mix(-3.0, y + 4.0, k)), d * 14.0, col, 6.0);
                }
                letter(a, 0.0, y, 38.0, k, si(t * 5.0) * 0.05);
            }
        }),
        // Waves all its arms.
        Act::Ring => {
            let b = rings(t);
            let w = |i: f32| si(t * 15.0 + i) * 8.0 * b;
            a.sm(0.0, 0.0, |a| {
                octopus(a, In { hy: -3.0 * b, rot: si(t * 15.0) * 0.06 * b, f: f(Mood::Oh, (3.0, -3.0)), arms: Some([(-46.0, -62.0 + w(0.0), -14.0), (-34.0, -30.0 + w(2.0), -9.0), (-9.0, -3.0, -2.0), (9.0, -3.0, 2.0), (34.0, -30.0 + w(4.0), 9.0), (42.0, -76.0 + w(1.0) * 0.4, 14.0)]), ..Default::default() });
                mobile(a, 43.0, -92.0 + w(1.0) * 0.4, 0.72, shakes(t, b) * 0.25, b > 0.4);
            })
        }
        Act::Talk => a.sm(0.0, 0.0, |a| {
            let hy = low + si(n * 1.6) * 1.5;
            octopus(a, In { hy, arms: rest(), f: talks(c, (0.0, 0.0)), ..Default::default() });
            headset(a, k, 0.0, -44.0 + hy, 31.0, 33.0, 0.95);
        }),
        Act::Bye => a.sm(0.0, 0.0, |a| octopus(a, In { rot: si(t * 6.0) * 0.06, f: f(Mood::Happy, (0.0, 0.0)), arms: arms(|x, i| if i < 5.0 { (x * 1.75, -3.0, x * 0.5) } else { (44.0 + si(t * 13.0) * 8.0, -78.0, 16.0) }), ..Default::default() })),
    }
}

// ---------- Shelly, a snail
fn shell(a: &mut Art, x: f32, y: f32, r: f32, rot: f32) {
    let p = a.g.p;
    a.g.save();
    a.g.mv(x, y);
    a.g.turn(rot);
    let disc = Path::ring(0.0, 0.0, r);
    let to = [(0.0, p.q[0]), (0.55, if p.dark { p.r[3] } else { p.q[2] }), (1.0, if p.dark { p.r[5] } else { p.q[4] })];
    a.g.fill(&disc, Fill::Round { from: (-r * 0.3, -r * 0.4), at: (0.0, 0.0), r: r * 1.1, to: &to });
    if p.dark {
        a.g.stroke(&disc, 1.6, p.r[0]);
    }
    let turns: Vec<P> = (0..=60).map(|i| i as f32 / 60.0).map(|q| (q * TAU * 2.1 + 0.9, r * 0.94 * (1.0 - q))).map(|(w, k)| (co(w) * k, si(w) * k)).collect();
    a.g.line(&turns, 2.8, if p.dark { p.r[0] } else { p.q[5] });
    a.g.turn(-rot);
    a.g.elt(-r * 0.38, -r * 0.62, r * 0.22, r * 0.1, -0.5, white(0.55));
    a.g.restore();
}
struct Sn {
    out: f32,
    stretch: f32,
    sway: f32,
    hy: f32,
    stalk: f32,
    sx: f32,
    shy: f32,
    rot: f32,
    f: Face,
}
impl Default for Sn {
    fn default() -> Self {
        Sn { out: 1.0, stretch: 0.0, sway: 0.0, hy: 0.0, stalk: 1.0, sx: 0.0, shy: 0.0, rot: 0.0, f: Face::default() }
    }
}
/// `over` draws on her house, whose middle is given to it. `hang` is how far her tail hangs over an edge.
fn snail(a: &mut Art, o: Sn, hang: f32, over: impl FnOnce(&mut Art, f32, f32)) {
    let (out, x, y) = (o.out > 0.9, 38.0 + o.stretch * 5.0, -34.0 + o.hy);
    // In her house there is no room for them.
    if out {
        phones(a, false, x, y, 14.0, 14.0, 0.55);
    }
    slow(a, o, hang, over);
    if out {
        phones(a, true, x, y, 14.0, 14.0, 0.55);
    }
}
fn slow(a: &mut Art, o: Sn, hang: f32, over: impl FnOnce(&mut Art, f32, f32)) {
    let p = a.g.p;
    let (e, st) = (o.out, o.stretch);
    let (c, d) = (p.r[if p.dark { 3 } else { 1 }], p.r[if p.dark { 4 } else { 2 }]);
    let line = if p.dark { p.r[0] } else { p.r[3] };
    a.g.save();
    let (hx, hy, tx) = (mix(8.0, 38.0 + st * 5.0, e), mix(-14.0, -32.0 + o.hy, e), mix(-14.0, -46.0 + st * 4.0, e));
    if e > 0.02 {
        for (sx, s) in [(-6.0, -1.0), (8.0, 1.0)] {
            let (x, y) = (hx + sx + o.sway * (1.0 + s * 0.1), hy - mix(4.0, 28.0, e * o.stalk));
            let stalk = Path::new().m(hx + sx * 0.5, hy - 5.0).q(hx + sx * 0.8, hy - 16.0, x, y);
            a.g.stroke(&stalk, 5.0, line);
            a.g.stroke(&stalk, 3.0, c);
            a.g.el(x, y, 7.0, 7.0, white(1.0));
            a.g.stroke(&Path::ring(x, y, 7.0), 1.1, line);
            let ink = rgb(0x10182e);
            if o.f.mood == Mood::Happy {
                a.g.stroke(&Path::new().arc(x, y + 1.6, 3.6, PI * 1.1, PI * 1.9), 2.0, ink);
            } else if o.f.shut {
                a.g.el(x, y, 7.0, 7.0, c);
                a.g.stroke(&Path::new().arc(x, y - 1.0, 3.6, 0.3, PI - 0.3), 2.0, ink);
            } else {
                a.g.el(x + o.f.look.0, y + o.f.look.1, 3.4, 4.2, ink);
                a.g.el(x + o.f.look.0 - 1.0, y + o.f.look.1 - 1.5, 1.3, 1.5, white(1.0));
            }
        }
        let mut b = Path::new().m(tx, 0.0);
        if hang > 0.0 {
            b = b.c(tx - 6.0, hang * 18.0, tx + 14.0, hang * 20.0, tx + 16.0, 0.0);
        }
        let b = b.l(hx + 2.0, 0.0).c(hx + 15.0, 0.0, hx + 15.0, hy + 12.0, hx + 12.0, hy).c(hx + 9.0, hy - 14.0, hx - 12.0, hy - 13.0, hx - 11.0, hy + 3.0)
            .c(hx - 10.0, -8.0 - st * 4.0, hx - 22.0, -12.0 - st * 5.0, -4.0, -13.0).c(-24.0, -12.0, tx + 12.0, -5.0, tx, 0.0).z();
        a.g.fill(&b, Fill::Line((0.0, -40.0), (0.0, 0.0), &[(0.0, if p.dark { p.r[2] } else { p.r[0] }), (1.0, d)]));
        a.g.stroke(&b, 1.3, if p.dark { p.r[0] } else { white(0.5) });
        a.g.el(hx + 7.0, hy + 5.0, 3.6, 2.4, fade(p.rose, 0.7));
        let mouth = if o.f.mood == Mood::Oh { Path::ring(hx + 2.0, hy + 6.0, 1.8) } else { Path::new().arc(hx + 1.0, hy + 3.0, 3.6, 0.25, PI - 0.35) };
        a.g.stroke(&mouth, 2.0, p.ink);
    }
    shell(a, -6.0 + o.sx, -32.0 + o.shy + (1.0 - e) * 5.0, 26.0, o.rot);
    over(a, -6.0, -32.0 + (1.0 - e) * 5.0);
    a.g.restore();
}
pub fn shelly(a: &mut Art, act: Act, c: &Cue) {
    let (t, n, k) = (c.t, c.now, c.k);
    let p = a.g.p;
    let none = |_: &mut Art, _: f32, _: f32| ();
    let hang = if c.sits { 1.0 + si(n * 2.0) * 0.12 } else { 0.0 };
    if !matches!(act, Act::Climb | Act::Drag | Act::Click | Act::Sleep | Act::Own(0)) {
        a.shade(c, 0.0, 72.0, 1.0);
    }
    match act {
        Act::Idle | Act::Sit => a.sm(0.0, 0.0, |a| snail(a, Sn { sway: si(n * 1.6) * 3.0, f: Face { shut: c.shut, look: c.look((2.8, 2.4), (si(n * 0.9) * 2.4, si(n * 0.6))), ..Default::default() }, ..Default::default() }, hang, none)),
        // She leaves a shiny trail.
        Act::Walk => {
            let s = si(n * 6.0);
            a.g.fill(&Path::rr(if c.dir > 0.0 { -160.0 } else { 60.0 }, -1.5, 100.0, 5.0, 2.5), Fill::Line((-c.dir * 60.0, 0.0), (-c.dir * 160.0, 0.0), &[(0.0, fade(p.r[0], 0.4)), (1.0, fade(p.r[0], 0.0))]));
            for i in 0..3 {
                a.g.a = si(fr(n + i as f32 / 3.0) * PI);
                a.star(-c.dir * (80.0 + i as f32 * 24.0), -5.0, 4.0, white(1.0));
            }
            a.g.a = 1.0;
            a.g.save();
            a.g.size(c.dir, 1.0);
            a.sm(0.0, 0.0, |a| snail(a, Sn { stretch: s, sx: -s * 2.4, rot: s * 0.05, sway: -s * 3.0, f: f(Mood::Calm, (2.4, 0.0)), ..Default::default() }, 0.0, none));
            a.g.restore();
        }
        // First her eyes look over the edge, to both sides, and then she comes crawling.
        Act::Climb => {
            let (b, u) = (seg(t, 0.0, 0.4), seg(t, 1.2, 2.4));
            a.sm(-10.0 * (1.0 - u), mix(mix(150.0, 80.0, b) + 20.0, 0.0, u), |a| snail(a, Sn { stretch: if u > 0.0 && u < 1.0 { si(t * 8.0) } else { 0.0 }, f: f(happy(u >= 1.0), (if t < 1.2 { si((t - 0.2) * 6.0) * 2.6 } else { 0.0 }, 0.0)), ..Default::default() }, 0.0, none));
            a.win();
        }
        Act::Dance => {
            let (b, s) = (c.k * beat(t), c.k * side(t));
            a.notes(n, 130.0, -120.0);
            a.sm(0.0, 0.0, |a| snail(a, Sn { sway: s * 8.0 * (1.0 - b), stalk: 1.0 + 0.2 * b, rot: t * 5.0, shy: -4.0 * b, hy: -5.0 * b, f: f(Mood::Happy, (0.0, 0.0)), ..Default::default() }, hang, none))
        }
        // Into her house, and slowly out again.
        Act::Click => {
            let q = t + 0.2;
            let o = cl(1.0 - seg(q, 0.3, 0.42) + seg(q, 1.7, 2.4));
            let w = if (0.42..1.6).contains(&q) { si(q * 26.0) * 0.12 * (-(q - 0.42) * 2.5).exp() } else { 0.0 };
            a.shade(c, 0.0, mix(44.0, 72.0, o), 1.0);
            a.sm(0.0, 0.0, |a| snail(a, Sn { out: o, rot: w, stalk: if q > 1.7 { seg(q, 1.9, 2.5) } else { 1.0 }, f: f(happy(q > 2.4), (if (1.7..2.5).contains(&q) { -2.0 } else { 0.0 }, 0.0)), ..Default::default() }, 0.0, none))
        }
        Act::Drag => {
            let v = c.v.0;
            a.g.save();
            if c.held {
                a.g.mv(6.0, -60.0);
                a.g.turn(v * 0.3);
                a.sm(-4.0, -14.0, |a| {
                    a.g.turn(1.05);
                    a.g.mv(0.0, 20.0);
                    snail(a, Sn { sway: v * 7.0 + 3.0, stretch: 0.6, f: f(Mood::Oh, (-1.0, -2.0)), ..Default::default() }, 0.0, none)
                });
            } else {
                // Falling she is in her house.
                a.sm(0.0, 0.0, |a| snail(a, Sn { out: 0.35, rot: si(n * 9.0) * 0.2, f: f(Mood::Oh, (0.0, 2.0)), ..Default::default() }, 0.0, none));
            }
            a.g.restore();
        }
        Act::Sleep => {
            let s = si(n * 1.5);
            a.shade(c, 0.0, 44.0, 1.0);
            a.sm(0.0, 0.0, |a| snail(a, Sn { out: 0.0, rot: s * 0.04, shy: s * 0.6, ..Default::default() }, 0.0, none));
            a.zs(n, 30.0, -90.0);
        }
        // Somebody knocked: her house shakes, one looks out, to both sides, and there she is.
        Act::Wake => a.sm(0.0, 0.0, |a| {
            let (w, o) = (si(t * 34.0) * (1.0 - seg(t, 0.15, 0.35)), 0.55 * seg(t, 0.35, 0.65) + 0.45 * seg(t, 1.1, 1.45));
            snail(a, Sn { out: o, rot: w * 0.14, shy: -w.abs() * 2.0, stalk: 0.4 + 0.6 * seg(t, 0.45, 0.8) + 0.15 * si(PI * cl((t - 1.2) / 0.6)), f: f(happy(t > 1.45), (if t < 1.2 { si((t - 0.6) * 9.0) * 2.8 } else { 0.0 }, 0.0)), ..Default::default() }, 0.0, none)
        }),
        // Rolls off in her shell and comes back.
        Act::Own(0) => {
            let (i, q) = (seg(t, 0.3, 0.7) * (1.0 - seg(t, 4.0, 4.6)), cl((t - 0.8) / 3.1));
            let x = si(q * TAU) * 78.0;
            a.shade(c, x, mix(72.0, 44.0, i), 1.0);
            a.sm(x, 0.0, |a| snail(a, Sn { out: 1.0 - i, rot: x / 26.0 * 0.62, f: f(happy(t > 4.4), (0.0, 0.0)), ..Default::default() }, 0.0, none))
        }
        // Puts the lights on at home.
        Act::Own(_) => {
            let m = seg(t, 0.7, 1.0) * (1.0 - seg(t, 4.3, 4.6));
            a.sm(0.0, 0.0, |a| {
                if m > 0.0 {
                    a.g.flat(&Path::rr(-20.0, -70.0, 8.0, 14.0, 0.0), fade(p.q[4], m));
                    a.g.flat(&Path::rr(-22.0, -72.0, 12.0, 4.0, 0.0), fade(p.q[4], m));
                    for i in 0..3 {
                        let q = fr(t * 0.5 + i as f32 / 3.0);
                        a.g.el(-16.0 + si(q * 5.0) * 5.0, -76.0 - q * 32.0, 3.0 + q * 5.0, 3.0 + q * 5.0, fade(rgb(0xdfe7f5), m * (1.0 - q) * 0.7));
                    }
                }
                snail(a, Sn { sway: si(t * 1.5) * 2.0, f: Face { shut: m > 0.5 && t % 2.0 < 0.9, mood: happy(t > 2.0 && t < 4.0), ..Default::default() }, ..Default::default() }, hang, |a, x, y| {
                    if m > 0.0 {
                        a.g.el(x, y, 17.0, 17.0, fade(rgb(0xffe28a), m * 0.35));
                        let pane = Path::rr(x - 9.0, y - 10.0, 18.0, 20.0, 8.0);
                        a.g.flat(&pane, fade(rgb(0xffd970), m));
                        let c = fade(p.q[5], m);
                        a.g.stroke(&pane, 2.2, c);
                        a.g.line(&[(x, y - 10.0), (x, y + 10.0)], 2.0, c);
                        a.g.line(&[(x - 9.0, y), (x + 9.0, y)], 2.0, c);
                    }
                })
            })
        }
        // Looks around at every one of the buttons.
        Act::Opens => a.sm(0.0, 0.0, |a| {
            let w = t * 3.6 - PI / 2.0;
            let around = t < 2.0;
            snail(a, Sn { stalk: 1.0 + 0.22 * k, sway: if around { co(w) * 3.0 } else { 0.0 }, f: f(happy(!around && c.eyes.is_none()), if around { (co(w) * 2.8, si(w) * 2.4) } else { c.look((2.8, 2.4), (0.0, 0.0)) }), ..Default::default() }, hang, none)
        }),
        // Her house has a clock.
        Act::Tell => a.sm(0.0, 0.0, |a| {
            snail(a, Sn { sway: -5.0 * k, rot: if k < 1.0 { k * TAU } else { 0.0 }, f: f(happy(k > 0.9), (-2.6 * k, 0.5 * k)), ..Default::default() }, hang, |a, x, y| {
                let e = (k - 0.3) / 0.7;
                if e > 0.0 {
                    a.g.save();
                    a.g.mv(x, y);
                    a.g.size(e, e);
                    a.dial(20.0, t, c.tell);
                    a.g.stroke(&Path::ring(0.0, 0.0, 20.0), 2.0, p.q[4]);
                    a.g.restore();
                    small(a, x, y - 46.0 - 3.0 * si(t * 5.0), e, &c.tell.words);
                }
            })
        }),
        // Carries the letter to you on her back.
        Act::Note => a.sm(mix(-34.0, 0.0, k), 0.0, |a| {
            let (comes, there) = (k < 1.0, k > 0.95);
            snail(a, Sn { stretch: if comes { si(t * 7.0) } else { 0.0 }, sway: si(t * 4.0) * 2.0, f: f(happy(there), if there { (-2.0, -2.0) } else { (2.4, 0.0) }), ..Default::default() }, hang, none);
            letter(a, -6.0, -72.0 + if comes { si(t * 7.0) * 1.5 } else { 0.0 }, 38.0, (k * 3.0).min(1.0), -0.06);
        }),
        // Her house rattles like an old alarm.
        Act::Ring => {
            let b = rings(t);
            let v = shakes(t, b);
            a.sm(0.0, 0.0, |a| {
                for d in [-1.0, 1.0] {
                    a.g.flat(&Path::new().arc(-6.0 + d * 13.0 + v, -58.0, 8.5, PI + d * 0.5, TAU + d * 0.5).z(), if p.dark { p.r[1] } else { p.q[1] });
                }
                a.g.line(&[(-6.0 + v * 7.0, -60.0), (-6.0, -52.0)], 3.0, p.q[4]);
                if b > 0.0 {
                    a.g.el(-6.0 + v * 7.0, -62.0, 3.0, 3.0, p.q[4]);
                }
                snail(a, Sn { sx: v * 1.6, shy: -v.abs() * 2.0, rot: v * 0.12, stalk: 1.0 + 0.15 * b, sway: v * 1.5, f: f(Mood::Oh, (-2.6, 0.0)), ..Default::default() }, hang, none)
            });
            a.waves(-10.0, -56.0, 62.0, t, b);
        }
        Act::Talk => a.sm(0.0, 0.0, |a| {
            snail(a, Sn { sway: si(n * 1.4) * 2.0, f: talks(c, (si(n * 0.9) * 2.0, 0.0)), ..Default::default() }, hang, none);
            headset(a, k, 38.0, -34.0, 14.0, 14.0, 0.55);
        }),
        Act::Bye => a.sm(0.0, 0.0, |a| snail(a, Sn { sway: si(t * 9.0) * 9.0, f: f(Mood::Happy, (0.0, 0.0)), ..Default::default() }, hang, none)),
    }
}
