//! The dynamic island: a pill of glass at the top of the screen that grows for what goes on.
use styled_platform as os;
use styled_platform::audio::Of;
use super::bar::music_color;
use super::home::transport_keys;
use crate::state::*;
use crate::ui::*;
use styled_core::color::Color;
use styled_core::date::{countdown, minutes, Date};
use styled_core::i18n::{capital, long_date, month, tr, weekday_short};
use styled_core::{rect, Rect};

/// Around the content while it is open.
const PAD: f32 = 16.0;
const MUSIC: f32 = 138.0;
const TIMER: f32 = 48.0;
const TALK: f32 = 40.0;
/// Another player.
const OTHER: f32 = 38.0;
const GAP: f32 = 10.0;
/// Two lines of a song.
const WORDS: f32 = 44.0;
/// Room for a sign at the end of the small pill.
const SIGN: f32 = 18.0;
/// One entry of a page.
const ROW: f32 = 36.0;
const EMPTY: f32 = 84.0;

/// As high as the second bar has room for, while it lies in that. Once the bar has made way, or is only signs and words
/// without a background, it has its own size.
fn fits(st: &State, h: f32) -> f32 {
    if st.in_bar() { h.min((st.cfg.top.height - 4.0) / st.cfg.island.size) } else { h }
}
/// About as many lines as the words of a message take.
fn lines(t: &str) -> f32 {
    let n: usize = t.lines().map(|l| l.chars().count().div_ceil(48).max(1)).sum();
    n.clamp(1, 4) as f32
}
fn message_height(st: &State) -> f32 {
    let Some(n) = st.toast.as_ref().map(|t| &t.note) else { return 0.0 };
    42.0 + if n.body.is_empty() { 0.0 } else { 6.0 + 18.0 * lines(&n.body) } + if from_somebody(st) { 44.0 } else { 0.0 }
}
/// There is an app behind it, which can be opened.
fn from_somebody(st: &State) -> bool {
    st.toast.as_ref().is_some_and(|t| t.to == To::Sender && !t.note.aumid.is_empty())
}
/// What it consists of while it is open, from the top, and how high each part is.
fn parts(st: &State, i: &Isle) -> Vec<(Part, f32)> {
    let all = [(i.call, Part::Talk, TALK), (i.note, Part::Message, message_height(st)), (i.music, Part::Music, MUSIC + if st.sung().is_some() { WORDS } else { 0.0 }), (i.timer, Part::Timer, TIMER)];
    let mut v: Vec<_> = all.into_iter().filter(|p| p.0).map(|p| (p.1, p.2)).collect();
    v.extend((0..i.others).map(|n| (Part::Other(n), OTHER)));
    // Over something large there is nothing but the message.
    if (st.isle_full || st.isle_under) && !i.call && i.note {
        return v;
    }
    let leaf = st.leaf();
    if leaf != Leaf::Main {
        // A call and a message are there whatever the page.
        v.retain(|p| matches!(p.0, Part::Talk | Part::Message));
        v.push((Part::Leaf(leaf), leaf_height(st, leaf)));
    } else if v.is_empty() {
        v.push((Part::Nothing, 86.0));
    }
    if i.signs {
        v.push((Part::Used, 30.0));
    }
    if st.leaves().len() > 1 {
        v.push((Part::Tabs, 26.0));
    }
    v
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Talk,
    Message,
    Music,
    Timer,
    Other(usize),
    Nothing,
    Leaf(Leaf),
    /// Who uses the microphone or the camera.
    Used,
    Tabs,
}

/// Another key, another page.
pub fn key(st: &State) -> String {
    let i = st.isle();
    if let (true, Some(f)) = (i.is_some_and(|i| i.flash), &st.flash) {
        return format!("f{:?}", f.0);
    }
    if i.is_some_and(|i| i.speech) {
        return super::speech::key(st);
    }
    let leaf = if st.isle_open { st.leaf() } else { Leaf::Main };
    let told = i.is_some_and(|i| i.note && !i.open) && st.toast.is_some();
    if let Some(c) = st.call.as_ref().filter(|_| !told || st.talk.is_none()) {
        return format!("c{}{i:?}{leaf:?}{}", c.id, st.track.as_ref().filter(|_| st.isle_open).map_or("", |t| t.title.as_str()));
    }
    if i.is_some_and(|i| i.note && !i.open) {
        return st.toast.as_ref().map_or("code".into(), |t| format!("t{}{}", t.note.id, t.note.title));
    }
    let note = st.toast.as_ref().filter(|_| i.is_some_and(|i| i.note)).map_or(0, |t| t.note.id);
    format!("{i:?}{leaf:?}{note}{}", st.track.as_ref().map_or("", |t| t.title.as_str()))
}

