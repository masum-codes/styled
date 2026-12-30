//! The widgets on the desktop. Each comes in three sizes.
use super::bar::*;
use super::widgets::{plans, sky_name, waiting, window_name};
use crate::state::*;
use crate::ui::*;
use styled_compose::Align;
use styled_core::color::Color;
use styled_core::config::{Extent, Gadget, Island};
use styled_core::date::{clock, countdown, minutes, span, Date};
use styled_core::i18n::{capital, long_date, month, tr, weekday, weekday_short};
use styled_core::usage::Plan;
use styled_core::{rect, Rect};
use styled_platform::media::Cmd;

const PAD: f32 = 16.0;

pub fn name(k: Gadget) -> &'static str {
    match k {
        Gadget::Clock => tr("Digital clock"),
        Gadget::Dial => tr("Clock with hands"),
        Gadget::Calendar => tr("Calendar"),
        Gadget::Weather => tr("Weather"),
        Gadget::Music => tr("Music"),
        Gadget::Computer => tr("Computer"),
        Gadget::Limits => tr("AI limits"),
        Gadget::Screen => tr("Screen time"),
        Gadget::Sound => tr("Sound"),
        Gadget::World => tr("World clocks"),
        Gadget::Focus => tr("Focus timer"),
        Gadget::Photo => tr("Photos"),
    }
}
pub fn size_name(e: Extent) -> &'static str {
    match e {
        Extent::Small => tr("Small"),
        Extent::Medium => tr("Medium"),
        Extent::Large => tr("Large"),
    }
}

/// Back to the places they take by themselves.
pub fn tidy() -> Change {
    std::rc::Rc::new(|c| c.widgets.list.iter_mut().for_each(|c| c.at = None))
}

pub fn draw(ui: &mut Ui, k: Gadget, e: Extent) {
    let st = ui.st;
    let all = ui.p.area();
    // A click anywhere opens what there is more to see of it.
    let more = match k {
        Gadget::Clock | Gadget::Dial | Gadget::Calendar => Act::Toggle(What::Home),
        Gadget::Weather if st.weather.is_some() => Act::Toggle(What::Weather),
        Gadget::Weather => Act::Open(What::Settings(Page::Feeds)),
        Gadget::Music => st.track.as_ref().map_or(Act::None, |t| Act::App(t.app.clone())),
        Gadget::Computer => Act::Toggle(What::Widget(Island::Cpu)),
        Gadget::Limits => Act::Toggle(What::Widget(Island::Ai)),
        Gadget::Screen => Act::Toggle(What::Widget(Island::ScreenTime)),
        Gadget::Sound => Act::Toggle(What::Quick(Quick::Sound)),
        Gadget::World => Act::Toggle(What::Home),
        Gadget::Focus => Act::Toggle(What::Home),
        Gadget::Photo if st.cfg.widgets.photos.is_empty() => Act::AddPhoto,
        Gadget::Photo => Act::NextPhoto,
    };
    ui.spot(all, name(k), 0.0, more).glow = None;
    let a = all.inset(PAD, PAD);
    match k {
        Gadget::Clock => digital(ui, a, e),
        Gadget::Dial => dial(ui, a, e),
        Gadget::Calendar => calendar(ui, a, e),
        Gadget::Weather => weather(ui, a, e),
        Gadget::Music => music(ui, all, e),
        Gadget::Computer => computer(ui, a, e),
        Gadget::Limits => limits(ui, a, e),
        Gadget::Screen => screen(ui, a, e),
        Gadget::Sound => sound(ui, a, e),
        Gadget::World => world(ui, a, e),
        Gadget::Focus => focus(ui, a, e),
        Gadget::Photo => photo(ui, all, e),
    }
}

