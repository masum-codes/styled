//! Files on their way, in a window of their own.
use crate::state::*;
use crate::ui::*;
use styled_core::i18n::{plural, tr};
use styled_core::{rect, Rect};
use styled_platform::going::{Answer, Ask, Going, Kind as Doing};
use std::collections::VecDeque;
use std::time::Instant;

const WIDE: f32 = 460.0;
/// How many places the line of the speed has.
const STEPS: usize = 48;

/// What the window shows.
#[derive(Clone, Default)]
pub struct Show {
    pub now: Going,
    pub ready: bool,
    /// The speed is shown as well.
    pub open: bool,
    /// How far the bar has got; it follows softly.
    pub shown: f32,
    pub paused: bool,
    pub stops: bool,
    /// Bytes a second, now.
    pub rate: f64,
    /// Seconds that are left.
    pub left: Option<u64>,
    seen: VecDeque<(Instant, u64, f32)>,
    /// The speed at each step of the way, 0 where nothing is known.
    speeds: Vec<f32>,
}
impl Show {
    pub fn new(open: bool) -> Show {
        Show { open, ..Default::default() }
    }
    pub fn take(&mut self, g: Going, at: Instant) {
        let part = g.part();
        if !g.counting && !self.paused && g.end.is_none() {
            // Nothing before counts for a file that goes at another speed; eight seconds are enough to judge.
            self.seen.retain(|s| at.duration_since(s.0).as_secs_f64() < 8.0);
            self.seen.push_back((at, g.bytes.0, part));
            let since = |secs: f64| self.seen.iter().find(|s| at.duration_since(s.0).as_secs_f64() <= secs).copied();
            if let Some((t, b, _)) = since(1.5).filter(|s| at.duration_since(s.0).as_millis() >= 250) {
                self.rate = g.bytes.0.saturating_sub(b) as f64 / at.duration_since(t).as_secs_f64();
                let i = ((part * STEPS as f32) as usize).min(STEPS);
                if self.speeds.len() <= i {
                    self.speeds.resize(i + 1, 0.0);
                }
                self.speeds[i] = self.rate as f32;
            }
            if let Some((t, _, p)) = since(8.0).filter(|s| at.duration_since(s.0).as_millis() >= 1500) {
                let went = (part - p) as f64;
                self.left = (went > 0.0).then(|| ((1.0 - part) as f64 * at.duration_since(t).as_secs_f64() / went).round() as u64);
            }
        }
        self.now = g;
        self.ready = true;
    }
    /// Go on, or wait. What was measured before the break says nothing after it.
    pub fn pause(&mut self, on: bool) {
        self.paused = on;
        self.seen.clear();
        self.left = None;
        self.rate = 0.0;
    }
    /// One step of the bar towards where it belongs. Whether there is more to go.
    pub fn flow(&mut self, at_once: bool) -> bool {
        let to = if self.now.end == Some(true) { 1.0 } else { self.now.part() };
        // While Windows still counts, it may turn out to be less.
        let by = to - self.shown;
        self.shown = if at_once || by.abs() < 0.0008 { to } else { self.shown + by * 0.22 };
        self.shown != to
    }
    /// The line of the speed, from 0 to 1, as far as it goes.
    fn line(&self) -> Vec<f32> {
        let top = self.speeds.iter().copied().fold(1.0, f32::max) * 1.25;
        let mut last = self.speeds.iter().copied().find(|v| *v > 0.0).unwrap_or(0.0);
        let mut v: Vec<f32> = self
            .speeds
            .iter()
            .map(|s| {
                if *s > 0.0 {
                    last = *s;
                }
                last / top
            })
            .collect();
        // One measurement makes no line.
        if v.len() == 1 {
            v.push(v[0]);
        }
        v
    }
}
fn things(g: &Going) -> String {
    plural(g.items.1.max(1), "item", "items", ["element", "elementy", "elementów"])
}
pub fn title(s: &Show) -> String {
    let g = &s.now;
    let done = g.end == Some(true);
    let t = match (g.kind, done) {
        (Doing::Copy, false) => tr("Copying {}"),
        (Doing::Move, false) => tr("Moving {}"),
        (Doing::Delete, false) => tr("Deleting {}"),
        (Doing::Copy, true) => tr("Copied: {}"),
        (Doing::Move, true) => tr("Moved: {}"),
        (Doing::Delete, true) => tr("Deleted: {}"),
    };
    t.replace("{}", &things(g))
}
fn left(s: &Show) -> String {
    match s.left {
        _ if s.stops => tr("Cancelling…").into(),
        _ if s.now.end == Some(true) => tr("Done").into(),
        _ if s.paused => tr("Paused").into(),
        _ if s.now.counting => tr("Getting ready…").into(),
        None => tr("Working out the time…").into(),
        Some(n) if n < 5 => tr("A few seconds left").into(),
        Some(n) if n <= 55 => tr("About {} left").replace("{}", &format!("{} s", n.div_ceil(5) * 5)),
        Some(n) if n < 3600 => tr("About {} left").replace("{}", &format!("{} min", n.div_ceil(60))),
        Some(n) => tr("About {} left").replace("{}", &format!("{} h {} min", n / 3600, n % 3600 / 60)),
    }
}

