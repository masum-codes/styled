//! What was copied: keeping it, choosing from it, putting it where the user was writing, and offering
//! a screenshot in the pill.
use crate::app::{file, App, Tick};
use crate::icons::BIG;
use crate::jobs::Copied;
use crate::overlay::Slot;
use crate::state::*;
use crate::surface::Place;
use crate::take::{self, Load};
use crate::ui::Ui;
use crate::views::{clips, topic};
use crate::win;
use styled_compose::Bitmap;
use styled_core::config::Island;
use styled_core::edit::TextBox;
use styled_core::emoji;
use styled_core::i18n::tr;
use styled_core::rect;
use styled_core::stash::{is_shot, Picture, Sort, StashKind};
use styled_platform::image::Pixels;
use styled_platform::{apps, clipboard, keys, util, wins};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// On its way to where the user was writing.
pub struct Pasting {
    what: Option<StashKind>,
    to: isize,
    since: Instant,
    /// Since when that window has the keyboard.
    there: Option<Instant>,
}
/// On the pointer, on its way into another program.
pub struct Taking {
    id: u64,
    /// What hangs on the pointer, and how large.
    look: Rc<Bitmap>,
    pub size: (f32, f32),
    /// The picture itself, if it is one.
    face: Option<Rc<Bitmap>>,
    pub at: (i32, i32),
    when: Instant,
    /// How fast it goes to the right, in pixels a second, and how far it leans for that.
    speed: f32,
    lean: f32,
}
/// A picture that is about to fly into the pill, and from where.
pub struct Flight {
    pub picture: Rc<Bitmap>,
    pub at: (i32, i32),
    pub width: f32,
    /// It has not been seen yet.
    pub fresh: bool,
}
/// How long a screenshot stays after somebody looked at it, and after a drag that came to nothing.
const LINGER: Duration = Duration::from_millis(2500);
const AGAIN: Duration = Duration::from_secs(5);
/// The Snipping Tool tells about its screenshot too.
const SNIPPING: &str = "Microsoft.ScreenSketch_";
/// How many large pictures stay in memory while the list is open.
const LARGE: usize = 12;