/// One city: what time it is there, and how far that is from here, in whole days and in seconds.
struct There<'a> {
    city: &'a str,
    now: i64,
    days: i64,
    ahead: i64,
}
fn elsewhere(st: &State) -> Vec<There<'_>> {
    use styled_platform::{tz, util};
    let utc = util::now();
    let here = (util::local_now() - utc + 30).div_euclid(60) * 60;
    let find = |city: &'_ String| Some((styled_core::cities::zone(city)?, tz::ahead(styled_core::cities::zone(city)?, utc)?));
    st.cfg
        .widgets
        .cities
        .iter()
        .filter_map(|city| {
            let ahead = find(city)?.1 - here;
            let now = st.now + ahead;
            Some(There { city, now, days: now.div_euclid(86400) - st.now.div_euclid(86400), ahead })
        })
        .collect()
}
fn day_there(t: &There) -> String {
    let day = match t.days {
        0 => tr("Today"),
        d if d > 0 => tr("Tomorrow"),
        _ => tr("Yesterday"),
    };
    let m = t.ahead / 60;
    match (m, m % 60) {
        (0, _) => day.into(),
        (_, 0) => format!("{day}, {:+} h", m / 60),
        _ => format!("{day}, {}{}:{:02} h", if m < 0 { '-' } else { '+' }, m.abs() / 60, m.abs() % 60),
    }
}
/// A small clock: light by day and dark by night, so that it can be seen who is asleep.
fn little(ui: &Ui, x: f32, y: f32, r: f32, now: i64) {
    let day = (6..19).contains(&(now.rem_euclid(86400) / 3600));
    let (ground, ink) = if day { (styled_core::color::rgb(0xF4F4F6), styled_core::color::rgb(0x1A1A1E)) } else { (styled_core::color::rgb(0x23242B), styled_core::color::rgb(0xF2F2F5)) };
    ui.p.circle(x, y, r, ground);
    ui.p.arc(x, y, r - 0.5, 1.0, 0.0, 1.0, ink.alpha(0.16));
    let at = |turn: f32, far: f32| {
        let (s, k) = (turn * std::f32::consts::TAU).sin_cos();
        (x + s * far, y - k * far)
    };
    for i in 0..12 {
        let t = i as f32 / 12.0;
        ui.p.line(at(t, r * 0.88), at(t, r * if i % 3 == 0 { 0.74 } else { 0.8 }), (r * 0.045).max(1.0), ink.alpha(if i % 3 == 0 { 0.75 } else { 0.35 }));
    }
    let s = now.rem_euclid(86400) as f32;
    for (turn, far, wide) in [(s / 43200.0, 0.46, 0.105), ((s / 3600.0).fract(), 0.7, 0.08)] {
        let wide = (r * wide).max(1.8);
        let to = at(turn, far * r);
        ui.p.line((x, y), to, wide, ink);
        ui.p.circle(to.0, to.1, wide / 2.0, ink);
    }
    ui.p.circle(x, y, (r * 0.09).max(2.2), ui.c.accent);
}
fn world(ui: &mut Ui, mut a: Rect, e: Extent) {
    let (st, c) = (ui.st, ui.c);
    let all = elsewhere(st);
    if all.is_empty() {
        return nothing(ui, a, g::GLOBE, tr("Choose cities in the settings"));
    }
    let time = |t: &There| clock(minutes(t.now), st.h24());
    match e {
        // Two of them, one below the other.
        Extent::Small => {
            let n = all.len().min(2);
            let h = a.h / n as f32;
            for t in &all[..n] {
                let r = a.cut_top(h);
                let d = 44.0;
                little(ui, r.x + d / 2.0, r.cy(), d / 2.0, t.now);
                let q = rect(r.x + d + 9.0, r.y, r.w - d - 9.0, r.h);
                let size = fit(ui, tr_city(t.city), q.w, 12.5, 600);
                ui.text(tr_city(t.city), rect(q.x, q.cy() - 19.0, q.w, 18.0), size, 600, c.text);
                ui.text(&time(t), rect(q.x, q.cy(), q.w, 18.0), 13.0, 400, c.dim);
            }
        }
        Extent::Medium => {
            let n = all.len().min(4);
            for (t, r) in all.iter().zip(a.columns(n, 6.0)) {
                let d = (r.w - 4.0).min(66.0);
                little(ui, r.cx(), r.y + 3.0 + d / 2.0, d / 2.0, t.now);
                let y = r.y + d + 9.0;
                let size = fit(ui, tr_city(t.city), r.w, 12.5, 600);
                ui.center(tr_city(t.city), rect(r.x, y, r.w, 18.0), size, 600, c.text);
                ui.center(&time(t), rect(r.x, y + 17.0, r.w, 17.0), 12.5, 400, c.dim);
            }
        }
        Extent::Large => {
            let n = all.len();
            let h = (a.h / n as f32).min(72.0);
            a.cut_top((a.h - h * n as f32) / 2.0);
            for (i, t) in all.iter().enumerate() {
                let r = a.cut_top(h);
                if i > 0 {
                    ui.p.fill(rect(r.x + 58.0, r.y, r.w - 58.0, 1.0), 0.0, c.line);
                }
                let d = (h - 12.0).min(46.0);
                little(ui, r.x + 23.0, r.cy(), d / 2.0, t.now);
                ui.text(tr_city(t.city), rect(r.x + 58.0, r.cy() - 19.0, r.w - 150.0, 20.0), 14.0, 600, c.text);
                ui.text(&day_there(t), rect(r.x + 58.0, r.cy() + 1.0, r.w - 150.0, 17.0), 12.0, 400, c.dim);
                ui.right(&time(t), rect(r.right() - 110.0, r.y, 110.0, r.h), 22.0, 600, c.text);
            }
        }
    }
}
/// What the city is called in the language of the interface.
pub fn tr_city(s: &str) -> &str {
    styled_core::cities::ALL.iter().find(|c| c.0 == s).map_or(s, |c| tr(c.0))
}

fn focus(ui: &mut Ui, mut a: Rect, e: Extent) {
    let (st, c) = (ui.st, ui.c);
    let mins = st.cfg.home.focus_minutes;
    // How much is left, in words and as a share, and whether it stands still.
    let (left, share, rests) = match &st.timer {
        Some(t) => {
            let l = t.left().as_secs_f32().ceil() as i64;
            (countdown(l), l as f32 / t.total.max(1) as f32, t.paused.is_some())
        }
        None => (countdown(mins * 60), 1.0, false),
    };
    let on = st.timer.is_some();
    let title = if st.pause { tr("Break") } else if st.timer.as_ref().is_none_or(|t| t.focus) { tr("Focus") } else { tr("Timer") };
    let col = if st.pause { c.good } else { c.accent };
    let ring = |ui: &Ui, x: f32, y: f32, r: f32, wide: f32| {
        ui.p.ring(x, y, r - wide / 2.0, wide, if on { share } else { 0.0 }, if rests { col.alpha(0.5) } else { col }, c.track);
    };
    let go = if on { Act::TimerPause } else { Act::Focus };
    let (sign, says) = match (on, rests) {
        (false, _) => (g::PLAY, tr("Start")),
        (_, true) => (g::PLAY, tr("Go on")),
        _ => (g::PAUSE, tr("Pause")),
    };
    // The round buttons: begin or rest, and be done with it.
    let keys = |ui: &mut Ui, x: f32, y: f32, d: f32| {
        let k = rect(x, y, d, d);
        ui.p.circle(k.cx(), k.cy(), d / 2.0, col);
        ui.p.icon(sign, k, d * 0.38, c.on_accent);
        ui.spot(k, says, d / 2.0, go.clone());
        if on {
            let k = rect(x + d + 8.0, y, d, d);
            ui.p.circle(k.cx(), k.cy(), d / 2.0, c.track);
            ui.p.icon(g::CLOSE, k, d * 0.32, c.text);
            ui.spot(k, tr("Stop"), d / 2.0, Act::TimerStop);
        }
    };
    let presets = |ui: &mut Ui, r: Rect| {
        for (m, r) in [15i64, 25, 45, 60].into_iter().zip(r.columns(4, 6.0)) {
            let on = m == mins;
            ui.p.fill(r, r.h / 2.0, if on { col.alpha(0.24) } else { c.card });
            ui.center(&m.to_string(), r, 12.5, 600, if on { c.text } else { c.dim });
            let s = ui.spot(r, &format!("{m} min"), r.h / 2.0, Act::Set(std::rc::Rc::new(move |c| c.home.focus_minutes = m)));
            s.role = Role::Radio(on);
        }
    };
    match e {
        Extent::Small => {
            let r = a.h / 2.0;
            ring(ui, a.cx(), a.cy(), r, 8.0);
            ui.center(&left, rect(a.x, a.cy() - 30.0, a.w, 28.0), 22.0, 600, c.text);
            let k = rect(a.cx() - 16.0, a.cy() + 3.0, 32.0, 32.0);
            ui.p.icon(sign, k, 15.0, c.text);
            ui.spot(k, says, 16.0, go);
        }
        Extent::Medium => {
            let q = a.cut_left(a.h);
            ring(ui, q.cx(), q.cy(), q.w / 2.0, 9.0);
            ui.center(&left, q, 24.0, 600, c.text);
            a.cut_left(18.0);
            ui.text(title, rect(a.x, a.y + 2.0, a.w, 20.0), 14.5, 600, c.text);
            let sub = if on { styled_core::date::span(st.timer.as_ref().map_or(0, |t| t.total)) } else { tr("How many minutes").into() };
            ui.text(&sub, rect(a.x, a.y + 22.0, a.w, 17.0), 12.0, 400, c.dim);
            if !on {
                presets(ui, rect(a.x, a.y + 46.0, a.w, 28.0));
            }
            keys(ui, a.x, a.bottom() - 36.0, 36.0);
        }
        Extent::Large => {
            ui.text(title, a.cut_top(22.0), 15.0, 600, c.text);
            a.cut_top(8.0);
            let q = a.cut_top(190.0);
            ring(ui, q.cx(), q.cy(), 95.0, 12.0);
            ui.center(&left, rect(q.x, q.cy() - 28.0, q.w, 50.0), 42.0, 600, c.text);
            let foot = a.cut_bottom(44.0);
            if on {
                keys(ui, foot.cx() - 48.0, foot.y, 44.0);
            } else {
                keys(ui, foot.cx() - 22.0, foot.y, 44.0);
                a.cut_bottom(10.0);
                presets(ui, a.cut_bottom(30.0));
            }
        }
    }
}

