//! Putting windows side by side: the layouts offered while one is dragged, and sets of windows that are opened together.
use crate::app::{App, Tick};
use crate::state::*;
use crate::views::{self, topic};
use styled_core::i18n::tr;
use styled_core::zones::{self, Member, Set, Windows};
use styled_core::Rect;
use styled_platform::{apps, snapbar, util, wins};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// How close to the top the pointer calls the panel, and how far from the panel it sends it away again.
const CALL: f32 = 44.0;
const LEAVE: f32 = 46.0;
/// So long a program has to open its window.
const COMING: Duration = Duration::from_secs(25);

/// A window that somebody is dragging.
pub struct Drag {
    win: isize,
    was: Rect,
    filled: bool,
    /// It is really moved, and not made larger or smaller.
    moves: bool,
    /// Only then are the layouts offered. Otherwise it is about the hand in place of the arrow.
    panel: bool,
    /// When the button was found released.
    released: Option<Instant>,
}
/// Windows of a set that are still to come.
pub struct Coming {
    left: Vec<Member>,
    known: Vec<isize>,
    until: Instant,
}

/// Automatic checks may take a real window of their own.
fn tried() -> bool {
    std::env::var("STYLED_TEST").is_ok_and(|v| v == "zones")
}
pub fn held() -> bool {
    [VK_LBUTTON, VK_RBUTTON].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

impl Drag {
    /// On its way, with the button still down.
    pub fn goes(&self) -> bool {
        self.moves && self.released.is_none()
    }
}

impl App {
    fn offers(&self) -> bool {
        self.st.cfg.windows.panel && (!self.run.hands_off || tried())
    }
    /// Somebody has taken hold of a window.
    pub fn drag_starts(&mut self, h: isize) {
        self.drag = None;
        // The arrow keys move windows too, but there is no pointer to choose with.
        let panel = self.offers() && wins::stretches(h);
        let hand = self.st.cfg.cursor.on && (!self.run.hands_off || std::env::var("STYLED_TEST").is_ok_and(|v| v == "cursors"));
        if !panel && !hand || self.game || !held() || wins::fullscreen(h).is_some() && !wins::maximized(h) {
            return;
        }
        let Some((was, filled)) = wins::frame(h) else { return };
        if panel {
            self.forget_seats(h, was);
        }
        // An earlier press does not count.
        util::pressed(VK_ESCAPE);
        self.drag = Some(Drag { win: h, was, filled, moves: false, panel, released: None });
        self.after(Tick::Drag, 30);
    }
    /// While it is on its way: is the panel wanted, and what does the pointer choose there?
    pub fn follow_drag(&mut self) {
        let Some(d) = &mut self.drag else { return };
        if !d.moves {
            d.moves = wins::frame(d.win).is_some_and(|(now, full)| !full && zones::moved(d.was, now, d.filled));
        }
        d.released = if held() { None } else { d.released.or(Some(Instant::now())) };
        // Whoever moved it says that it is over. This is for the one who does not.
        let over = d.released.is_some_and(|t| t.elapsed() > Duration::from_secs(1)) || !wins::exists(d.win);
        let (win, moves) = (d.win, d.moves && d.panel);
        if over || util::pressed(VK_ESCAPE) {
            return self.forget_drag();
        }
        let (x, y) = util::cursor();
        let id = util::monitor_at(x, y);
        let mut close = false;
        let zone = self.screens.iter().find(|s| s.m.id == id).filter(|_| moves).and_then(|s| {
            let (px, py) = s.point(x - s.m.x, y - s.m.y);
            let r = s.zones_at(&self.st);
            let shown = self.st.zone.as_ref().is_some_and(|z| z.monitor == id);
            close = py < r.bottom() + 260.0;
            // The same thing of Windows would lie on top of it.
            snapbar::hide((s.m.x, s.m.y, s.m.w, s.m.h));
            let near = if shown { px > r.x - 3.0 * LEAVE && px < r.right() + 3.0 * LEAVE && py < r.bottom() + LEAVE } else { py < CALL.max(r.bottom() - 20.0) && px > r.x && px < r.right() };
            if !near {
                return None;
            }
            let at = views::zones::hit(s.ctx, px - r.x, py - r.y);
            // The same part again leads to the same place.
            if let Some(z) = self.st.zone.as_ref().filter(|z| shown && z.at == at) {
                return Some(z.clone());
            }
            let to = at.and_then(|(l, n)| {
                let work = self.room(id)?;
                let part = zones::turned(zones::LAYOUTS[l][n], s.ctx.h > s.ctx.w);
                wins::way_to(win, id, zones::place(work, part, self.gap(s.scale)), false)
            });
            Some(Zone { monitor: id, at, to })
        });
        if zone != self.st.zone {
            let open = zone.is_some() != self.st.zone.is_some();
            self.st.zone = zone;
            self.dirty |= if open { topic::VIEW } else { topic::PICK };
            self.aside();
        }
        self.after(Tick::Drag, if close || self.st.zone.is_some() { 15 } else { 50 });
    }
    fn gap(&self, scale: f32) -> f32 {
        if self.st.cfg.windows.gap { (zones::GAP * scale).round() } else { 0.0 }
    }
    fn forget_drag(&mut self) {
        self.drag = None;
        self.cancel(Tick::Drag);
        if self.st.zone.take().is_some() {
            self.dirty |= topic::VIEW;
        }
    }
    /// It was let go. Windows has put it where the pointer left it, and now it goes to its part.
    pub fn drag_ends(&mut self, h: isize) {
        if self.drag.as_ref().is_some_and(|d| d.win == h) {
            // The pointer may have gone on since the last look.
            self.follow_drag();
            let to = self.st.zone.as_ref().and_then(|z| z.to);
            let moved = self.drag.as_ref().is_some_and(|d| d.moves && d.panel);
            self.forget_drag();
            // Pulled out of a split and left somewhere: that split is over.
            if to.is_none() && moved && self.seated.iter().any(|s| s.0 == h) {
                self.seated.clear();
            }
            if let Some(to) = to {
                self.put_window(h, to);
                self.clear_beside(h, to);
            }
        }
    }
    /// Windows that were put side by side belong together as long as they are in view. `was`: where the one that is
    /// dragged lay, in front of all.
    fn forget_seats(&mut self, h: isize, was: Rect) {
        self.windows();
        let mut above = vec![was];
        for w in self.st.wins.iter().filter(|w| w.hwnd != h) {
            let Some(r) = wins::seen(w.hwnd).filter(|_| !w.minimized) else {
                self.seated.retain(|s| s.0 != w.hwnd);
                continue;
            };
            if zones::hidden(r, &above) {
                self.seated.retain(|s| s.0 != w.hwnd);
            }
            above.push(r);
        }
    }
    /// What to put beside it is for the user to choose, so what happens to be open there goes down.
    fn clear_beside(&mut self, h: isize, to: wins::Landing) {
        if !self.st.cfg.windows.clear || !self.seated.iter().any(|s| s.0 == h) {
            return;
        }
        self.windows();
        // On a part that is taken a new split begins.
        let others: Vec<Rect> = self.seated.iter().filter(|s| s.0 != h).map(|s| s.1).collect();
        if zones::taken(to.seen, &others) {
            self.seated.retain(|s| s.0 == h);
        }
        for w in self.st.wins.iter().filter(|w| w.hwnd != h && !w.minimized && w.monitor == to.monitor) {
            // Checks leave the windows of the user alone.
            if tried() && !w.title.starts_with("Styled drag test") {
                continue;
            }
            let seat = self.seated.iter().find(|s| s.0 == w.hwnd).map(|s| s.1);
            if wins::seen(w.hwnd).is_some_and(|r| zones::in_the_way(to.seen, r, seat)) {
                wins::minimize(w.hwnd);
            }
        }
    }
    fn put_window(&mut self, h: isize, to: wins::Landing) {
        if wins::move_to(h, &to) {
            self.seated.retain(|s| s.0 != h && wins::exists(s.0));
            self.seated.push((h, to.seen));
            self.putting.retain(|p| p.0 != h);
            self.putting.push((h, to, 2));
            self.after(Tick::Settle, 220);
            self.after(Tick::Windows, 250);
        } else {
            self.say(tr("This window stays where it is"), tr("It runs as administrator, so Windows does not let others move it."));
        }
    }
    /// Some windows have other edges than most, or find a size of their own while they open. They are told again.
    pub fn settle_windows(&mut self) {
        let off = |a: Rect, b: Rect| [a.x - b.x, a.y - b.y, a.right() - b.right(), a.bottom() - b.bottom()].iter().any(|d| d.abs() > 1.5);
        let mut left = vec![];
        for (h, to, times) in std::mem::take(&mut self.putting) {
            if to.maximized() || !wins::seen(h).is_some_and(|s| off(s, to.seen)) {
                continue;
            }
            if let Some(again) = wins::way_to(h, to.monitor, to.seen, false) {
                wins::move_to(h, &again);
                if times > 1 {
                    left.push((h, again, times - 1));
                }
            }
        }
        self.putting = left;
        if !self.putting.is_empty() {
            self.after(Tick::Settle, 500);
        }
    }

    /// The windows that can be seen now, as a set. One that lies wholly under another is not meant.
    pub fn windows_now(&mut self) -> Vec<Member> {
        self.windows();
        let mut above: Vec<Rect> = vec![];
        let mut out = vec![];
        for w in self.st.wins.iter().filter(|w| !w.minimized) {
            let (Some(r), Some(work), Some(app)) = (wins::seen(w.hwnd), self.room(w.monitor), self.st.owner.get(&w.hwnd)) else { continue };
            let hidden = above.iter().any(|a| a.x <= r.x + 4.0 && a.y <= r.y + 4.0 && a.right() >= r.right() - 4.0 && a.bottom() >= r.bottom() - 4.0);
            above.push(r);
            if hidden || app.is_empty() || out.len() >= Windows::WINDOWS {
                continue;
            }
            let screen = self.screens.iter().find(|s| s.m.id == w.monitor).map(|s| s.m.name.clone()).unwrap_or_default();
            out.push(Member { app: app.clone(), screen, part: zones::part_of(work, r), maximized: wins::maximized(w.hwnd) });
        }
        out
    }
    /// Keep them under the name in the field, or under those of the apps.
    pub fn keep_set(&mut self) {
        let windows = self.windows_now();
        if windows.is_empty() {
            return self.say(tr("No windows"), tr("Open the windows that belong together first"));
        }
        let mut names: Vec<String> = windows.iter().map(|m| self.st.app_name(&m.app)).collect();
        let mut seen = std::collections::HashSet::new();
        names.retain(|n| seen.insert(n.clone()));
        names.truncate(3);
        let typed = self.st.draft(Field::Layout).trim().to_string();
        let name = if typed.is_empty() { names.join(" + ") } else { typed };
        if self.st.cfg.windows.sets.len() >= Windows::MOST && !self.st.cfg.windows.sets.iter().any(|s| s.name == name) {
            return self.say(tr("There is no room for more."), "");
        }
        self.st.drafts.remove(&Field::Layout);
        self.set_field(None);
        self.set(|c| c.windows.keep(Set { name, windows }));
    }
    /// Bring all windows of a set to their places, and start what is missing.
    pub fn open_set(&mut self, name: &str) {
        let Some(set) = self.st.cfg.windows.sets.iter().find(|s| s.name == name).cloned() else { return };
        self.close(false);
        self.windows();
        let open: Vec<(isize, String)> = self.st.wins.iter().map(|w| (w.hwnd, self.st.owner.get(&w.hwnd).cloned().unwrap_or_default())).collect();
        let (there, missing) = zones::cast(&set, &open);
        // The first of them was in front.
        for (h, i) in there.iter().rev() {
            self.seat(*h, &set.windows[*i]);
            wins::raise(*h);
        }
        if let Some((h, _)) = there.iter().min_by_key(|t| t.1).filter(|_| !self.run.hands_off) {
            wins::front(*h);
        }
        if missing.is_empty() {
            return self.coming = None;
        }
        let left: Vec<Member> = missing.iter().map(|i| set.windows[*i].clone()).collect();
        let ids: Vec<String> = left.iter().map(|m| m.app.clone()).collect();
        ids.iter().for_each(|id| self.starts(id));
        self.coming = Some(Coming { left, known: open.iter().map(|o| o.0).collect(), until: Instant::now() + COMING });
        wins::let_forward();
        let files = self.st.cfg.general.files;
        util::thread("launch", move || {
            for id in ids {
                if !(files && id == styled_core::tasks::EXPLORER && crate::explorer::open(None)) {
                    apps::launch(&id, false);
                }
            }
        });
    }
    fn seat(&mut self, h: isize, m: &Member) {
        let Some(s) = self.screens.iter().find(|s| s.m.name == m.screen).or(self.screens.first()) else { return };
        let id = s.m.id;
        let Some(to) = self.room(id).and_then(|work| wins::way_to(h, id, zones::place(work, m.part, 0.0), m.maximized)) else { return };
        self.put_window(h, to);
    }
    /// Is one of the new windows one that a set is waiting for?
    pub fn seat_new(&mut self) {
        let Some(mut c) = self.coming.take() else { return };
        let new: Vec<(isize, String)> = self.st.wins.iter().filter(|w| !c.known.contains(&w.hwnd)).filter_map(|w| Some((w.hwnd, self.st.owner.get(&w.hwnd)?.clone()))).collect();
        for (h, app) in new {
            if let Some(i) = c.left.iter().position(|m| m.app == app) {
                let m = c.left.remove(i);
                c.known.push(h);
                self.seat(h, &m);
            }
        }
        if !c.left.is_empty() && Instant::now() < c.until {
            self.coming = Some(c);
        }
    }
}
