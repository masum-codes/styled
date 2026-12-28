//! Sets of windows that are kept, and opened together again.
use crate::app::{App, Tick};
use crate::state::*;
use styled_core::i18n::tr;
use styled_core::zones::{self, Member, Set, Windows};
use styled_core::Rect;
use styled_platform::{apps, util, wins};
use std::time::{Duration, Instant};

/// So long a program has to open its window.
const COMING: Duration = Duration::from_secs(25);

/// Windows of a set that are still to come.
pub struct Coming {
    left: Vec<Member>,
    known: Vec<isize>,
    until: Instant,
}

impl App {
    fn put_window(&mut self, h: isize, to: wins::Landing) {
        if wins::move_to(h, &to) {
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
            let (Some(r), Some(work), Some(app)) = (wins::seen(w.hwnd), wins::work(w.monitor), self.st.owner.get(&w.hwnd)) else { continue };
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
        let Some(to) = wins::work(id).and_then(|work| wins::way_to(h, id, zones::place(work, m.part), m.maximized)) else { return };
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