fn photo(ui: &mut Ui, all: Rect, e: Extent) {
    let (st, c) = (ui.st, ui.c);
    let v = &st.cfg.widgets.photos;
    // Widgets of another size show another one.
    let Some(p) = v.get((st.photo + e as usize) % v.len().max(1)) else {
        return nothing(ui, all.inset(PAD, PAD), g::PICTURE, tr("Click to choose a picture"));
    };
    let q = super::radius(st, &What::Card(Gadget::Photo, e), all.h) / st.cfg.look.round().max(0.01);
    match st.icon(&format!("{}{p}", crate::icons::PHOTO)) {
        Some(b) => ui.p.image(&b, all, q, 1.0),
        None => ui.p.icon(g::PICTURE, all, 26.0, c.faint),
    }
}

/// The largest letters up to `most` with which it fits.
fn fit(ui: &Ui, s: &str, w: f32, most: f32, weight: u16) -> f32 {
    let is = ui.p.measure(s, most, weight);
    if is > w { (most * w / is).floor() } else { most }
}
fn day_month(d: Date) -> String {
    format!("{} {}", d.d, month(d.m))
}
/// The time, with AM or PM small behind it.
fn time(ui: &Ui, r: Rect, most: f32) {
    let (st, c) = (ui.st, ui.c);
    let s = st.clock(minutes(st.now));
    let (t, half) = s.split_once(' ').unwrap_or((&s, ""));
    let small = most * 0.32;
    let tail = if half.is_empty() { 0.0 } else { ui.p.measure(half, small, 600) + 6.0 };
    let size = fit(ui, t, r.w - tail, most, 600);
    ui.text(t, r, size, 600, c.text);
    if tail > 0.0 {
        let x = r.x + ui.p.measure(t, size, 600) + 6.0;
        ui.text(half, rect(x, r.cy() + size * 0.34 - small * 0.95, tail + 4.0, small * 1.4), small, 600, c.dim);
    }
}
/// What is next today, or that there is nothing.
fn coming(ui: &Ui, mut a: Rect, most: usize) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let list: Vec<_> = st.agenda(today).into_iter().filter(|e| e.1.max(e.0) >= st.now).collect();
    if list.is_empty() {
        ui.text(tr("Nothing planned"), a.cut_top(20.0), 12.5, 400, c.dim);
        return;
    }
    for (start, end, title, _, own) in list.into_iter().take(most) {
        let mut r = a.cut_top(34.0);
        a.cut_top(4.0);
        let all_day = end - start >= 86400 || minutes(start) == 0 && (own.is_some() || end > start && minutes(end) == 0);
        let when = if all_day { tr("All day").to_string() } else { clock(minutes(start), st.h24()) };
        ui.p.fill(rect(r.x, r.y + 3.0, 3.0, r.h - 6.0), 1.5, c.accent);
        r.cut_left(11.0);
        ui.text(&title, rect(r.x, r.y, r.w, 18.0), 12.5, 600, c.text);
        ui.text(&when, rect(r.x, r.y + 17.0, r.w, 16.0), 11.5, 400, c.dim);
    }
}

fn digital(ui: &mut Ui, mut a: Rect, e: Extent) {
    let (st, c) = (ui.st, ui.c);
    let day = st.today();
    match e {
        Extent::Small => {
            ui.text(&capital(weekday(day.weekday())), a.cut_top(20.0), 13.0, 600, c.accent);
            ui.text(&day_month(day), a.cut_bottom(20.0), 13.0, 400, c.dim);
            time(ui, a, 48.0);
        }
        Extent::Medium => {
            let right = a.cut_right(112.0);
            time(ui, rect(a.x, a.y + 8.0, a.w - 12.0, 74.0), 66.0);
            ui.text(&greeting(st), rect(a.x, a.bottom() - 28.0, a.w - 12.0, 22.0), 13.0, 400, c.dim);
            let mut r = right;
            ui.p.fill(rect(r.x - 6.0, r.y + 6.0, 1.0, r.h - 12.0), 0.0, c.line);
            r.cut_left(8.0);
            ui.text(&capital(weekday(day.weekday())), rect(r.x, r.y + 6.0, r.w, 20.0), 13.0, 600, c.accent);
            ui.text(&day.d.to_string(), rect(r.x, r.y + 28.0, r.w, 48.0), 42.0, 600, c.text);
            ui.text(&capital(month(day.m)), rect(r.x, r.bottom() - 28.0, r.w, 22.0), 13.0, 400, c.dim);
        }
        Extent::Large => {
            ui.text(&greeting(st), a.cut_top(22.0), 14.0, 600, c.accent);
            time(ui, a.cut_top(98.0), 88.0);
            ui.text(&capital(&long_date(day)), a.cut_top(22.0), 14.0, 400, c.dim);
            a.cut_top(12.0);
            ui.p.fill(a.cut_top(1.0), 0.0, c.line);
            a.cut_top(14.0);
            ui.text(tr("Coming up"), a.cut_top(22.0), 12.5, 600, c.dim);
            a.cut_top(2.0);
            coming(ui, a, 2);
        }
    }
}