impl App {
    /// Something was copied somewhere.
    pub fn copied(&mut self, c: Copied) {
        // A code that was just offered is already there.
        if let (StashKind::Text(t), Some(code)) = (&c.kind, &self.st.code) {
            if *t == code.digits {
                return;
            }
        }
        if !self.st.cfg.feeds.clipboard {
            return;
        }
        let shot = c.picture.is_some_and(|p| p.shot);
        // Its editor copies after every stroke. Only the last version is worth keeping.
        let front = wins::foreground();
        let editing = shot && self.st.wins.iter().any(|w| w.hwnd == front && is_shot(&w.exe, None));
        if let Some(old) = self.sketch.take().filter(|_| editing) {
            if self.st.stash.items.first().is_some_and(|i| i.id == old && !i.pinned && i.kind != c.kind) {
                let gone = self.st.stash.remove(old, util::now());
                self.forget_pictures(gone);
            }
        }
        self.keep_as(c.kind, c.picture);
        let Some(id) = self.st.stash.items.first().map(|i| i.id) else { return };
        if self.st.cfg.island.copied && !shot {
            if let Some(t) = self.st.stash.get(id).map(crate::views::clips::title) {
                self.flash(Flash::Copied(t), 1500);
            }
        }
        if editing {
            self.sketch = Some(id);
        } else if let Some(p) = c.small.filter(|_| shot) {
            self.offer(id, p);
        }
    }
    /// Have a look at what the history of Windows has.
    pub fn ask_windows(&self) {
        if self.st.cfg.feeds.clipboard && !self.run.hands_off {
            let _ = self.to.past.send(self.st.stash.seen);
        }
    }
    /// It had this. What is not here yet comes in where it belongs, without a word.
    pub fn missed(&mut self, v: Vec<(Copied, i64)>, till: i64) {
        if !self.st.cfg.feeds.clipboard {
            return;
        }
        let mut gone = vec![];
        for (c, at) in v {
            let of_code = |t: &String| self.st.code.as_ref().is_some_and(|c| *t == c.digits);
            if matches!(&c.kind, StashKind::Text(t) if of_code(t)) {
                continue;
            }
            let path = match &c.kind {
                StashKind::Image(p) => Some(p.clone()),
                _ => None,
            };
            gone.extend(self.st.stash.missed(c.kind, at, c.picture).unwrap_or(path.into_iter().collect()));
        }
        // The file of a picture that is in the list already may be the same one.
        gone.retain(|p| !self.st.stash.items.iter().any(|i| matches!(&i.kind, StashKind::Image(q) if q == p)));
        self.st.stash.seen = self.st.stash.seen.max(till);
        self.forget_pictures(gone);
    }
    pub fn keep(&mut self, k: StashKind) {
        self.keep_as(k, None);
    }
    /// What we have copied ourselves: the list takes no notice of that.
    pub fn keep_own(&mut self, t: String) {
        if self.st.cfg.feeds.clipboard {
            self.keep(StashKind::Text(t));
        }
    }
    fn keep_as(&mut self, k: StashKind, p: Option<Picture>) {
        let gone = self.st.stash.push(k, util::now(), p);
        self.forget_pictures(gone);
    }
    /// The list has changed, and these pictures are no longer in it.
    pub fn forget_pictures(&mut self, gone: Vec<String>) {
        let ours = file("stash");
        for p in gone {
            let path = std::path::Path::new(&p);
            if path.starts_with(&ours) {
                let mut icons = self.st.icons.borrow_mut();
                icons.remove(&format!("preview:{p}"));
                icons.remove(&format!("{BIG}{p}"));
                let _ = std::fs::remove_file(path);
                // Its folder goes with it; one that is not empty stays by itself.
                if let Some(dir) = path.parent().filter(|d| *d != ours) {
                    let _ = std::fs::remove_dir(dir);
                }
            }
        }
        if self.st.shot.is_some_and(|s| self.st.stash.get(s.id).is_none()) {
            self.drop_shot();
        }
        if self.panel() == Some(&What::Clips) {
            self.list_clips();
        }
        self.unsaved.stash = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    /// Large pictures come in one by one while somebody goes through the list.
    pub fn thin_out(&mut self) {
        let shot = self.st.shot.and_then(|s| Some(format!("{BIG}{}", self.st.stash.get(s.id)?.face()?)));
        let open = matches!(self.panel(), Some(What::Clips | What::Shot));
        let mut icons = self.st.icons.borrow_mut();
        let n = icons.keys().filter(|k| k.starts_with(BIG)).count();
        if !open && n > 0 || n > LARGE {
            icons.retain(|k, _| !k.starts_with(BIG) || shot.as_ref() == Some(k));
        }
    }

    // The list.

    /// Look up what the list shows, and stay with what was selected.
    pub fn list_clips(&mut self) {
        let st = &mut self.st;
        if !st.sort.copied() {
            st.clips.clear();
            st.emoji = st.sort.set().map(|s| emoji::find(s, st.draft(Field::Clips), &st.emoji_used)).unwrap_or_default();
            let n = if st.sort == Sort::Gifs { st.gifs.len() } else { emoji::count(&st.emoji) };
            st.selected = st.selected.min(n.saturating_sub(1));
            self.dirty |= topic::LISTS;
            if self.st.sort == Sort::Gifs {
                self.want_gifs();
            }
            return;
        }
        let on = st.clips.get(st.selected).copied();
        st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
        let at = on.and_then(|o| st.clips.iter().position(|c| *c == o));
        st.selected = at.unwrap_or(st.selected.min(st.clips.len().saturating_sub(1)));
        self.dirty |= topic::LISTS;
    }
    pub fn open_clips(&mut self) {
        self.st.drafts.insert(Field::Clips, TextBox::default());
        self.st.now = util::local_now();
        self.st.sort = Sort::All;
        self.sort_clips(Sort::All);
        self.want_faces();
        self.ask_windows();
    }
    pub fn sort_clips(&mut self, s: Sort) {
        // Words for one kind of thing are of no use for another, and GIPHY need not know them.
        if s != self.st.sort && !(s.copied() && self.st.sort.copied()) {
            self.st.drafts.insert(Field::Clips, TextBox::default());
        }
        if self.st.gifs_error.take().is_some() {
            self.st.gifs_for = None;
        }
        self.st.sort = s;
        self.st.by_key = false;
        self.set_field(Some(if self.needs_key() { Field::Giphy } else { Field::Clips }));
        self.first_clip();
    }
    /// GIFs cannot be had yet.
    pub fn needs_key(&self) -> bool {
        self.st.sort == Sort::Gifs && self.st.cfg.feeds.giphy.is_empty()
    }
    /// Have the emojis drawn before somebody looks at them, as large as the finest screen needs them.
    fn want_faces(&mut self) {
        let k = self.screens.iter().map(|s| s.scale).fold(1.0, f32::max);
        let px = (clips::FACE * k).round() as u32;
        if self.st.faces_px != px {
            self.st.faces.clear();
            self.st.faces_px = px;
            crate::jobs::faces(&self.link, px);
        }
    }
    /// Another list: begin at its top.
    pub fn first_clip(&mut self) {
        self.st.clips.clear();
        self.list_clips();
        self.st.selected = self.st.newest();
        self.reveal = true;
        self.dirty |= topic::VIEW;
    }
    /// The pointer has moved: what it is on is selected.
    pub fn point_clip(&mut self) {
        if self.panel() != Some(&What::Clips) || self.shown.menu.is_some() {
            return;
        }
        let Some((h, slot, Some(place @ Place::Body(n)))) = self.hover else { return };
        let at = match self.screens.iter().find(|s| s.input == h).and_then(|s| s.spot(slot, place)).map(|(s, _)| s.act.clone()) {
            Some(Act::Paste(id)) => self.st.clips.iter().position(|c| *c == id),
            // One used lately is there twice, so its place counts.
            Some(Act::Emoji(_) | Act::Gif(_)) => Some(n),
            _ => None,
        };
        if let Some(i) = at.filter(|i| *i != self.st.selected || self.st.by_key) {
            (self.st.selected, self.st.by_key) = (i, false);
            self.dirty |= topic::PICK;
        }
    }
    /// The light goes from where the pointer rests to the frame, so that only one thing stands out.
    fn pick_by_key(&mut self, to: usize) {
        (self.st.selected, self.st.by_key) = (to, true);
        if let Some(n) = self.hover.and_then(|h| self.screens.iter().position(|s| s.input == h.0)) {
            self.point(n, None);
        }
    }
    /// The keyboard in the list; `false` when the key means nothing there.
    pub fn clips_key(&mut self, k: VIRTUAL_KEY, ctrl: bool) -> bool {
        if self.panel() != Some(&What::Clips) || self.focus.is_some() || self.shown.menu.is_some() {
            return false;
        }
        if self.st.sort.set().is_some() {
            return self.emoji_key(k, ctrl);
        }
        if self.st.sort == Sort::Gifs {
            return self.gif_key(k, ctrl);
        }
        let (n, at) = (self.st.clips.len(), self.st.selected);
        let grid = self.st.sort == Sort::Pictures;
        let row = if grid { clips::COLS } else { 1 };
        let last = n.saturating_sub(1);
        let on = self.st.clips.get(at).copied();
        let to = match k {
            VK_UP if at >= row => at - row,
            // The last row may be a short one.
            VK_DOWN if at / row < last / row => (at + row).min(last),
            VK_UP | VK_DOWN => at,
            VK_LEFT if grid => at.saturating_sub(1),
            VK_RIGHT if grid => (at + 1).min(last),
            VK_PRIOR => at.saturating_sub(row * clips::PAGE),
            VK_NEXT => (at + row * clips::PAGE).min(last),
            VK_HOME if ctrl => 0,
            VK_END if ctrl => last,
            VK_TAB if ctrl => {
                self.next_sort();
                return true;
            }
            _ => {
                let Some(id) = on else { return false };
                let text = self.st.drafts.get(&Field::Clips);
                let act = match k {
                    VK_RETURN if ctrl => Act::StashCopy(id),
                    VK_RETURN => Act::Paste(id),
                    VK_P if ctrl => Act::StashPin(id),
                    // These belong to the text of the search as long as they can do something there.
                    VK_C if ctrl && text.is_none_or(|t| t.selected().is_empty()) => Act::StashCopy(id),
                    VK_DELETE if text.is_none_or(|t| t.selected().is_empty() && t.caret == t.len()) => Act::StashDelete(id),
                    _ => return false,
                };
                self.act(act, self.keyboard());
                return true;
            }
        };
        self.pick_by_key(to);
        self.reveal = true;
        self.dirty |= topic::PICK;
        true
    }

    fn next_sort(&mut self) {
        let i = Sort::ALL.iter().position(|s| *s == self.st.sort).unwrap_or(0);
        self.sort_clips(Sort::ALL[(i + 1) % Sort::ALL.len()]);
    }
    fn emoji_key(&mut self, k: VIRTUAL_KEY, ctrl: bool) -> bool {
        let (all, at) = (&self.st.emoji, self.st.selected);
        let (last, cols) = (emoji::count(all).saturating_sub(1), clips::cols(self.st.sort));
        let go = |by| emoji::step(all, cols, at, by);
        let to = match k {
            VK_UP => go(-1),
            VK_DOWN => go(1),
            VK_PRIOR => go(-(clips::PAGE as isize)),
            VK_NEXT => go(clips::PAGE as isize),
            VK_LEFT if !ctrl => at.saturating_sub(1),
            VK_RIGHT if !ctrl => (at + 1).min(last),
            VK_HOME if ctrl => 0,
            VK_END if ctrl => last,
            VK_TAB if ctrl => {
                self.next_sort();
                return true;
            }
            VK_RETURN => {
                let Some(e) = emoji::nth(all, at) else { return false };
                self.use_emoji(e.text, ctrl);
                return true;
            }
            _ => return false,
        };
        self.pick_by_key(to);
        self.reveal = true;
        self.dirty |= topic::PICK;
        true
    }
    fn gif_key(&mut self, k: VIRTUAL_KEY, ctrl: bool) -> bool {
        if k == VK_TAB && ctrl {
            self.next_sort();
            return true;
        }
        let (at, last) = (self.st.selected, self.st.gifs.len().saturating_sub(1));
        if self.needs_key() || self.st.gifs.is_empty() {
            return false;
        }
        let all = clips::gif_places(&self.st, clips::GIF_WIDTH).0;
        let go = |dx, dy, n: usize| (0..n).fold(at, |i, _| styled_core::feeds::beside(&all, i, dx, dy));
        let to = match k {
            VK_UP => go(0, -1, 1),
            VK_DOWN => go(0, 1, 1),
            VK_LEFT if !ctrl => go(-1, 0, 1),
            VK_RIGHT if !ctrl => go(1, 0, 1),
            VK_PRIOR => go(0, -1, 3),
            VK_NEXT => go(0, 1, 3),
            VK_RETURN => {
                let id = self.st.gifs[at.min(last)].id.clone();
                self.use_gif(&id, ctrl);
                return true;
            }
            _ => return false,
        };
        self.pick_by_key(to);
        self.reveal = true;
        self.dirty |= topic::PICK;
        true
    }

    // GIFs, which GIPHY has.

    /// Ask for what the search says, once somebody has stopped typing.
    fn want_gifs(&mut self) {
        let words = self.st.draft(Field::Clips).trim().to_string();
        if !self.needs_key() && self.st.gifs_for.as_ref() != Some(&words) {
            self.later(Tick::Gifs, if words.is_empty() { 0 } else { 600 });
        }
    }
    pub fn ask_gifs(&mut self) {
        let words = self.st.draft(Field::Clips).trim().to_string();
        let open = self.panel() == Some(&What::Clips) && self.st.sort == Sort::Gifs && !self.needs_key();
        // One letter says nothing, and only so many questions are free.
        if open && words.chars().count() != 1 {
            self.ask_for((words, 0));
        }
    }
    fn ask_for(&mut self, ask: (String, usize)) {
        self.st.gifs_asked = Some(ask.clone());
        crate::jobs::gifs(&self.link, &self.st.cfg.feeds.giphy, ask);
    }
    /// The next ones are asked for before the last ones are reached. Returns whether they were.
    pub fn more_gifs(&mut self) -> bool {
        // About two screens ahead.
        const AHEAD: f32 = 600.0;
        if self.st.sort != Sort::Gifs || self.panel() != Some(&What::Clips) || self.st.gifs_asked.is_some() || self.gifs_rest.is_some_and(|t| t > Instant::now()) {
            return false;
        }
        let (Some(from), Some(words)) = (self.st.gifs_more, self.st.gifs_for.clone()) else { return false };
        let near = self.screens.iter().filter_map(|s| s.surface(Slot::Pop)).any(|s| s.what == What::Clips && s.page.below().is_some_and(|b| b < AHEAD));
        // Another search is about to begin.
        if !near || words != self.st.draft(Field::Clips).trim() {
            return false;
        }
        self.ask_for((words, from));
        true
    }
    pub fn gifs_here(&mut self, ask: (String, usize), r: Result<(Vec<styled_core::feeds::Gif>, Option<usize>), u32>) {
        // Only the last question counts.
        if self.st.gifs_asked.as_ref() != Some(&ask) {
            return;
        }
        self.st.gifs_asked = None;
        let (words, from) = ask;
        self.dirty |= topic::LISTS;
        if from > 0 {
            match r {
                Ok((v, more)) => {
                    // What many people like changes while somebody looks, so one may come twice.
                    let new: Vec<_> = v.into_iter().filter(|g| self.st.gifs.iter().all(|o| o.id != g.id)).collect();
                    self.st.gifs.extend(new);
                    self.st.gifs_more = more;
                }
                Err(e) => self.gifs_rest = Some(Instant::now() + Duration::from_secs(if e == 429 { 600 } else { 15 })),
            }
            return;
        }
        if words != self.st.draft(Field::Clips).trim() || self.st.sort != Sort::Gifs {
            return;
        }
        (self.st.gifs, self.st.gifs_more, self.st.gifs_error) = match r {
            Ok((v, more)) => (v, more, None),
            Err(e) => (vec![], None, Some(e)),
        };
        self.gifs_rest = None;
        self.st.gifs_for = Some(words);
        self.st.selected = 0;
        self.st.icons.borrow_mut().retain(|k, _| !k.starts_with(crate::icons::GIF));
        self.reveal = true;
    }
    pub fn forget_gifs(&mut self) {
        (self.st.gifs, self.st.gifs_for, self.st.gifs_error) = (vec![], None, None);
        (self.st.gifs_more, self.st.gifs_asked, self.gifs_rest) = (None, None, None);
        self.dirty |= topic::LISTS | topic::VIEW;
    }
    /// It is fetched first. Only its address can be had at once.
    pub fn use_gif(&mut self, id: &str, only_link: bool) {
        let Some(g) = self.st.gifs.iter().find(|g| g.id == id).cloned() else { return };
        if only_link {
            return self.copy_kind(StashKind::Text(g.page), false);
        }
        self.st.gif_busy = Some(g.id.clone());
        self.dirty |= topic::PICK;
        crate::jobs::gif(&self.link, g);
    }
    pub fn gif_here(&mut self, id: String, path: Option<String>) {
        // Somebody may have chosen another one, or closed the panel.
        if self.st.gif_busy.as_ref() != Some(&id) {
            return;
        }
        self.st.gif_busy = None;
        self.dirty |= topic::PICK;
        if self.panel() != Some(&What::Clips) {
            return;
        }
        match path {
            Some(p) => self.paste_kind(StashKind::Files(vec![p]), false),
            None => self.say(tr("The GIF did not arrive"), ""),
        }
    }

    // Using it.

    pub fn use_emoji(&mut self, text: &str, only_copy: bool) {
        emoji::note(&mut self.st.emoji_used, text);
        self.unsaved.emoji = true;
        self.after(Tick::Save, 500);
        // It does not join what was copied; those used last are first among the emojis anyway.
        let k = StashKind::Text(text.into());
        if only_copy {
            self.copy_kind(k, false)
        } else {
            self.paste_kind(k, false)
        }
    }

    /// Put it on the clipboard, if it is still there.
    fn put(&mut self, k: &StashKind) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        let clip = match k {
            StashKind::Text(t) | StashKind::Code { code: t, .. } => Some(clipboard::Clip::Text(t.clone())),
            StashKind::Files(f) => Some(f.iter().filter(|f| std::path::Path::new(f).exists()).cloned().collect::<Vec<_>>()).filter(|f| !f.is_empty()).map(clipboard::Clip::Files),
            StashKind::Image(p) => std::fs::read(p).ok().map(clipboard::Clip::Png),
        };
        match clip {
            Some(c) => clipboard::write(self.link_host(), &c),
            None => {
                self.say(tr("It is no longer there"), tr("The file was moved or deleted"));
                false
            }
        }
    }
    pub fn copy_item(&mut self, id: u64) {
        if let Some(k) = self.st.stash.get(id).map(|i| i.kind.clone()) {
            self.copy_kind(k, true);
        }
    }
    fn copy_kind(&mut self, k: StashKind, keep: bool) {
        if self.put(&k) {
            if keep {
                self.keep(k);
            }
            self.close(true);
            self.say(tr("Copied"), "");
        }
    }
    /// Copy it, go back to the window the user was in, and press Ctrl+V there.
    pub fn paste(&mut self, id: u64) {
        if let Some(k) = self.st.stash.get(id).map(|i| i.kind.clone()) {
            self.paste_kind(k, true);
        }
    }
    fn paste_kind(&mut self, k: StashKind, keep: bool) {
        let to = self.before();
        // Windows does not pass keys on to a program that may do more than we may.
        let blocked = to == 0 || !wins::exists(to) || wins::is_shell(wins::pid(util::hwnd(to))) || wins::elevated(wins::pid(util::hwnd(to))) && !wins::elevated(std::process::id());
        if blocked || self.run.hands_off {
            return self.copy_kind(k, keep);
        }
        // Moving up is for when nobody is looking any more.
        self.close(false);
        if keep {
            self.keep(k.clone());
        }
        self.pasting = Some(Pasting { what: Some(k), to, since: Instant::now(), there: None });
        self.later(Tick::Paste, 0);
    }
    /// The next step on the way. It waits for the keys that chose it to be released: an Enter that is
    /// still down would repeat in the other window, and in a chat that sends the message.
    pub fn go_on_pasting(&mut self) {
        let Some(mut p) = self.pasting.take() else { return };
        if let Some(k) = p.what.take() {
            if !self.put(&k) {
                return;
            }
            wins::activate(p.to);
        }
        if p.since.elapsed() > Duration::from_secs(3) || !wins::exists(p.to) {
            return self.say(tr("Copied"), tr("Ctrl+V puts it where you want it"));
        }
        if wins::foreground() != p.to {
            p.there = None;
        } else if !keys::busy() {
            // The window needs a moment to give the keyboard to the field that had it.
            if p.there.get_or_insert_with(Instant::now).elapsed() >= Duration::from_millis(30) {
                return keys::paste();
            }
        }
        self.pasting = Some(p);
        self.after(Tick::Paste, 12);
    }

