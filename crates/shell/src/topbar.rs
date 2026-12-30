//! The second bar: on each screen a pair of windows of its own, right below those of everything else.
use crate::acts::At;
use crate::app::App;
use crate::overlay::{Overlay, Slot};
use crate::state::*;
use crate::surface::{px, Cx, Place, Poke, Surface};
use crate::ui::Ctx;
use crate::views::{self, topbar::H, topic};
use crate::win::{self, Button, Ev};
use styled_compose::parts::Lens;
use styled_compose::{Backdrop, Bitmap, Gfx, GlassStyle, Layer};
use styled_core::{rect, Rect};
use styled_motion::{Animated, Motion};
use styled_platform::taskbar::Strip;
use styled_platform::util::Monitor;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;

pub struct TopBar {
    pub m: Monitor,
    /// Of the other things on this screen, and how much larger this is.
    base: f32,
    zoom: f32,
    ctx: Ctx,
    show: isize,
    input: isize,
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    style: GlassStyle,
    wall: Option<Layer>,
    lens: Lens,
    bar: Option<Surface>,
    strip: Option<Strip>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    hover: Option<Place>,
    press: Option<(Place, String, Button)>,
    /// Its menu was open when the mark was pressed, so that click only closes it.
    shut: bool,
    seen: bool,
    /// It takes clicks. Not in a game.
    open: bool,
    /// Out of sight above the edge, and when its window can go too.
    away: bool,
    gone_at: Option<Instant>,
    /// How far it is from its place.
    slide: Animated,
    /// Who was told to keep that in mind.
    told: Option<CompositionPropertySet>,
}