/// `date`: on the large one there is room for it, and for numbers.
fn face(ui: &Ui, x: f32, y: f32, r: f32, date: Option<&str>) {
    let (st, c) = (ui.st, ui.c);
    let at = |turn: f32, far: f32| {
        let (s, k) = (turn * std::f32::consts::TAU).sin_cos();
        (x + s * far, y - k * far)
    };
    let numbers = date.is_some();
    ui.p.circle(x, y, r, c.card);
    let marks = if r > 60.0 { 60 } else { 12 };
    for i in 0..marks {
        let hour = i * 12 % marks == 0;
        if hour && numbers {
            continue;
        }
        let long = if hour { 0.11 } else { 0.05 };
        let t = i as f32 / marks as f32;
        ui.p.line(at(t, r * 0.93), at(t, r * (0.93 - long)), if hour { (r * 0.028).max(1.6) } else { 1.0 }, if hour { c.dim } else { c.faint });
    }
    if numbers {
        for n in 1..=12 {
            let (cx, cy) = at(n as f32 / 12.0, r * 0.81);
            ui.center(&n.to_string(), rect(cx - 16.0, cy - 12.0, 32.0, 24.0), r * 0.13, 600, if n % 3 == 0 { c.text } else { c.dim });
        }
    }
    if let Some(d) = date {
        // Under the hands, in the upper half when those are below.
        let low = (st.now.rem_euclid(3600) as f32 / 3600.0 - 0.5).abs() < 0.12;
        ui.center(d, rect(x - 60.0, y + if low { -r * 0.42 } else { r * 0.36 } - 10.0, 120.0, 20.0), 13.0, 600, c.accent);
    }
    let secs = st.now.rem_euclid(86400) as f32;
    let hand = |turn: f32, back: f32, far: f32, wide: f32, col: Color| {
        let (from, to) = (at(turn, -back * r), at(turn, far * r));
        ui.p.line(from, to, wide, col);
        // Its ends are round.
        ui.p.circle(from.0, from.1, wide / 2.0, col);
        ui.p.circle(to.0, to.1, wide / 2.0, col);
    };
    hand(secs / 43200.0, 0.0, 0.48, (r * 0.085).max(3.5), c.text);
    hand((secs / 3600.0).fract(), 0.0, 0.74, (r * 0.06).max(2.6), c.text);
    if st.cfg.widgets.seconds {
        hand((secs / 60.0).fract(), 0.16, 0.84, (r * 0.022).max(1.4), c.accent);
    }
    ui.p.circle(x, y, (r * 0.065).max(3.4), c.accent);
}

fn dial(ui: &mut Ui, a: Rect, e: Extent) {
    let (st, c) = (ui.st, ui.c);
    let day = st.today();
    match e {
        Extent::Small => face(ui, a.cx(), a.cy(), a.w / 2.0 + 5.0, None),
        Extent::Medium => {
            let r = a.h / 2.0 + 5.0;
            face(ui, a.x + r - 5.0, a.cy(), r, None);
            let t = rect(a.x + a.h + 26.0, a.y, a.w - a.h - 26.0, a.h);
            ui.text(&capital(weekday(day.weekday())), rect(t.x, t.y + 14.0, t.w, 20.0), 13.0, 600, c.accent);
            time(ui, rect(t.x, t.y + 36.0, t.w, 48.0), 40.0);
            ui.text(&day_month(day), rect(t.x, t.y + 88.0, t.w, 20.0), 13.0, 400, c.dim);
        }
        Extent::Large => face(ui, a.cx(), a.cy(), a.w / 2.0 + 2.0, Some(&capital(&format!("{} {}", weekday_short(day.weekday()), day.d)))),
    }
}

/// The weeks of this month, as large as they fit.
fn weeks(ui: &Ui, mut a: Rect, size: f32) {
    let (st, c) = (ui.st, ui.c);
    let (monday, today) = (st.cfg.general.week_starts_monday, st.today());
    let one = Date::new(today.y, today.m, 1);
    let first = one.week_start(monday);
    let rows = ((one.days() - first.days()) as usize + one.month_len() as usize).div_ceil(7);
    let names = a.cut_top(size * 1.45);
    for (i, r) in names.columns(7, 0.0).into_iter().enumerate() {
        let n: String = weekday_short(first.add(i as i64).weekday()).chars().take(if size > 12.0 { 3 } else { 1 }).collect();
        ui.center(&capital(&n), rect(r.x - 4.0, r.y, r.w + 8.0, r.h), size * 0.85, 600, c.faint);
    }
    let h = (a.h / rows as f32).min(size * 2.5);
    for w in 0..rows {
        for (i, r) in a.cut_top(h).columns(7, 0.0).into_iter().enumerate() {
            let d = first.add((w * 7 + i) as i64);
            if d.m != today.m {
                continue;
            }
            let on = d == today;
            if on {
                let q = r.w.min(h).min(size * 2.2);
                ui.p.fill(r.center(q, q), q * 0.36, c.accent);
            }
            ui.center(&d.d.to_string(), rect(r.x - 4.0, r.y, r.w + 8.0, r.h), size, if on { 600 } else { 400 }, if on { c.on_accent } else { c.text });
            if size > 12.0 && !on && !st.agenda(d).is_empty() {
                ui.p.circle(r.cx(), r.cy() + size * 0.85, 1.6, c.accent);
            }
        }
    }
}
fn calendar(ui: &mut Ui, mut a: Rect, e: Extent) {
    let (st, c) = (ui.st, ui.c);
    let day = st.today();
    let title = capital(month(day.m));
    match e {
        Extent::Small => {
            ui.text(&title, a.cut_top(20.0), 13.0, 600, c.accent);
            weeks(ui, rect(a.x - 4.0, a.y + 2.0, a.w + 8.0, a.h), 10.5);
        }
        Extent::Medium => {
            let mut l = a.cut_left(118.0);
            ui.text(&capital(weekday(day.weekday())), l.cut_top(18.0), 13.0, 600, c.accent);
            ui.text(&day.d.to_string(), l.cut_top(46.0), 38.0, 600, c.text);
            l.cut_top(6.0);
            coming(ui, l, 1);
            a.cut_left(20.0);
            ui.text(&title, a.cut_top(20.0), 13.0, 600, c.text);
            weeks(ui, rect(a.x - 4.0, a.y + 2.0, a.w + 8.0, a.h), 10.5);
        }
        Extent::Large => {
            let mut h = a.cut_top(28.0);
            ui.right(&day.y.to_string(), h.cut_right(60.0), 14.0, 400, c.dim);
            ui.text(&title, h, 18.0, 600, c.text);
            weeks(ui, a.cut_top(184.0), 13.0);
            a.cut_top(8.0);
            coming(ui, a, 2);
        }
    }
}

