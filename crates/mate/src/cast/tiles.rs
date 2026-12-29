//! The four that are made of large square pixels. Their lengths are in dots.
use super::*;
use crate::coat::WHITE;
use crate::dots::{figures, put_on, Tile, HEART};

const fn ti(x: f32, y: f32, w: f32, h: f32, round: i32, from: f32, span: f32) -> Tile {
    Tile::new(x, y, w, h, round, from, span)
}
/// What is told, made of blocks of two by two dots that fly there from `from`.
fn blocks(l: &mut Dots, s: &str, k: f32, from: P, y: f32, light: impl Fn(&Dots, usize, usize) -> Col) {
    for (n, (x, v)) in figures(s).into_iter().enumerate() {
        let q = cl(k * 2.2 - n as f32 / 40.0);
        if q > 0.0 {
            let e = ease(q);
            let (x, v) = (mix(from.0, x * 2.0, e).round(), (mix(from.1, y + v * 2.0, e) - si(PI * q) * 5.0).round());
            for (i, b) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].into_iter().enumerate() {
                let c = light(l, n, i);
                l.dot(x + b.0, v + b.1, c);
            }
        }
    }
}

// ---------- Pixel, the four tiles of the logo
const HANDS: [P; 2] = [(-22.0, 6.0), (17.0, 6.0)];
struct Px {
    up: f32,
    aside: f32,
    flat: bool,
    feet: [P; 2],
    hands: Option<[P; 2]>,
    tip: P,
    beat: f32,
    f: Face,
}
impl Default for Px {
    fn default() -> Self {
        Px { up: 0.0, aside: 0.0, flat: false, feet: [(-9.0, 14.0), (3.0, 14.0)], hands: Some(HANDS), tip: (-2.0, -22.0), beat: 0.0, f: Face::default() }
    }
}
/// Its headphones: a band over the head and a glowing cup on each side.
fn cans(l: &mut Dots, front: bool, x: f32, y: f32, on: bool) {
    let Some((_, small, up)) = put_on(l.wear).filter(|w| w.0 == front) else { return };
    let (p, y, half) = (l.p, (y - up * 18.0).round(), (14.0 * small).round());
    let (band, lit) = (if p.dark { p.r[1] } else { p.q[4] }, if p.dark { p.r[0] } else { p.q[3] });
    for i in -(half as i32)..half as i32 {
        let (i, d) = (i as f32, (i as f32 + 0.5).abs() + 14.0 - half);
        let h = if d > 12.0 { -9.0 } else if d > 10.0 { -12.0 } else if d > 8.0 { -13.0 } else { -14.0 };
        l.dot(x + i, y + h, lit);
        l.dot(x + i, y + h + 1.0, band);
        if d > 12.0 {
            (-8..-4).for_each(|j| l.dot(x + i, y + j as f32, band));
        }
    }
    for s in [-half - if on { 5.0 } else { 4.0 }, half - 1.0] {
        l.tile(ti(x + s, y - 5.0, if on { 6.0 } else { 5.0 }, 10.0, 1, 0.0, 4.0), p.q);
        let left = if s < 0.0 { 1.0 } else { 0.0 };
        for a in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.0, 2.0), (1.0, 2.0)] {
            l.dot(x + s + 1.0 + a.0 + left, y - 1.0 + a.1, if on { WHITE } else { p.q[0] });
        }
    }
}
fn body(l: &mut Dots, mut o: Px) {
    let p = l.p;
    let (x, y, f) = (o.aside.round(), (-18.0 - o.up).round(), o.flat as i32 as f32);
    cans(l, false, x, y, false);
    // It puts them on with both hands.
    if let (Some(h), Some((_, _, up))) = (&mut o.hands, put_on(l.wear)) {
        let with = seg(l.wear, 0.15, 0.45) * (1.0 - seg(l.wear, 0.85, 1.0));
        for (h, side) in h.iter_mut().zip([-24.0, 19.0]) {
            *h = (mix(h.0, side, with), mix(h.1, -4.0 - up * 18.0, with));
        }
    }
    for a in o.feet {
        l.tile(ti(x + a.0, y + a.1, 7.0, 4.0, 1, 2.0, 2.0), p.r);
    }
    l.tile(ti(x + o.tip.0, y + o.tip.1 + f * 2.0, 5.0, 5.0, 1, 0.0, 2.0), p.r);
    l.tile(if o.flat { ti(x - 14.0, y - 9.0, 28.0, 20.0, 3, 0.0, 4.0) } else { ti(x - 13.0, y - 11.0, 26.0, 22.0, 3, 0.0, 4.0) }, p.r);
    for a in [(-9.0, -8.0), (-8.0, -8.0), (-7.0, -8.0), (-10.0, -7.0), (-10.0, -6.0)] {
        l.dot(x + a.0, y + a.1 + f * 2.0, WHITE);
    }
    cans(l, true, x, y + f * 2.0, o.beat > 0.5);
    l.face(x, y + f, o.f, 7, true);
    for a in o.hands.iter().flatten() {
        l.tile(ti(x + a.0, y + a.1, 5.0, 7.0, 1, 1.0, 2.0), p.r);
    }
}
fn hearts(l: &mut Dots, c: f32) {
    if (0.0..1.3).contains(&c) {
        for i in [-1.0f32, 0.0, 1.0] {
            let rose = l.p.rose;
            l.stamp(i * 20.0 - 2.0, if i == 0.0 { -50.0 } else { -32.0 } - c * 10.0, &HEART, rose);
        }
    }
}
pub fn pixel(a: &mut Art, act: Act, c: &Cue) {
    let (t, n) = (c.t, c.now);
    let calm = |look: P| Face { shut: c.shut, look, ..Default::default() };
    if !matches!(act, Act::Walk | Act::Climb | Act::Drag) {
        a.shade(c, 0.0, 52.0, 1.0);
    }
    // Seated, its feet hang down and swing.
    let feet = if c.sits { [(-9.0, 12.0 + si(n * 3.6) * 1.6), (3.0, 12.0 - si(n * 3.6) * 1.6)] } else { Px::default().feet };
    match act {
        Act::Idle | Act::Sit => a.px(0.0, 0.0, |l| {
            let up = if !c.sits && si(n * TAU) > 0.3 { -1.0 } else { 0.0 };
            let look = c.look((2.6, 2.4), if si(n * 0.8).abs() > 0.5 { (2.0 * si(n * 0.8).signum(), 0.0) } else { (0.0, 0.0) });
            body(l, Px { up, feet, f: calm(look), hands: Some([(-22.0, 6.0 + si(n * 3.0)), (17.0, 6.0 + si(n * 3.0 + 1.0))]), tip: (-2.0, -22.0 + si(n * 3.0) * 1.2), ..Default::default() })
        }),
        Act::Walk => {
            let w = c.step.pace * PI;
            a.shade(c, 0.0, 50.0, 1.0);
            a.put(0.0, 0.0, c.dir < 0.0, |l| body(l, Px {
                up: si(w).abs() * 1.5, f: calm((3.0, 0.0)), tip: (-4.0, -22.0),
                feet: [(-9.0 + 4.0 * co(w), 14.0 - (3.0 * si(w)).max(0.0)), (3.0 - 4.0 * co(w), 14.0 - (-3.0 * si(w)).max(0.0))], hands: Some([(-22.0, 6.0 + 3.0 * si(w)), (17.0, 6.0 - 3.0 * si(w))]), ..Default::default()
            }))
        }
        Act::Climb => over(a, c),
        Act::Dance => {
            let (b, s) = (c.k * beat(t), c.k * side(t));
            a.px(0.0, 0.0, |l| {
                tunes(l, n, 33.0, -20.0);
                let hands = [(-22.0, if s > 0.0 { 6.0 } else { -6.0 - 5.0 * b }), (17.0, if s > 0.0 { -6.0 - 5.0 * b } else { 6.0 })];
                body(l, Px { beat: b, f: Face { mood: Mood::Happy, ..Default::default() }, aside: 3.0 * s * (1.0 - b), up: 4.0 * si(PI * b), flat: b > 0.7, feet, hands: Some(hands), tip: (-2.0 - 2.0 * s, -22.0), })
            })
        }
        Act::Click => {
            let q = t + 0.2;
            let j = 11.0 * si(PI * cl((q - 0.35) / 0.7)) * if c.sits { 0.6 } else { 1.0 };
            a.px(0.0, 0.0, |l| {
                let f = Face { mood: happy(q < 1.6), ..Default::default() };
                body(l, Px { up: j, flat: (0.25..0.35).contains(&q) || (1.05..1.15).contains(&q), f, feet: feet.map(|f| (f.0, f.1 + j.min(2.0))), ..Default::default() });
                hearts(l, q - 0.35);
            })
        }
        Act::Drag => a.px(0.0, 0.0, |l| {
            let g = -c.v.0 * 5.0;
            let look = (0.0, if c.held { -2.0 } else { 2.0 });
            body(l, Px { f: Face { mood: Mood::Oh, look, ..Default::default() }, hands: Some([(-22.0 + g * 0.8, -4.0), (17.0 + g * 0.8, -4.0)]), feet: [(-9.0 + g, 16.0), (3.0 + g, 16.0)], ..Default::default() })
        }),
        Act::Sleep => a.px(0.0, 0.0, |l| {
            let low = if c.sits { 0.0 } else { -3.0 };
            body(l, Px { up: low, flat: si(n * 1.6) > 0.0, f: Face { shut: true, ..Default::default() }, hands: Some([(-19.0, 9.0), (14.0, 9.0)]), feet: if c.sits { feet } else { [(-10.0, 11.0), (4.0, 11.0)] }, tip: (3.0, -20.0), ..Default::default() });
            zeds(l, n, 16.0, -30.0);
        }),
        // Startled: all its tiles fly up. Then it stretches and yawns.
        Act::Wake => a.px(0.0, 0.0, |l| {
            let (j, y) = (si(PI * cl(t / 0.5)), seg(t, 0.55, 0.85) * (1.0 - seg(t, 1.3, 1.6)));
            let f = Face { mood: if t < 1.4 { Mood::Oh } else { Mood::Happy }, shut: t < 0.08 || y > 0.4, look: (0.0, -y) };
            body(l, Px { up: 7.0 * j + y, f, flat: (0.5..0.6).contains(&t), hands: Some([(-22.0 - 3.0 * j, 6.0 - 9.0 * j - 16.0 * y), (17.0 + 3.0 * j, 6.0 - 9.0 * j - 16.0 * y)]), tip: (-2.0, -22.0 - 9.0 * j - 2.0 * y), feet: feet.map(|f| (f.0, f.1 + 2.0 * j)), ..Default::default() });
        }),
        // Juggles its tiles.
        Act::Own(0) => {
            let s = si(t * TAU * 1.4);
            a.px(0.0, 0.0, |l| {
                body(l, Px { feet, f: Face { mood: Mood::Happy, ..Default::default() }, hands: Some([(-22.0, 2.0 + 3.0 * s), (17.0, 2.0 - 3.0 * s)]), ..Default::default() });
                for i in 0..3 {
                    let q = fr(t * 0.7 + i as f32 / 3.0);
                    let (u, d) = if q < 0.5 { (q * 2.0, 1.0) } else { (q * 2.0 - 1.0, -1.0) };
                    let ramp = if i % 2 == 1 { l.p.r } else { l.p.q };
                    l.tile(ti(d * mix(-20.0, 17.0, u) - 1.0, -22.0 - 160.0 * u * (1.0 - u) * 0.72, 5.0, 5.0, 1, i as f32, 2.0), ramp);
                }
            })
        }
        // Falls into the logo and back.
        Act::Own(_) => {
            let k = seg(t, 0.7, 1.3) * (1.0 - seg(t, 3.3, 3.9));
            a.px(0.0, 0.0, |l| {
                if k <= 0.0 {
                    return body(l, Px { feet, f: Face { shut: (0.45..0.7).contains(&t), mood: happy(t > 4.0), ..Default::default() }, ..Default::default() });
                }
                let b = 5.0 * si(PI * k);
                let r = l.p.r;
                for (x, y) in [
                    (ti(-13.0, -11.0, 26.0, 22.0, 3, 0.0, 4.0), ti(-16.0, -14.0, 18.0, 18.0, 2, 0.0, 3.0)), (ti(-2.0, -22.0, 5.0, 5.0, 1, 0.0, 2.0), ti(-16.0, 7.0, 9.0, 9.0, 1, 1.0, 2.0)),
                    (ti(-22.0, 6.0, 5.0, 7.0, 1, 1.0, 2.0), ti(5.0, -14.0, 9.0, 18.0, 1, 2.0, 2.0)), (ti(17.0, 6.0, 5.0, 7.0, 1, 1.0, 2.0), ti(5.0, -14.0, 9.0, 18.0, 1, 2.0, 2.0)),
                    (ti(-9.0, 14.0, 7.0, 4.0, 1, 2.0, 2.0), ti(-4.0, 7.0, 18.0, 9.0, 1, 3.0, 2.0)), (ti(3.0, 14.0, 7.0, 4.0, 1, 2.0, 2.0), ti(-4.0, 7.0, 18.0, 9.0, 1, 3.0, 2.0)),
                ] {
                    let m = x.to(y, k);
                    l.tile(Tile { y: m.y - 18.0 - b - if c.sits { 8.0 * k } else { 0.0 }, ..m }, r);
                }
            })
        }
        // Throws its tiles out.
        Act::Opens => a.px(0.0, 0.0, |l| {
            let (k, j) = (c.k, si(PI * cl(t / 0.5)));
            let h = mix(6.0, -9.0, k);
            body(l, Px { feet, up: 6.0 * j, f: Face { mood: Mood::Happy, look: c.look((2.6, 2.4), (0.0, 0.0)), ..Default::default() }, hands: Some([(-22.0, h + si(t * 8.0) * k), (17.0, h - si(t * 8.0) * k)]), tip: (-2.0, -22.0 - 6.0 * si(PI * cl(t / 0.6))), ..Default::default() })
        }),
        // Builds it out of little tiles.
        Act::Tell => a.px(0.0, 0.0, |l| {
            let k = c.k;
            body(l, Px { feet, f: Face { mood: happy(k > 0.9), look: (0.0, if k > 0.1 { -2.0 } else { 0.0 }), ..Default::default() }, hands: Some([(-22.0, mix(6.0, -8.0, k)), (17.0, mix(6.0, -8.0, k))]), tip: (-2.0, -22.0 + k * 8.0), ..Default::default() });
            blocks(l, &c.tell.dots, k, (-1.0, -30.0), -54.0, |l, n, i| if n % 3 == 0 { l.p.q } else { l.p.r }[(i > 0) as usize]);
        }),
        // Catches the envelope.
        Act::Note => a.px(0.0, 0.0, |l| {
            let (k, flies, j) = (c.k, t < 0.5, 4.0 * si(PI * cl((t - 0.5) / 0.4)));
            let j = if flies { 0.0 } else { j };
            body(l, Px { feet, up: j, f: Face { mood: if flies { Mood::Oh } else { Mood::Happy }, look: (0.0, if flies { -3.0 } else { -1.0 }), ..Default::default() }, hands: Some([(mix(-22.0, -14.0, k), mix(6.0, -16.0, k)), (mix(17.0, 9.0, k), mix(6.0, -16.0, k))]), tip: (-2.0, -22.0 - 6.0 * k), ..Default::default() });
            if k > 0.02 {
                l.letter(0.0, mix(-68.0, -46.0, ease(t / 0.5)) - j);
            }
        }),
        // Holds up a ringing phone.
        Act::Ring => {
            let b = rings(t);
            a.px(0.0, 0.0, |l| {
                let j = if b > 0.5 && si(t * 13.0) > 0.0 { 1.0 } else { 0.0 };
                body(l, Px { feet, up: j, f: Face { mood: Mood::Oh, look: (2.0, -2.0), ..Default::default() }, hands: Some([(-22.0, if b > 0.5 { -2.0 + si(t * 20.0) * 2.0 } else { 4.0 }), (16.0, -8.0)]), tip: (-2.0, -22.0 - b * 2.0), ..Default::default() });
                l.phone(19.0 + shakes(t, b) * 1.2, -35.0 - j, b > 0.4);
            });
            a.waves(76.0, -140.0, 30.0, t, b);
        }
        Act::Talk => a.px(0.0, 0.0, |l| {
            let f = Face { mood: happy(si(n * 1.1) > 0.3), ..calm((si(n * 0.9) * 1.6, 0.0)) };
            body(l, Px { feet, f, up: if si(n * 2.4) > 0.6 { 1.0 } else { 0.0 }, hands: Some([(-22.0, 6.0), (17.0, if si(n * 2.0) > 0.3 { 3.0 } else { 6.0 })]), ..Default::default() });
            l.headset(c.k, 14, -19, -33, false);
        }),
        Act::Bye => a.px(0.0, 0.0, |l| body(l, Px { feet, f: Face { mood: Mood::Happy, ..Default::default() }, hands: Some([(-22.0, 6.0), (17.0 + (si(t * 13.0) * 2.0).round(), -12.0)]), up: si(t * 6.0).abs() * 1.4, ..Default::default() })),
    }
}
/// Up over an edge: one hand after the other takes hold of it, and then it pulls itself up.
fn over(a: &mut Art, c: &Cue) {
    let s = &c.step;
    let kneel = s.kneel.clamp(0.0, 1.0);
    let mut o = Px { hands: None, f: Face { mood: if s.holds < 1.0 { Mood::Oh } else { Mood::Calm }, ..Default::default() }, ..Default::default() };
    for (i, f) in o.feet.iter_mut().enumerate() {
        // Its feet come from under it once it is up, and hang down when it sits.
        f.1 = mix(mix(f.1, 6.0, kneel), 12.0 + si(c.now * 3.6 + i as f32 * PI) * 1.6, s.sits);
    }
    let edge = c.edge.unwrap_or(0.0) / DOT;
    if s.holds >= 1.0 && s.frees < 0.05 {
        // Over the edge it looks to both sides first.
        o.f.look = (si(c.now * 4.0) * 2.5, if edge < 21.0 { 0.0 } else { -2.0 });
    }
    a.px(0.0, 0.0, |l| body(l, o));
    let mut late = vec![];
    for (i, off) in [1.0f32, 0.0].into_iter().enumerate() {
        let g = (s.holds * 1.3 - off * 0.3).clamp(0.0, 1.0);
        // From the edge the hand hangs on, or over its feet as it stands.
        let grip = -edge + if g < 0.5 { mix(1.0, -5.0, ease(g * 2.0)) } else { mix(-5.0, -3.0, ease(g * 2.0 - 1.0)) };
        let y = if c.edge.is_some() { mix(grip, -12.0, ease(s.frees)) } else { -12.0 } * DOT;
        let hand = (HANDS[i].0, y);
        if g <= 0.5 || s.frees > 0.6 {
            a.px(0.0, y, |l| l.tile(ti(hand.0, 0.0, 5.0, 7.0, 1, 1.0, 2.0), l.p.r));
        } else {
            late.push(hand);
        }
    }
    a.win();
    for h in late {
        a.px(0.0, h.1, |l| l.tile(ti(h.0, 0.0, 5.0, 7.0, 1, 1.0, 2.0), l.p.r));
    }
}

