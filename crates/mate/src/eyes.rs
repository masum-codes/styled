//! When it blinks, and when it looks at the mouse.

/// Now and then she looks at the mouse, for a short while, and never at a time one could guess.
pub struct Glances {
    chance: u32,
    until: f32,
    looks: bool,
}
impl Glances {
    pub fn new(seed: u32) -> Self {
        let mut g = Self { chance: seed | 1, until: 0.0, looks: false };
        g.until = g.between(3.0, 9.0);
        g
    }
    fn between(&mut self, from: f32, to: f32) -> f32 {
        self.chance ^= self.chance << 13;
        self.chance ^= self.chance >> 17;
        self.chance ^= self.chance << 5;
        from + (to - from) * (self.chance >> 8) as f32 / (1u32 << 24) as f32
    }
    /// Whether she looks at it now. A mouse that does not stir is nothing to look at.
    pub fn look(&mut self, t: f32, stirs: bool) -> bool {
        if t >= self.until {
            self.looks = !self.looks && stirs;
            self.until = t + if self.looks { self.between(1.4, 4.0) } else { self.between(6.0, 20.0) };
        }
        self.looks
    }
}

/// How far the eyes are shut at `t` seconds: a quick blink every few seconds, sometimes two.
pub fn blink(t: f32) -> f32 {
    let slot = (t / 4.0).floor();
    let dice = |k: f32| ((slot * 12.9898 + k * 78.233).sin() * 43758.547).fract().abs();
    let start = 0.4 + 2.6 * dice(1.0);
    let one = |s: f32| {
        let p = t - slot * 4.0 - s;
        if p < 0.0 || p > 0.24 { 0.0 } else if p < 0.08 { p / 0.08 } else if p < 0.12 { 1.0 } else { 1.0 - (p - 0.12) / 0.12 }
    };
    one(start).max(if dice(2.0) > 0.8 { one(start + 0.32) } else { 0.0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn she_glances_only_now_and_then() {
        let mut g = Glances::new(77);
        let (mut looks, mut times, mut was) = (0, Vec::new(), false);
        for i in 0..36000 {
            let l = g.look(i as f32 / 30.0, true);
            looks += l as usize;
            if l && !was {
                times.push(i / 30);
            }
            was = l;
        }
        assert!((2000..10000).contains(&looks), "{looks}");
        let gaps: std::collections::HashSet<_> = times.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(times.len() > 40 && gaps.len() > 8, "{times:?}");
        assert!((0..9000).all(|i| !Glances::new(5).look(i as f32 / 30.0, false)));
    }

    #[test]
    fn blinks_are_short_and_keep_coming() {
        let shut: Vec<bool> = (0..6000).map(|i| blink(i as f32 / 100.0) > 0.5).collect();
        let times = shut.windows(2).filter(|w| !w[0] && w[1]).count();
        assert!((15..=30).contains(&times), "{times} in a minute");
        assert!(shut.iter().filter(|s| **s).count() < 600);
        assert_eq!(blink(0.0), 0.0);
    }
}