pub fn size(st: &State) -> (f32, f32) {
    let Some(i) = st.isle() else { return (0.0, 0.0) };
    if i.flash {
        return (if matches!(st.flash, Some((Flash::Came(_) | Flash::Copied(_) | Flash::Loaded(_), _))) { 300.0 } else { 236.0 }, fits(st, 40.0));
    }
    if i.speech {
        return super::speech::size(st);
    }
    if i.call && !i.open {
        return if st.talk.is_some() { (290.0, 38.0) } else { (300.0, 50.0) };
    }
    if i.note && !i.open {
        return if st.toast.is_some() { (380.0, 64.0) } else { (210.0, 42.0) };
    }
    // Everything in it needs some room, so while it is open it does not get as narrow as when it is small.
    let cfg = &st.cfg.island;
    if i.open {
        let parts = parts(st, &i);
        let narrow = parts.iter().all(|p| matches!(p.0, Part::Timer | Part::Nothing | Part::Used | Part::Tabs));
        let (w, h) = (if narrow { 324.0f32 } else { 384.0 }, parts.iter().map(|p| p.1).sum::<f32>() + GAP * (parts.len() - 1) as f32 + 2.0 * PAD);
        return ((w * cfg.width.max(0.85)).round(), (h * cfg.height.max(1.0)).round());
    }
    let (w, h) = match (i.music, i.timer) {
        // A line of a song takes more room than its title.
        (true, _) if st.sung().is_some_and(|s| !s.0.is_empty()) => (340.0, 36.0),
        (true, true) => (300.0, 36.0),
        (true, false) => (240.0, 36.0),
        (false, true) => (164.0, 36.0),
        (false, false) if i.load => (230.0, 36.0),
        (false, false) if i.signs => (170.0, 36.0),
        (false, false) if st.weather.is_some() => (158.0, 34.0),
        (false, false) => (116.0f32, 32.0f32),
    };
    ((w * cfg.width).round() + SIGN * signs(st, &i).len() as f32, fits(st, (h * cfg.height).round()))
}

pub fn draw(ui: &mut Ui) {
    // As round inside as it is outside.
    ui.p.corners = ui.st.cfg.island.round();
    let Some(i) = ui.st.isle() else { return };
    let a = ui.p.area();
    if i.flash {
        return flash(ui, a);
    }
    if i.speech {
        return super::speech::draw(ui, a);
    }
    if i.call && !i.open {
        return if ui.st.talk.is_some() { talk(ui, a) } else { call(ui, a) };
    }
    if i.note && !i.open {
        return news(ui, a);
    }
    if !i.open {
        return closed(ui, a, &i);
    }
    let mut a = a.inset(PAD, PAD);
    // What it is taller by is shared above and below.
    let more = a.h - a.h / ui.st.cfg.island.height.max(1.0);
    a.cut_top((more / 2.0).round());
    a.cut_bottom((more / 2.0).round());
    for (part, h) in parts(ui.st, &i) {
        let r = a.cut_top(h);
        a.cut_top(GAP);
        match part {
            Part::Talk => talk(ui, r),
            Part::Message => message(ui, r),
            Part::Music => music(ui, r),
            Part::Timer => timer(ui, r),
            Part::Other(n) => other(ui, r, n),
            Part::Nothing => nothing(ui, r),
            Part::Leaf(l) => match l {
                Leaf::Weather => weather(ui, r),
                Leaf::Computer => computer(ui, r),
                Leaf::Devices => devices(ui, r),
                Leaf::Clips => clips(ui, r),
                Leaf::Downloads => downloads(ui, r),
                Leaf::Calendar => calendar(ui, r),
                Leaf::Main => {}
            },
            Part::Used => used(ui, r),
            Part::Tabs => tabs(ui, r),
        }
    }
}