/// How tall it is: as slim as it can be, unless one wants to see more or has to decide.
pub fn size(s: &Show) -> (f32, f32) {
    let h = match &s.now.ask {
        None if s.open => 222.0,
        _ => 108.0,
    };
    (WIDE, h)
}
fn go(act: FileAct) -> Act {
    Act::Files(act)
}
fn way(g: &Going) -> String {
    match (g.from.is_empty(), g.to.is_empty() || g.kind == Doing::Delete) {
        (false, false) => format!("{}  →  {}", g.from, g.to),
        (false, true) => g.from.clone(),
        (true, false) => g.to.clone(),
        _ => String::new(),
    }
}
/// The picture and the two lines at the top. `free`: how much the buttons beside them take.
fn head(ui: &mut Ui, sign: char, title: &str, way: &str, free: f32) {
    let c = ui.c;
    let mut a = ui.p.area().inset(16.0, 0.0);
    a = rect(a.x, 13.0, a.w - free, 38.0);
    let badge = a.cut_left(38.0);
    ui.p.fill(badge, 12.0, c.accent.alpha(0.18));
    ui.p.icon(sign, badge, 16.0, c.accent);
    a.cut_left(12.0);
    ui.text(title, a.cut_top(21.0), 14.5, 600, c.text);
    ui.text(way, a, 12.0, 400, c.dim);
}
/// What replacing it would mean, in a few words.
fn change(a: &Ask) -> String {
    let age = match a.new_is.1.cmp(&a.old_is.1) {
        std::cmp::Ordering::Greater => tr("The new one is newer"),
        std::cmp::Ordering::Less => tr("The new one is older"),
        _ => tr("Both are equally old"),
    };
    let size = if a.new_is.0 == a.old_is.0 { bytes(a.new_is.0) } else { tr("{a} instead of {b}").replace("{a}", &bytes(a.new_is.0)).replace("{b}", &bytes(a.old_is.0)) };
    format!("{age}  ·  {size}")
}
/// Something is there already.
fn question(ui: &mut Ui, a: &Ask) {
    let g = &ui.st.going.now;
    let title = match (a.files, a.folders) {
        (0, 1) => tr("There is already a folder named {}").replace("{}", &a.name),
        (0, n) => tr("{} are there already").replace("{}", &plural(n, "folder", "folders", ["folder", "foldery", "folderów"])),
        (1, _) => tr("There is already a file named {}").replace("{}", &a.name),
        (n, _) => tr("{} are there already").replace("{}", &plural(n, "file", "files", ["plik", "pliki", "plików"])),
    };
    let line = if a.files == 1 { change(a) } else { way(g) };
    head(ui, g::INFO, &title, &line, 40.0);
    let area = ui.p.area();
    ui.icon_button(rect(area.w - 46.0, 13.0, 32.0, 32.0), g::CLOSE, tr("Cancel"), go(FileAct::Say(Answer::Stop)));
    let r = rect(16.0, 62.0, area.w - 32.0, 32.0);
    let list: &[(&str, Answer)] = if a.files > 0 { &[("Replace", Answer::Replace), ("Skip", Answer::Skip), ("Keep both", Answer::Both)] } else { &[("Merge", Answer::Replace), ("Keep both", Answer::Both), ("Cancel", Answer::Stop)] };
    let w = (r.w - 16.0) / 3.0;
    for (i, (label, a)) in list.iter().enumerate() {
        ui.button(rect(r.x + i as f32 * (w + 8.0), r.y, w, r.h), None, tr(label), if i == 0 { Kind::Primary } else { Kind::Normal }, go(FileAct::Say(*a)));
    }
}
pub fn draw(ui: &mut Ui) {
    let (c, st) = (ui.c, ui.st);
    let s = &st.going;
    let g = &s.now;
    if let Some(a) = &g.ask {
        return question(ui, a);
    }
    let area = ui.p.area();
    let done = g.end == Some(true);
    let sign = match g.kind {
        _ if done => g::CHECK,
        Doing::Copy => g::COPY,
        Doing::Move => g::MOVE,
        Doing::Delete => g::DELETE,
    };
    let mut buttons = vec![(g::MINIMIZE, tr("Minimise"), FileAct::Minimize), (if s.open { g::UP } else { g::DOWN }, if s.open { tr("Hide the speed") } else { tr("Show the speed") }, FileAct::Unfold)];
    if !done && !s.stops {
        buttons.insert(0, (g::CLOSE, tr("Cancel"), FileAct::Say(Answer::Stop)));
        buttons.push(if s.paused { (g::PLAY, tr("Resume"), FileAct::Pause) } else { (g::PAUSE, tr("Pause"), FileAct::Pause) });
    }
    head(ui, sign, &title(s), &way(g), buttons.len() as f32 * 34.0 + 4.0);
    for (i, (sign, label, act)) in buttons.into_iter().enumerate() {
        ui.icon_button(rect(area.w - 46.0 - i as f32 * 34.0, 13.0, 32.0, 32.0), sign, label, go(act)).tip = Some(label.into());
    }
    let tone = if s.paused || s.stops { c.dim } else { c.accent };
    let mut a = rect(16.0, 63.0, area.w - 32.0, area.h - 63.0);
    let bar = a.cut_top(6.0);
    ui.p.fill(bar, 3.0, c.track);
    if s.shown > 0.0 {
        ui.p.fill(rect(bar.x, bar.y, (bar.w * s.shown).max(6.0), bar.h), 3.0, tone);
    }
    a.cut_top(7.0);
    let mut row = a.cut_top(20.0);
    let whole = format!("{}%", (s.shown * 100.0).floor() as u32);
    ui.text(&whole, row.cut_left(ui.p.measure(&whole, 13.0, 600) + 10.0), 13.0, 600, c.text);
    let time = left(s);
    ui.right(&time, row.cut_right(ui.p.measure(&time, 12.0, 400) + 4.0), 12.0, 400, c.dim);
    let mut much = vec![];
    if s.rate >= 1.0 && !done && !s.paused {
        much.push(format!("{}/s", bytes(s.rate as u64)));
    }
    if g.bytes.1 > 0 {
        much.push(of(&bytes(g.bytes.0), &bytes(g.bytes.1)));
    }
    ui.text(&much.join("  ·  "), row, 12.0, 400, c.dim);
    if area.h < 116.0 {
        return;
    }

    // Only for those who want to know: the way so far, as high as it was fast, and the file that is on its way.
    a.cut_top(8.0);
    let well = a.cut_top(74.0);
    ui.p.fill(well, 13.0, c.well);
    let q = well.inset(12.0, 9.0);
    for i in 1..4 {
        ui.p.fill(rect(q.x, q.y + q.h * i as f32 / 4.0, q.w, 1.0), 0.0, c.line.alpha(c.line.a * 0.5));
    }
    let v = s.line();
    if v.len() > 1 && s.shown > 0.01 {
        let r = rect(q.x, q.y, q.w * s.shown, q.h);
        ui.p.chart(r, &v, 2.0, tone, true);
        let y = r.bottom() - v[v.len() - 1].clamp(0.0, 1.0) * r.h;
        ui.p.circle(r.right(), y, 6.0, tone.alpha(0.25));
        ui.p.circle(r.right(), y, 3.2, tone);
    }
    a.cut_top(8.0);
    let mut row = a.cut_top(22.0);
    if g.items.1 > 1 {
        let n = of(&g.items.0.min(g.items.1).to_string(), &g.items.1.to_string());
        ui.right(&n, row.cut_right(ui.p.measure(&n, 12.0, 400) + 8.0), 12.0, 400, c.dim);
    }
    if !g.item.is_empty() {
        let p: Rect = row.cut_left(18.0).center(18.0, 18.0);
        let kind = if g.path.is_empty() { IconRef::Glyph(g::FILE) } else { IconRef::File(g.path.clone()) };
        ui.picture(&kind, p);
        row.cut_left(8.0);
        ui.text(&g.item, rect(row.x, row.y, row.w - 10.0, row.h), 12.0, 400, c.text);
    }
}
fn of(a: &str, b: &str) -> String {
    tr("{a} of {b}").replace("{a}", a).replace("{b}", b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn speed_and_time_are_worked_out() {
        let (mut s, t) = (Show::default(), Instant::now());
        for i in 0..=20u64 {
            // 100 MB of 1000 a second.
            let g = Going { bytes: (i * 10_000_000, 1_000_000_000), ..Default::default() };
            s.take(g, t + Duration::from_millis(i * 100));
        }
        assert!((s.rate / 100_000_000.0 - 1.0).abs() < 0.01, "{}", s.rate);
        assert_eq!(s.left, Some(8));
        assert!(s.line().len() > 5 && s.line().iter().all(|v| *v > 0.7 && *v <= 0.81));
        s.pause(true);
        assert_eq!((s.left, s.rate), (None, 0.0));
        // After a break the time it took does not count.
        s.pause(false);
        s.take(Going { bytes: (200_000_000, 1_000_000_000), ..Default::default() }, t + Duration::from_secs(60));
        assert_eq!((s.left, s.rate), (None, 0.0));
    }
    #[test]
    fn the_bar_arrives() {
        let mut s = Show::default();
        s.now.bytes = (1, 2);
        let mut n = 0;
        while s.flow(false) {
            n += 1;
            assert!(n < 60);
        }
        assert_eq!(s.shown, 0.5);
        s.now.end = Some(true);
        s.flow(true);
        assert_eq!(s.shown, 1.0);
    }
}
