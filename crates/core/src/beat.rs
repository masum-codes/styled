//! What can be seen of a sound: how strong each of its pitches is, and when there is a beat. It gets the sound in
//! pieces, keeps the last twentieth of a second of it and nothing else.
use std::f32::consts::TAU;

/// Samples in a second.
pub const RATE: u32 = 48_000;
pub const BANDS: usize = 32;
/// Rings of a beat that can be under way at once.
pub const RINGS: usize = 4;
/// Seconds one of them takes.
pub const RING: f32 = 1.5;
const LONG: usize = 2048;
/// It looks a hundred times a second.
const STEP: usize = 480;
/// What is quieter than this, in decibels, is nothing.
const FLOOR: f32 = -72.0;
/// From the quietest that is seen to the loudest.
const REACH: f32 = 34.0;

/// How it looks at one moment. All from 0 to 1, but for the ages.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound {
    /// From the deepest to the highest.
    pub bands: [f32; BANDS],
    pub bass: f32,
    /// 1 on a beat, and then quickly less.
    pub hit: f32,
    /// Seconds since each of the last beats.
    pub ages: [f32; RINGS],
}
impl Sound {
    pub const NONE: Sound = Sound { bands: [0.0; BANDS], bass: 0.0, hit: 0.0, ages: [f32::MAX; RINGS] };
    /// One in the middle of a song, for a picture that stands still.
    pub fn sample() -> Sound {
        let bands = std::array::from_fn(|i| {
            let x = i as f32;
            ((0.80 - 0.014 * x) * (0.66 + 0.34 * (x * 1.45 + 0.6).sin()) + 0.10 * (x * 2.7).cos()).clamp(0.08, 1.0)
        });
        Sound { bands, bass: 0.6, hit: 0.5, ages: [0.18, 0.62, f32::MAX, f32::MAX] }
    }
    /// The strength at a place between the deepest (0) and the highest (1).
    pub fn band(&self, at: f32) -> f32 {
        let x = at.clamp(0.0, 1.0) * (BANDS - 1) as f32;
        let i = (x as usize).min(BANDS - 2);
        self.bands[i] + (self.bands[i + 1] - self.bands[i]) * (x - i as f32)
    }
}

pub struct Beat {
    last: Vec<f32>,
    fresh: Vec<f32>,
    window: Vec<f32>,
    /// Where each band begins and ends, in steps of the analysis.
    edges: [f32; BANDS + 1],
    /// The loudest of late: a quiet song moves as much as a loud one.
    top: f32,
    deep: [f32; 6],
    /// How much the bass usually rises.
    usual: f32,
    deepest: f32,
    since: f32,
    count: usize,
    pub now: Sound,
}
impl Default for Beat {
    fn default() -> Self {
        let step = RATE as f32 / LONG as f32;
        Beat {
            last: vec![0.0; LONG],
            fresh: vec![],
            window: (0..LONG).map(|i| 0.5 - 0.5 * (TAU * i as f32 / LONG as f32).cos()).collect(),
            edges: std::array::from_fn(|i| 38.0 * (13_000.0f32 / 38.0).powf(i as f32 / BANDS as f32) / step),
            top: FLOOR + REACH,
            deep: [0.0; 6],
            usual: 0.0,
            deepest: 0.0,
            since: 10.0,
            count: 0,
            now: Sound::NONE,
        }
    }
}
impl Beat {
    /// The next piece of the sound, one channel, `RATE` samples a second.
    pub fn hear(&mut self, more: &[f32]) {
        self.fresh.extend_from_slice(more);
        let whole = self.fresh.len() / STEP * STEP;
        // After a pause only the end of it counts.
        for at in (whole.saturating_sub(LONG * 2) / STEP * STEP..whole).step_by(STEP) {
            self.last.drain(..STEP);
            self.last.extend(self.fresh[at..at + STEP].iter().map(|v| if v.is_finite() { *v } else { 0.0 }));
            self.look();
        }
        self.fresh.drain(..whole);
    }
    fn look(&mut self) {
        let dt = STEP as f32 / RATE as f32;
        let mut re: Vec<f32> = self.last.iter().zip(&self.window).map(|(a, b)| a * b).collect();
        let mut im = vec![0.0; LONG];
        fourier(&mut re, &mut im);
        let much: Vec<f32> = (0..LONG / 2).map(|i| re[i].hypot(im[i]) * 4.0 / LONG as f32).collect();

        // High ones are weaker in all music. They are to be seen as well.
        let loud: [f32; BANDS] = std::array::from_fn(|b| {
            let (from, to) = (self.edges[b], self.edges[b + 1]);
            let (a, z) = (from.floor() as usize, (to.ceil() as usize).max(from.floor() as usize + 1));
            let most = much[a..z.min(much.len())].iter().fold(0.0f32, |m, v| m.max(*v));
            20.0 * most.max(1e-7).log10() + 0.62 * b as f32
        });
        let most = loud.iter().copied().fold(FLOOR, f32::max);
        self.top = if most > self.top { self.top + (most - self.top) * 0.35 } else { (self.top - 3.0 * dt).max(FLOOR + REACH) };
        for (out, db) in self.now.bands.iter_mut().zip(loud) {
            let v = ((db - (self.top - REACH)) / REACH).clamp(0.0, 1.0).powf(1.5);
            // Up at once, down gently.
            *out += (v - *out) * if v > *out { 0.45 } else { 0.085 };
        }

        // A beat is when the bass rises much more than it usually does.
        let to = (150.0 * LONG as f32 / RATE as f32) as usize;
        let deep = much[1..=to].iter().map(|v| v * v).sum::<f32>().sqrt();
        self.deepest = (self.deepest * (1.0 - 0.12 * dt)).max(deep);
        let rise = (deep - self.deep[0]).max(0.0);
        self.deep.rotate_left(1);
        self.deep[5] = deep;
        self.since += dt;
        let clear = 20.0 * deep.max(1e-7).log10() > FLOOR + 12.0;
        if clear && self.since > 0.23 && rise > 0.22 * self.deepest && rise > 1.9 * self.usual {
            self.since = 0.0;
            self.now.hit = 1.0;
            self.now.ages[self.count % RINGS] = 0.0;
            self.count += 1;
        } else {
            self.now.hit *= 1.0 - 5.5 * dt;
            self.now.ages.iter_mut().for_each(|a| *a = (*a + dt).min(f32::MAX));
        }
        self.usual += (rise - self.usual) * 0.012;
        let bass = if clear { (deep / self.deepest).powf(1.3) } else { 0.0 };
        self.now.bass += (bass - self.now.bass) * if bass > self.now.bass { 0.40 } else { 0.07 };
    }
}