/// A message, all of it.
fn message(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.toast else { return };
    let m = &t.note;
    let mut top = a.cut_top(42.0);
    if let Some((w, h)) = shot_size(st, 40.0) {
        shot_picture(ui, top.cut_left(w).center(w, h));
    } else {
        ui.sender(m, top.cut_left(38.0).center(38.0, 38.0));
    }
    top.cut_left(12.0);
    ui.icon_button(top.cut_right(28.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(m.id));
    top.cut_right(8.0);
    let app = if m.app.is_empty() { st.app_name(&st.sender(m)) } else { m.app.clone() };
    ui.text(if m.title.is_empty() { &app } else { &m.title }, rect(top.x, top.y + 3.0, top.w, 19.0), 14.0, 600, c.text);
    ui.text(&app, rect(top.x, top.y + 22.0, top.w, 17.0), 12.0, 400, c.dim);
    if !m.body.is_empty() {
        a.cut_top(6.0);
        ui.para(&m.body, a.cut_top(18.0 * lines(&m.body)), 13.0, c.text);
    }
    if from_somebody(st) {
        a.cut_top(10.0);
        let row = a.cut_top(34.0);
        ui.button(row, None, tr("Open"), Kind::Normal, Act::NoteOpen(m.id));
    }
}

/// Something else that plays: a video in the browser, or another player.
fn other(ui: &mut Ui, mut a: Rect, n: usize) {
    use styled_platform::media::{Button, Cmd};
    let (st, c) = (ui.st, ui.c);
    let Some(p) = st.others().get(n).copied() else { return };
    ui.picture(&IconRef::App(p.app.clone()), a.cut_left(34.0).center(28.0, 28.0));
    a.cut_left(9.0);
    let mut key = |on: bool, icon, label, b| {
        if on {
            ui.icon_button(a.cut_right(32.0).center(32.0, 32.0), icon, label, Act::Media(Cmd::Preview(p.key, b)));
        }
    };
    key(p.can_next, g::NEXT, tr("Next"), Button::Next);
    if p.playing {
        key(p.can_play_pause, g::PAUSE, tr("Pause"), Button::Pause);
    } else {
        key(p.can_play_pause, g::PLAY, tr("Play"), Button::Play);
    }
    key(p.can_prev, g::PREV, tr("Previous"), Button::Previous);
    a.cut_right(8.0);
    if p.playing {
        ui.out.waves.push((Of::Player(p.key), a.cut_right(26.0).center(24.0, 16.0), c.accent));
        a.cut_right(8.0);
    }
    let under = if p.artist.is_empty() { st.app_name(&p.app) } else { p.artist.clone() };
    ui.text(&p.title, rect(a.x, a.y + 2.0, a.w, 18.0), 13.0, 600, c.text);
    ui.text(&under, rect(a.x, a.y + 20.0, a.w, 16.0), 11.5, 400, c.dim);
}
fn closed(ui: &mut Ui, a: Rect, i: &Isle) {
    let (st, c) = (ui.st, ui.c);
    let mut q = a.inset(6.0, 0.0);
    // Everything else is under the buttons, so that they are what is pressed.
    let label = if i.music { st.track.as_ref().map_or(String::new(), |t| t.title.clone()) } else { tr("Dynamic island").into() };
    ui.spot(a, &label, a.h / 2.0, Act::Isle);
    let all = signs(st, i);
    if !all.is_empty() {
        q.cut_right(4.0);
    }
    for s in all {
        sign(ui, s, q.cut_right(SIGN));
    }
    if *i == Isle::default() {
        return calm(ui, a);
    }
    if !i.music && !i.timer {
        if let (true, Some(l)) = (i.load, st.loads.first()) {
            ui.p.icon(g::DOWNLOAD, q.cut_left(26.0), 13.0, c.accent);
            q.cut_left(5.0);
            let v: f64 = st.loads.iter().map(|l| l.speed).sum();
            // It takes two looks to know.
            let v = if v >= 1024.0 { super::bar::speed(v) } else { String::new() };
            q.cut_right(8.0);
            ui.right(&v, q.cut_right(ui.p.measure(&v, 12.0, 400).ceil() + 8.0), 12.0, 400, c.dim);
            ui.text(if l.name.is_empty() { tr("Download") } else { &l.name }, q, 13.0, 600, c.text);
        } else if let (true, Some(who)) = (i.signs, st.in_use.camera.first().or(st.in_use.microphone.first())) {
            ui.picture(&IconRef::App(who.clone()), q.cut_left(26.0).center(22.0, 22.0));
            q.cut_left(8.0);
            ui.text(&st.app_name(who), q, 13.0, 600, c.text);
        }
    }
    if i.music {
        let k = (a.h - 10.0).clamp(18.0, 44.0);
        cover(ui, q.cut_left(k).center(k, k), k * 0.35);
        let r = q.cut_right(32.0).center(24.0, 16.0);
        if st.track.as_ref().is_some_and(|t| !t.playing) {
            // Paused: it stays, and goes on from here.
            let key = r.center(26.0, 26.0);
            ui.p.icon(g::PLAY, key, 12.0, c.text);
            ui.spot(key, tr("Play"), 13.0, Act::Media(styled_platform::media::Cmd::Toggle));
        } else if let Some(t) = &st.track {
            ui.out.waves.push((Of::Player(t.key), r, music_color(st)));
        }
    }
    if let (true, Some(t)) = (i.timer, &st.timer) {
        let left = t.left().as_secs_f32();
        let ring = if i.music { None } else { Some(q.cut_left(26.0)) };
        if let Some(r) = ring {
            ui.p.ring(r.cx(), r.cy(), 9.0, 2.6, left / t.total.max(1) as f32, c.accent, c.track);
        }
        let r = if i.music { q } else { rect(q.x, q.y, q.w - 9.0, q.h) };
        let words = countdown(left.ceil() as i64);
        let color = if t.paused.is_some() { c.dim } else { c.accent };
        let r = if i.music { q.cut_right(52.0) } else { r };
        ui.right(&words, r, 13.5, 600, color);
        q.cut_right(6.0);
    }
    if let (true, Some(t)) = (i.music, &st.track) {
        q.cut_left(9.0);
        let line = st.sung().map(|s| s.0).filter(|l| !l.is_empty());
        if t.playing {
            passing(ui, line.unwrap_or(&t.title), q, 13.0);
        } else {
            ui.text(&t.title, q, 13.0, 600, c.dim);
        }
    }
}
/// Nothing goes on: the weather and the time.
fn calm(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let clock = st.clock(minutes(st.now));
    let Some(w) = &st.weather else {
        return ui.center(&clock, a, 13.5, 600, c.text);
    };
    let mut q = a.inset(13.0, 0.0);
    let sky = super::bar::sky_glyph(w.sky, w.day);
    ui.p.text(sky, q.cut_left(22.0), Ui::style(15.0, 400, c.text, styled_compose::Align::Center));
    q.cut_left(6.0);
    let time = ui.p.measure(&clock, 13.0, 600).ceil() + 2.0;
    ui.right(&clock, q.cut_right(time), 13.0, 600, c.dim);
    ui.text(&super::bar::degrees(st, w.temp), q, 13.5, 600, c.text);
}

/// A line that passes by when it is too long.
fn passing(ui: &mut Ui, words: &str, r: Rect, size: f32) {
    let (weight, color) = (600, ui.c.text);
    let look = &ui.st.cfg.look;
    if look.marquee && look.moves(ui.st.look.animations) && ui.p.measure(words, size, weight) > r.w {
        ui.out.marquee = Some((r, words.into(), Ui::style(size, weight, color, styled_compose::Align::Left)));
    } else {
        ui.text(words, r, size, weight, color);
    }
}

fn round_key(ui: &mut Ui, r: Rect, icon: char, label: &str, (back, front): (Color, Color), act: Act) {
    let k = r.w;
    let r = r.center(k, k);
    ui.p.fill(r, k / 2.0, back);
    ui.p.icon(icon, r, (k * 0.42).round(), front);
    ui.spot(r, label, k / 2.0, act);
}
fn green(ui: &Ui) -> Color {
    Color::parse("#2fb457").unwrap_or(ui.c.good)
}
fn red(ui: &Ui) -> Color {
    Color::parse("#e5484d").unwrap_or(ui.c.bad)
}

/// Somebody is calling.
fn call(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(n) = &st.call else { return };
    let who = if n.title.is_empty() { &n.app } else { &n.title };
    let mut q = a.inset(10.0, 0.0);
    ui.sender(n, q.cut_left(30.0).center(30.0, 30.0));
    q.cut_left(10.0);
    // Whether to take it is decided in the program.
    let w = (ui.p.measure(tr("Open"), 13.0, 600) + 30.0).ceil().max(70.0);
    ui.button(q.cut_right(w).center(w, 32.0), None, tr("Open"), Kind::Primary, Act::NoteOpen(n.id));
    q.cut_right(8.0);
    let from = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " · ") };
    passing(ui, who, rect(q.x, 7.0, q.w, 19.0), 13.5);
    ui.text(&from, rect(q.x, 26.0, q.w, 16.0), 11.5, 400, c.dim);
}
/// A call that is on: with whom, and how it sounds.
fn talk(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let (Some(n), Some(t)) = (&st.call, &st.talk) else { return };
    let who = if n.title.is_empty() { &n.app } else { &n.title };
    let open = st.isle_open;
    if !open {
        ui.spot(a, who, a.h / 2.0, Act::Isle);
    }
    // Among the other things it has more room.
    let (mut q, face, key) = if open { (a, 34.0, 34.0) } else { (a.inset(7.0, 0.0), 24.0, 26.0) };
    ui.sender(n, q.cut_left(face).center(face, face));
    q.cut_left(9.0);
    let (on, off) = (green(ui), red(ui));
    if t.end.is_empty() {
        q.cut_right(6.0);
        let w = ui.p.measure(tr("Connecting"), 12.0, 400).ceil() + 2.0;
        ui.right(tr("Connecting"), q.cut_right(w), 12.0, 400, c.dim);
    } else {
        round_key(ui, q.cut_right(key), g::HANG_UP, tr("End call"), (off, Color::WHITE), Act::HangUp);
        q.cut_right(6.0);
        if t.mute.is_some() {
            let look = if t.muted { (Color::WHITE, off) } else { (c.raised, c.text) };
            round_key(ui, q.cut_right(key), if t.muted { g::MIC_OFF } else { g::MIC }, if t.muted { tr("Turn on the microphone") } else { tr("Mute the microphone") }, look, Act::Hush);
            q.cut_right(8.0);
        }
        ui.out.waves.push((Of::Call, q.cut_right(28.0).center(24.0, 16.0), on));
        // Muted for every program, whatever this one thinks.
        if st.cfg.island.signs && st.mic == Some(true) && !t.muted {
            q.cut_right(4.0);
            sign(ui, Sign::Off, q.cut_right(SIGN));
        } else if st.cfg.island.signs && !st.in_use.camera.is_empty() {
            q.cut_right(4.0);
            sign(ui, Sign::Camera, q.cut_right(SIGN));
        }
    }
    q.cut_right(8.0);
    passing(ui, who, q, 13.0);
}