// ---------- Sprout, a plant in its pot
struct Sp {
    up: f32,
    tilt: f32,
    roots: Option<[f32; 2]>,
    stem: f32,
    sway: f32,
    curve: f32,
    droop: f32,
    leaf: f32,
    other: f32,
    bloom: f32,
    spin: f32,
    f: Face,
}
impl Default for Sp {
    fn default() -> Self {
        Sp { up: 0.0, tilt: 0.0, roots: None, stem: 18.0, sway: 0.0, curve: 0.0, droop: 0.0, leaf: 0.5, other: 1.0, bloom: 0.0, spin: 0.0, f: Face::default() }
    }
}
fn leaf(l: &mut Dots, x: f32, y: f32, a: f32, n: f32, w: f32) {
    let q = l.p.q;
    let m = n as i32;
    for i in -m..=m {
        for j in -m..=m {
            let (i, j) = (i as f32, j as f32);
            let (u, v) = ((i * co(a) + j * si(a)) / n, -i * si(a) + j * co(a));
            if (0.0..=1.0).contains(&u) && v.abs() <= w * si(PI * u.powf(0.7)) {
                l.dot(x + i, y + j, if v.abs() < 0.6 { q[4] } else if v < 0.0 { q[1] } else { q[3] });
            }
        }
    }
}
/// Gives back where its bud is.
fn plant(l: &mut Dots, o: Sp) -> P {
    let y = -o.up;
    l.phones(false, 0.0, y, 12, -9, -24);
    let bud = grown(l, o);
    l.phones(true, 0.0, y, 12, -9, -24);
    bud
}
fn grown(l: &mut Dots, o: Sp) -> P {
    let p = l.p;
    let (y, ti_) = (-o.up, o.tilt);
    for (i, r) in o.roots.iter().flatten().enumerate() {
        for j in 0..8 {
            let j = j as f32;
            let x = if i == 1 { 5.0 } else { -6.0 } + (si(j * 0.5 + r) * j * 0.25).round();
            l.dot(x, y + j, p.r[4]);
            l.dot(x + 1.0, y + j, p.r[3]);
        }
    }
    let (n, by) = (o.stem, y - 19.0);
    let (mut tx, mut ty) = (0.0, by);
    for i in 0..=(n * 2.0) as i32 {
        let i = i as f32 / 2.0;
        let q = i / n;
        tx = o.sway * q * q + o.curve * si(q * TAU) * 3.0;
        ty = by - i * (1.0 - 0.25 * (o.sway.abs() / 14.0).min(1.0) * q) + o.droop * q * q;
        l.dot(tx, ty, p.q[3]);
        l.dot(tx + 1.0, ty, p.q[4]);
        if (q - 0.45).abs() < 0.25 / n + 0.001 {
            leaf(l, tx, ty, -o.leaf, 11.0, 3.4);
            leaf(l, tx + 1.0, ty, PI + o.leaf * o.other, 11.0, 3.4);
        }
    }
    let b = o.bloom;
    if b > 0.0 {
        for i in 0..6 {
            let a = i as f32 / 6.0 * TAU + o.spin;
            for u in -3i32..=3 {
                for v in -3i32..=3 {
                    if (u * u + v * v) as f32 <= 8.0 * b + 1.0 {
                        l.dot(tx + co(a) * 5.0 * b + u as f32, ty - 2.0 + si(a) * 5.0 * b + v as f32, p.r[if u + v < -1 { 0 } else if u + v > 2 { 3 } else { 1 }]);
                    }
                }
            }
        }
    }
    let open = b > 0.5;
    l.tile(if open { ti(tx - 3.0, ty - 5.0, 7.0, 7.0, 2, 0.0, 3.0) } else { ti(tx - 4.0, ty - 7.0, 8.0, 9.0, 2, 1.0, 3.0) }, p.q);
    l.tile(ti(-10.0, y - 15.0, 20.0, 15.0, 2, 1.0, 4.0).tilt(ti_), p.r);
    l.tile(ti(-12.0, y - 19.0, 24.0, 6.0, 1, 0.0, 3.0).tilt(ti_), p.r);
    l.dot(-9.0, y - 17.0 + (-9.0 * ti_).round(), WHITE);
    l.dot(-8.0, y - 17.0 + (-8.0 * ti_).round(), WHITE);
    l.face(0.0, y - 8.0, o.f, 6, false);
    (tx, ty)
}
pub fn sprout(a: &mut Art, act: Act, c: &Cue) {
    let (t, n, k) = (c.t, c.now, c.k);
    let f = |mood: Mood, look: P| Face { mood, look, ..Default::default() };
    if !matches!(act, Act::Climb | Act::Drag) {
        a.shade(c, 0.0, 46.0, 1.0);
    }
    let roots = c.sits.then_some([n * 3.0, n * 3.0 + 1.6]);
    let rest = || Sp { roots, sway: si(n * 1.6) * 3.0, leaf: 0.45 + si(n * 1.6) * 0.12, f: Face { shut: c.shut, look: c.look((1.8, 1.5), (si(n * 0.9) * 1.4, 0.0)), ..Default::default() }, ..Default::default() };
    match act {
        Act::Idle | Act::Sit => a.px(0.0, 0.0, |l| { plant(l, rest()); }),
        Act::Walk => {
            let s = si(c.step.pace * PI);
            a.put(0.0, 0.0, c.dir < 0.0, |l| _ = plant(l, Sp { tilt: s * 0.16, up: s.abs() * 1.6, sway: -3.0 - s * 3.0, leaf: 0.45 + si(c.step.pace * PI + 1.0) * 0.25, f: f(Mood::Calm, (2.0, 0.0)), ..Default::default() }))
        }
        // A vine grows over the edge, hooks on, and hoists the pot.
        Act::Climb => {
            let (gr, u, b) = (seg(t, 0.1, 0.9), seg(t, 1.0, 2.0), seg(t, 2.0, 2.4));
            a.px(0.0, mix(190.0, 0.0, u), |l| { plant(l, Sp { bloom: b * (1.0 - seg(t, 2.5, 2.8)), f: f(if u < 1.0 { Mood::Oh } else { Mood::Happy }, (0.0, 0.0)), ..Default::default() }); });
            a.win();
            if u < 1.0 && gr > 0.0 {
                a.px(56.0, 0.0, |l| {
                    let q = l.p.q;
                    for i in 0..(9.0 * gr) as i32 {
                        let i = i as f32;
                        l.dot(-3.0 - i, -2.0 - si(i / 9.0 * PI) * 4.0, q[2]);
                        l.dot(-3.0 - i, -1.0 - si(i / 9.0 * PI) * 4.0, q[4]);
                    }
                    let m = (1.0 - u) * gr * 16.0;
                    for i in 0..m as i32 {
                        let i = i as f32;
                        l.dot(si(i * 0.6) * 1.5, i - 2.0, q[2]);
                        l.dot(si(i * 0.6) * 1.5 + 1.0, i - 2.0, q[4]);
                    }
                    if gr > 0.7 {
                        leaf(l, 0.0, -1.0, -0.7, 8.0, 2.6);
                        if m > 6.0 {
                            leaf(l, 1.0, 6.0, 0.5, 7.0, 2.4);
                        }
                    }
                })
            }
        }
        Act::Dance => {
            let (b, s) = (c.k * beat(t), c.k * side(t));
            a.px(0.0, 0.0, |l| {
                tunes(l, n, 30.0, -26.0);
                plant(l, Sp { roots, curve: si(t * TAU) * 1.1, sway: si(t * TAU) * 6.0, leaf: 0.2 + b, bloom: 0.75 + 0.25 * b, spin: t * 2.0, tilt: s * 0.08 * b, f: f(Mood::Happy, (0.0, 0.0)), ..Default::default() });
            })
        }
        Act::Click => {
            let q = t + 0.2;
            let b = seg(q, 0.35, 0.8) * (1.0 - seg(q, 2.0, 2.4));
            a.px(0.0, 0.0, |l| {
                let (x, y) = plant(l, Sp { roots, bloom: b, spin: b * 2.0, stem: 18.0 + b * 4.0, leaf: 0.45 + b * 0.4, f: f(happy(q > 0.35 && q < 2.0), (0.0, 0.0)), ..Default::default() });
                let e = q - 0.6;
                if e > 0.0 && e < 1.4 {
                    for i in 0..7 {
                        let w = i as f32 / 7.0 * TAU;
                        let col = if i % 2 == 1 { l.p.r[1] } else { l.p.rose };
                        l.stamp(x + co(w) * (10.0 + e * 13.0), y + si(w) * (8.0 + e * 8.0) + e * e * 9.0, &["##", "##"], col);
                    }
                }
            })
        }
        Act::Drag => a.px(0.0, 0.0, |l| { plant(l, Sp { sway: c.v.0 * 10.0, leaf: 0.9, stem: 20.0, tilt: -c.v.0 * 0.1, roots: Some([n * 9.0, n * 9.0 + 2.0]), f: f(Mood::Oh, (0.0, 0.0)), ..Default::default() }); }),
        Act::Sleep => {
            let z = si(n * 1.6);
            a.px(0.0, 0.0, |l| {
                plant(l, Sp { roots, droop: 15.0 + z * 1.2, sway: 12.0, stem: 19.0, leaf: -0.75 - z * 0.05, tilt: 0.02, f: Face { shut: true, ..Default::default() }, ..Default::default() });
                zeds(l, n, -24.0, -24.0);
            })
        }
        // Its stem straightens up with a swing, the leaves shake off the dew, and the flower opens for a moment.
        Act::Wake => a.px(0.0, 0.0, |l| {
            let (u, w) = (ease(t / 0.55), (-t * 3.0).exp() * si(t * 14.0));
            let b = seg(t, 0.8, 1.1) * (1.0 - seg(t, 1.5, 1.85));
            let (x, y) = plant(l, Sp { roots, droop: 15.0 * (1.0 - u), sway: 12.0 * (1.0 - u) + 7.0 * w * u, stem: 19.0 + 2.0 * b, leaf: mix(-0.75, 0.5, u) + 0.5 * si(t * 26.0) * seg(t, 0.45, 0.6) * (1.0 - seg(t, 0.95, 1.1)), bloom: b, f: Face { mood: if t < 0.9 { Mood::Oh } else { Mood::Happy }, shut: t < 0.25, ..Default::default() }, ..Default::default() });
            let e = t - 0.5;
            if (0.0..0.7).contains(&e) {
                for i in 0..6 {
                    let d = (i as f32 - 2.5) * (3.0 + e * 7.0);
                    l.dot(x + d, y + 6.0 + e * e * 40.0 - e * 12.0, WHITE);
                }
            }
        }),
        // Waters itself and grows.
        Act::Own(0) => {
            let (u, g, b) = (seg(t, 0.2, 0.8) * (1.0 - seg(t, 2.9, 3.5)), seg(t, 1.6, 3.2) * (1.0 - seg(t, 4.5, 5.0)), seg(t, 3.1, 3.7) * (1.0 - seg(t, 4.5, 5.0)));
            let w = u > 0.9;
            a.px(0.0, 0.0, |l| {
                let p = l.p;
                plant(l, Sp { roots, stem: 18.0 + 6.0 * g, bloom: b, leaf: 0.4 + 0.25 * g, sway: -2.0 * g, f: Face { look: if w { (1.0, -1.0) } else { (0.0, 0.0) }, mood: happy(b > 0.5), shut: w && t % 1.0 < 0.5 }, ..Default::default() });
                let (x, y) = (mix(32.0, 17.0, u), -42.0 - u * 6.0);
                if u > 0.02 {
                    l.tile(ti(x, y, 12.0, 9.0, 1, 1.0, 3.0), p.r);
                    let low = if w { 3.0 } else { 0.0 };
                    for i in 0..7 {
                        let i = i as f32;
                        l.dot(x - i, y + 6.0 - i * 0.6 + low, p.r[3]);
                        l.dot(x - i, y + 7.0 - i * 0.6 + low, p.r[4]);
                        l.dot(x + 12.0 + 2.4 * si(i / 6.0 * PI), y + 1.0 + i, p.r[4]);
                        if w {
                            let q = fr(t * 1.6 + i / 7.0);
                            l.dot(x - 7.0 - q * 3.0 - i % 3.0, y + 8.0 + q * 24.0, rgb(0xbfeaff));
                            l.dot(x - 7.0 - q * 3.0 - i % 3.0, y + 9.0 + q * 24.0, rgb(0x8fd0ff));
                        }
                    }
                }
            })
        }
        // Meets a butterfly.
        Act::Own(_) => {
            let h = seg(t, 0.3, 2.4) * (1.0 - seg(t, 3.6, 4.8));
            a.px(0.0, 0.0, |l| {
                let p = l.p;
                let on = h > 0.98;
                let (x, y) = plant(l, Sp { roots, sway: si(t * 1.4) * 2.0, leaf: 0.45 + if on { 0.2 * si(t * 9.0) } else { 0.0 }, f: f(happy(on), (if on { 0.0 } else { (si(t * 2.2) * 2.0).round() }, -1.0)), ..Default::default() });
                if h <= 0.0 {
                    return;
                }
                let x = x + (1.0 - h) * if t < 3.0 { -34.0 } else { 34.0 } + si(t * 3.2) * 9.0 * (1.0 - h);
                let y = y - 9.0 - (1.0 - h) * 6.0 + si(t * 5.0) * 4.0 * (1.0 - h);
                let wing = si(t * if on { 5.0 } else { 14.0 }).abs();
                for s in [-1.0, 1.0] {
                    for i in 1..=1 + (5.0 * wing).round() as i32 {
                        for j in -4i32..=3 {
                            if j.abs() as f32 <= 1.0 + i as f32 * 0.6 && !(j == 0 && i > 4) {
                                l.dot(x + s * i as f32, y + j as f32 - 1.0, if j < 0 { p.rose } else { p.r[0] });
                            }
                        }
                    }
                }
                (-3..3).for_each(|j| l.dot(x, y + j as f32, p.ink));
            })
        }
        Act::Opens => a.px(0.0, 0.0, |l| { plant(l, Sp { roots, bloom: k, spin: k * 1.5 + t * 0.4, leaf: 0.35 + 0.6 * k + si(t * 5.0) * 0.08 * k, stem: 18.0 + 3.0 * k, f: f(Mood::Happy, c.look((1.8, 1.5), (0.0, 0.0))), ..Default::default() }); }),
        // Its flower becomes a clock.
        Act::Tell => {
            let mut top = (0.0, 0.0);
            a.px(0.0, 0.0, |l| top = plant(l, Sp { roots, bloom: k, stem: 18.0 + 2.0 * k, leaf: 0.45 + 0.25 * k, spin: k * 2.0, f: f(happy(k > 0.9), (0.0, 0.0)), ..Default::default() }));
            if k > 0.0 {
                let r = a.g.p.r;
                let (x, y) = ((top.0 + 0.5) * DOT, (top.1 - 2.0) * DOT - 10.0 * k);
                a.g.save();
                a.g.mv(x, y);
                a.g.size(k, k);
                for i in 0..12 {
                    a.g.save();
                    a.g.turn(i as f32 / 12.0 * TAU + si(t * 2.0) * 0.03);
                    a.g.el(0.0, -38.0, 10.0, 15.0, r[i % 2]);
                    a.g.restore();
                }
                a.dial(33.0, t, c.tell);
                a.g.restore();
                a.pill(0.0, y - 70.0, k, &c.tell.words);
            }
        }
        // A letter grows on its flower.
        Act::Note => a.px(0.0, 0.0, |l| {
            let (x, y) = plant(l, Sp { roots, bloom: k, leaf: 0.45 + 0.3 * k, stem: 18.0 + 3.0 * k, sway: si(t * 5.0) * 2.0 * k, f: f(happy(k > 0.8), (0.0, 0.0)), ..Default::default() });
            if k > 0.5 {
                l.letter(x.round(), y.round() - 6.0);
            }
        }),
        // Shakes its flower like a bell.
        Act::Ring => {
            let b = rings(t);
            let s = si(t * 24.0) * b;
            a.px(0.0, 0.0, |l| { plant(l, Sp { roots, bloom: 1.0, stem: 21.0, sway: s * 9.0, leaf: 0.5 + s.abs() * 0.5, tilt: s * 0.05, f: f(Mood::Oh, (0.0, -1.0)), ..Default::default() }); });
            a.waves(s * 24.0, -176.0, 38.0, t, b);
        }
        Act::Talk => a.px(0.0, 0.0, |l| {
            plant(l, Sp { f: Face { mood: happy(si(n * 1.1) > 0.3), shut: c.shut, ..Default::default() }, ..rest() });
            l.headset(k, 12, -9, -24, true);
        }),
        Act::Bye => a.px(0.0, 0.0, |l| { plant(l, Sp { roots, sway: 4.0, leaf: 0.4 + 0.5 * si(t * 8.0).abs(), other: 0.4, tilt: si(t * 8.0) * 0.05, bloom: 0.6, f: f(Mood::Happy, (0.0, 0.0)), ..Default::default() }); }),
    }
}

