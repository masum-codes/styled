//! How she gets out from behind a window: up over its edge, where she sits down, or on foot to the side of it.

/// How she is at one moment. `y` counts downwards, as on the screen, and is where her feet are when she stands.
#[derive(Clone, Copy, Debug, Default)]
pub struct Step {
    pub x: f32,
    pub y: f32,
    pub sits: f32,
    /// Bent knees, being in the air, and kneeling, from 0 to 1.
    pub crouch: f32,
    pub air: f32,
    pub kneel: f32,
    /// How firmly her hands are on the edge, and how high that is over her feet.
    pub holds: f32,
    /// How far she has let go of it again.
    pub frees: f32,
    pub edge: f32,
    /// Hand over hand, and walking, to the right or, below zero, to the left; `pace` counts the steps of both.
    pub scales: f32,
    pub walks: f32,
    pub pace: f32,
    /// For one with a way up of its own: how long it has been at it.
    pub own: Option<f32>,
    /// All of her is over the edge: from now on she is before the window.
    pub over: bool,
    pub done: bool,
}
pub fn ease(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}
/// How far her knees give way so long after she touched the ground: quickly, and softly up again.
pub fn lands(after: f32) -> f32 {
    let k = after / 0.42;
    0.7 * if k < 0.3 { ease(k / 0.3) } else { 1.0 - ease((k - 0.3) / 0.7) }
}
/// How high over her feet her seat, her knees and her eyes are.
#[derive(Clone, Copy, Debug, Default)]
pub struct Build {
    pub seat: f32,
    pub knee: f32,
    pub eyes: f32,
    /// How high over her feet an edge must be for her straight arms to push on it still.
    pub push: f32,
    /// How long its own way up takes, if it has one; and how high it is.
    pub own: Option<f32>,
    pub top: f32,
}
/// Up to an edge at the height `edge`, from where she stands or sits.
pub struct Climb {
    pub from: (f32, f32),
    pub sat: bool,
    pub edge: f32,
    pub build: Build,
}
impl Climb {
    pub fn at(&self, gone: f32, tall: f32) -> Step {
        let b = &self.build;
        if let Some(long) = b.own {
            // Behind the window until nothing of it is seen, up its back or down into cover, and there it begins.
            let hide = self.edge + b.top;
            let up = 0.35 + (hide - self.from.1).abs() / (tall * 1.2);
            let own = Some(gone - up).filter(|t| *t >= 0.0);
            let y = if own.is_some() { self.edge } else { self.from.1 + (hide - self.from.1) * ease(gone / up) };
            return Step { x: self.from.0, y, edge: y - self.edge, own, sits: if own.is_some() { 1.0 } else { 0.0 }, over: own >= Some(long), done: own >= Some(long), ..Default::default() };
        }
        // First her hands alone are seen, then her eyes. One who stands higher already need not go down for it.
        let hang = (self.edge + b.eyes + tall * 0.12).min(self.from.1);
        let peek = (self.edge + b.eyes - tall * 0.04).min(hang);
        let knees = self.edge + b.knee * 0.97;
        let way = self.from.1 - hang;
        let up = if way > 0.0 { 0.25 + way / (tall * 0.85) } else { 0.0 };
        let mut t = gone;
        let mut next = |long: f32| {
            let k = (t / long.max(1e-3)).clamp(0.0, 1.0);
            t -= long;
            k
        };
        // Up the back of the window, hands on the edge, a look around, up onto the knees, and down on the seat.
        let (rises, grips, peeks, looks, pulls, kneels, turns) = (next(up), next(1.0), next(0.5), next(0.8), next(1.5), next(0.18), next(0.7));
        let _ = looks;
        let pull = ease(pulls);
        let y = if turns > 0.0 {
            knees + (self.edge + b.seat - knees) * ease(turns)
        } else {
            let at = self.from.1 - way * ease(rises) - (hang - peek) * ease(peeks);
            // A little dip before the pull.
            let dip = tall * 0.02 * (std::f32::consts::PI * (pulls / 0.3).min(1.0)).sin();
            at + (knees - at) * ease((pulls - 0.12) / 0.88) + dip
        };
        let sat = if self.sat { 1.0 - ease(gone / 0.4) } else { 0.0 };
        Step {
            x: self.from.0,
            y,
            sits: sat.max(ease(turns)),
            kneel: ease((pulls - 0.25) / 0.7) * (1.0 - ease(turns)),
            // She lets go when her arms are straight, before they are too short.
            holds: if turns < 1.0 { grips } else { 0.0 },
            frees: 1.0 - ((y - self.edge - b.push) / (tall * 0.3).min(peek - self.edge - b.push).max(1.0)).clamp(0.0, 1.0),
            edge: y - self.edge,
            scales: ease(rises / 0.15) * (1.0 - ease((rises - 0.8) / 0.2)),
            pace: (self.from.1 - y) / (tall * 0.3),
            crouch: 0.25 * (std::f32::consts::PI * pull).sin(),
            over: kneels >= 0.5,
            done: turns >= 1.0,
            ..Default::default()
        }
    }
}
/// On foot over the ground, from one place to another.
pub struct Walk {
    pub from: (f32, f32),
    pub to: f32,
    /// Against the usual speed.
    pub fast: f32,
}
impl Walk {
    pub fn at(&self, gone: f32, tall: f32) -> Step {
        const TURN: f32 = 0.35;
        let way = self.to - self.from.0;
        let all = (way.abs() / (tall * 0.55 * self.fast)).max(0.4);
        let k = (gone - TURN * 0.6) / all;
        // Slower at both ends.
        let k = 0.5 * (k.clamp(0.0, 1.0) + ease(k));
        let much = ease(gone / TURN) * (1.0 - ease((gone - TURN * 0.6 - all) / TURN));
        Step { x: self.from.0 + way * k, y: self.from.1, walks: much * way.signum(), pace: way.abs() * k / (tall * 0.27), done: gone > TURN * 1.6 + all, ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn soft(at: impl Fn(f32) -> Step) -> Step {
        let mut last = at(0.0);
        for n in 1..2400 {
            let s = at(n as f32 / 240.0);
            assert!((s.y - last.y).abs() < 5.0 && (s.x - last.x).abs() < 4.0, "{last:?} {s:?}");
            for (a, b) in [(s.crouch, last.crouch), (s.sits, last.sits), (s.kneel, last.kneel), (s.holds * (1.0 - s.frees), last.holds * (1.0 - last.frees)), (s.scales, last.scales), (s.walks, last.walks)] {
                assert!((a - b).abs() < 0.07 && a.abs() <= 1.0, "{last:?} {s:?}");
            }
            assert!(!last.over || s.over);
            last = s;
        }
        last
    }

    #[test]
    fn up_and_seated() {
        let build = Build { seat: 180.0, knee: 105.0, eyes: 370.0, push: 215.0, ..Default::default() };
        for (y, sat) in [(1000.0, false), (650.0, false), (700.0, true)] {
            let c = Climb { from: (100.0, y), sat, edge: 400.0, build };
            let s = soft(|t| c.at(t, 400.0));
            assert!(s.done && s.over && (s.y - 580.0).abs() < 0.01 && s.sits == 1.0, "{s:?}");
            assert_eq!((s.kneel, s.holds, s.scales, s.crouch < 1e-3), (0.0, 0.0, 0.0, true));
            // Before she is over it nothing of her may hang below the edge any more.
            let first = (0..2400).map(|n| c.at(n as f32 / 240.0, 400.0)).find(|s| s.over).unwrap();
            assert!(first.kneel > 0.99 && first.edge <= build.knee && first.sits == 0.0, "{first:?}");
        }
    }

    #[test]
    fn hides_before_its_own_way_up() {
        let build = Build { own: Some(2.8), top: 300.0, ..Default::default() };
        for y in [1200.0, 500.0] {
            let c = Climb { from: (100.0, y), sat: false, edge: 400.0, build };
            let all: Vec<Step> = (0..3000).map(|n| c.at(n as f32 / 240.0, 400.0)).collect();
            let n = all.iter().position(|s| s.own.is_some()).unwrap();
            assert!((all[n - 1].y - 700.0).abs() < 1.0 && all[n].y == 400.0 && !all[n].done);
            assert!(all[..n].windows(2).all(|w| (w[0].y - w[1].y).abs() < 5.0) && all.iter().any(|s| s.done && s.over));
        }
    }

    #[test]
    fn aside_on_foot() {
        for to in [-200.0, 330.0] {
            let w = Walk { from: (100.0, 900.0), to, fast: 1.0 };
            let s = soft(|t| w.at(t, 400.0));
            assert_eq!((s.x, s.y, s.walks, s.done), (to, 900.0, 0.0, true));
        }
    }
}