/// How large the screenshot is that the message is about.
fn shot_size(st: &State, h: f32) -> Option<(f32, f32)> {
    st.toast.as_ref().filter(|t| t.to == To::Shot)?;
    let p = st.stash.get(st.shot?.id)?.picture?;
    Some(((h * p.w as f32 / p.h.max(1) as f32).clamp(h * 0.6, h * 1.8).round(), h))
}
fn shot_picture(ui: &Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    match st.shot.and_then(|s| st.icon(&format!("{}{}", crate::icons::BIG, st.stash.get(s.id)?.face()?))) {
        Some(b) => {
            ui.p.image(&b, r, 6.0, 1.0);
            ui.p.stroke(r, 6.0, 1.0, c.text.alpha(0.13));
        }
        None => ui.p.fill(r, 6.0, c.track),
    }
}

/// A notification over something full screen.
fn news(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.toast else {
        let Some(k) = &st.code else { return };
        ui.spot(a, &format!("{}: {}", tr("Copy"), k.digits), a.h / 2.0, Act::CopyCode);
        ui.p.icon(g::KEY, rect(a.x + 16.0, a.y, 18.0, a.h), 14.0, c.dim);
        ui.center(&k.digits, a, 16.0, 600, c.text);
        return ui.p.icon(if k.copied { g::CHECK } else { g::COPY }, rect(a.right() - 34.0, a.y, 18.0, a.h), 14.0, if k.copied { c.good } else { c.dim });
    };
    let m = &t.note;
    let act = match &t.to {
        // Opened all of it can be read.
        To::Sender => Act::Isle,
        To::Thread(id) => Act::Agent(id.clone()),
        To::Update => Act::Open(What::Update),
        To::Shot => Act::ShotLook,
    };
    ui.spot(a, &format!("{}: {}. {}", m.app, m.title, m.body), a.h / 2.0, act);
    let mut q = a.inset(16.0, 0.0);
    let shot = shot_size(st, 38.0);
    let (w, h) = shot.unwrap_or((34.0, 34.0));
    let face = q.cut_left(w).center(w, h);
    if shot.is_some() {
        shot_picture(ui, face);
    } else if !m.aumid.is_empty() || m.face.is_some() {
        ui.sender(m, face);
    } else if m.app == styled_core::APP {
        super::welcome::mark(ui, face.center(26.0, 26.0));
    } else {
        ui.p.icon(g::BELL, face, 20.0, c.dim);
    }
    q.cut_left(12.0);
    ui.icon_button(q.cut_right(28.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(m.id));
    q.cut_right(8.0);
    let body = m.body.replace('\n', " · ");
    ui.text(if m.title.is_empty() { &m.app } else { &m.title }, rect(q.x, 12.0, q.w, 20.0), 13.5, 600, c.text);
    ui.text(if body.is_empty() { &m.app } else { &body }, rect(q.x, 32.0, q.w, 18.0), 12.5, 400, c.dim);
}

fn cover(ui: &Ui, r: Rect, round: f32) {
    match (&ui.st.cover, &ui.st.track) {
        (Some(k), _) => {
            ui.p.image(&k.1, r, round, 1.0);
            // A dark cover would melt into dark glass. Browsers give their logo where there is none, and a frame would float around that.
            if k.1.fills() {
                ui.p.stroke(r, round, 1.0, ui.c.text.alpha(0.13));
            }
        }
        (None, Some(t)) => ui.picture(&IconRef::App(t.app.clone()), r),
        _ => {}
    }
}

fn music(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    if let Some((now, next)) = st.sung() {
        let mut w = a.cut_bottom(WORDS);
        w.cut_top(6.0);
        ui.center(if now.is_empty() { "♪" } else { now }, w.cut_top(20.0), 13.5, 600, c.text);
        ui.center(next, w, 12.0, 400, c.faint);
    }
    let mut top = a.cut_top(66.0);
    cover(ui, top.cut_left(66.0), 16.0);
    top.cut_left(13.0);
    if t.playing {
        ui.out.waves.push((Of::Player(t.key), top.cut_right(30.0).center(26.0, 20.0), music_color(st)));
        top.cut_right(8.0);
    }
    passing(ui, &t.title, rect(top.x, top.y + 12.0, top.w, 21.0), 14.5);
    ui.text(if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist }, rect(top.x, top.y + 33.0, top.w, 18.0), 12.5, 400, c.dim);
    a.cut_top(10.0);
    let mut line = a.cut_top(20.0);
    if t.duration > 0.0 {
        let now = t.now();
        let v = (now / t.duration) as f32;
        ui.text(&countdown(now as i64), line.cut_left(46.0), 11.5, 400, c.dim);
        ui.right(&countdown(t.duration as i64), line.cut_right(46.0), 11.5, 400, c.dim);
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, c.text);
        if t.can_seek {
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
    }
    use styled_platform::media::Cmd;
    transport_keys(ui, a, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
}

fn timer(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.timer else { return };
    let left = t.left().as_secs_f32();
    let ring = a.cut_left(38.0);
    ui.p.ring(ring.cx(), ring.cy(), 15.0, 3.4, left / t.total.max(1) as f32, c.accent, c.track);
    a.cut_left(10.0);
    ui.icon_button(a.cut_right(36.0).center(34.0, 34.0), g::CLOSE, tr("End"), Act::TimerStop);
    a.cut_right(4.0);
    let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
    ui.icon_button(a.cut_right(36.0).center(34.0, 34.0), gl, l, Act::TimerPause);
    ui.text(if t.focus { tr("Focus") } else if st.pause { tr("Break") } else { tr("Timer") }, rect(a.x, a.y + 4.0, a.w, 16.0), 11.5, 400, c.dim);
    ui.text(&countdown(left.ceil() as i64), rect(a.x, a.y + 19.0, a.w, 26.0), 20.0, 600, c.accent);
}

/// The time, and a timer to start.
fn nothing(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut top = a.cut_top(40.0);
    let clock = st.clock(minutes(st.now));
    let w = ui.p.measure(&clock, 24.0, 600).ceil() + 4.0;
    ui.text(&clock, top.cut_left(w), 24.0, 600, c.text);
    top.cut_left(10.0);
    ui.right(&long_date(Date::of(st.now)), top, 12.5, 400, c.dim);
    let mut keys = a.cut_bottom(36.0);
    let w = (keys.w - 16.0) / 3.0;
    for n in [5, 15, 25] {
        let r = keys.cut_left(w);
        keys.cut_left(8.0);
        ui.button(r, Some(g::TIMER), &format!("{n} min"), Kind::Normal, Act::Timer(n * 60)).label = format!("{} {n} min", tr("Timer"));
    }
}

// What uses the microphone and the camera.

#[derive(Clone, Copy, PartialEq)]
enum Sign {
    Camera,
    Mic,
    /// The microphone, muted for every program.
    Off,
    Load,
}
/// The signs at the end of the small pill.
fn signs(st: &State, i: &Isle) -> Vec<Sign> {
    let mut v = vec![];
    if i.signs {
        v.extend((!st.in_use.camera.is_empty()).then_some(Sign::Camera));
        v.extend((!st.in_use.microphone.is_empty()).then_some(if st.mic == Some(true) { Sign::Off } else { Sign::Mic }));
    }
    v.extend((i.load && (i.music || i.timer)).then_some(Sign::Load));
    v
}
fn sign(ui: &mut Ui, s: Sign, r: Rect) {
    let c = ui.c;
    match s {
        Sign::Camera => ui.p.circle(r.cx(), r.cy(), 4.0, green(ui)),
        Sign::Mic => ui.p.circle(r.cx(), r.cy(), 4.0, orange(ui)),
        Sign::Off => ui.p.icon(g::MIC_OFF, r, 13.0, red(ui)),
        Sign::Load => ui.p.icon(g::DOWNLOAD, r, 11.0, c.accent),
    }
    if matches!(s, Sign::Mic | Sign::Off) {
        let r = r.center(SIGN, 24.0);
        ui.spot(r, mic_label(s == Sign::Off), 9.0, Act::Mic);
    }
}
fn mic_label(muted: bool) -> &'static str {
    if muted { tr("Turn on the microphone") } else { tr("Mute the microphone") }
}
fn orange(ui: &Ui) -> Color {
    Color::parse("#ff9500").unwrap_or(ui.c.warn)
}
fn used(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let (mic, cam) = (st.in_use.microphone.first(), st.in_use.camera.first());
    let Some(who) = cam.or(mic) else { return };
    let words = match (mic, cam) {
        (Some(m), Some(v)) if m == v => tr("{} is using the camera and the microphone"),
        (_, Some(_)) => tr("{} is using the camera"),
        _ => tr("{} is using the microphone"),
    };
    ui.p.fill(a, a.h / 2.0, c.card);
    let mut q = a.inset(10.0, 0.0);
    let muted = st.mic == Some(true);
    if mic.is_some() {
        let r = q.cut_right(28.0).center(26.0, 26.0);
        ui.p.icon(if muted { g::MIC_OFF } else { g::MIC }, r, 13.0, if muted { red(ui) } else { c.dim });
        ui.spot(r, mic_label(muted), 13.0, Act::Mic);
    }
    let dot = q.cut_left(14.0);
    ui.p.circle(dot.cx(), dot.cy(), 4.0, if cam.is_some() { green(ui) } else if muted { red(ui) } else { orange(ui) });
    q.cut_left(6.0);
    ui.text(&words.replace("{}", &st.app_name(who)), q, 12.0, 400, c.dim);
}