// ---------- Byte, a small computer
struct By {
    x: f32,
    up: f32,
    feet: [P; 2],
    ant: f32,
    lamp: bool,
    /// Its face, if that is what is on the screen.
    f: Option<Face>,
}
impl Default for By {
    fn default() -> Self {
        By { x: 0.0, up: 0.0, feet: [(-10.0, -3.0), (4.0, -3.0)], ant: 0.0, lamp: true, f: Some(Face::default()) }
    }
}
/// One dot on the screen of Byte, from its middle.
struct Screen<'a>(&'a mut Dots, f32, f32);
impl Screen<'_> {
    fn dot(&mut self, i: f32, j: f32, c: Col) {
        let (i, j) = (i.round(), j.round());
        if (-11.0..11.0).contains(&i) && (-8.0..8.0).contains(&j) {
            self.0.dot(self.1 + i, self.2 - 21.0 + j, c);
        }
    }
    fn rows(&mut self, x: f32, y: f32, what: &[&str], c: Col) {
        for (j, r) in what.iter().enumerate() {
            r.bytes().enumerate().filter(|b| b.1 == b'#').for_each(|(i, _)| self.dot(x + i as f32, y + j as f32, c));
        }
    }
    fn fill(&mut self, c: Col) {
        (-8..8).for_each(|j| (-11..11).for_each(|i| self.dot(i as f32, j as f32, c)));
    }
    fn logo(&mut self, x: f32, y: f32) {
        let r = self.0.p.r;
        for j in 0..7 {
            for i in (0..7).filter(|i| *i != 4 && j != 4) {
                self.dot(x + i as f32, y + j as f32, r[if j < 4 { (i >= 4) as usize } else if i < 4 { 2 } else { 1 }]);
            }
        }
    }
}
fn machine(l: &mut Dots, o: By, shows: impl FnOnce(&mut Screen)) {
    let (x, y) = (o.x, -o.up);
    l.phones(false, x, y, 16, -19, -38);
    case(l, o, shows);
    l.phones(true, x, y, 16, -19, -38);
}
fn case(l: &mut Dots, o: By, shows: impl FnOnce(&mut Screen)) {
    let p = l.p;
    let (x, y) = (o.x.round(), -o.up);
    for f in o.feet {
        l.tile(ti(x + f.0, y + f.1, 7.0, 4.0, 1, 2.0, 2.0), p.r);
    }
    let (an, wire) = (o.ant, p.r[if p.dark { 1 } else { 4 }]);
    for i in 0..7 {
        let i = i as f32;
        l.dot(x - 4.0 - i * 0.7 + an * i * 0.35, y - 33.0 - i, wire);
        l.dot(x + 3.0 + i * 0.7 + an * i * 0.35, y - 33.0 - i, wire);
    }
    l.tile(ti(x - 10.0 + an * 2.4, y - 42.0, 3.0, 3.0, 0, 0.0, 1.0), p.q);
    l.tile(ti(x + 7.0 + an * 2.4, y - 42.0, 3.0, 3.0, 0, 0.0, 1.0), p.q);
    l.tile(ti(x - 15.0, y - 33.0, 30.0, 28.0, 2, 0.0, 4.0), p.r);
    let screen = rgb(if p.dark { 0x050a08 } else { 0x0b1226 });
    for j in -30..-12 {
        for i in -12..12 {
            if !((i == -12 || i == 11) && (j == -30 || j == -13)) {
                l.dot(x + i as f32, y + j as f32, screen);
            }
        }
    }
    [-11.0, -8.0, -5.0].iter().for_each(|i| l.dot(x + i, y - 9.0, p.r[5]));
    l.tile(ti(x + 8.0, y - 10.0, 3.0, 3.0, 0, 0.0, 1.0), [if o.lamp { p.q[1] } else { p.r[5] }; 6]);
    let mut s = Screen(l, x, y);
    if let Some(f) = o.f {
        let (a, b) = (f.look.0.round(), f.look.1.round());
        let lit = if p.dark { p.r[0] } else { p.r[1] };
        for e in [-6.0, 3.0] {
            if f.mood == Mood::Happy {
                [(0.0, 0.0), (1.0, -1.0), (2.0, 0.0)].iter().for_each(|q| s.dot(e + a + q.0, q.1 - 1.0 + b, lit));
            } else if f.shut {
                (0..3).for_each(|i| s.dot(e + a + i as f32, -1.0 + b, lit));
            } else {
                (-3..1).for_each(|j| (0..3).for_each(|i| s.dot(e + a + i as f32, j as f32 + b, lit)));
            }
        }
        let mouth: &[P] = if f.mood == Mood::Oh { &[(-1.0, 3.0), (0.0, 3.0), (-1.0, 4.0), (0.0, 4.0)] } else { &[(-3.0, 3.0), (-2.0, 4.0), (-1.0, 4.0), (0.0, 4.0), (1.0, 4.0), (2.0, 3.0)] };
        mouth.iter().for_each(|q| s.dot(q.0 + a, q.1 + b, lit));
        [-9.0, -8.0, 7.0, 8.0].iter().for_each(|i| s.dot(i + a, 3.0 + b, p.rose));
    }
    shows(&mut s);
}
/// There and back again between 0 and `n`.
fn tri(v: f32, n: f32) -> f32 {
    let q = v.rem_euclid(2.0 * n);
    if q < n { q } else { 2.0 * n - q }
}
const PHONE: [&str; 8] = [".##.....", "####....", "####....", ".##.....", ".###....", "..###.##", "...#####", "....###."];
pub fn byte(a: &mut Art, act: Act, c: &Cue) {
    let (t, n, k) = (c.t, c.now, c.k);
    let nothing = |_: &mut Screen| ();
    let f = |mood: Mood, look: P| Some(Face { mood, look, ..Default::default() });
    if !matches!(act, Act::Climb | Act::Drag) {
        a.shade(c, 0.0, 54.0, 1.0);
    }
    // On a window it sits flat, and its feet hang down.
    let seated = |o: By| if c.sits { By { up: o.up - 5.0, feet: [(-10.0, -5.0 + si(n * 3.4) * 1.6), (4.0, -5.0 - si(n * 3.4) * 1.6)], ..o } } else { o };
    match act {
        Act::Idle | Act::Sit => a.px(0.0, 0.0, |l| machine(l, seated(By { ant: si(n * 1.7) * 0.5, f: Some(Face { shut: c.shut, look: c.look((3.0, 2.0), (si(n * 0.9) * 3.0, 0.0)), ..Default::default() }), ..Default::default() }), nothing)),
        Act::Walk => {
            let w = c.step.pace * PI;
            let u = si(w).abs();
            a.put(0.0, 0.0, c.dir < 0.0, |l| machine(l, By { up: u, ant: -si(w) * 1.2, f: f(Mood::Calm, (4.0, 0.0)), feet: [(-10.0 + 4.0 * co(w), -3.0 - (3.0 * si(w)).max(0.0) + u), (4.0 - 4.0 * co(w), -3.0 - (-3.0 * si(w)).max(0.0) + u)], ..Default::default() }, nothing))
        }
        // It is loaded, line by line.
        Act::Climb => {
            let u = seg(t, 0.2, 2.2);
            let rows = (u * 44.0).round();
            a.win();
            if u > 0.0 {
                a.px(0.0, 0.0, |l| {
                    let p = l.p;
                    machine(l, seated(By { f: f(if u < 1.0 { Mood::Oh } else { Mood::Happy }, (0.0, 0.0)), ..Default::default() }), nothing);
                    l.below(-rows as i32);
                    if u < 1.0 {
                        for i in -16i32..16 {
                            l.dot(i as f32, -rows - 1.0, if i * 5 % 3 != 0 { p.q[0] } else { WHITE });
                            if (i * 7 + (t * 30.0).round() as i32) % 5 == 0 {
                                l.dot(i as f32, -rows - 3.0 - (i * i % 5) as f32, p.q[1]);
                            }
                        }
                    }
                });
            }
            if u < 1.0 && t > 0.1 {
                let p = a.g.p;
                a.g.flat(&Path::rr(-60.0, 54.0, 120.0, 12.0, 6.0), gray(p.h, 25.0, if p.dark { 30.0 } else { 78.0 }));
                a.g.flat(&Path::rr(-60.0, 54.0, (120.0 * u).max(12.0), 12.0, 6.0), p.q[2]);
            }
        }
        Act::Dance => {
            let (b, s) = (c.k * beat(t), c.k * side(t));
            a.px(0.0, 0.0, |l| {
                tunes(l, n, 33.0, -26.0);
                let p = l.p;
                machine(l, seated(By { x: s * 2.0 * (1.0 - b), up: 3.0 * si(PI * b), ant: s * 2.0, f: None, ..Default::default() }), |d| {
                    for i in 0..7 {
                        let w = i as f32;
                        let h = 2 + ((0.5 + 0.5 * si(t * TAU * (1.0 + (i % 3) as f32) + w * 2.0)) * 5.0 + b * 7.0).round() as i32;
                        for j in 0..h {
                            (0..2).for_each(|m| d.dot(-10.0 + w * 3.0 + m as f32, 7.0 - j as f32, if j > 8 { p.rose } else if j > 5 { p.q[1] } else { p.r[1] }));
                        }
                    }
                });
            })
        }
        Act::Click => {
            let q = t + 0.2;
            let h = q > 0.3 && q < 1.8;
            let z = if si(q * 7.0).abs() > 0.5 { 3 } else { 2 };
            a.px(0.0, 0.0, |l| {
                let p = l.p;
                machine(l, seated(By { up: if (0.3..0.6).contains(&q) { 3.0 * si((q - 0.3) / 0.3 * PI) } else { 0.0 }, ant: if h { si(q * 20.0) } else { 0.0 }, f: (!h).then(Face::default), ..Default::default() }), |d| {
                    if h {
                        for (j, r) in HEART.iter().enumerate() {
                            for (i, _) in r.bytes().enumerate().filter(|b| b.1 == b'#') {
                                for m in 0..z * z {
                                    d.dot(((i as f32 - 2.5) * z as f32 + (m % z) as f32).trunc(), ((j as f32 - 2.5) * z as f32 + (m / z) as f32).trunc(), p.rose);
                                }
                            }
                        }
                    }
                });
                if h {
                    for i in 0..4 {
                        let e = fr((q - 0.3) * 0.9 + i as f32 * 0.25);
                        l.stamp(-24.0 + i as f32 * 14.0 + if i > 1 { 4.0 } else { 0.0 }, -36.0 - e * 22.0, &["#.#", "###", ".#."], if i % 2 == 1 { p.rose } else { p.q[1] });
                    }
                }
            })
        }
        Act::Drag => a.px(0.0, 0.0, |l| {
            let v = c.v.0;
            machine(l, By { ant: -v * 1.5, feet: [(-10.0 - v * 4.0, -1.0), (4.0 - v * 4.0, -1.0)], f: None, ..Default::default() }, |d| {
                let c = gray(d.0.p.h, 30.0, 38.0);
                for j in -8..8 {
                    for i in -11..11 {
                        if fr(si(i as f32 * 127.1 + j as f32 * 311.7 + (n * 14.0).floor() % 97.0 * 74.7) * 43758.5) > 0.62 {
                            d.dot(i as f32, j as f32, c);
                        }
                    }
                }
                (-6..7).filter(|j| *j != 3).for_each(|j| (-1..2).for_each(|i| d.dot(i as f32, j as f32, WHITE)));
            })
        }),
        // The logo wanders over its screen.
        Act::Sleep => a.px(0.0, 0.0, |l| {
            machine(l, seated(By { lamp: si(n * 2.0) > 0.0, ant: -0.8, feet: [(-11.0, -3.0), (5.0, -3.0)], f: None, ..Default::default() }), |d| d.logo(-11.0 + tri(n * 4.0 + 3.0, 14.0).round(), -8.0 + tri(n * 3.0, 8.0).round()));
            zeds(l, n, 18.0, -30.0);
        }),
        // Its screen goes on like an old one: a line, a picture, and there it is.
        Act::Wake => a.px(0.0, 0.0, |l| {
            let p = l.p;
            let hop = 4.0 * si(PI * cl((t - 1.2) / 0.35));
            let on = t > 1.1;
            machine(l, seated(By { up: hop, lamp: t % 0.2 < 0.1 || on, ant: mix(-0.8, 0.0, ease(t / 0.5)) + if on { si(t * 24.0) * (1.9 - t).max(0.0) } else { 0.0 }, f: on.then_some(Face { mood: happy(t > 1.25), ..Default::default() }), ..Default::default() }), |d| {
                if t < 0.35 {
                    let w = 11.0 * ease(t / 0.18);
                    let h = 8.0 * seg(t, 0.18, 0.35);
                    for j in -8..8 {
                        for i in -11..11 {
                            if (i as f32 + 0.5).abs() <= w && (j as f32 + 0.5).abs() <= h.max(0.6) {
                                d.dot(i as f32, j as f32, WHITE);
                            }
                        }
                    }
                } else if !on {
                    d.logo(-3.0, -7.0);
                    (0..(seg(t, 0.4, 1.0) * 16.0).round() as i32).for_each(|i| (4..6).for_each(|j| d.dot(-8.0 + i as f32, j as f32, p.q[1])));
                }
            })
        }),
        // Plays a game on its screen.
        Act::Own(0) => a.px(0.0, 0.0, |l| {
            let p = l.p;
            machine(l, seated(By { ant: si(t * 8.0) * 0.6, f: None, ..Default::default() }), |d| {
                let (x, y) = (tri(t * 17.0 + 4.0, 17.0).round() - 9.0, tri(t * 9.3, 12.0).round() - 6.0);
                let (one, two) = (y.clamp(-5.0, 4.0), (y + si(t * 3.0) * 1.5).clamp(-5.0, 4.0).round());
                for j in -2..3 {
                    d.dot(-11.0, one + j as f32, p.r[1]);
                    d.dot(10.0, two + j as f32, p.q[1]);
                }
                (0..6).for_each(|j| d.dot(0.0, -8.0 + j as f32 * 3.0, gray(p.h, 30.0, 36.0)));
                [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].iter().for_each(|b| d.dot(x + b.0, y + b.1, WHITE));
            })
        }),
        // Crashes and starts again.
        Act::Own(_) => a.px(0.0, 0.0, |l| {
            let p = l.p;
            let j = if (0.6..0.9).contains(&t) { si(t * 60.0) } else { 0.0 };
            machine(l, seated(By { x: j, ant: if (0.7..2.2).contains(&t) { -2.0 } else if t > 4.0 { 1.0 } else { 0.0 }, f: (t < 0.7 || t >= 4.0).then_some(Face { mood: happy(t >= 4.0), ..Default::default() }), ..Default::default() }), |d| {
                if t < 0.7 || t >= 4.0 {
                } else if t < 2.3 {
                    d.fill(hsl(215.0, 80.0, 48.0));
                    for a in [(-5.0, -4.0), (-5.0, -3.0), (-5.0, 1.0), (-5.0, 2.0), (-1.0, -5.0), (-2.0, -4.0), (-3.0, -3.0), (-3.0, -2.0), (-3.0, -1.0), (-3.0, 0.0), (-3.0, 1.0), (-2.0, 2.0), (-1.0, 3.0)] {
                        d.dot(a.0 + 3.0, a.1, WHITE);
                        d.dot(a.0 + 4.0, a.1, WHITE);
                    }
                } else if t > 2.6 {
                    d.logo(-3.0, -7.0);
                    let lit = if p.dark { p.r[0] } else { p.r[1] };
                    (0..((t - 2.6) / 1.3 * 16.0).round() as i32).for_each(|i| (4..6).for_each(|j| d.dot(-8.0 + i as f32, j as f32, lit)));
                }
            })
        }),
        // Shows the buttons on its screen.
        Act::Opens => a.px(0.0, 0.0, |l| {
            let p = l.p;
            machine(l, seated(By { ant: si(t * 9.0) * k, f: (t >= 0.9).then_some(Face { mood: Mood::Happy, look: c.look((3.0, 2.0), (0.0, 0.0)), ..Default::default() }), ..Default::default() }), |d| {
                if t < 0.9 {
                    for n in (0..8).filter(|n| (*n as f32) < t * 10.0) {
                        let (i, j) = (n % 4, n / 4);
                        for m in 0..9 {
                            d.dot((-9 + i * 5 + m % 3) as f32, (-5 + j * 6 + m / 3) as f32, if (i + j) % 2 == 1 { p.q[1] } else { p.r[1] });
                        }
                    }
                }
            })
        }),
        Act::Tell => a.px(0.0, 0.0, |l| {
            let p = l.p;
            machine(l, seated(By { ant: si(t * 4.0) * 0.4, f: (k <= 0.1).then_some(Face { mood: Mood::Happy, ..Default::default() }), ..Default::default() }), |d| {
                if k > 0.1 {
                    // What does not fit goes without its little picture.
                    let mut pts = figures(&c.tell.dots);
                    if pts.iter().any(|q| q.0 < -11.0 || q.0 > 10.0) {
                        pts = figures(c.tell.dots.trim_start_matches(|c: char| c.is_ascii_lowercase()));
                    }
                    let n = pts.len().max(1) as f32;
                    for (i, (x, y)) in pts.into_iter().enumerate() {
                        if i as f32 / n < k * 1.2 {
                            d.dot(x, y - 1.0, p.r[(i % 2 == 0) as usize]);
                        }
                    }
                    let b = 20.0 * k * c.tell.part.unwrap_or(1.0);
                    (0..20).for_each(|i| d.dot(-10.0 + i as f32, 5.0, if (i as f32) < b { p.q[1] } else { gray(p.h, 30.0, 30.0) }));
                }
            })
        }),
        Act::Note => a.px(if t < 1.0 { si(t * 50.0) * 3.0 * (1.0 - t) } else { 0.0 }, 0.0, |l| {
            let p = l.p;
            let on = k > 0.2 && t < 3.0;
            machine(l, seated(By { ant: if t < 1.4 { si(t * 18.0) * k } else { 0.0 }, f: (!on).then_some(Face { mood: Mood::Happy, ..Default::default() }), ..Default::default() }), |d| {
                if on {
                    for j in 0..10i32 {
                        for i in 0..16i32 {
                            let line = i == 0 || i == 15 || j == 0 || j == 9 || j < 6 && (i == j + 2 || i == 13 - j || i == j + 1 || i == 14 - j);
                            d.dot((i - 8) as f32, (j - 5) as f32, if line { p.q[2] } else { WHITE });
                        }
                    }
                    if t % 0.6 < 0.4 {
                        [(7.0, -7.0), (8.0, -7.0), (7.0, -6.0), (8.0, -6.0), (9.0, -6.0), (7.0, -5.0), (8.0, -5.0)].iter().for_each(|a| d.dot(a.0, a.1, p.rose));
                    }
                }
            })
        }),
        Act::Ring => {
            let b = rings(t);
            let v = shakes(t, b);
            a.px((v * 3.0).round(), 0.0, |l| machine(l, seated(By { ant: si(t * 22.0) * b, lamp: b > 0.5, f: None, ..Default::default() }), |d| {
                let on = b > 0.4;
                if on {
                    d.fill(rgb(0x0d3a20));
                }
                let s = if on { si(t * 44.0).round() } else { 0.0 };
                d.rows(-4.0 + s, -4.0, &PHONE, rgb(if on { 0x5dff93 } else { 0x2c9450 }));
                if on && si(t * 20.0) > 0.0 {
                    [(5.0, -5.0), (6.0, -4.0), (7.0, -3.0), (3.0, -3.0), (4.0, -2.0), (4.0, -7.0), (6.0, -7.0), (8.0, -6.0), (9.0, -5.0)].iter().for_each(|a| d.dot(a.0 + s, a.1, rgb(0x5dff93)));
                }
            }));
        }
        Act::Talk => a.px(0.0, 0.0, |l| {
            machine(l, seated(By { ant: si(n * 1.5) * 0.3, f: Some(Face { shut: c.shut, mood: happy(si(n * 1.1) > 0.3), look: (si(n * 0.9) * 1.6, 0.0) }), ..Default::default() }), nothing);
            l.headset(k, 16, if c.sits { -14 } else { -19 }, if c.sits { -33 } else { -38 }, true);
        }),
        Act::Bye => a.px(0.0, 0.0, |l| machine(l, seated(By { ant: si(t * 13.0), up: si(t * 6.0).abs() * 1.5, f: f(Mood::Happy, (0.0, 0.0)), ..Default::default() }), nothing)),
    }
}