fn hours(ui: &Ui, a: Rect, n: usize) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    for (r, (h, t, s, _)) in a.columns(n, 0.0).into_iter().zip(w.hours.iter().step_by(2)) {
        ui.center(&st.clock(*h as i64 * 60).replace(":00", ""), rect(r.x - 6.0, r.y, r.w + 12.0, 15.0), 10.8, 400, c.faint);
        ui.p.text(sky_glyph(*s, (6..21).contains(h)), rect(r.x, r.y + 16.0, r.w, 24.0), Ui::style(16.0, 400, c.text, Align::Center));
        ui.center(&degrees(st, *t), rect(r.x, r.y + 41.0, r.w, 17.0), 12.5, 600, c.text);
    }
}
fn weather(ui: &mut Ui, mut a: Rect, e: Extent) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else {
        let known = st.cfg.weather.town.is_some();
        return nothing(ui, a, g::SUN, if known { tr("Asking for the weather…") } else { tr("Choose a town") });
    };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let today = w.days.first().map(|d| format!("↑ {}  ↓ {}", degrees(st, d.2), degrees(st, d.1))).unwrap_or_default();
    let sky = |ui: &Ui, r: Rect, size: f32| ui.p.text(sky_glyph(w.sky, w.day), r, Ui::style(size, 400, c.text, Align::Right));
    if e == Extent::Small {
        let mut h = a.cut_top(20.0);
        sky(ui, h.cut_right(30.0), 19.0);
        ui.text(town, h, 13.0, 600, c.text);
        ui.text(&today, a.cut_bottom(18.0), 12.0, 400, c.dim);
        ui.text(sky_name(w.sky), a.cut_bottom(18.0), 12.5, 600, c.text);
        ui.text(&degrees(st, w.temp), rect(a.x, a.y - 2.0, a.w, a.h), 44.0, 600, c.text);
        return;
    }
    let mut h = a.cut_top(56.0);
    sky(ui, h.cut_right(50.0), 38.0);
    let wide = ui.p.measure(&degrees(st, w.temp), 42.0, 600) + 14.0;
    ui.text(&degrees(st, w.temp), h.cut_left(wide), 42.0, 600, c.text);
    ui.text(town, rect(h.x, h.y + 8.0, h.w, 20.0), 14.0, 600, c.text);
    ui.text(&format!("{}  {today}", sky_name(w.sky)), rect(h.x, h.y + 28.0, h.w, 18.0), 12.0, 400, c.dim);
    a.cut_top(8.0);
    hours(ui, a.cut_top(60.0), 6);
    if e == Extent::Medium {
        return;
    }
    a.cut_top(12.0);
    ui.p.fill(a.cut_top(1.0), 0.0, c.line);
    a.cut_top(8.0);
    let days = &w.days[..w.days.len().min(5)];
    let (lo, hi) = days.iter().fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.1), m.1.max(d.2)));
    for (n, (d, l, h, s)) in days.iter().enumerate() {
        let mut r = a.cut_top(30.0);
        let name = if n == 0 { tr("Today").to_string() } else { capital(weekday(d.weekday())) };
        ui.text(&name, r.cut_left(96.0), 13.0, 400, c.text);
        ui.p.text(sky_glyph(*s, true), r.cut_left(28.0), Ui::style(15.0, 400, c.text, Align::Center));
        ui.right(&degrees(st, *l), r.cut_left(36.0), 12.5, 400, c.dim);
        ui.right(&degrees(st, *h), r.cut_right(34.0), 12.5, 600, c.text);
        let b = rect(r.x + 9.0, r.cy() - 2.5, r.w - 12.0, 5.0);
        let k = (hi - lo).max(1.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill_gradient(rect(b.x + b.w * (l - lo) / k, b.y, (b.w * (h - l) / k).max(5.0), 5.0), 2.5, &[(0.0, c.accent), (1.0, c.warn)], true);
    }
}

fn nothing(ui: &Ui, a: Rect, glyph: char, says: &str) {
    let c = ui.c;
    ui.p.icon(glyph, rect(a.x, a.cy() - 34.0, a.w, 34.0), 26.0, c.faint);
    let h = ui.p.height(says, 12.5, 400, a.w).min(34.0);
    let lines = if h > 20.0 { 2 } else { 1 };
    if lines == 1 {
        ui.center(says, rect(a.x, a.cy() + 8.0, a.w, 20.0), 12.5, 400, c.dim);
    } else {
        ui.para(says, rect(a.x, a.cy() + 8.0, a.w, h), 12.5, c.dim);
    }
}

