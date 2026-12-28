//! The right button on the desktop and in File Explorer: our menu with everything Windows has in it.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::overlay::{Panel, Slot};
use crate::state::*;
use crate::views::topic;
use crate::win::{Button, Ev};
use crate::win;
use styled_compose::painter::Bitmap;
use styled_compose::parts::Frame;
use styled_compose::Gfx;
use styled_core::{rect, Rect};
use std::time::Duration;
use windows::core::{Interface, Result};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::SpriteVisual;
use windows_numerics::{Vector2, Vector3};
use styled_platform::context::{self, Answer, Click};
use styled_platform::{rightclick, wins};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// After this another helper is asked, and that one has longer.
const PATIENCE: [u64; 2] = [1500, 4000];
/// What there is to choose when neither had an answer.
const AGAIN: u32 = 0x9001;
const WINDOWS: u32 = 0x9002;

/// Beside the Styled that is in use, to see whether the menus work.
pub fn tried() -> bool {
    std::env::var("STYLED_TEST").is_ok_and(|v| v == "menus")
}

/// The frame around icons of the desktop. Windows draws one too, but depending on its settings that is only a line of dots,
/// which this covers. It lies right above the desktop, below every program.
pub struct Band {
    from: (i32, i32),
    m: styled_platform::util::Monitor,
    scale: f32,
    show: isize,
    _target: DesktopWindowTarget,
    /// The four lines where Windows has its dots, blurred, so that these cannot be seen.
    edges: [SpriteVisual; 4],
    frame: Frame,
}
impl Band {
    fn new(gfx: &Gfx, m: &styled_platform::util::Monitor, scale: f32, accent: styled_core::color::Color, c: &Click) -> Result<Band> {
        let show = win::below(c.root, m.x, m.y, m.w, m.h)?;
        let make = || {
            let k = &gfx.compositor;
            let target = unsafe { k.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(styled_platform::util::hwnd(show), false)? };
            let root = k.CreateContainerVisual()?;
            target.SetRoot(&root)?;
            // As in our own explorer.
            let frame = Frame::new(gfx, (m.w as f32, m.h as f32), 0.0, accent.alpha(0.22))?;
            root.Children()?.InsertAtTop(&frame.visual)?;
            win::see_behind(show);
            let behind = k.CreateHostBackdropBrush()?;
            let edge = || -> Result<SpriteVisual> {
                let v = k.CreateSpriteVisual()?;
                v.SetBrush(&behind)?;
                root.Children()?.InsertAtBottom(&v)?;
                Ok(v)
            };
            let edges = [edge()?, edge()?, edge()?, edge()?];
            Ok(Band { from: (c.x, c.y), m: m.clone(), scale, show, _target: target, edges, frame })
        };
        let b = make().inspect_err(|_: &windows::core::Error| win::destroy(show))?;
        win::above(show, c.root);
        win::visible(show, true);
        Ok(b)
    }
    fn go(&self, to: (i32, i32)) {
        let r = spanned((self.from.0 - self.m.x, self.from.1 - self.m.y), (to.0 - self.m.x, to.1 - self.m.y), (self.m.w, self.m.h));
        let _ = self.frame.go(r, 6.0 * self.scale, None, Duration::ZERO);
        for (v, e) in self.edges.iter().zip(edges(r)) {
            let _ = v.SetOffset(Vector3 { X: e.x, Y: e.y, Z: 0.0 }).and_then(|_| v.SetSize(Vector2 { X: e.w, Y: e.h }));
        }
    }
}
impl Drop for Band {
    fn drop(&mut self) {
        win::destroy(self.show);
    }
}
/// The outermost pixels of it: left, right, top and bottom.
fn edges(r: Rect) -> [Rect; 4] {
    [rect(r.x, r.y, 1.0, r.h), rect(r.right() - 1.0, r.y, 1.0, r.h), rect(r.x, r.y, r.w, 1.0), rect(r.x, r.bottom() - 1.0, r.w, 1.0)]
}
/// From one point to another on a screen of that size.
fn spanned(a: (i32, i32), b: (i32, i32), size: (i32, i32)) -> Rect {
    let one = |a: i32, b: i32, end: i32| (a.min(b).clamp(0, end), a.max(b).clamp(0, end));
    let ((l, r), (t, b)) = (one(a.0, b.0, size.0), one(a.1, b.1, size.1));
    rect(l as f32, t as f32, (r - l).max(1) as f32, (b - t).max(1) as f32)
}