    // A screenshot on offer.

    fn offer(&mut self, id: u64, p: Pixels) {
        if !self.st.cfg.alerts.shots || self.game {
            return;
        }
        let Some(path) = self.st.stash.get(id).and_then(|i| i.face()).map(str::to_string) else { return };
        let now = Instant::now();
        if !self.shots.accept(id, now) {
            return;
        }
        self.stop_flight();
        let b = Bitmap::new(p.w, p.h, p.bgra);
        self.st.icons.borrow_mut().insert(format!("{BIG}{path}"), Some(b.clone()));
        if self.st.toast.as_ref().is_some_and(|t| t.note.aumid.starts_with(SNIPPING)) {
            self.st.toast = None;
        }
        // The old one makes room.
        if self.panel() == Some(&What::Shot) {
            self.close(false);
        }
        let away = !self.motion.flight().is_zero();
        let until = now + Duration::from_secs(self.st.cfg.alerts.seconds as u64) + self.motion.flight();
        self.st.shot = Some(Shot { id, until, away });
        self.tell_shot(until);
        self.flight = away.then(|| Flight { picture: b, at: self.pointer(), width: 230.0, fresh: true });
        self.dirty |= topic::PILL | topic::NOTES;
    }
    /// The pill knows where the picture goes, so off it flies.
    pub fn take_off(&mut self) {
        let Some(f) = self.flight.take() else { return };
        let m = util::monitor_at(f.at.0, f.at.1);
        let (st, motion) = (&self.st, self.motion);
        let time = self.screens.iter_mut().find(|s| s.m.id == m).and_then(|s| s.fly(st, motion, &f));
        // Switch from the moving picture to the thumbnail in the same compositor update.
        self.at(Tick::Land, Instant::now() + time.unwrap_or_default());
    }
    pub fn land(&mut self) {
        let Some(s) = self.st.shot.as_mut().filter(|s| s.away) else { return };
        s.away = false;
        self.dirty |= topic::PILL;
        for screen in &mut self.screens {
            if screen.end_flight() {
                screen.land(Island::Pill, self.motion);
            }
        }
    }

