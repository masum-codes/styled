//! The mate on the desktop. It is drawn in a small process of its own, so that the rest never waits for it.
use crate::app::App;
use crate::overlay::Side;
use std::os::windows::process::CommandExt;
use std::io::{BufRead, Write};
use std::process::{Command, Stdio};
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Instant;
use styled_core::cursors::{file, Role};
use styled_core::config::Finish;
use styled_core::feeds::Sky;
use styled_mate::body::Heard;
use styled_mate::cast::{Act, Cue, Who};
use styled_mate::life::{Mate, WORDS};
use styled_mate::wish;
use styled_core::i18n::tr;
use styled_platform::audio::{self, Of, Source};
use styled_platform::util;
use windows::Win32::System::Threading::DETACHED_PROCESS;

pub const STANDS: &str = "--mate";

/// The closed hand that holds her.
fn hand() -> PathBuf {
    util::data_dir().join("mate-grab.cur")
}

impl App {
    /// The hand that holds her looks like the cursors of Styled, also while those are off.
    pub fn mate_hand(&self) {
        static DRAWN: Mutex<String> = Mutex::new(String::new());
        let c = &self.st.cfg;
        if !c.mate.on {
            return;
        }
        let scale = util::monitors().first().map_or(1.0, |m| m.scale);
        let size = ((if c.cursor.on { c.cursor.size } else { 32.0 } * scale).round() as u32).clamp(16, 255);
        let look = self.st.cursor_look();
        let key = format!("{look:?} {size}");
        let mut drawn = DRAWN.lock().unwrap_or_else(|e| e.into_inner());
        if *drawn != key {
            *drawn = key;
            let _ = std::fs::write(hand(), file(Role::Grab, &look, size, false));
        }
    }
    /// The settings of her were changed, or it is the start.
    pub fn mates(&mut self) {
        let now = self.st.cfg.mate.clone();
        if !now.on {
            return self.mate_leaves();
        }
        self.mate_hand();
        // One that ended by itself is started again with the next change.
        let alive = self.mate.as_mut().is_some_and(|m| matches!(m.0.try_wait(), Ok(None)));
        if let Some((c, told)) = self.mate.as_mut().filter(|_| alive) {
            if *told != now.size {
                *told = now.size;
                styled_mate::resize(c.id(), now.size);
            }
            return;
        }
        self.mate_leaves();
        if let Ok(exe) = std::env::current_exe() {
            let made = Command::new(exe).args([STANDS, &std::process::id().to_string(), &now.size.to_string(), &now.who, &self.st.mate_look()]).stdin(Stdio::piped()).creation_flags(DETACHED_PROCESS.0).spawn();
            self.mate = made.ok().map(|c| (c, now.size));
            self.mate_said.clear();
            // Nobody here waits for it to read.
            self.mate_ear = self.mate.as_mut().and_then(|m| m.0.stdin.take()).map(|mut to| {
                let (tx, rx) = mpsc::channel::<String>();
                util::thread("mate", move || while rx.recv().is_ok_and(|l| writeln!(to, "{l}").and_then(|_| to.flush()).is_ok()) {});
                tx
            });
        }
    }
    /// She was given another size with the wheel. She has it already, so nobody tells her.
    pub fn mate_sized(&mut self, size: f32) {
        if size < 1.0 {
            self.mate_told.clear();
            return self.mate_bars();
        }
        if let Some(m) = &mut self.mate {
            m.1 = size;
            self.set(|c| c.mate.size = size);
        }
    }
    /// It stands on the lower bar and stays under the upper one as long as they are there.
    pub fn mate_bars(&mut self) {
        let Some((c, _)) = &self.mate else { return };
        let mut all = vec![];
        for s in &self.screens {
            let m = &s.m;
            let (mut above, mut below) = (0, 0);
            if s.side == Side::Here {
                let a = s.area(&self.st);
                // Wherever it was moved to, it is nearer to one of the edges.
                if a.1 + a.3 > 2 * m.y + m.h {
                    below = m.y + m.h - a.1;
                } else {
                    above = a.3 - m.y;
                }
            }
            if let Some(t) = self.tops.iter().find(|t| t.m.id == m.id && t.here()) {
                above = above.max(t.area(&self.st).3 - m.y);
            }
            all.push((m.id, above, below));
        }
        if all != self.mate_told {
            all.iter().for_each(|(id, above, below)| styled_mate::bars(c.id(), *id, *above, *below));
            self.mate_told = all;
        }
    }
    fn mate_hears(&self, parts: &[&str]) {
        if let Some(to) = &self.mate_ear {
            let clean = |s: &&str| s.split(['\t', '\n', '\r']).collect::<Vec<_>>().join(" ");
            let _ = to.send(parts.iter().map(clean).collect::<Vec<_>>().join("\t"));
        }
    }
    /// Tells it what has changed since the last time.
    pub fn mate_news(&mut self) {
        if self.mate_ear.is_none() {
            return;
        }
        let st = &self.st;
        let m = &st.cfg.mate;
        let words = WORDS.map(tr).join("\t");
        let weather = st.weather.as_ref().map_or(String::new(), |w| {
            let sky = [Sky::Clear, Sky::Partly, Sky::Cloudy, Sky::Fog, Sky::Rain, Sky::Snow, Sky::Storm].iter().position(|s| *s == w.sky).unwrap_or(2);
            format!("{}\t{sky}\t{}\t{}", crate::views::bar::degrees(st, w.temp), !w.day as u8, crate::views::widgets::sky_name(w.sky))
        });
        let music = st.music().map_or("0".into(), |s| played(&s));
        let call = st.call.as_ref().filter(|_| m.tells).map_or(String::new(), |n| {
            let who = if n.title.is_empty() { &n.app } else { &n.title };
            let who = who.replace(['\t', '\n', '\r'], " ");
            match &st.talk {
                Some(t) => format!("talk\t{who}\t{}", !t.end.is_empty() as u8),
                // Without a name on the buttons there is nothing to press.
                None => format!("ring\t{who}\t{}", st.mate_keys().is_some() as u8),
            }
        });
        for (what, now) in [("who", m.who.clone()), ("look", st.mate_look()), ("words", words), ("weather", weather), (MUSIC, music)] {
            if self.mate_said.get(what) != Some(&now) {
                self.mate_hears(&[&[what], &now.split('\t').collect::<Vec<_>>()[..]].concat());
                self.mate_said.insert(what, now);
            }
        }
        let was = self.mate_said.get("call").cloned().unwrap_or_default();
        if was != call {
            if call.is_empty() {
                // Neither taken nor refused by anybody here.
                let seen = self.mate_took || self.st.answered.is_some() || !was.starts_with("ring");
                self.mate_hears(&["over", if seen { "" } else { "missed" }]);
                self.mate_took = false;
            } else {
                self.mate_hears(&call.split('\t').collect::<Vec<_>>());
            }
            self.mate_said.insert("call", call);
        }
    }
    /// A message that the island shows now.
    pub fn mate_note(&self, n: &styled_platform::notify::Note) {
        if self.st.cfg.mate.tells {
            self.mate_hears(&["note", &n.id.to_string(), &n.app, if n.title.is_empty() { &n.app } else { &n.title }, &n.body.chars().take(200).collect::<String>()]);
        }
    }
    /// Something was pressed on it.
    pub fn mate_wishes(&mut self, about: usize, what: isize) {
        let at = crate::acts::At { monitor: 0, slot: crate::overlay::Slot::Isle, from: Default::default(), x: 0.0, y: 0.0 };
        match what {
            wish::CHANGE => {
                if let Some(w) = styled_mate::cast::ALL.get(about) {
                    // It has changed already.
                    self.mate_said.insert("who", w.name().into());
                    let name = w.name().to_string();
                    self.set(|c| c.mate.who = name);
                }
            }
            wish::ANSWER | wish::DECLINE => {
                let Some((win, yes, no)) = self.st.mate_keys() else { return };
                self.mate_took = true;
                let label = if what == wish::ANSWER { yes } else { no };
                util::thread("call", move || {
                    styled_platform::calls::press_in(win, &label);
                });
            }
            wish::HANG_UP => self.act(crate::state::Act::HangUp, at),
            wish::OPEN if about != 0 => self.act(crate::state::Act::NoteOpen(about as u32), at),
            wish::SOUND => self.ring_out(),
            _ => (),
        }
    }
    pub fn mate_leaves(&mut self) {
        self.mate_ear = None;
        if let Some((mut c, _)) = self.mate.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl crate::state::State {
    /// The player that the island and the widget show, while it plays, and how to know its sound.
    fn music(&self) -> Option<Source> {
        let key = self.track.as_ref().filter(|t| t.playing)?.key;
        self.sources().into_iter().find(|s| s.of == Of::Player(key))
    }
    /// The window that rings, and what its two buttons are called.
    fn mate_keys(&self) -> Option<(isize, String, String)> {
        let c = self.call.as_ref()?.call.as_ref()?;
        self.ringing.filter(|_| self.talk.is_none() && !c.accept.is_empty()).zip(c.decline.clone()).map(|(w, no)| (w, c.accept.clone(), no))
    }
    /// The colours it wears: its own ones, or those of Styled.
    pub fn mate_look(&self) -> String {
        if !self.cfg.mate.look.is_empty() {
            return self.cfg.mate.look.clone();
        }
        match self.cfg.look.finish {
            Finish::Ruby => "ruby",
            Finish::Sakura => "sakura",
            Finish::Lagoon => "lagoon",
            Finish::Ivory => "ivory",
            Finish::Terminal => "terminal",
            Finish::Neon => "neon",
            Finish::Contrast => "contrast",
            // The others are glass in the colour of the accent.
            _ => return accent(self.pal.accent),
        }
        .into()
    }
}
fn accent(c: styled_core::color::Color) -> String {
    let (max, min) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
    let (d, l): (f32, f32) = (max - min, (max + min) / 2.0);
    if d < 0.001 {
        return "accent 215 8".into();
    }
    let h = if max == c.r { (c.g - c.b) / d } else if max == c.g { (c.b - c.r) / d + 2.0 } else { (c.r - c.g) / d + 4.0 };
    let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(0.01);
    format!("accent {} {}", (h * 60.0).rem_euclid(360.0).round(), (s * 100.0).round().min(95.0))
}

/// A small one to look at: who, and in which colours.
pub const SMALL: &str = "mate:";
pub fn key(who: Who, look: &str) -> String {
    format!("{SMALL}{}:{look}", who.name())
}
pub fn small(rest: &str) -> Option<styled_platform::image::Pixels> {
    let (who, look) = rest.split_once(':')?;
    let who = Who::named(who);
    const SIDE: u32 = 128;
    let mut m = Mate::new(who, look, 1).ok()?;
    let tell = Default::default();
    let cue = Cue { t: 0.6, now: 0.6, dir: 1.0, k: 1.0, ..Cue::still(&tell) };
    // In dots of two pixels it is as sharp as on the desktop.
    let bgra = m.still(Act::Idle, &cue, (SIDE, SIDE), (SIDE as f32 / 2.0, SIDE as f32 - 12.0), 2.0).to_vec();
    Some(styled_platform::image::Pixels { w: SIDE, h: SIDE, bgra })
}

/// Which player plays, as Styled tells it.
const MUSIC: &str = "music";
fn played(s: &Source) -> String {
    let pids: Vec<_> = s.who.pids.iter().map(u32::to_string).collect();
    // No path has a bar in it.
    format!("1\t{}\t{}\t{}", s.who.id, s.who.exes.join("|"), pids.join("|"))
}
fn player(l: &str) -> Option<Source> {
    let mut p = l.strip_prefix("1\t")?.split('\t');
    let mut next = || p.next().unwrap_or_default();
    let id = next().to_string();
    let exes = next().split('|').filter(|e| !e.is_empty()).map(str::to_string).collect();
    let pids = next().split('|').filter_map(|p| p.parse().ok()).collect();
    Some(Source { of: Of::Player(0), who: audio::Who { id, exes, pids } })
}

/// Finds the beats in how loud a player is, and nothing else of the computer.
struct Pulse {
    /// Its loudness of the last moment, and how far it usually is from that.
    slow: f32,
    swing: f32,
    /// It is still in the last beat.
    high: bool,
    hit: Option<Instant>,
}
impl Pulse {
    const NEW: Pulse = Pulse { slow: 0.0, swing: 0.0, high: false, hit: None };
    /// The shortest time between two beats, and how long one is felt, in seconds.
    const APART: f32 = 0.24;
    const FELT: f32 = 0.2;
    fn hear(&mut self, v: f32, now: Instant) {
        if v <= 0.0 {
            *self = Pulse { hit: self.hit, ..Pulse::NEW };
            return;
        }
        if self.slow == 0.0 {
            self.slow = v;
        }
        let over = v - self.slow;
        let much = (self.swing * 0.6).max(0.035);
        if !self.high && over > much && self.hit.is_none_or(|t| (now - t).as_secs_f32() > Self::APART) {
            (self.high, self.hit) = (true, Some(now));
        } else if over < much * 0.4 {
            self.high = false;
        }
        self.slow += over * 0.05;
        self.swing += (over.abs() - self.swing) * 0.02;
    }
    fn felt(&self, now: Instant) -> Heard {
        let hit = self.hit.map_or(0.0, |t| (1.0 - (now - t).as_secs_f32() / Self::FELT).max(0.0));
        Heard { plays: false, hit, force: if self.slow > 0.0 { (0.25 + self.swing * 5.0).min(1.0) } else { 0.0 } }
    }
}
/// Whether the player plays, and its beat.
static HEARS: Mutex<(bool, Pulse)> = Mutex::new((false, Pulse::NEW));
fn hears<R>(f: impl FnOnce(&mut (bool, Pulse)) -> R) -> R {
    f(&mut HEARS.lock().unwrap_or_else(|e| e.into_inner()))
}
/// Another player, or none any more.
fn listens(to: Option<Source>) {
    hears(|h| *h = (to.is_some(), Pulse::NEW));
    match to {
        Some(s) => audio::pulses(Arc::new(|v| hears(|h| h.1.hear(v, Instant::now()))), s),
        None => audio::stop_listening(),
    }
}

pub fn run(pid: u32, size: f32, who: &str, look: &str) {
    let (tx, lines) = mpsc::channel();
    util::thread("lines", move || {
        for l in std::io::stdin().lock().lines() {
            // One that is not text is no reason to stop listening.
            match l {
                Ok(l) => {
                    if let Some(p) = l.strip_prefix(MUSIC).and_then(|l| l.strip_prefix('\t')) {
                        listens(player(p));
                    } else if tx.send(l).is_err() {
                        return;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::InvalidData => (),
                Err(_) => return,
            }
        }
    });
    let hears = || hears(|h| Heard { plays: h.0, ..h.1.felt(Instant::now()) });
    let _ = styled_mate::run(pid, size, styled_core::config::Mate::SIZE, (Who::named(who), look), &util::data_dir().join("mate.txt"), hand(), &hears, &lines);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn the_player_arrives_as_it_was_sent() {
        let who = audio::Who { id: "Some.App_1!App".into(), exes: vec![r"C:\a b\x.exe".into(), r"C:\y.exe".into()], pids: vec![7, 12] };
        let s = Source { of: Of::Player(0), who };
        assert_eq!(player(&played(&s)), Some(s));
        let bare = Source { of: Of::Player(0), who: audio::Who { id: "Spotify.exe".into(), ..Default::default() } };
        assert_eq!(player(&played(&bare)), Some(bare));
        assert_eq!(player("0"), None);
    }
    /// Beats found in so many seconds of a loudness.
    fn beats(secs: f32, of: impl Fn(f32) -> f32) -> usize {
        let (start, mut p, mut n, mut was) = (Instant::now(), Pulse::NEW, 0, None);
        for i in 0..(secs / 0.012) as usize {
            let t = i as f32 * 0.012;
            p.hear(of(t), start + Duration::from_secs_f32(t));
            if p.hit != was {
                (n, was) = (n + 1, p.hit);
            }
        }
        n
    }
    /// `NAME=x.exe PLAYER=pid cargo test -p styled-shell it_hears_one -- --ignored --nocapture`, while that program and others play.
    #[test]
    #[ignore = "needs a program that plays"]
    fn it_hears_one_program_only() {
        let pids = vec![std::env::var("PLAYER").unwrap().parse().unwrap()];
        let id = std::env::var("NAME").unwrap();
        listens(Some(Source { of: Of::Player(0), who: audio::Who { id, pids, ..Default::default() } }));
        let (start, mut n, mut was, mut force) = (Instant::now(), 0, None, 0.0f32);
        while start.elapsed().as_secs_f32() < 8.0 {
            let (hit, f) = hears(|h| (h.1.hit, h.1.felt(Instant::now()).force));
            if hit != was {
                (n, was) = (n + 1, hit);
            }
            force = force.max(f);
            std::thread::sleep(Duration::from_millis(5));
        }
        listens(None);
        println!("BEATS {n} force {force:.2}");
    }
    #[test]
    fn it_finds_the_beats_of_the_player() {
        // Two a second, over something that is always there.
        let n = beats(10.0, |t| 0.5 + 0.3 * (-(t % 0.5) * 12.0).exp());
        assert!((18..=21).contains(&n), "{n}");
        // Fast ones, each of which is nearly gone when the next one comes.
        let n = beats(9.0, |t| 0.3 + 0.7 * (-(t % 0.3) * 14.0).exp());
        assert!((28..=31).contains(&n), "{n}");
        // Nothing, and one long tone.
        assert_eq!((beats(5.0, |_| 0.0), beats(5.0, |_| 0.55)), (0, 0));
    }
}
