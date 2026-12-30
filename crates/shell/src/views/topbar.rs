//! The second bar, at the top: what is in front on the left, how things are on the right. The middle is for the island.
use super::bar::{self, battery_glyph, degrees, net_glyph, sky_glyph, volume_glyph};
use crate::state::*;
use crate::ui::*;
use styled_core::color::Color;
use styled_core::config::{FpsLook, Island, Piece};
use styled_core::date::minutes;
use styled_core::i18n::{long_date, tr, weekday_short};
use styled_core::{rect, Rect};

/// Its height in units of its own; they grow with it.
pub const H: f32 = 32.0;
/// The sprite of the mark, and its place: the mark fills 16 of it.
const MARK: &str = "mark:";
const MARK_W: f32 = 80.0 / 3.0;

/// What is still free on the right and on the left of the middle.
type Sides = [Rect; 2];

/// How much of the middle belongs to the island, to each side.
fn middle(st: &State) -> f32 {
    let i = &st.cfg.island;
    // A song needs more room.
    let half = if st.isle().is_some_and(|i| i.music) { 190.0 } else { 130.0 };
    if i.on { half * i.width.max(1.0) * i.size * H / st.cfg.top.height } else { 6.0 }
}

pub fn draw(ui: &mut Ui) {
    let st = ui.st;
    let a = ui.p.area().inset(8.0, 0.0);
    let room = (a.w / 2.0 - middle(st)).max(40.0);
    let mut left = rect(a.x, a.y, room, a.h);
    // The mark, with the menu of the system behind it.
    let start = left.cut_left(34.0);
    // Its panes change places while the menu is open, like those of Start.
    let col = if ui.c.dark { Color::WHITE } else { ui.c.text };
    ui.out.sprites.push(Sprite { key: MARK.into(), r: start.center(MARK_W, MARK_W), draw: Drawn::Clear(col), magnify: false, over: 0.0 });
    let s = ui.spot(start.inset(0.0, 3.0), styled_core::APP, 9.0, Act::Open(What::Menu(Menu::Mark)));
    s.alt = Act::Open(What::Menu(Menu::Start));
    s.pic = Some(MARK.into());
    left.cut_left(4.0);
    let mut sides = [rect(a.right() - room, a.y, room, a.h), left];
    // From the right to the left, and what has no room there goes to the other side of the middle.
    for p in Piece::ALL.into_iter().rev().filter(|p| st.cfg.on_top(*p)) {
        if let Some(i) = p.island().filter(|i| *i != Island::Notifications) {
            let w = bar::width(st, ui.p.shared(), ui.ctx, i, H);
            if let Some(r) = take(&mut sides, w).filter(|r| r.w > 0.0) {
                bar::inline(ui, i, r);
            }
            continue;
        }
        match p {
            Piece::Clock => clock(ui, &mut sides),
            Piece::Notifications => bell(ui, &mut sides),
            Piece::Weather => weather(ui, &mut sides),
            // Network, sound and battery are one button, drawn with the first of them that is there.
            Piece::Battery | Piece::Sound | Piece::Wifi => {
                let on = [Piece::Battery, Piece::Sound, Piece::Wifi].into_iter().find(|q| st.cfg.on_top(*q));
                if on == Some(p) {
                    quick(ui, &mut sides);
                }
            }
            _ => {}
        }
    }
    frames(ui, &mut sides);
    if st.cfg.on_top(Piece::App) {
        front(ui, sides[1]);
    }
}
fn clock(ui: &mut Ui, a: &mut Sides) {
    let (st, c) = (ui.st, ui.c);
    let day = st.today();
    let clock = st.clock(minutes(st.now));
    let date = format!("{} {}", weekday_short(day.weekday()), day.d);
    let (dw, cw) = (ui.p.measure(&date, 12.5, 400), ui.p.measure(&clock, 13.0, 600));
    let Some(r) = part(ui, a, dw + 7.0 + cw, tr("Home"), format!("{}, {clock}", long_date(day)), Act::Toggle(What::Home)) else { return };
    ui.text(&date, rect(r.x, r.y, dw + 4.0, r.h), 12.5, 400, c.dim);
    ui.text(&clock, rect(r.x + dw + 7.0, r.y, cw + 4.0, r.h), 13.0, 600, c.text);
}
fn bell(ui: &mut Ui, a: &mut Sides) {
    let (st, c) = (ui.st, ui.c);
    let quiet = st.cfg.alerts.do_not_disturb;
    let n = if quiet { 0 } else { st.unread() };
    let count = if n > 0 { n.min(99).to_string() } else { String::new() };
    let w = if n > 0 { ui.p.measure(&count, 12.0, 600) + 5.0 } else { 0.0 };
    let says = if quiet { tr("Do not disturb").into() } else { count.clone() };
    let Some(r) = part(ui, a, 15.0 + w, tr("Notifications"), says, Act::Toggle(What::Widget(Island::Notifications))) else { return };
    if let Some(s) = ui.out.spots.last_mut() {
        s.alt = Act::Open(What::Menu(Menu::Notes));
    }
    ui.p.icon(g::BELL, rect(r.x, r.y, 15.0, r.h), 14.0, if n > 0 { c.text } else { c.dim });
    if quiet {
        ui.p.line((r.x + 0.5, r.cy() - 7.0), (r.x + 14.5, r.cy() + 7.0), 1.6, c.text);
    }
    ui.text(&count, rect(r.x + 20.0, r.y, w + 4.0, r.h), 12.0, 600, c.text);
}
fn quick(ui: &mut Ui, a: &mut Sides) {
    let (st, c) = (ui.st, ui.c);
    let mut signs: Vec<(char, f32, Color)> = vec![];
    // Who listens and looks is said once: here, unless the other bar has such a button too.
    if bar::quick_here(st) == [false; 3] {
        let used = [(&st.in_use.microphone, g::MIC, c.warn), (&st.in_use.camera, g::CAMERA, c.good)];
        signs.extend(used.into_iter().filter(|u| !u.0.is_empty()).map(|u| (u.1, 13.0, u.2)));
    }
    if st.cfg.on_top(Piece::Wifi) {
        signs.push((net_glyph(st), 14.0, if st.net.online { c.text } else { c.dim }));
    }
    if st.cfg.on_top(Piece::Sound) {
        signs.push((volume_glyph(st), 14.0, if st.sound.muted { c.dim } else { c.text }));
    }
    let level = st.battery.as_ref().filter(|_| st.cfg.on_top(Piece::Battery));
    if let Some(b) = level {
        signs.push((battery_glyph(b), 16.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text }));
    }
    if signs.is_empty() {
        return;
    }
    let says = level.map_or(String::new(), |b| format!("{}%", b.percent));
    let tw = if says.is_empty() { 0.0 } else { ui.p.measure(&says, 12.0, 400) + 4.0 };
    let w = signs.iter().map(|s| s.1 + 1.0).sum::<f32>() + 8.0 * (signs.len() - 1) as f32 + tw;
    let Some(mut r) = part(ui, a, w, tr("Quick settings"), bar::percent(st.sound.volume), Act::Toggle(What::Quick(Quick::Main))) else { return };
    for (glyph, size, col) in signs {
        ui.p.icon(glyph, r.cut_left(size + 1.0), size, col);
        r.cut_left(8.0);
    }
    if !says.is_empty() {
        ui.text(&says, rect(r.x - 4.0, r.y, tw + 4.0, r.h), 12.0, 400, c.dim);
    }
}
/// How smoothly the game runs.
fn frames(ui: &mut Ui, a: &mut Sides) {
    let (st, c) = (ui.st, ui.c);
    let Some(now) = st.fps.last().filter(|_| st.cfg.top.frames) else { return };
    let says = format!("{now:.0}");
    // The same room for every number of its length, or everything beside it would tremble.
    let (nw, uw) = (ui.p.measure(&"0".repeat(says.len().max(2)), 13.0, 600), ui.p.measure("FPS", 10.5, 600));
    let look = st.cfg.top.fps;
    let lead = match look {
        FpsLook::Plain => 0.0,
        FpsLook::Colour => 13.0,
        FpsLook::Curve => 42.0,
    };
    let col = if *now >= 55.0 { c.good } else if *now >= 30.0 { c.warn } else { c.bad };
    let Some(r) = part(ui, a, lead + nw + 4.0 + uw, "FPS", says.clone(), Act::Open(What::Menu(Menu::Bar))) else { return };
    match look {
        FpsLook::Plain => {}
        FpsLook::Colour => ui.p.circle(r.x + 3.5, r.cy(), 3.5, col),
        FpsLook::Curve => {
            let (w, h) = (36.0, 13.0);
            let (least, most) = st.fps.iter().fold((f32::MAX, 1.0f32), |a, b| (a.0.min(*b), a.1.max(*b)));
            // A little up and down is no mountain.
            let (mid, span) = ((least + most) / 2.0, (most - least).max(most * 0.35));
            let n = st.fps.len().max(2) - 1;
            let v: Vec<_> = st.fps.iter().enumerate().map(|(i, f)| (r.x + w * i as f32 / n as f32, r.cy() - h * (f - mid) / span)).collect();
            ui.p.along(&v, 1.6, col);
        }
    }
    ui.text(&says, rect(r.x + lead, r.y, nw + 4.0, r.h), 13.0, 600, if look == FpsLook::Colour { col } else { c.text });
    ui.text("FPS", rect(r.x + lead + nw + 4.0, r.y + 1.0, uw + 4.0, r.h), 10.5, 600, c.dim);
}
fn weather(ui: &mut Ui, a: &mut Sides) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    let says = degrees(st, w.temp);
    let tw = ui.p.measure(&says, 12.5, 600);
    let Some(r) = part(ui, a, 20.0 + tw, tr("Weather"), says.clone(), Act::Toggle(What::Weather)) else { return };
    ui.text(sky_glyph(w.sky, w.day), rect(r.x, r.y, 18.0, r.h), 13.0, 400, c.text);
    ui.text(&says, rect(r.x + 20.0, r.y, tw + 4.0, r.h), 12.5, 600, c.text);
}
/// The app in front and what its window says.
fn front(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(front) = st.wins.iter().find(|w| w.hwnd == st.active) else { return };
    let name = st.owner.get(&front.hwnd).map_or(String::new(), |id| st.app_name(id));
    // Half a letter of it says nothing.
    if a.w < 40.0 {
        return;
    }
    let w = ui.p.measure(&name, 13.0, 600) + 3.0;
    ui.text(&name, a.cut_left(w.min(a.w)), 13.0, 600, c.text);
    a.cut_left(9.0);
    // Many a title is only the name again.
    if a.w > 60.0 && front.title != name {
        ui.text(&front.title, a, 12.5, 400, c.dim);
    }
}
/// Room for something `w` wide, on the right if there is any, or else on the other side of the middle.
fn take(a: &mut Sides, w: f32) -> Option<Rect> {
    Some(a.iter_mut().find(|r| r.w >= w)?.cut_right(w))
}
/// The next part from the right, `w` wide inside. Returns where to draw it.
fn part(ui: &mut Ui, a: &mut Sides, w: f32, label: &str, detail: String, act: Act) -> Option<Rect> {
    let r = take(a, w + 20.0)?;
    let r = rect(r.x + 2.0, r.y, r.w - 2.0, r.h);
    let s = ui.spot(r.inset(0.0, 3.0), label, 9.0, act);
    (s.detail, s.alt) = (detail, Act::Open(What::Menu(Menu::Bar)));
    Some(r.inset(9.0, 0.0))
}