impl App {
    /// A frame begins there, or it is gone.
    pub fn desk_band(&mut self, c: Option<Click>) {
        self.band = c.and_then(|c| {
            let s = self.screens.iter().find(|s| (s.m.x..s.m.x + s.m.w).contains(&c.x) && (s.m.y..s.m.y + s.m.h).contains(&c.y))?;
            Band::new(&self.gfx, &s.m, s.scale, self.st.pal.accent, &c).ok()
        });
        if self.band.is_some() {
            self.stretch_band();
        }
    }
    pub fn stretch_band(&mut self) {
        let Some(b) = &self.band else { return };
        // Whatever becomes of the message that it is over, no frame stays behind.
        if !crate::arrange::held() {
            self.band = None;
            return;
        }
        b.go(styled_platform::util::cursor());
        self.after(Tick::Band, 8);
    }
    /// Catch the right button on the desktop, or leave it to Windows.
    pub fn take_desk(&self, may: bool) {
        let ours = !self.run.trial && !self.run.hands_off || tried();
        if may && ours && self.st.cfg.general.menus {
            context::ready(&self.link.post(Msg::DeskMenu));
            rightclick::start(self.link.post(Msg::Desk), self.link.post(Msg::DeskBand), if tried() { 250 } else { 10_000 });
        } else {
            rightclick::stop();
            context::stop();
        }
    }
    pub fn desk_click(&mut self, c: Click) {
        if c.root == 0 {
            return self.desk_beside(c);
        }
        self.desk_ask(c, 0);
    }
    /// One of our menus was open: a click beside it closes it, and is for what lies there.
    fn desk_beside(&mut self, c: Click) {
        let Some(n) = self.screens.iter().position(|s| (s.m.x..s.m.x + s.m.w).contains(&c.x) && (s.m.y..s.m.y + s.m.h).contains(&c.y)) else { return };
        let (h, x, y) = (self.screens[n].input, c.x - self.screens[n].m.x, c.y - self.screens[n].m.y);
        if self.shown.menu.is_none() {
            // It has closed in the meantime.
            self.input(Ev::Press(h, Button::Right, x, y));
            return self.input(Ev::Release(h, Button::Right, x, y));
        }
        let (px, py) = self.screens[n].point(x, y);
        if !matches!(self.screens[n].hit(&self.st, px, py), Some((Slot::Menu | Slot::Sub, _))) {
            self.close_menu();
            rightclick::again(&c);
        }
    }
    fn desk_ask(&mut self, c: Click, tries: usize) {
        self.close(false);
        // Without a bar on that screen there is nothing to draw a menu with.
        let here = self.screens.iter().any(|s| (s.m.x..s.m.x + s.m.w).contains(&c.x) && (s.m.y..s.m.y + s.m.h).contains(&c.y));
        self.st.desk = Desk { number: self.st.desk.number + 1, click: c, tries, ..Default::default() };
        if !here {
            rightclick::give_back(&c);
        } else if context::ask(&self.link.post(Msg::DeskMenu), self.st.desk.number, c) {
            self.later(Tick::Desk, PATIENCE[tries]);
        } else {
            self.desk_lost();
        }
    }
    /// No answer: whatever is wrong there, a new helper gets the question. The menu of Windows comes only if it is asked for.
    pub fn desk_lost(&mut self) {
        self.cancel(Tick::Desk);
        let (c, tries) = (self.st.desk.click, self.st.desk.tries);
        context::stop();
        context::ready(&self.link.post(Msg::DeskMenu));
        if tries == 0 {
            return self.desk_ask(c, 1);
        }
        // An answer that still comes is too late.
        self.st.desk.number += 1;
        let one = |id, label: &str| (context::Entry { id, label: label.into(), ..Default::default() }, None);
        self.st.desk.parts.insert(0, vec![one(AGAIN, "Try again"), one(WINDOWS, "Show the menu of Windows")]);
        self.desk_open();
    }
    pub fn desk_menu(&mut self, a: Answer) {
        if a.menu != self.st.desk.number {
            return;
        }
        let Some(v) = a.entries.filter(|v| a.part != 0 || !v.is_empty()) else {
            if a.part == 0 && a.leave {
                self.cancel(Tick::Desk);
                rightclick::give_back(&self.st.desk.click);
            } else if a.part == 0 {
                self.desk_lost();
            }
            return;
        };
        let v = v.into_iter().map(|e| (e.pic.as_ref().and_then(|p| p.pixels()).map(|p| Bitmap::new(p.w, p.h, p.bgra)), e)).map(|(p, e)| (e, p));
        self.st.desk.parts.insert(a.part, v.collect());
        self.dirty |= topic::VIEW;
        if a.part == 0 {
            self.cancel(Tick::Desk);
            if let Some((x, y)) = a.at {
                (self.st.desk.click.x, self.st.desk.click.y) = (x, y);
            }
            self.desk_open();
        }
    }
    fn desk_open(&mut self) {
        let c = self.st.desk.click;
        let Some((m, (x, y))) = self.screens.iter().find(|s| (s.m.x..s.m.x + s.m.w).contains(&c.x) && (s.m.y..s.m.y + s.m.h).contains(&c.y)).map(|s| (s.m.id, s.point(c.x - s.m.x, c.y - s.m.y))) else { return };
        self.open_menu(What::Menu(Menu::Desk(self.st.desk.number)), m, x, y);
        // That is where the keyboard goes back to.
        self.before = c.root;
    }
    /// The menu is gone: the desktop has the keyboard again, unless somebody else took it.
    pub fn desk_shut(&mut self, monitor: isize) {
        self.cancel(Tick::DeskPart);
        self.focus_part = false;
        if self.shown.panel.is_none() && self.screen(monitor).is_some_and(|s| s.input == wins::foreground()) {
            wins::front(self.st.desk.click.root);
            self.before = 0;
        }
    }
    pub fn desk_run(&mut self, id: u32) {
        let c = self.st.desk.click;
        match id {
            AGAIN => return self.desk_ask(c, 0),
            WINDOWS => return rightclick::give_back(&c),
            _ => {}
        }
        context::run(&self.link.post(Msg::DeskMenu), self.st.desk.number, id);
    }
    fn knows(&self, part: u32) -> bool {
        part == PART_POWER || self.st.desk.parts.contains_key(&part)
    }
    /// Open what is behind an entry, or go back to where that was opened from.
    pub fn desk_more(&mut self, part: u32, back: Option<u32>, at: At) {
        self.cancel(Tick::DeskPart);
        if !self.knows(part) {
            return;
        }
        let what = What::Menu(if part == PART_POWER { Menu::Power } else { Menu::DeskPart(self.st.desk.number, part, back) });
        let from = if at.slot == Slot::Menu { at.from } else { self.shown.sub.as_ref().map_or(at.from, |p| p.from) };
        if at.slot == Slot::Menu {
            self.st.desk.open = Some(part);
        }
        // Opened by a key, it is used by keys.
        self.focus_part = self.focus.is_some();
        self.shown.sub = Some(Panel { what, monitor: at.monitor, from });
        self.dirty |= topic::VIEW;
    }
    /// The pointer moves over the menu: what it rests on opens.
    pub fn over_desk(&mut self, slot: Option<Slot>, act: Option<&Act>) {
        if !matches!(self.shown.menu.as_ref().map(|p| &p.what), Some(What::Menu(Menu::Desk(_) | Menu::Start))) {
            return;
        }
        match (slot, act) {
            (Some(Slot::Menu), Some(Act::DeskMore(p, _))) if self.st.desk.open != Some(*p) => self.later(Tick::DeskPart, if self.st.desk.open.is_some() { 220 } else { 130 }),
            // On the way to an open part the pointer may cross other entries.
            (Some(Slot::Menu), Some(a)) if self.st.desk.open.is_some() && !matches!(a, Act::DeskMore(..)) => self.later(Tick::DeskPart, 280),
            _ => self.cancel(Tick::DeskPart),
        }
    }
    pub fn desk_rest(&mut self) {
        let Some((w, Slot::Menu, Some(place))) = self.hover else { return };
        let Some(n) = self.index(w) else { return };
        let Some((act, from)) = self.screens[n].spot(Slot::Menu, place).map(|(s, r)| (s.act.clone(), r)) else { return };
        match act {
            // Windows is still telling what is in it.
            Act::DeskMore(p, _) if !self.knows(p) => self.later(Tick::DeskPart, 60),
            Act::DeskMore(p, back) => {
                let monitor = self.screens[n].m.id;
                self.show_focus(None);
                self.desk_more(p, back, At { monitor, slot: Slot::Menu, from, x: from.x, y: from.y });
            }
            _ => self.shut_part(),
        }
    }
    fn shut_part(&mut self) {
        self.st.desk.open = None;
        if self.shown.sub.take().is_some() {
            self.dirty |= topic::VIEW;
        }
    }
    /// Right goes into what is behind an entry, left and Esc out of it again.
    pub fn desk_key(&mut self, k: VIRTUAL_KEY) -> bool {
        let Some((w, slot, place)) = self.focus else { return false };
        let Some(n) = self.index(w) else { return false };
        match (slot, k) {
            (Slot::Menu | Slot::Sub, VK_RIGHT) => {
                let Some((s, from)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.act.clone(), r)) else { return false };
                if let Act::DeskMore(p, back) = s {
                    let monitor = self.screens[n].m.id;
                    self.desk_more(p, back, At { monitor, slot, from, x: from.x, y: from.y });
                    return true;
                }
                matches!(s, Act::Desk(_))
            }
            (Slot::Sub, VK_LEFT | VK_ESCAPE) => {
                let open = self.st.desk.open;
                self.shut_part();
                let row = self.screens[n].surface(Slot::Menu).and_then(|s| s.page.order().into_iter().find(|p| matches!(s.page.spot(*p).map(|s| &s.act), Some(Act::DeskMore(n, _)) if open == Some(*n))));
                match row {
                    Some(p) => self.focus_on(n, Slot::Menu, p),
                    None => self.show_focus(None),
                }
                true
            }
            _ => false,
        }
    }
    /// After painting: the first entry of what has just been opened by a key.
    pub fn focus_desk(&mut self) {
        if !std::mem::take(&mut self.focus_part) {
            return;
        }
        let Some(n) = self.shown.sub.as_ref().and_then(|p| self.screens.iter().position(|s| s.m.id == p.monitor)) else { return };
        if let Some(p) = self.screens[n].surface(Slot::Sub).and_then(|s| s.page.order().first().copied()) {
            self.focus_on(n, Slot::Sub, p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_frame_goes_from_the_press_to_the_pointer() {
        let s = (1920, 1080);
        assert_eq!(spanned((100, 200), (300, 260), s), rect(100.0, 200.0, 200.0, 60.0));
        assert_eq!(spanned((300, 260), (100, 200), s), spanned((100, 200), (300, 260), s), "whichever way it is drawn");
        assert_eq!(spanned((100, 200), (-500, 4000), s), rect(0.0, 200.0, 100.0, 880.0), "it ends where the screen does");
        assert_eq!(edges(rect(10.0, 20.0, 30.0, 40.0)).map(|e| (e.x, e.y)), [(10.0, 20.0), (39.0, 20.0), (10.0, 20.0), (10.0, 59.0)]);
    }
}