/// Into its pitches, in place. The length has to be a power of two.
fn fourier(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if j > i {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut half = 1;
    while half < n {
        for k in 0..half {
            let (s, c) = (-TAU * k as f32 / (2 * half) as f32).sin_cos();
            for a in (k..n).step_by(2 * half) {
                let b = a + half;
                let (r, i) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - r, im[a] - i);
                (re[a], im[a]) = (re[a] + r, im[a] + i);
            }
        }
        half *= 2;
    }
}

/// A made-up song of 120 beats a minute, to see and to test it without playing anything.
pub fn song(sample: usize) -> f32 {
    let t = sample as f32 / RATE as f32;
    let beat = t % 0.5;
    let kick = (TAU * (52.0 * beat + 9.0 * (1.0 - (-beat * 30.0).exp()) / 3.0)).sin() * (-beat * 11.0).exp();
    let off = (t + 0.25) % 0.5;
    let hat = (sample.wrapping_mul(0x9e37_79b1) as u32 >> 16) as f32 / 32768.0 - 1.0;
    let tone = [220.0, 261.6, 329.6, 440.0, 392.0, 329.6, 523.3, 659.3][(t * 4.0) as usize % 8];
    let note = t % 0.25;
    let lead = ((TAU * tone * t).sin() + 0.5 * (TAU * tone * 2.0 * t).sin() + 0.3 * (TAU * tone * 4.0 * t).sin()) * (-note * 7.0).exp();
    0.55 * kick + 0.10 * hat * (-off * 40.0).exp() + 0.16 * lead + 0.05 * (TAU * 110.0 * t).sin()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beats(seconds: usize, of: impl Fn(usize) -> f32) -> (usize, Beat) {
        let mut b = Beat::default();
        let all: Vec<f32> = (0..seconds * RATE as usize).map(of).collect();
        // In uneven pieces, as they come.
        all.chunks(441).for_each(|c| b.hear(c));
        (b.count, b)
    }
    #[test]
    fn every_beat_of_a_song_is_found() {
        let (n, b) = beats(10, song);
        assert!((18..=21).contains(&n), "{n} beats");
        assert!(b.now.bands.iter().any(|v| *v > 0.4));
    }
    #[test]
    fn a_quiet_song_moves_as_much() {
        let (loud, a) = beats(10, song);
        let (quiet, b) = beats(10, |i| 0.02 * song(i));
        assert!(loud.abs_diff(quiet) <= 1, "{loud} and {quiet}");
        assert!(a.now.bands.iter().zip(b.now.bands).all(|(a, b)| (a - b).abs() < 0.15));
    }
    #[test]
    fn a_tone_has_no_beat_and_is_seen_at_its_pitch() {
        let (n, b) = beats(5, |i| 0.3 * (TAU * 1000.0 * i as f32 / RATE as f32).sin());
        assert!(n <= 1, "{n} beats");
        let most = (0..BANDS).max_by(|x, y| b.now.bands[*x].total_cmp(&b.now.bands[*y])).unwrap();
        let (from, to) = (b.edges[most] * RATE as f32 / LONG as f32, b.edges[most + 1] * RATE as f32 / LONG as f32);
        assert!(from < 1060.0 && to > 940.0, "{from} to {to}");
        assert!(beats(5, |i| 0.3 * (TAU * 60.0 * i as f32 / RATE as f32).sin()).0 <= 1);
    }
    #[test]
    fn nothing_is_seen_in_silence() {
        let (n, b) = beats(3, |_| 0.0);
        assert_eq!((n, b.now), (0, Sound { ages: b.now.ages, ..Sound::NONE }));
        assert!(b.now.ages.iter().all(|a| *a > RING));
        // And a song that ends goes away.
        let (_, b) = beats(8, |i| if i < 4 * RATE as usize { song(i) } else { 0.0 });
        assert!(b.now.bands.iter().all(|v| *v < 0.01) && b.now.bass < 0.01 && b.now.hit < 0.01);
        assert!(beats(2, |_| f32::NAN).1.now.bands.iter().all(|v| v.is_finite()));
    }
}