fn cover(ui: &Ui, r: Rect, q: f32) {
    let (st, c) = (ui.st, ui.c);
    match (&st.cover, &st.track) {
        (Some(k), _) => ui.p.image(&k.1, r, q, 1.0),
        (_, t) => {
            ui.p.fill(r, q, c.track);
            if let Some(t) = t {
                ui.picture(&IconRef::App(t.app.clone()), r.center(r.w * 0.46, r.w * 0.46));
            }
        }
    }
}
/// How far the song is.
fn progress(ui: &Ui, r: Rect, tint: Color, times: bool) {
    let c = ui.c;
    let Some(t) = ui.st.track.as_ref().filter(|t| t.duration > 0.0) else { return };
    let v = (t.now() / t.duration).clamp(0.0, 1.0) as f32;
    let bar = rect(r.x, r.y, r.w, 4.0);
    ui.p.fill(bar, 2.0, c.track);
    ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
    if times {
        let l = rect(r.x, r.y + 8.0, r.w, 16.0);
        ui.text(&countdown(t.now() as i64), l, 11.0, 400, c.dim);
        ui.right(&countdown(t.duration as i64), l, 11.0, 400, c.dim);
    }
}
fn music(ui: &mut Ui, all: Rect, e: Extent) {
    let (st, c) = (ui.st, ui.c);
    let mut a = all.inset(PAD, PAD);
    let Some(t) = &st.track else { return nothing(ui, a, g::HEADPHONES, tr("Nothing playing")) };
    let tint = music_color(st);
    // The colour of the cover, as light that comes from it.
    let q = super::radius(st, &What::Card(Gadget::Music, e), all.h) / st.cfg.look.round().max(0.01);
    ui.p.fill_gradient(all, q, &[(0.0, tint.alpha(0.3)), (1.0, tint.alpha(0.05))], e != Extent::Large);
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    let keys = (t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
    match e {
        Extent::Small => {
            ui.text(artist, a.cut_bottom(17.0), 11.5, 400, c.dim);
            ui.text(&t.title, a.cut_bottom(19.0), 13.0, 600, c.text);
            let pic = rect(a.x, a.y, 78.0, 78.0);
            cover(ui, pic, 13.0);
            let k = rect(a.right() - 36.0, pic.bottom() - 36.0, 36.0, 36.0);
            ui.p.circle(k.cx(), k.cy(), 18.0, c.text);
            let ink = if c.dark { styled_core::color::rgb(0x111114) } else { Color::WHITE };
            ui.p.icon(if t.playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
            ui.spot(k, if t.playing { tr("Pause") } else { tr("Play") }, 18.0, Act::Media(Cmd::Toggle));
        }
        Extent::Medium => {
            cover(ui, a.cut_left(a.h), 14.0);
            a.cut_left(16.0);
            ui.text(&t.title, rect(a.x, a.y + 4.0, a.w, 21.0), 14.5, 600, c.text);
            ui.text(artist, rect(a.x, a.y + 25.0, a.w, 18.0), 12.5, 400, c.dim);
            progress(ui, rect(a.x, a.y + 56.0, a.w, 24.0), tint, true);
            super::home::transport_keys(ui, a.cut_bottom(34.0), t.playing, keys.0, keys.1, keys.2);
        }
        Extent::Large => {
            let pic = a.cut_top(162.0);
            cover(ui, pic.center(162.0, 162.0), 18.0);
            a.cut_top(12.0);
            let center = |ui: &Ui, s: &str, r: Rect, size, weight, col| ui.center(s, r, size, weight, col);
            center(ui, &t.title, a.cut_top(22.0), 15.5, 600, c.text);
            center(ui, artist, a.cut_top(19.0), 12.5, 400, c.dim);
            a.cut_top(10.0);
            progress(ui, a.cut_top(24.0), tint, true);
            super::home::transport_keys(ui, rect(a.x, a.bottom() - 36.0, a.w, 36.0), t.playing, keys.0, keys.1, keys.2);
        }
    }
}

/// What the computer is busy with: glyph, how much of it, in words, its name, and the panel with more.
fn loads(st: &State) -> [(char, f32, String, &'static str, Island); 4] {
    let s = &st.stats;
    let mem = s.mem_used as f32 / s.mem_total.max(1) as f32;
    let disk = s.disks.first().map_or(0.0, |d| 1.0 - d.free as f32 / d.total.max(1) as f32);
    let most = st.traffic.iter().map(|t| t.0 + t.1).fold(256.0 * 1024.0, f32::max);
    [
        (g::CPU, s.cpu, percent(s.cpu), tr("Processor"), Island::Cpu),
        (g::MEMORY, mem, percent(mem), tr("Memory"), Island::Memory),
        (g::DISK, disk, percent(disk), tr("Disk"), Island::Disk),
        (g::NETWORK, (s.down + s.up) as f32 / most, speed(s.down + s.up), tr("Network"), Island::Network),
    ]
}
/// Processor, memory and disk in rings, one inside the other. They begin on the right and go clockwise.
fn nested(ui: &mut Ui, x: f32, y: f32, r: f32, all: &[(char, f32, String, &'static str, Island); 4]) {
    const FROM: f32 = 0.265;
    let st = ui.st;
    let wide = r * 0.235;
    for (i, l) in all.iter().take(3).enumerate() {
        let out = r - i as f32 * r * 0.265;
        let (mid, col) = (out - wide / 2.0, st.ring_colour(i));
        ui.p.slice(x, y, mid, wide, 0.0, 1.0, col.alpha(0.2));
        ui.p.slice(x, y, mid, wide, FROM, FROM + l.1.clamp(0.0, 1.0), col);
        let s = ui.spot(rect(x - out, y - out, out * 2.0, out * 2.0), l.3, out, Act::Toggle(What::Widget(l.4)));
        (s.glow, s.round, s.detail, s.tip) = (None, true, l.2.clone(), Some(format!("{}  {}", l.3, l.2)));
    }
}
fn computer(ui: &mut Ui, mut a: Rect, e: Extent) {
    let (st, c) = (ui.st, ui.c);
    let all = loads(st);
    if e == Extent::Small {
        const LINE: f32 = 18.5;
        let says: Vec<String> = ["CPU", "RAM", "SSD"].iter().zip(&all).map(|(n, l)| format!("{n} {}", l.2)).collect();
        // As wide as the widest they get, so that nothing moves while the numbers change.
        let wide = ui.p.measure("RAM 88%", 14.5, 600);
        let across = a.h - LINE * 3.0 - 7.0;
        let x = a.cx() - wide / 2.0;
        nested(ui, x + across / 2.0, a.y + across / 2.0, across / 2.0, &all);
        for (i, s) in says.iter().enumerate() {
            ui.text(s, rect(x, a.bottom() - LINE * (3 - i) as f32, a.right() - x, LINE), 14.5, 600, c.text);
        }
        return;
    }
    let mut top = a.cut_top(124.0);
    let left = top.cut_left(top.h);
    nested(ui, left.cx(), left.cy(), left.w / 2.0 + 1.0, &all);
    top.cut_left(20.0);
    for (i, l) in all.iter().enumerate() {
        let r = top.cut_top(31.0);
        ui.p.circle(r.x + 4.0, r.cy(), 4.0, st.ring_colour(i));
        ui.right(&l.2, r, 13.0, 600, c.text);
        ui.text(l.3, rect(r.x + 18.0, r.y, r.w - 84.0, r.h), 12.5, 400, c.dim);
        ui.spot(r.inset(-6.0, 1.0), l.3, 9.0, Act::Toggle(What::Widget(l.4))).detail = l.2.clone();
    }
    if e == Extent::Medium {
        return;
    }
    a.cut_top(10.0);
    let most = st.traffic.iter().map(|t| t.0.max(t.1)).fold(64.0 * 1024.0, f32::max);
    let past = |v: Vec<f32>| -> Vec<f32> { std::iter::repeat_n(0.0, 60usize.saturating_sub(v.len())).chain(v).collect() };
    let cpu = past(st.cpu.iter().copied().collect());
    let down = past(st.traffic.iter().map(|t| t.0 / most).collect());
    let up = past(st.traffic.iter().map(|t| t.1 / most).collect());
    let mem = format!("{} / {}", bytes(st.stats.mem_used), bytes(st.stats.mem_total));
    let flow = format!("↓ {}   ↑ {}", speed(st.stats.down), speed(st.stats.up));
    let h = (a.h - 10.0) / 2.0;
    for (name, says, lines) in [(tr("Processor"), mem, vec![(cpu, st.ring_colour(0))]), (tr("Network"), flow, vec![(down, st.ring_colour(3)), (up, c.faint)])] {
        let r = a.cut_top(h);
        a.cut_top(10.0);
        ui.card(r);
        let q = r.inset(12.0, 7.0);
        let top = rect(q.x, q.y, q.w, 17.0);
        ui.text(name, top, 11.5, 600, c.dim);
        ui.right(&if name == tr("Processor") { format!("{} {says}", tr("Memory")) } else { says }, top, 11.5, 400, c.dim);
        for (i, (v, col)) in lines.iter().enumerate() {
            ui.p.chart(rect(q.x, q.y + 21.0, q.w, q.h - 23.0), v, 1.8, *col, i == 0);
        }
    }
}

/// A tall bar for the volume, and next to it what it plays through and silence.
fn sound(ui: &mut Ui, mut a: Rect, e: Extent) {
    let (st, c) = (ui.st, ui.c);
    let (lit, ink) = if c.dark { (Color::WHITE, styled_core::color::rgb(0x101014)) } else { (c.text, Color::WHITE) };
    let mut top = a.cut_top(124.0);
    let mut keys = top.cut_left(124.0);
    let bar = keys.cut_left(57.0);
    keys.cut_left(10.0);
    let v = if st.sound.muted { 0.0 } else { st.sound.volume.clamp(0.0, 1.0) };
    let q = bar.w / 2.0 - 0.1;
    ui.p.fill(bar, q, c.track);
    let h = bar.w + (bar.h - bar.w) * v;
    ui.p.fill(rect(bar.x, bar.bottom() - h, bar.w, h), q, lit);
    ui.p.icon(volume_glyph(st), rect(bar.x, bar.bottom() - bar.w, bar.w, bar.w), 20.0, ink);
    let s = ui.spot(bar, tr("Volume"), q, Act::Slide(Slide::Volume));
    (s.role, s.glow, s.value) = (Role::Slider, None, v);
    let on = st.sound.devices.iter().find(|d| d.id == st.sound.device);
    let through = on.map_or(String::new(), |d| d.name.clone());
    let rows = [
        (g::HEADPHONES, on.is_some_and(|d| d.headphones), tr("Play through"), through.clone(), Act::Toggle(What::Quick(Quick::Sound))),
        (g::MUTE, st.sound.muted, if st.sound.muted { tr("Unmute") } else { tr("Mute") }, String::new(), Act::Mute),
    ];
    for (i, (glyph, on, label, detail, act)) in rows.into_iter().enumerate() {
        let r = rect(keys.x, keys.y + i as f32 * 67.0, 57.0, 57.0);
        ui.p.fill(r, q, if on { lit } else { c.track });
        ui.p.icon(glyph, r, 21.0, if on { ink } else { c.text });
        let tip = if detail.is_empty() { label.to_string() } else { detail.clone() };
        let s = ui.spot(r, label, q, act);
        (s.detail, s.tip) = (detail, Some(tip));
        if i == 1 {
            s.role = Role::Toggle(on);
        }
    }
    if e == Extent::Small {
        return;
    }
    top.cut_left(18.0);
    ui.text(tr("Volume"), top.cut_top(18.0), 12.5, 400, c.dim);
    ui.text(&if st.sound.muted { tr("Muted").to_string() } else { percent(v) }, top.cut_top(32.0), 24.0, 600, c.text);
    top.cut_top(6.0);
    // The one in use is always among them.
    let mut list: Vec<_> = st.sound.devices.iter().collect();
    list.sort_by_key(|d| d.id != st.sound.device);
    for d in list.into_iter().take(2) {
        let r = top.cut_top(34.0).inset(0.0, 1.5);
        super::quick::choice(ui, r, &d.name, d.id == st.sound.device, Act::Output(d.id.clone()));
    }
    if e == Extent::Large {
        a.cut_top(14.0);
        ui.text(tr("Apps"), a.cut_top(22.0), 12.5, 600, c.dim);
        super::quick::sessions(ui, a, 2);
    }
}

fn plan_ring(ui: &Ui, x: f32, y: f32, r: f32, p: &Plan) {
    let (st, c) = (ui.st, ui.c);
    let now = utc(st);
    let Some(w) = p.main(st.cfg.ai.number, now) else {
        ui.p.ring(x, y, r, r * 0.19, 0.0, c.accent, c.track);
        return ui.center("–", rect(x - r, y - r, r * 2.0, r * 2.0), r * 0.5, 600, c.faint);
    };
    let v = w.used / 100.0;
    ui.p.ring(x, y, r, r * 0.19, st.cfg.ai.shown(v).clamp(0.0, 1.0), load_color(&c, v), load_track(&c, v));
    ui.center(&percent(st.cfg.ai.shown(v)), rect(x - r, y - r, r * 2.0, r * 2.0), r * 0.46, 600, c.text);
}
fn limits(ui: &mut Ui, mut a: Rect, e: Extent) {
    let (st, c) = (ui.st, ui.c);
    let now = utc(st);
    let all: Vec<&Plan> = plans(st).collect();
    let Some(first) = all.first() else { return nothing(ui, a, g::BOLT, tr("No numbers yet")) };
    match e {
        Extent::Small => {
            ui.text(&first.name, a.cut_top(19.0), 13.0, 600, c.text);
            let says = first.main(st.cfg.ai.number, now).map_or(String::new(), |w| window_name(&w));
            ui.center(&says, a.cut_bottom(17.0), 11.5, 400, c.dim);
            plan_ring(ui, a.cx(), a.cy() + 1.0, 37.0, first);
        }
        Extent::Medium => {
            let n = all.len().min(3);
            for (r, p) in a.columns(n, 0.0).into_iter().zip(&all) {
                plan_ring(ui, r.cx(), r.y + 44.0, 38.0, p);
                ui.center(&p.name, rect(r.x, r.y + 88.0, r.w, 18.0), 13.0, 600, c.text);
                let says = p.main(st.cfg.ai.number, now).map_or(waiting(st, &p.id).to_string(), |w| match w.resets_at - now {
                    left if w.resets_at > 0 && left > 0 => format!("{} {}", tr("resets in"), span(left)),
                    _ => window_name(&w),
                });
                ui.center(&says, rect(r.x + 2.0, r.y + 106.0, r.w - 4.0, 16.0), 11.5, 400, c.dim);
            }
        }
        Extent::Large => {
            ui.text(tr("AI limits"), a.cut_top(24.0), 14.0, 600, c.text);
            a.cut_top(4.0);
            for p in all {
                if a.h < 26.0 + 36.0 {
                    break;
                }
                ui.text(&p.name, a.cut_top(24.0), 13.0, 600, c.accent);
                if p.windows.is_empty() {
                    ui.text(waiting(st, &p.id), a.cut_top(22.0), 12.0, 400, c.dim);
                }
                for w in p.windows.iter().take(((a.h + 6.0) / 36.0) as usize) {
                    let w = w.current(now);
                    let v = w.used / 100.0;
                    let r = a.cut_top(36.0);
                    let top = rect(r.x, r.y, r.w, 19.0);
                    ui.right(&limit(&st.cfg.ai, w.used), top, 12.0, 600, if v > 0.8 { load_color(&c, v) } else { c.text });
                    ui.text(&window_name(&w), rect(top.x, top.y, top.w - 90.0, top.h), 12.0, 400, c.dim);
                    let bar = rect(r.x, r.y + 22.0, r.w, 6.0);
                    ui.p.fill(bar, 3.0, load_track(&c, v));
                    let shown = st.cfg.ai.shown(v).min(1.0);
                    if shown > 0.0 {
                        ui.p.fill(rect(bar.x, bar.y, (bar.w * shown).max(6.0), 6.0), 3.0, load_color(&c, v));
                    }
                }
                a.cut_top(8.0);
            }
        }
    }
}

fn week(ui: &Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let first = today.week_start(st.cfg.general.week_starts_monday);
    let most = (0..7).map(|i| st.screen.total(first.add(i))).max().unwrap_or(0).max(3600) as f32;
    for (i, r) in a.columns(7, 6.0).into_iter().enumerate() {
        let d = first.add(i as i64);
        let v = st.screen.total(d) as f32 / most;
        let bar = rect(r.x, r.y, r.w, r.h - 18.0);
        let q = (r.w / 2.0).min(6.0);
        ui.p.fill(bar, q, c.card);
        if v > 0.0 {
            let h = (bar.h * v).max(q * 2.0);
            ui.p.fill(rect(bar.x, bar.bottom() - h, bar.w, h), q, if d == today { c.accent } else { c.accent.alpha(0.38) });
        }
        let n: String = weekday_short(d.weekday()).chars().take(if r.w > 26.0 { 3 } else { 1 }).collect();
        ui.center(&capital(&n), rect(r.x - 4.0, r.bottom() - 15.0, r.w + 8.0, 15.0), 10.5, if d == today { 600 } else { 400 }, if d == today { c.text } else { c.faint });
    }
}
fn screen(ui: &mut Ui, mut a: Rect, e: Extent) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let total = span(st.screen.total(today));
    let icons = |ui: &Ui, a: Rect, n: usize| {
        for (i, (id, _)) in st.screen.top(today, n).into_iter().enumerate() {
            ui.picture(&IconRef::App(id), rect(a.x + i as f32 * 32.0, a.y, 24.0, 24.0));
        }
    };
    match e {
        Extent::Small => {
            ui.text(tr("Screen time"), a.cut_top(20.0), 13.0, 600, c.accent);
            icons(ui, a.cut_bottom(26.0), 4);
            let size = fit(ui, &total, a.w, 28.0, 600);
            ui.text(&total, a, size, 600, c.text);
        }
        Extent::Medium => {
            let mut l = a.cut_left(116.0);
            ui.text(tr("Screen time"), l.cut_top(20.0), 13.0, 600, c.accent);
            icons(ui, l.cut_bottom(26.0), 3);
            let size = fit(ui, &total, l.w, 26.0, 600);
            ui.text(&total, l, size, 600, c.text);
            a.cut_left(16.0);
            week(ui, a);
        }
        Extent::Large => {
            ui.text(tr("Screen time"), a.cut_top(20.0), 13.0, 600, c.accent);
            ui.text(&total, a.cut_top(40.0), 30.0, 600, c.text);
            a.cut_top(8.0);
            week(ui, a.cut_top(112.0));
            a.cut_top(10.0);
            for (id, s) in st.screen.top(today, 3) {
                let mut r = a.cut_top(34.0);
                ui.picture(&IconRef::App(id.clone()), r.cut_left(24.0).center(22.0, 22.0));
                r.cut_left(10.0);
                ui.right(&span(s), r.cut_right(80.0), 12.5, 600, c.text);
                ui.text(&st.app_name(&id), r, 13.0, 400, c.text);
            }
        }
    }
}