// A short word.

/// Its sign, what it is about and how that is now.
pub fn flash_words(f: &Flash) -> (char, String, String) {
    let on = |on: bool| if on { tr("On") } else { tr("Off") }.to_string();
    match f {
        Flash::Battery(b) => (super::bar::battery_glyph(b), if b.plugged { tr("Charging") } else if b.percent <= 20 { tr("Battery low") } else { tr("Battery") }.into(), format!("{}%", b.percent)),
        Flash::Came(d) => {
            let how = match (d.here, d.drive) {
                (true, _) => d.battery.map_or(tr("Connected").into(), |b| format!("{b}%")),
                (false, true) => tr("Removed").into(),
                (false, false) => tr("Disconnected").into(),
            };
            (if d.drive { g::USB } else { g::BLUETOOTH }, d.name.clone(), how)
        }
        Flash::Lock(caps, x) => (g::KEYBOARD, if *caps { "Caps Lock" } else { "Num Lock" }.into(), on(*x)),
        Flash::Quiet(x) => (g::MOON, tr("Do not disturb").into(), on(*x)),
        Flash::Mic(Some(muted)) => (if *muted { g::MIC_OFF } else { g::MIC }, tr("Microphone").into(), on(!muted)),
        Flash::Mic(None) => (g::MIC_OFF, tr("No microphone found").into(), String::new()),
        Flash::Copied(t) => (g::COPY, t.clone(), tr("Copied").into()),
        Flash::Loaded(p) => (g::DOWNLOAD, name_of(p).into(), tr("Downloaded").into()),
    }
}
fn name_of(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}
fn flash(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some((f, _)) = &st.flash else { return };
    let (icon, what, how) = flash_words(f);
    let col = match f {
        Flash::Mic(m) if *m != Some(false) => red(ui),
        Flash::Battery(b) if !b.plugged && b.percent <= 20 => red(ui),
        Flash::Battery(b) if b.plugged => green(ui),
        Flash::Mic(_) | Flash::Came(os::coming::Came { here: true, .. }) | Flash::Loaded(_) => green(ui),
        Flash::Lock(_, false) | Flash::Quiet(false) | Flash::Came(_) => c.dim,
        _ => c.accent,
    };
    let act = match f {
        Flash::Loaded(p) => Act::Reveal(p.clone()),
        Flash::Mic(Some(_)) => Act::Mic,
        _ => Act::Isle,
    };
    ui.spot(a, &format!("{what} {how}"), a.h / 2.0, act);
    let mut q = a.inset(7.0, 0.0);
    let b = q.cut_left(26.0).center(26.0, 26.0);
    ui.p.fill(b, 13.0, col.alpha(0.2));
    ui.p.icon(icon, b, 13.0, col);
    q.cut_left(10.0);
    q.cut_right(8.0);
    if !how.is_empty() {
        ui.right(&how, q.cut_right(ui.p.measure(&how, 13.0, 600).ceil() + 2.0), 13.0, 600, col);
        q.cut_right(10.0);
    }
    ui.text(&what, q, 13.0, 600, c.text);
}