    fn stop_flight(&mut self) {
        self.cancel(Tick::Land);
        self.flight = None;
        for screen in &mut self.screens {
            screen.end_flight();
        }
    }

    /// Its time is up, unless somebody is busy with it.
    pub fn shot_expires(&mut self) {
        let now = Instant::now();
        let Some(s) = self.st.shot.filter(|s| s.until <= now) else { return };
        let looking = self.panel() == Some(&What::Shot) || self.taking.is_some() || matches!(self.hover, Some((_, Slot::Bar(Island::Pill), _)));
        if looking {
            self.st.shot = Some(Shot { until: now + LINGER, ..s });
        } else {
            self.drop_shot();
        }
    }
    pub fn drop_shot(&mut self) {
        if self.st.shot.take().is_some() {
            if self.st.toast.as_ref().is_some_and(|t| t.to == To::Shot) {
                self.st.toast = None;
                self.next_note();
            }
            self.stop_flight();
            if self.panel() == Some(&What::Shot) {
                self.close(false);
            }
            self.dirty |= topic::PILL | topic::NOTES;
            self.thin_out();
        }
    }
    /// Is this the Snipping Tool telling what the pill already shows?
    pub fn told_by_shot(&self, aumid: &str) -> bool {
        aumid.starts_with(SNIPPING) && self.shots.recent(Instant::now())
    }
    pub fn draw_on(&mut self, path: String) {
        self.expect();
        self.close(false);
        self.drop_shot();
        util::thread("edit", move || {
            apps::draw_on(&path);
        });
    }