impl TopBar {
    fn new(gfx: &Rc<Gfx>, st: &State, o: &Overlay) -> Result<TopBar> {
        let m = o.m.clone();
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        let make = || {
            let c = &gfx.compositor;
            let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(styled_platform::util::hwnd(show), false)? };
            let root = c.CreateContainerVisual()?;
            target.SetRoot(&root)?;
            Ok(TopBar {
                base: o.scale,
                zoom: 1.0,
                ctx: o.ctx,
                show,
                input,
                gfx: gfx.clone(),
                _target: target,
                root,
                style: GlassStyle::new(gfx, Backdrop::Solid, o.scale, st.pal.shadow, 1.0)?,
                wall: None,
                lens: Lens::new(gfx)?,
                bar: None,
                strip: None,
                region: vec![],
                hover: None,
                press: None,
                shut: false,
                seen: true,
                open: true,
                away: false,
                gone_at: None,
                slide: Animated::new(0.0),
                told: None,
                m: m.clone(),
            })
        };
        let b = make().inspect_err(|_: &Error| {
            win::destroy(input);
            win::destroy(show);
        })?;
        win::under(input, o.show);
        win::under(show, input);
        win::visible(show, true);
        win::visible(input, true);
        Ok(b)
    }
    fn scale(&self) -> f32 {
        self.base * self.zoom
    }
    /// As large as the settings say. Whether that is another size than before.
    fn fit(&mut self, st: &State, o: &Overlay) -> bool {
        let zoom = st.cfg.top.height / H;
        let was = std::mem::replace(&mut self.zoom, zoom);
        self.ctx = Ctx { w: o.ctx.w / zoom, h: o.ctx.h / zoom, ..o.ctx };
        was != zoom
    }
    fn place(&self, st: &State) -> Rect {
        let w = self.ctx.w * st.cfg.top.width;
        rect((self.ctx.w - w) / 2.0, st.cfg.top.begins() / self.zoom, w, H)
    }
    fn restyle(&mut self, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
                l.stretch()?;
                let brush = l.brush().cast()?;
                self.wall = Some(l);
                Backdrop::Wallpaper(brush)
            }
            None => Backdrop::Live,
        };
        self.style = GlassStyle::new(&self.gfx, backdrop, self.scale(), st.pal.shadow, st.cfg.look.round())?;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale(), lens: &self.lens };
        if let Some(s) = &mut self.bar {
            s.redo(&cx, &self.style)?;
        }
        Ok(())
    }
    fn refresh(&mut self, st: &State, motion: Motion, menu: bool, dirty: u32) -> Result<()> {
        let r = self.place(st);
        let k = self.scale();
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: k, lens: &self.lens };
        match &mut self.bar {
            Some(s) => s.update(&cx, &What::TopBar, r, dirty, None)?,
            None => {
                let s = Surface::new(&cx, &self.style, (self.m.w as f32, self.m.h as f32), &What::TopBar, r, (0.5, 0.0))?;
                self.root.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.pop_in((r.cx() * k, 0.0), motion.popover())?;
                self.bar = Some(s);
                self.told = None;
            }
        }
        if let Some(s) = &mut self.bar {
            s.page.turn(&cx, menu)?;
            s.glass.bare(!st.cfg.top.background)?;
            let to = up(self.away, r, k);
            s.glass.lift(to, None)?;
            if self.slide.target() != to {
                self.slide.set(to);
            }
        }
        let p = px(r, k);
        let v = vec![(p.x as i32, p.y as i32, p.right() as i32, p.bottom() as i32, (views::radius(st, &What::TopBar, r.h) * k) as i32)];
        if v != self.region {
            win::region(self.input, &v);
            self.region = v;
        }
        Ok(())
    }
    /// Keep maximised windows below it.
    fn reserve(&mut self, st: &State, on: bool) {
        if !on {
            self.strip = None;
            return;
        }
        let height = (st.cfg.top_height() * self.base).round() as i32;
        self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, true, height);
    }
    /// The part of the screen it is on: `left, top, right, bottom`.
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let (r, m) = (px(self.place(st), self.scale()), &self.m);
        (m.x + r.x as i32, m.y, m.x + r.right() as i32, m.y + r.bottom() as i32)
    }
    /// Over what is full screen as well, even if that has put itself on top. Whether it had to be moved.
    pub fn keep_over(&self, front: isize) -> bool {
        let below = self.here() && styled_platform::wins::lies_over(front, self.show);
        if below {
            win::raise(self.show);
            win::raise(self.input);
        }
        below
    }
    pub fn here(&self) -> bool {
        self.seen && !self.away
    }
    /// Not over what is full screen, there it goes at once. `away`: a window has reached it, so it slides out.
    fn appear(&mut self, st: &State, motion: Motion, on: bool, away: bool, open: bool) {
        if std::mem::replace(&mut self.open, open) != open {
            win::visible(self.input, on && !away && open);
        }
        let (seen, was) = (std::mem::replace(&mut self.seen, on), std::mem::replace(&mut self.away, away));
        if (seen, was) == (on, away) {
            return;
        }
        let spring = if !on || !seen { None } else if away { motion.retreat() } else { motion.panel() };
        let to = up(away, self.place(st), self.scale());
        if let Some(s) = &self.bar {
            let _ = s.glass.lift(to, spring);
        }
        self.slide.go(Instant::now(), to, spring);
        self.gone_at = None;
        if on && away && spring.is_some() {
            self.gone_at = Some(Instant::now() + motion.popover() * 2);
        } else {
            win::visible(self.show, on && !away);
        }
        win::visible(self.input, on && !away && open);
    }
    /// Its window goes once nothing of it can be seen any more.
    fn tick(&mut self, now: Instant) -> Option<Instant> {
        if self.gone_at.is_some_and(|t| t <= now) {
            self.gone_at = None;
            win::visible(self.show, false);
        }
        [self.gone_at, self.bar.as_mut().and_then(|s| s.tick(now))].into_iter().flatten().min()
    }
    fn point(&mut self, st: &State, motion: Motion, at: Option<(f32, f32)>) {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.base * self.zoom, lens: &self.lens };
        let Some(s) = &mut self.bar else { return };
        let hit = at.and_then(|(x, y)| s.local(x, y)).and_then(|(x, y)| s.page.hit(x, y));
        if hit != self.hover {
            self.hover = hit;
            let _ = s.page.hover(&cx, hit);
        }
    }
    fn feel(&mut self, st: &State, motion: Motion, place: Place, at: Option<(f32, f32)>) {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.base * self.zoom, lens: &self.lens };
        if let Some(s) = &mut self.bar {
            let _ = s.page.press(&cx, place, at.map(|(x, y)| (x - s.rect.x, y - s.rect.y)));
            if let Some(key) = s.page.spot(place).and_then(|p| p.pic.clone()) {
                let _ = s.page.poke(&cx, &key, if at.is_some() { Poke::Down } else { Poke::Up });
            }
        }
    }
}
/// How far it is moved up: with its shadow over the edge, or not at all.
fn up(away: bool, r: Rect, scale: f32) -> f32 {
    if away { -((r.bottom() + 28.0) * scale).round() } else { 0.0 }
}
impl Drop for TopBar {
    fn drop(&mut self) {
        // The strip belongs to the window, so it goes first.
        self.strip = None;
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

impl App {
    /// Have it on every screen, or have it no longer, in the size the settings say.
    pub fn build_top(&mut self) {
        if self.st.cfg.top_height() == 0.0 {
            self.tops.clear();
            return;
        }
        let fresh = self.tops.len() != self.screens.len();
        if fresh {
            self.tops = self.screens.iter().filter_map(|o| TopBar::new(&self.gfx, &self.st, o).ok()).collect();
        }
        let mut other = fresh;
        for t in &mut self.tops {
            if let Some(o) = self.screens.iter().find(|o| o.m.id == t.m.id) {
                other |= t.fit(&self.st, o);
            }
        }
        if other {
            self.restyle_top();
        }
        self.dirty |= topic::VIEW;
    }
    pub fn restyle_top(&mut self) {
        let grounds: Vec<_> = self.tops.iter().map(|t| self.ground(t.m.id)).collect();
        for (t, (solid, wall)) in self.tops.iter_mut().zip(grounds) {
            let _ = t.restyle(&self.st, self.motion, solid, wall.as_ref());
        }
    }
    pub fn refresh_top(&mut self, dirty: u32) -> bool {
        let menu = self.shown.menu.as_ref().filter(|p| p.what == What::Menu(Menu::Mark)).map(|p| p.monitor);
        self.tops.iter_mut().all(|t| t.refresh(&self.st, self.motion, menu == Some(t.m.id), dirty).is_ok())
    }
    /// How long until the border of the bar gets to the upper edge of the island, on its way in or out.
    pub fn touch(&self) -> Duration {
        let of = |s: &&Overlay| s.m.id == self.st.main;
        let (Some(t), Some(top)) = (self.tops.iter().find(|t| t.m.id == self.st.main), self.screens.iter().find(of).and_then(|s| s.isle_top())) else { return Duration::ZERO };
        t.slide.until(Instant::now(), top - px(t.place(&self.st), t.scale()).bottom())
    }
    /// Its border has a gap where it goes around the island.
    pub fn open_top(&mut self) {
        let isle = self.screens.iter().find_map(|s| s.mouth().map(|m| (s.m.id, m)));
        for t in &mut self.tops {
            let Some(s) = &t.bar else { continue };
            if let Some(o) = self.screens.iter().find(|o| o.m.id == t.m.id && t.told.as_ref() != Some(&o.bar_y)) {
                if s.glass.tell(&o.bar_y).is_ok() {
                    t.told = Some(o.bar_y.clone());
                }
            }
            let m = isle.as_ref().filter(|i| i.0 == t.m.id).map(|i| &i.1);
            let _ = s.glass.open(m, px(t.place(&self.st), t.scale()).bottom());
        }
    }
    /// The part of a screen that windows can be put in. A bar that hides from them needs no room there.
    pub fn room(&self, monitor: isize) -> Option<Rect> {
        let work = styled_platform::wins::work(monitor)?;
        let bar = self.tops.iter().find(|t| t.m.id == monitor && t.strip.is_some() && self.st.cfg.top.hides);
        Some(bar.map_or(work, |t| styled_core::zones::with_top(work, t.m.y as f32, (self.st.cfg.top_height() * t.base).round())))
    }
    pub fn reserve_top(&mut self) {
        // The icons of the desktop begin below it as well, so the strip is given up only while a window fills the screen.
        let may = !self.run.trial || std::env::var("STYLED_TEST").is_ok_and(|v| v == "strip" || v == "zones");
        let leaves = self.st.cfg.top.leaves();
        for t in &mut self.tops {
            let on = may && !(leaves && self.top_free.contains(&t.m.id));
            t.reserve(&self.st, on);
        }
    }
    pub fn aside_top(&mut self) {
        let stays = self.st.cfg.top.stays();
        let shut: Vec<isize> = self.tops.iter().map(|t| t.m.id).filter(|m| self.only_seen(*m)).collect();
        for t in &mut self.tops {
            t.appear(&self.st, self.motion, stays || !self.game && !self.covered.contains(&t.m.id), self.top_reached.contains(&t.m.id), !shut.contains(&t.m.id));
        }
    }
    pub fn tick_top(&mut self, now: Instant) -> Option<Instant> {
        self.tops.iter_mut().filter_map(|t| t.tick(now)).min()
    }
    /// The part of it that opens this, so that a shortcut opens it there too.
    pub fn top_button(&self, monitor: isize, what: &What) -> Option<Rect> {
        let t = self.tops.iter().find(|t| t.m.id == monitor)?;
        let s = t.bar.as_ref()?;
        let what = if matches!(what, What::Quick(q) if *q != Quick::Tray) { &What::Quick(Quick::Main) } else { what };
        let hit = s.page.out.spots.iter().find(|p| matches!(&p.act, Act::Toggle(w) if w == what))?;
        let r = hit.r.offset(s.rect.x, s.rect.y);
        Some(rect(r.x * t.zoom, r.y * t.zoom, r.w * t.zoom, r.h * t.zoom))
    }
    /// Whether it happened on one of them.
    pub fn top_input(&mut self, e: &Ev) -> bool {
        let (h, x, y) = match *e {
            Ev::Move(h, x, y) | Ev::Press(h, _, x, y) | Ev::Release(h, _, x, y) => (h, x, y),
            Ev::Leave(h) | Ev::Wheel(h, ..) => (h, 0, 0),
            _ => return false,
        };
        let Some(n) = self.tops.iter().position(|t| t.input == h) else { return false };
        let k = self.tops[n].scale();
        let (x, y) = (x as f32 / k, y as f32 / k);
        let (st, motion) = (&self.st, self.motion);
        let marks = self.shown.menu.as_ref().is_some_and(|p| p.what == What::Menu(Menu::Mark) && p.monitor == self.tops[n].m.id);
        let t = &mut self.tops[n];
        match *e {
            Ev::Move(..) => t.point(st, motion, Some((x, y))),
            Ev::Leave(_) => t.point(st, motion, None),
            Ev::Wheel(_, d, ..) => self.turn_volume(d),
            Ev::Press(_, button, ..) => {
                t.point(st, motion, Some((x, y)));
                t.shut = marks;
                if let Some(place) = t.hover {
                    let label = t.bar.as_ref().and_then(|s| s.page.spot(place)).map_or(String::new(), |s| s.label.clone());
                    win::capture(Some(t.input));
                    t.feel(st, motion, place, Some((x, y)));
                    t.press = Some((place, label, button));
                }
                if self.shown.menu.is_some() {
                    self.close_menu();
                }
            }
            Ev::Release(_, button, ..) => {
                let Some((place, label, _)) = t.press.take_if(|p| p.2 == button) else { return true };
                win::capture(None);
                t.feel(st, motion, place, None);
                t.point(st, motion, Some((x, y)));
                let (zoom, monitor, over, shut) = (t.zoom, t.m.id, t.hover == Some(place), t.shut);
                let found = t.bar.as_ref().and_then(|s| Some((s.page.spot(place)?.clone(), s.page.place(place)?.offset(s.rect.x, s.rect.y))));
                let Some((spot, r)) = found.filter(|f| over && f.0.label == label) else { return true };
                let act = match button {
                    Button::Left => spot.act,
                    Button::Right => spot.alt,
                    Button::Middle => return true,
                };
                if shut && matches!(act, Act::Open(What::Menu(Menu::Mark))) {
                    return true;
                }
                // What opens has the scale of everything else, and comes out of the lower edge.
                let from = rect(r.x * zoom, r.y * zoom, r.w * zoom, r.h * zoom);
                let (x, y) = match &act {
                    // The menu of the mark hangs below it.
                    Act::Open(What::Menu(_)) if button == Button::Left => (from.x, self.st.cfg.top_height() + 4.0),
                    _ => (x * zoom, y * zoom),
                };
                self.act(act, At { monitor, slot: Slot::Card, from, x, y });
            }
            _ => {}
        }
        true
    }
}