// ---------- Ember, a flame on two logs
struct Em {
    t: f32,
    up: f32,
    h: f32,
    w: f32,
    sway: f32,
    l: f32,
    r: f32,
    logs: f32,
    fy: f32,
    f: Option<Face>,
}
impl Default for Em {
    fn default() -> Self {
        Em { t: 0.0, up: 0.0, h: 32.0, w: 12.0, sway: 0.0, l: 0.0, r: 0.0, logs: 0.0, fy: 0.0, f: Some(Face::default()) }
    }
}
fn flame(l: &mut Dots, o: Em) {
    // The band goes up with it.
    let (y, top) = (-o.up, (-4.0 - o.h * 0.83).min(-22.0) as i32);
    l.phones(false, 0.0, y, 13, -13, top);
    burn(l, o);
    l.phones(true, 0.0, y, 13, -13, top);
}
fn burn(l: &mut Dots, o: Em) {
    let p = l.p;
    let (y, t, h, wd, sw) = (-o.up, o.t, o.h, o.w, o.sway);
    let ramp = if p.dark { [p.r[0], p.r[1], p.r[2], p.r[4]] } else { [p.r[4], p.r[3], p.r[1], p.r[0]] };
    let mut tongue = |cx: f32, high: f32, wide: f32, s: f32, ph: f32| {
        for v in 0..high.ceil().max(0.0) as i32 {
            let q = v as f32 / high;
            let w = wide * if q < 0.3 { 0.72 + 0.28 * si(q / 0.3 * PI / 2.0) } else { co((q - 0.3) / 0.7 * PI / 2.0).max(0.0).powf(1.15) };
            let c = cx + s * q * q + si(q * 5.0 - t * 9.0 + ph) * 1.7 * q;
            for i in (c - w).ceil() as i32..=(c + w).floor() as i32 {
                let e = (1.0 - (i as f32 - c).abs() / (w + 0.6)) * (1.0 - q * 0.75) * 1.5;
                l.dot(i as f32, y - 4.0 - v as f32, ramp[if e < 0.22 { 0 } else if e < 0.5 { 1 } else if e < 0.8 { 2 } else { 3 }]);
            }
        }
    };
    if h > 1.0 {
        tongue(-wd * 0.72, h * (0.55 + 0.12 * si(t * 7.0) + o.l), wd * 0.36, sw * 0.6 - 2.0, 1.0);
        tongue(wd * 0.72, h * (0.55 + 0.12 * si(t * 6.0 + 2.0) + o.r), wd * 0.36, sw * 0.6 + 2.0, 3.0);
        tongue(0.0, h + si(t * 8.0) * 1.2, wd, sw, 0.0);
    }
    l.tile(ti(-13.0, y - 4.0 - o.logs, 12.0, 5.0, 1, 1.0, 3.0).tilt(-0.12), p.q);
    l.tile(ti(1.0, y - 4.0 + o.logs, 12.0, 5.0, 1, 2.0, 3.0).tilt(0.12), p.q);
    if let Some(f) = o.f {
        l.face((sw * 0.08).round(), y - 13.0 + o.fy, f, 6, false);
    }
}
pub fn ember(a: &mut Art, act: Act, c: &Cue) {
    let (t, n, k) = (c.t, c.now, c.k);
    let f = |mood: Mood, look: P| Some(Face { mood, look, ..Default::default() });
    if !matches!(act, Act::Climb | Act::Drag) {
        a.shade(c, 0.0, 50.0, 1.0);
        if act != Act::Sleep {
            a.glow(0.0, -56.0, 130.0, 0.22 + 0.04 * si(n * 8.0));
        }
    }
    // On a window two more bits of wood hang down as its legs.
    let legs = |l: &mut Dots| {
        if c.sits {
            for s in [-1.0, 1.0] {
                l.tile(ti(s * 7.0 - 3.0, (si(n * 3.0 + s) * 1.4).round(), 6.0, 5.0, 1, 2.0, 2.0), l.p.q);
            }
        }
    };
    match act {
        Act::Idle | Act::Sit => a.px(0.0, 0.0, |l| {
            legs(l);
            flame(l, Em { t: n, h: if c.sits { 28.0 } else { 32.0 }, sway: si(n * 1.3) * 4.0, f: Some(Face { shut: c.shut, look: c.look((1.8, 1.5), (si(n * 0.8) * 1.5, 0.0)), ..Default::default() }), ..Default::default() });
            l.sparks(0.0, -34.0, n * 0.5, 4, 14.0);
        }),
        Act::Walk => {
            let s = si(c.step.pace * PI);
            a.put(0.0, 0.0, c.dir < 0.0, |l| {
                flame(l, Em { t: n, h: 30.0, sway: -9.0, up: s.abs() * 2.0, logs: s * 1.5, f: f(Mood::Calm, (2.0, 0.0)), ..Default::default() });
                for i in 0..5 {
                    let q = fr(n * 1.5 + i as f32 / 5.0);
                    l.dot(-12.0 - q * 22.0, -6.0 - i as f32 * 4.0 - q * 4.0, l.p.r[i % 2]);
                }
            })
        }
        // A spark jumps over the edge and lights the fire anew.
        Act::Climb => {
            let (u, b) = (cl((t - 0.2) / 0.9), seg(t, 1.1, 2.3));
            if u < 1.0 {
                a.px(0.0, 0.0, |l| {
                    for i in (0..6).rev() {
                        let w = cl(u - i as f32 * 0.05);
                        let (x, y, s) = (mix(-26.0, 0.0, w), mix(16.0, -4.0, w) - si(PI * w) * 26.0, if i > 0 { 2.0 } else { 4.0 });
                        l.tile(ti(x - 1.0, y - 1.0, s, s, 0, 0.0, 1.0), l.p.r);
                    }
                });
            }
            a.win();
            if u >= 1.0 {
                a.glow(0.0, -40.0, 110.0, 0.22 * b);
                a.px(0.0, 0.0, |l| {
                    legs(l);
                    flame(l, Em { t: n, h: 3.0 + 29.0 * b, w: 4.0 + 8.0 * b, f: (b >= 0.55).then_some(Face { mood: if b < 1.0 { Mood::Oh } else { Mood::Happy }, ..Default::default() }), ..Default::default() });
                    if b < 1.0 {
                        l.sparks(0.0, -6.0 - 20.0 * b, t * 1.6, 8, 26.0);
                    }
                });
            }
        }
        Act::Dance => {
            let (b, s) = (c.k * beat(t), c.k * side(t));
            a.px(0.0, 0.0, |l| {
                tunes(l, n, 30.0, -26.0);
                legs(l);
                flame(l, Em { t: n * 1.5, h: 26.0 + 14.0 * b, sway: s * 9.0 * (1.0 - b), l: if s > 0.0 { 0.55 * b } else { 0.0 }, r: if s < 0.0 { 0.55 * b } else { 0.0 }, logs: s * b * 1.5, f: f(Mood::Happy, (0.0, 0.0)), ..Default::default() });
                l.sparks(0.0, -34.0, n * 1.2, 8, 26.0);
            })
        }
        // Little fireworks.
        Act::Click => {
            let q = t + 0.2;
            let e = cl((q - 0.35) / 1.3);
            a.px(0.0, 0.0, |l| {
                let p = l.p;
                legs(l);
                flame(l, Em { t: n, h: if q < 0.36 { 20.0 } else { 32.0 + 10.0 * (-(q - 0.45).abs() * 8.0).exp() }, f: f(happy(q > 0.35 && q < 1.9), (0.0, 0.0)), ..Default::default() });
                if e > 0.0 && e < 1.0 {
                    for (x, y, m, late, col) in [(-20.0, -44.0, 8, 0.0, p.q[0]), (20.0, -46.0, 8, 0.15, p.rose), (0.0, -56.0, 10, 0.28, p.r[0])] {
                        let w = cl((e - late) / 0.62);
                        if w > 0.0 && w < 1.0 {
                            for i in 0..m {
                                let v = i as f32 / m as f32 * TAU;
                                l.dot(x + co(v) * w * 13.0, y + si(v) * w * 13.0 + w * w * 4.0, col);
                                l.dot(x + co(v) * (w * 13.0 - 2.0), y + si(v) * (w * 13.0 - 2.0) + w * w * 4.0, p.q[1]);
                            }
                        }
                    }
                }
            })
        }
        Act::Drag => a.px(0.0, 0.0, |l| {
            let v = c.v.0;
            flame(l, Em { t: n * 1.4, h: 36.0, sway: v * 3.0, w: 11.0, logs: v * 2.0, f: f(Mood::Oh, (0.0, if c.held { -1.0 } else { 1.0 })), ..Default::default() });
            for i in 0..6 {
                let q = fr(n * 1.6 + i as f32 / 6.0);
                l.dot(-v * 8.0 - v * q * 20.0 + si(i as f32 * 9.0) * 7.0, -2.0 + q * 12.0, l.p.r[i % 2]);
            }
        }),
        Act::Sleep => {
            let s = si(n * 1.6);
            a.glow(0.0, -16.0, 80.0, 0.22 + 0.09 * s);
            a.px(0.0, 0.0, |l| {
                legs(l);
                flame(l, Em { t: n * 0.35, h: 12.0 + s * 1.5, w: 11.0, fy: 4.0, f: Some(Face { shut: true, ..Default::default() }), ..Default::default() });
                for i in 0..9 {
                    let q = fr(n * 0.22 + i as f32 / 9.0);
                    l.dot(si(q * 9.0 + i as f32) * 3.0 + 2.0, -16.0 - q * 28.0, if q < 0.4 { l.p.r[1] } else if q < 0.7 { l.p.r[3] } else { gray(l.p.h, 12.0, 40.0) });
                }
                zeds(l, n, 14.0, -18.0);
            })
        }
        // Somebody blew into it: it glows, flares up high, and is itself again.
        Act::Wake => {
            let (g, s) = (seg(t, 0.2, 0.55), seg(t, 0.8, 1.3));
            a.px(0.0, 0.0, |l| {
                legs(l);
                flame(l, Em { t: n * 1.6, h: 12.0 + 36.0 * g - 16.0 * s, w: 11.0 + 3.0 * g - 2.0 * s, fy: 4.0 * (1.0 - g), sway: si(t * 22.0) * 3.0 * g * (1.0 - s), l: 0.4 * g * (1.0 - s), r: 0.4 * g * (1.0 - s), f: Some(Face { mood: if t < 1.1 { Mood::Oh } else { Mood::Happy }, shut: t < 0.25, look: (0.0, -g * (1.0 - s)) }), ..Default::default() });
                if g > 0.0 && t < 1.7 {
                    l.sparks(0.0, -20.0 - 20.0 * g, t * 1.7, 12, 32.0);
                }
            })
        }
        // Toasts a marshmallow.
        Act::Own(0) => {
            let (u, b, eaten) = (seg(t, 0.2, 0.9) * (1.0 - seg(t, 3.0, 3.4)), seg(t, 1.2, 2.8), t > 3.2);
            a.px(0.0, 0.0, |l| {
                legs(l);
                flame(l, Em { t: n, sway: u * 4.0, h: 32.0 + if eaten { 6.0 * (-(t - 3.2) * 3.0).exp() } else { 0.0 }, f: f(happy(eaten && t < 4.6), (u * 2.0, -u)), ..Default::default() });
                if !eaten {
                    let x = mix(50.0, 17.0, u);
                    (0..20).for_each(|i| l.dot(x + 4.0 + i as f32, -26.0 + i as f32 * 0.45, rgb(0xa9764a)));
                    for j in 0..7 {
                        for i in (0..7).filter(|i| !((*i == 0 || *i == 6) && (j == 0 || j == 6))) {
                            let w = b * (1.0 - i as f32 / 9.0);
                            l.dot(x + i as f32, -29.0 + j as f32, [mix(255.0, 214.0, w) / 255.0, mix(250.0, 150.0, w) / 255.0, mix(244.0, 84.0, w) / 255.0, 1.0]);
                        }
                    }
                } else if t < 4.4 {
                    l.sparks(6.0, -30.0, (t - 3.2) * 0.8, 6, 20.0);
                }
            })
        }
        // Nearly blown out by the wind.
        Act::Own(_) => {
            let (w, b) = (seg(t, 0.5, 1.0) * (1.0 - seg(t, 2.6, 2.9)), if t > 2.9 { (-(t - 2.9) * 2.0).exp() } else { 0.0 });
            if w > 0.0 {
                for i in 0..5 {
                    let i = i as f32;
                    let q = fr(t * 1.3 + i * 0.21);
                    a.g.a = w * si(q * PI) * 0.6;
                    a.g.line(&[(-170.0 + q * 290.0, -40.0 - i * 22.0), (-120.0 + q * 290.0, -42.0 - i * 22.0 + si(q * 9.0) * 4.0)], 3.0, WHITE);
                }
                a.g.a = 1.0;
            }
            a.px(0.0, 0.0, |l| {
                legs(l);
                flame(l, Em { t: n, h: mix(32.0, 13.0, w) + 16.0 * b, w: 12.0 - 2.0 * w, sway: w * 16.0, fy: w * 3.0, f: f(if w > 0.3 { Mood::Oh } else { happy(t > 3.0) }, (0.0, 0.0)), ..Default::default() });
                if b > 0.1 {
                    l.sparks(0.0, -34.0, t * 1.5, 10, 30.0);
                }
            })
        }
        Act::Opens => a.px(0.0, 0.0, |l| {
            legs(l);
            flame(l, Em { t: n, h: 30.0 + 16.0 * (-t * 2.2).exp() * si(PI * cl(t * 1.6 + 0.1)), sway: si(t * 3.0) * 3.0, f: f(Mood::Happy, c.look((1.8, 1.5), (0.0, 0.0))), ..Default::default() });
            l.sparks(0.0, -34.0, t * 0.9, 9, 30.0);
        }),
        // Writes it in sparks.
        Act::Tell => a.px(0.0, 0.0, |l| {
            legs(l);
            flame(l, Em { t: n, h: 32.0 + 4.0 * k, f: f(happy(k > 0.9), (0.0, if k > 0.1 { -1.0 } else { 0.0 })), ..Default::default() });
            blocks(l, &c.tell.dots, k, (0.0, -36.0), -56.0, |l, n, i| {
                let lit = si(t * 11.0 + n as f32 * 1.7) > 0.2;
                match i {
                    0 if lit => WHITE,
                    3 => if lit { l.p.r[1] } else { l.p.q[1] },
                    _ => l.p.r[0],
                }
            });
        }),
        // Sends up smoke signals.
        Act::Note => {
            a.px(0.0, 0.0, |l| {
                legs(l);
                flame(l, Em { t: n, h: 32.0 - 6.0 * si(PI * cl(t / 0.6)) + 5.0 * k, f: f(if k > 0.8 { Mood::Happy } else { Mood::Oh }, (0.0, -k)), ..Default::default() });
                l.letter((si(t * 2.0) * 2.0).round(), mix(-30.0, -52.0, k).round());
            });
            for i in 0..4 {
                let q = fr(t * 0.7 + i as f32 / 4.0);
                a.g.el(si(q * 6.0 + i as f32) * 14.0, -205.0 - q * 50.0, 9.0 + q * 8.0, 7.0 + q * 6.0, fade(rgb(0xdfe6f4), k * (1.0 - q) * 0.5));
            }
        }
        Act::Ring => {
            let b = rings(t);
            a.px(0.0, 0.0, |l| {
                legs(l);
                flame(l, Em { t: n, h: 28.0 + 16.0 * b, l: 0.3 * b, r: 0.3 * b, sway: shakes(t, b) * 2.0, f: f(Mood::Oh, (0.0, -1.0)), ..Default::default() });
                if b > 0.1 {
                    l.sparks(0.0, -32.0, t * 1.3, 10, 24.0);
                }
            });
            a.waves(0.0, -90.0, 70.0, t, b);
        }
        Act::Talk => a.px(0.0, 0.0, |l| {
            legs(l);
            flame(l, Em { t: n * 0.6, h: 29.0, f: Some(Face { shut: c.shut, mood: happy(si(n * 1.1) > 0.3), ..Default::default() }), ..Default::default() });
            l.headset(k, 13, -13, -28, true);
        }),
        Act::Bye => a.px(0.0, 0.0, |l| {
            legs(l);
            flame(l, Em { t: n, sway: si(t * 8.0) * 11.0, f: f(Mood::Happy, (0.0, 0.0)), ..Default::default() })
        }),
    }
}