    // Dragging it into another program.

    pub fn take_out(&mut self, id: u64, scale: f32) {
        let Some(item) = self.st.stash.get(id).cloned() else { return };
        let load = match &item.kind {
            StashKind::Text(t) | StashKind::Code { code: t, .. } => Load::Text(t.clone()),
            StashKind::Files(f) => Load::Files(f.clone()),
            StashKind::Image(p) => Load::Files(vec![p.clone()]),
        };
        // What hangs on the pointer: the picture, or a scrap with the text or the name on it.
        let face = item.face().and_then(|p| [BIG, "preview:"].iter().find_map(|k| self.st.icons.borrow().get(&format!("{k}{p}")).cloned().flatten()));
        let (w, h) = match &face {
            Some(b) => {
                let k = (200.0 / b.w as f32).min(150.0 / b.h as f32).min(1.0);
                ((b.w as f32 * k).max(24.0), (b.h as f32 * k).max(24.0))
            }
            None => ((self.gfx.shared.measure(&clips::title(&item), 13.0, 400, None).0 + 62.0).clamp(90.0, 280.0), 44.0),
        };
        let (pw, ph) = ((w * scale).ceil() as u32, (h * scale).ceil() as u32);
        let (st, monitor) = (&self.st, self.st.monitor);
        let drawn = self.gfx.offscreen(pw, ph, scale, |p| {
            let a = p.area();
            match &face {
                Some(b) => {
                    p.image(b, a, 12.0, 1.0);
                    p.stroke(a, 12.0, 1.0, st.pal.line);
                }
                None => {
                    let mut ui = Ui::new(p, st, crate::ui::Ctx { apps: 0, monitor, w, h });
                    let c = ui.c;
                    ui.p.fill(a, 13.0, if c.dark { styled_core::color::rgb(0x26262b) } else { styled_core::color::rgb(0xf6f6f8) });
                    let mut r = a.inset(7.0, 7.0);
                    clips::tile(&ui, &item, r.cut_left(30.0), 9.0);
                    r.cut_left(9.0);
                    ui.text(&clips::title(&item), rect(r.x, r.y, r.w, r.h), 13.0, 400, c.text);
                    ui.out = Default::default();
                }
            }
        });
        let Ok(bgra) = drawn else { return };
        win::capture(None);
        // Back to the program the user came from, which is often where it goes.
        self.close(true);
        // It is on the pointer now, and no longer in the pill.
        if let Some(s) = self.st.shot.as_mut().filter(|s| s.id == id) {
            s.away = true;
            self.stop_flight();
            self.dirty |= topic::PILL;
        }
        self.taking = Some(Taking { id, look: Bitmap::new(pw, ph, bgra), size: (w, h), face, at: self.pointer(), when: Instant::now(), speed: 0.0, lean: 0.0 });
        self.aside();
        self.hang();
        if self.run.hands_off || !take::start(&self.link, load) {
            self.taken(false);
        }
    }
    /// The pointer goes somewhere with it.
    pub fn drag_on(&mut self) {
        let (at, calm) = (self.pointer(), self.motion.flight().is_zero());
        let Some(t) = self.taking.as_mut().filter(|t| t.at != at) else { return };
        let secs = t.when.elapsed().as_secs_f32().max(0.001);
        // Styleded over some 50 ms, because single steps of a mouse say little.
        t.speed += ((at.0 - t.at.0) as f32 / secs - t.speed) * (secs / 0.05).min(1.0);
        let lean = if calm { 0.0 } else { (t.speed * -0.006).clamp(-10.0, 10.0) };
        // Small differences are not worth a new start of the spring.
        if (lean - t.lean).abs() > 1.0 {
            t.lean = lean;
        }
        let other = util::monitor_at(at.0, at.1) != util::monitor_at(t.at.0, t.at.1);
        (t.at, t.when) = (at, Instant::now());
        self.later(Tick::Level, 70);
        if other {
            self.aside();
        }
        self.hang();
    }
    /// The pointer has stopped.
    pub fn level(&mut self) {
        if let Some(t) = &mut self.taking {
            (t.speed, t.lean) = (0.0, 0.0);
            self.hang();
        }
    }
    fn hang(&mut self) {
        let Some(t) = &self.taking else { return };
        for s in &mut self.screens {
            let _ = s.hold(self.motion, &t.look, t.size, t.at, t.lean);
        }
    }
    /// It was let go of, over a program that took it or not.
    pub fn taken(&mut self, yes: bool) {
        let Some(t) = self.taking.take() else { return };
        self.cancel(Tick::Level);
        let shot = self.st.shot.filter(|s| s.id == t.id);
        // A screenshot nobody wanted returns to the pill.
        let back = t.face.filter(|_| shot.is_some() && !yes && !self.motion.flight().is_zero());
        for s in &mut self.screens {
            s.let_go(self.motion, back.is_none());
        }
        if let Some(s) = shot {
            if yes {
                self.drop_shot();
            } else {
                self.st.shot = Some(Shot { until: Instant::now() + AGAIN, away: back.is_some(), ..s });
                self.flight = back.map(|picture| Flight { picture, at: self.pointer(), width: t.size.0, fresh: false });
                self.dirty |= topic::PILL | topic::NOTES;
            }
        }
        self.aside();
    }
}