// The pages.

fn leaf_look(l: Leaf) -> (char, &'static str) {
    match l {
        Leaf::Main => (g::HOME, tr("Now")),
        Leaf::Weather => (g::SUN, tr("Weather")),
        Leaf::Computer => (g::CPU, tr("Computer")),
        Leaf::Devices => (g::BLUETOOTH, tr("Devices")),
        Leaf::Clips => (g::PASTE, tr("Clipboard")),
        Leaf::Downloads => (g::DOWNLOAD, tr("Downloads")),
        Leaf::Calendar => (g::CALENDAR, tr("Calendar")),
    }
}
fn tabs(ui: &mut Ui, a: Rect) {
    let (now, all, c) = (ui.st.leaf(), ui.st.leaves(), ui.c);
    ui.out.foot = Some(a.y - GAP / 2.0);
    let mut row = a.center(all.len() as f32 * 34.0 - 4.0, a.h);
    for l in all {
        let r = row.cut_left(30.0);
        row.cut_left(4.0);
        let (icon, label) = leaf_look(l);
        if l == now {
            ui.out.here = Some((r, 13.0, c.track));
        }
        ui.p.icon(icon, r, 12.0, if l == now { c.text } else { c.faint });
        ui.spot(r, label, 13.0, Act::Leaf(l)).role = Role::Radio(l == now);
    }
}
fn linked(st: &State) -> impl Iterator<Item = &os::net::Bluetooth> {
    st.net.devices.iter().filter(|d| d.connected)
}
fn leaf_height(st: &State, l: Leaf) -> f32 {
    let rows = |n: usize| if n == 0 { EMPTY } else { ROW * n as f32 };
    match l {
        Leaf::Main => 0.0,
        Leaf::Weather => 148.0,
        Leaf::Computer => ROW * 4.0,
        Leaf::Devices => rows(linked(st).count().min(5)),
        Leaf::Clips => rows(st.stash.items.len().min(4)),
        Leaf::Downloads => rows(st.loads.len().min(3) + st.loaded.len()),
        Leaf::Calendar => 28.0 + 18.0 + 26.0 * 6.0 + 24.0,
    }
}
fn weather(ui: &mut Ui, mut a: Rect) {
    use super::bar::{degrees, sky_glyph};
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    let picture = |ui: &Ui, s: &str, r: Rect, size| ui.p.text(s, r, Ui::style(size, 400, c.text, styled_compose::Align::Center));
    let mut h = a.cut_top(48.0);
    picture(ui, sky_glyph(w.sky, w.day), h.cut_left(46.0), 32.0);
    h.cut_left(8.0);
    ui.text(&degrees(st, w.temp), h.cut_left(74.0), 30.0, 600, c.text);
    ui.right(st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str()), rect(h.x, h.y + 6.0, h.w, 18.0), 13.5, 600, c.text);
    ui.right(&format!("{} · {} {}", super::widgets::sky_name(w.sky), tr("Feels like"), degrees(st, w.feels)), rect(h.x, h.y + 25.0, h.w, 16.0), 11.5, 400, c.dim);
    a.cut_top(8.0);
    for (r, (h, t, s, _)) in a.cut_top(62.0).columns(7, 0.0).into_iter().zip(w.hours.iter().step_by(2)) {
        ui.center(&st.clock(*h as i64 * 60), rect(r.x, r.y, r.w, 15.0), 10.8, 400, c.faint);
        picture(ui, sky_glyph(*s, (6..21).contains(h)), rect(r.x, r.y + 17.0, r.w, 22.0), 16.0);
        ui.center(&degrees(st, *t), rect(r.x, r.y + 42.0, r.w, 17.0), 12.5, 600, c.text);
    }
    a.cut_top(12.0);
    let mut row = a.cut_top(16.0);
    let moon = ["🌑", "🌒", "🌓", "🌔", "🌕", "🌖", "🌗", "🌘"][styled_core::isle::moon_shape(Date::of(st.now))];
    picture(ui, moon, row.cut_right(20.0), 14.0);
    if let Some(uv) = w.uv {
        ui.right(&format!("UV {uv:.0}"), row.cut_right(52.0).inset(8.0, 0.0), 11.5, 600, c.dim);
    }
    if let Some((up, down)) = w.sun {
        // The way of the sun from morning to evening, and where it is now.
        let (l, r) = (st.clock(up), st.clock(down));
        let side = ui.p.measure(&l, 11.5, 400).max(ui.p.measure(&r, 11.5, 400)).ceil() + 8.0;
        ui.text(&l, row.cut_left(side), 11.5, 400, c.dim);
        ui.right(&r, row.cut_right(side), 11.5, 400, c.dim);
        let line = rect(row.x, row.cy() - 1.5, row.w, 3.0);
        ui.p.fill(line, 1.5, c.track);
        let v = (minutes(st.now) - up) as f32 / (down - up).max(1) as f32;
        if (0.0..=1.0).contains(&v) {
            let sun = orange(ui);
            ui.p.fill(rect(line.x, line.y, (line.w * v).max(3.0), 3.0), 1.5, sun);
            ui.p.circle(line.x + line.w * v, line.cy(), 5.0, sun);
        }
    }
}
fn computer(ui: &mut Ui, mut a: Rect) {
    use super::bar::{load_color, percent, speed};
    let (st, c) = (ui.st, ui.c);
    let s = &st.stats;
    let share = |used: u64, all: u64| used as f32 / all.max(1) as f32;
    let mut line = |icon, label: &str, v: f32, words: &str| {
        let mut r = a.cut_top(ROW);
        ui.p.icon(icon, r.cut_left(24.0), 15.0, c.dim);
        r.cut_left(8.0);
        ui.text(label, r.cut_left(84.0), 13.0, 400, c.text);
        ui.right(words, r.cut_right(116.0), 12.5, 600, c.text);
        r.cut_right(10.0);
        let b = rect(r.x, r.cy() - 2.5, r.w, 5.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v.clamp(0.0, 1.0)).max(5.0), 5.0), 2.5, load_color(&c, v));
    };
    line(g::CPU, tr("Processor"), s.cpu, &percent(s.cpu));
    line(g::MEMORY, tr("Memory"), share(s.mem_used, s.mem_total), &format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)));
    if let Some(d) = s.disks.first() {
        let used = share(d.total.saturating_sub(d.free), d.total);
        line(g::DISK, &format!("{} {}:", tr("Disk"), d.letter), used, &tr("{} free").replace("{}", &bytes(d.free)));
    }
    let mut r = a.cut_top(ROW);
    ui.p.icon(g::NETWORK, r.cut_left(24.0), 15.0, c.dim);
    r.cut_left(8.0);
    ui.text(tr("Network"), r.cut_left(84.0), 13.0, 400, c.text);
    ui.right(&format!("↓ {}   ↑ {}", speed(s.down), speed(s.up)), r, 12.5, 600, c.text);
}
fn devices(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if linked(st).next().is_none() {
        return ui.empty(a, g::BLUETOOTH, tr("Nothing is connected"), "");
    }
    for d in linked(st).take(5) {
        let mut r = a.cut_top(ROW);
        ui.p.icon(g::BLUETOOTH, r.cut_left(24.0), 15.0, c.accent);
        r.cut_left(8.0);
        if let Some(b) = d.battery {
            let v = b as f32 / 100.0;
            ui.right(&format!("{b}%"), r.cut_right(42.0), 12.5, 600, if b <= 20 { red(ui) } else { c.text });
            let k = r.cut_right(22.0);
            ui.p.ring(k.cx(), k.cy(), 8.0, 2.4, v, if b <= 20 { red(ui) } else { green(ui) }, c.track);
        }
        ui.text(&d.name, r, 13.0, 400, c.text);
    }
}
fn clips(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.stash.items.is_empty() {
        return ui.empty(a, g::PASTE, tr("Nothing copied yet"), "");
    }
    for i in st.stash.items.iter().take(4) {
        let mut r = a.cut_top(ROW);
        let name = super::clips::title(i);
        ui.spot(r, &format!("{}: {name}", tr("Copy")), 10.0, Act::StashCopy(i.id));
        r.cut_left(4.0);
        super::clips::tile(ui, i, r.cut_left(28.0).center(28.0, 28.0), 8.0);
        r.cut_left(10.0);
        ui.p.icon(g::COPY, r.cut_right(26.0), 12.0, c.faint);
        ui.text(&name, r, 13.0, 400, c.text);
    }
}
fn downloads(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.loads.is_empty() && st.loaded.is_empty() {
        return ui.empty(a, g::DOWNLOAD, tr("No downloads yet"), "");
    }
    for l in st.loads.iter().take(3) {
        let mut r = a.cut_top(ROW);
        ui.p.icon(g::DOWNLOAD, r.cut_left(32.0), 15.0, c.accent);
        r.cut_left(10.0);
        ui.right(&format!("{} · {}", bytes(l.size), super::bar::speed(l.speed)), r.cut_right(140.0), 12.0, 400, c.dim);
        ui.text(if l.name.is_empty() { tr("Download") } else { &l.name }, r, 13.0, 600, c.text);
    }
    for p in &st.loaded {
        let mut r = a.cut_top(ROW);
        let name = name_of(p);
        // A program is only shown where it is, so that nothing starts by mistake.
        let act = if styled_core::isle::runs(name) { Act::Reveal(p.clone()) } else { Act::Url(p.clone()) };
        ui.spot(r, &format!("{}: {name}", tr("Open")), 10.0, act);
        ui.picture(&IconRef::File(p.clone()), r.cut_left(32.0).center(22.0, 22.0));
        r.cut_left(10.0);
        ui.icon_button(r.cut_right(32.0).center(28.0, 28.0), g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()));
        ui.text(name, r, 13.0, 400, c.text);
    }
}
fn calendar(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let (today, day) = (st.today(), st.day);
    let mut head = a.cut_top(28.0);
    ui.icon_button(head.cut_right(28.0).center(26.0, 26.0), g::RIGHT, tr("Later"), Act::Day(day.add_months(1)));
    ui.icon_button(head.cut_right(28.0).center(26.0, 26.0), g::LEFT, tr("Earlier"), Act::Day(day.add_months(-1)));
    ui.text(&capital(&format!("{} {}", month(day.m), day.y)), head, 13.5, 600, c.text);
    let first = Date::new(day.y, day.m, 1).week_start(st.cfg.general.week_starts_monday);
    for (i, r) in a.cut_top(18.0).columns(7, 2.0).into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 10.8, 400, c.faint);
    }
    for week in 0..6 {
        for (i, r) in a.cut_top(26.0).columns(7, 2.0).into_iter().enumerate() {
            let d = first.add(week * 7 + i as i64);
            let q = r.center(30.0, 24.0);
            if d == today {
                ui.p.fill(q, 12.0, c.accent);
            } else if d == day {
                ui.p.fill(q, 12.0, c.track);
            }
            let col = if d == today { c.on_accent } else if d.m != day.m { c.faint } else { c.text };
            ui.center(&d.d.to_string(), q, 12.5, if d == today { 600 } else { 400 }, col);
            if !st.agenda(d).is_empty() {
                ui.p.circle(q.cx(), q.bottom() - 3.0, 1.5, if d == today { c.on_accent } else { c.accent });
            }
            ui.spot(q, &long_date(d), 12.0, Act::Day(d)).role = Role::Radio(d == day);
        }
    }
    a.cut_top(4.0);
    let list = st.agenda(day);
    let words = match list.first() {
        Some(e) => format!("{}  {}", if day.at(0) == e.0 { String::new() } else { st.clock(minutes(e.0)) }, e.2).trim().to_string() + &if list.len() > 1 { format!("  +{}", list.len() - 1) } else { String::new() },
        None => long_date(day),
    };
    ui.center(&words, a, 12.0, 400, c.dim);
}
