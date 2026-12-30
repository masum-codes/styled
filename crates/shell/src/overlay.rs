//! One screen: its two windows, the islands and whatever is open above them.
use styled_platform::audio::Of;
use crate::clips::Flight;
use crate::layout;
use crate::state::*;
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use styled_compose::parts::{Frame, Lens};
use styled_compose::play::{Away, Carrier, Cover, Held, Touch};
use styled_compose::{Backdrop, Bitmap, Gfx, GlassStyle, Layer, Mouth, Notch, Thumbs};
use styled_core::config::{Edge, Island, Piece};
use styled_core::{rect, Rect};
use styled_motion::Motion;
use styled_platform::taskbar::Strip;
use styled_platform::util::Monitor;
use styled_platform::wins::Landing;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;

/// Something open on a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub what: What,
    pub monitor: isize,
    /// What it belongs to: an island, a button, the point of a click.
    pub from: Rect,
}

/// A window taken from the bar by its picture, on its way to another place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub win: isize,
    /// The pointer, on the desktop, and where on the picture it holds it, in units of the interface.
    pub at: (i32, i32),
    pub grip: (f32, f32),
    /// The part of the desktop where letting go puts it back.
    pub home: Rect,
    /// Where it goes when it is let go now, if anywhere.
    pub to: Option<Landing>,
}

/// Which island a panel grows out of, if it does.
pub fn grows_from(st: &State, w: &What) -> Option<Island> {
    let above = match w {
        What::Home => st.cfg.on_top(Piece::Clock),
        What::Quick(_) => [Piece::Wifi, Piece::Sound, Piece::Battery].iter().any(|p| st.cfg.on_top(*p)),
        _ => false,
    };
    if st.cfg.bar.floating_panels || above {
        None
    } else {
        panel_owner(w)
    }
}

/// The island that normally expands, even when the panel is set to float.
pub fn panel_owner(w: &What) -> Option<Island> {
    match w {
        What::Home | What::Start | What::Code | What::Shot | What::Update => Some(Island::Pill),
        What::Quick(Quick::Tray) => None,
        What::Quick(_) => Some(Island::Status),
        _ => None,
    }
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Switcher | What::Spot)
}

/// How much of the bar a screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    /// Only the pill, because it has something to say.
    Pill,
    /// Nothing of it, but there is a panel in the middle of the screen.
    Panel,
    /// Nothing at all, and the window is gone too.
    Gone,
}

/// What decides about that.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    /// The bar is not wanted right now.
    pub away: bool,
    /// The pointer called it back.
    pub revealed: bool,
    /// Something belonging to the bar is open.
    pub used: bool,
    pub middle: bool,
    pub news: bool,
}
impl Side {
    pub fn of(s: Scene) -> Side {
        match s {
            _ if !s.away || s.revealed || s.used => Side::Here,
            _ if s.news => Side::Pill,
            _ if s.middle => Side::Panel,
            _ => Side::Gone,
        }
    }
    pub fn shows(self, i: Island) -> bool {
        match self {
            Side::Here => true,
            Side::Pill => i == Island::Pill,
            Side::Panel | Side::Gone => false,
        }
    }
}

#[derive(Default, Clone)]
pub struct Shown {
    pub panel: Option<Panel>,
    /// The settings, in a window of their own.
    pub frame: Option<Panel>,
    pub menu: Option<Panel>,
    /// What is behind an entry of the menu, next to it.
    pub sub: Option<Panel>,
    pub tip: Option<Panel>,
    /// The colour preview outlives hover and the bar itself.
    pub picker: Option<Panel>,
    /// An island under the pointer while it is being dragged, and the pointer's place.
    pub held: Option<(Island, f32)>,
    /// The bar or the dynamic island hangs on the pointer, so it must not lag behind.
    pub placing: bool,
    pub cargo: Option<Cargo>,
}

/// The layers of a screen, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// Beside the menu.
    Sub,
    Menu,
    Sheet,
    Pop,
    /// The dynamic island.
    Isle,
    Bar(Island),
    /// Of the widgets on the desktop, which have windows of their own.
    Card,
}

/// How far the top bar comes out of its border to go around the island.
const BULGE: f32 = 12.0;

pub struct Overlay {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    pub input: isize,
    /// Not a screen, but the window with the settings.
    own: bool,
    /// The screen that one is on.
    pub on: isize,
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    /// The islands, and what opens above them.
    bars: ContainerVisual,
    panels: ContainerVisual,
    touch: Touch,
    style: GlassStyle,
    wall: Option<Layer>,
    lens: Lens,
    thumbs: Thumbs,
    /// Where the windows on their way are shown.
    under: isize,
    thumbs_at: Option<Instant>,
    strip: Option<Strip>,
    pub bar: Vec<(Island, Surface)>,
    /// What takes each of them over the edge and back.
    carriers: Vec<(Island, Carrier)>,
    pop: Option<Surface>,
    sheet: Option<Surface>,
    menu: Option<Surface>,
    sub: Option<Surface>,
    tip: Option<Surface>,
    /// The volume, above everything. Clicks go through it.
    volume: Option<Surface>,
    /// The layouts for a window that is dragged. Clicks go through it as well.
    zones: Option<Surface>,
    /// How far the top bar is from its place right now, as `y`.
    pub bar_y: CompositionPropertySet,
    /// The dynamic island, and its glass.
    isle: Option<Surface>,
    /// The same glass for the dynamic island, which has a size and corners of its own.
    pane: GlassStyle,
    /// How large everything in it is. Its surface counts in units of that size.
    pub zoom: f32,
    /// The picture under the pointer, and the outline and the shade of the place the window goes to.
    cargo: Option<Surface>,
    target: Option<[Frame; 2]>,
    leaving: Vec<(Surface, Option<Carrier>)>,
    /// Drag previews fading out after a drop, and when to remove them.
    fading_drags: Vec<(ContainerVisual, Instant)>,
    /// Sheets over the places where windows are about to open, by app.
    covers: Vec<(String, Cover)>,
    /// Windows that go into their icons, until when, and those that come out of them.
    tucks: Vec<(isize, Option<Instant>)>,
    /// Only one screenshot can own the pill. Fading clipboard drags are independent.
    shot_flight: Option<ContainerVisual>,
    /// What is being dragged out of the stash.
    held: Option<Held>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    pub side: Side,
    /// The pill is out without the others, so it takes the middle of the screen.
    alone: bool,
    /// What was out of sight goes to its new place unseen.
    unseen: bool,
    /// Something is full screen here, and the edge belongs to it.
    kept_off: bool,
    /// All of the screen is ours for a moment, so that the pointer is one that can be seen.
    whole: bool,
    /// The edge does not call the bar.
    sealed: bool,
    hide_at: Option<Instant>,
}

impl Overlay {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        Self::inside(gfx, st, m, show, input).inspect(|o| o.tell_layer()).inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    /// The window with the settings, which is there already and stays when this goes.
    pub fn frame(gfx: &Rc<Gfx>, st: &State, m: &Monitor, h: isize) -> Result<Overlay> {
        Self::inside(gfx, st, m, h, h)
    }
    /// That window has another size or place.
    pub fn fit(&mut self, m: Monitor) {
        let (w, h) = (m.w as f32, m.h as f32);
        (self.ctx.w, self.ctx.h) = (w / self.scale, h / self.scale);
        self.m = m;
        for s in [&self.pop, &self.sheet, &self.menu, &self.sub, &self.tip].into_iter().flatten().chain(self.leaving.iter().map(|l| &l.0)) {
            let _ = s.glass.resize_overlay(w, h);
        }
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize) -> Result<Overlay> {
        let under = win::below(show, m.x, m.y, m.w, m.h)?;
        let scale = m.scale * st.cfg.general.size.factor();
        let c = &gfx.compositor;
        // Not the topmost layer: live pictures of windows go above it.
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(styled_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let (bars, panels) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let glow = st.pal.accent;
        let touch = Touch::new(gfx, (620.0 * scale, 150.0 * scale), glow.alpha(0.55))?;
        root.Children()?.InsertAtTop(&touch.visual)?;
        root.Children()?.InsertAtTop(&bars)?;
        root.Children()?.InsertAtTop(&panels)?;
        let o = Overlay {
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale },
            m: m.clone(),
            scale,
            show,
            input,
            own: show == input,
            on: styled_platform::wins::monitor_of(show),
            gfx: gfx.clone(),
            _target: target,
            bars,
            panels,
            touch,
            style: GlassStyle::new(gfx, Backdrop::Solid, scale, st.pal.shadow, st.cfg.look.round())?,
            wall: None,
            lens: Lens::new(gfx)?,
            thumbs: Thumbs::new(show, under),
            under,
            thumbs_at: None,
            strip: None,
            bar: vec![],
            carriers: vec![],
            pop: None,
            sheet: None,
            menu: None,
            sub: None,
            tip: None,
            volume: None,
            zones: None,
            bar_y: {
                let y = gfx.compositor.CreatePropertySet()?;
                y.InsertScalar(h!("y"), 0.0)?;
                y
            },
            isle: None,
            pane: GlassStyle::new(gfx, Backdrop::Solid, scale, st.pal.shadow, 1.0)?,
            zoom: 1.0,
            cargo: None,
            target: None,
            leaving: vec![],
            fading_drags: vec![],
            covers: vec![],
            tucks: vec![],
            shot_flight: None,
            held: None,
            region: vec![],
            side: Side::Here,
            alone: false,
            unseen: false,
            kept_off: false,
            whole: false,
            sealed: false,
            hide_at: None,
        };
        if !o.own {
            win::visible(show, true);
            win::visible(input, true);
        }
        Ok(o)
    }
    /// Pixels of the window as units of the interface.
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }

    /// Glass made of a blurred picture of the wallpaper; `None` for live blur or a plain colour.
    pub fn restyle(&mut self, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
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
        self.style = GlassStyle::new(&self.gfx, backdrop, self.scale, st.pal.shadow, st.cfg.look.round())?;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.sub, &mut self.tip, &mut self.volume, &mut self.zones, &mut self.cargo].into_iter().flatten()) {
            s.redo(&cx, &self.style)?;
        }
        self.pane = GlassStyle::new(&self.gfx, self.style.backdrop.clone(), self.scale * self.zoom, st.isle_shadow(), 1.0)?;
        let cx = Cx { scale: self.scale * self.zoom, ..cx };
        if let Some(s) = &mut self.isle {
            s.redo(&cx, &self.pane)?;
        }
        self.target = None;
        Ok(())
    }

    /// Keep maximised windows off the bar.
    pub fn reserve(&mut self, st: &State, on: bool) {
        let up = layout::lift(st, self.ctx);
        // Away from the edge it lies over the windows.
        if !on || up > 24.0 {
            self.strip = None;
            return;
        }
        let height = ((layout::STRIP + up) * self.scale).round() as i32;
        self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, st.cfg.bar.edge == Edge::Top, height);
    }
    /// The part of the monitor the bar needs, down to the edge: `left, top, right, bottom`.
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let (m, h) = (&self.m, ((layout::STRIP + 4.0 - layout::MARGIN) * self.scale).round() as i32);
        let up = layout::lift(st, self.ctx);
        if let Some(r) = self.row().filter(|_| up > 0.0) {
            let r = px(r, self.scale);
            return (m.x + r.x as i32, m.y + r.y as i32, m.x + r.right() as i32, m.y + r.bottom() as i32);
        }
        match st.cfg.bar.edge {
            Edge::Bottom => (m.x, m.y + m.h - h, m.x + m.w, m.y + m.h),
            Edge::Top => (m.x, m.y, m.x + m.w, m.y + h),
        }
    }
    /// All of the bar, from its first island to its last, at rest.
    pub fn row(&self) -> Option<Rect> {
        let (l, r) = self.bar.iter().fold((f32::MAX, f32::MIN), |a, b| (a.0.min(b.1.rect.x), a.1.max(b.1.rect.right())));
        // All of them lie on one line, and one of these is always there.
        let pill = self.island(Island::Status).or_else(|| self.island(Island::Apps))?;
        Some(rect(l, pill.cy() - views::bar::PILL_H / 2.0, r - l, views::bar::PILL_H))
    }
    /// The dynamic island, in units of the interface.
    pub fn isle_rect(&self) -> Option<Rect> {
        self.isle.as_ref().map(|s| px(s.rect, self.zoom))
    }
    pub fn forget_strip(&mut self) {
        self.strip = None;
    }

    /// Bring everything on this screen in line with the state.
    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (panel, menu, tip) = (mine(if self.own { &shown.frame } else { &shown.panel }), mine(&shown.menu), mine(&shown.picker).or_else(|| mine(&shown.tip)));
        let sub = mine(&shown.sub).filter(|_| menu.is_some());
        let grown = panel.as_ref().and_then(|p| Some((grows_from(st, &p.what)?, views::size(st, &sh, self.ctx, &p.what))));
        let mut places = if self.own { vec![] } else { layout::islands(st, &sh, &mut self.ctx, grown) };
        if self.alone {
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Pill) {
                p.1.x = layout::put(self.ctx, (st.cfg.bar.place.map_or(0.5, |p| p.0), 0.0), (p.1.w, p.1.h)).x;
            }
        }
        if let Some((i, x)) = shown.held {
            if let Some(p) = places.iter_mut().find(|p| p.0 == i) {
                p.1.x = x - p.1.w / 2.0;
            }
        }
        let bottom = st.cfg.bar.edge == Edge::Bottom;
        let edge = if bottom { (0.5, 1.0) } else { (0.5, 0.0) };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        let mut old = std::mem::take(&mut self.bar);
        for (i, r) in &places {
            let what = panel.as_ref().map(|p| &p.what).filter(|_| grown.is_some_and(|(owner, _)| owner == *i)).cloned().unwrap_or(What::Island(*i));
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    let held = shown.held.is_some_and(|h| h.0 == *i);
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    // Growing swings a little, going back does not.
                    let spring = match panel {
                        _ if held || unseen || shown.placing => None,
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        _ => motion.panel(),
                    };
                    s.update(&cx, &what, *r, dirty, spring)?;
                    if opens || held {
                        s.glass.lift(0.0, motion.feedback())?;
                        // Panels lie above the other islands.
                        if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                            self.bars.Children()?.Remove(&c.visual)?;
                            self.bars.Children()?.InsertAtTop(&c.visual)?;
                        }
                    }
                    let opens = match i {
                        Island::Apps => Some(What::Start),
                        Island::Tray => Some(What::Widget(Island::Tray)),
                        _ => None,
                    };
                    if let Some(w) = opens {
                        s.page.turn(&cx, panel.as_ref().is_some_and(|p| p.what == w))?;
                    }
                    self.bar.push((*i, s));
                }
                None => {
                    let s = Surface::new(&cx, &self.style, size, &what, *r, edge)?;
                    let c = Carrier::new(&self.gfx, &s.glass)?;
                    self.bars.Children()?.InsertAtTop(&c.visual)?;
                    if first || !self.side.shows(*i) {
                        c.stow()?;
                        s.glass.show()?;
                    } else {
                        s.glass.pop_in(px(*r, self.scale).center_point(), motion.popover())?;
                    }
                    self.carriers.push((*i, c));
                    self.bar.push((*i, s));
                }
            }
        }
        for (i, s) in old {
            s.glass.pop_out(motion.popover())?;
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            self.leaving.push((s, c));
        }

        if first && !self.own {
            self.carry(st, motion, None, |i| self.side.shows(i).then_some(true));
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };

        // What floats: at most one popover, one sheet, one menu, one tooltip.
        let floating = |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grown.is_none() && in_the_middle(&p.what) == sheet);
        let apps = places.iter().find(|i| i.0 == Island::Apps && st.cfg.bar.magnify).map(|i| i.1);
        let root = menu.as_ref().map_or(Rect::default(), |p| layout::at(st, cx.ctx, p.from.x, p.from.y, views::size(st, &sh, cx.ctx, &p.what)));
        let own = self.own;
        let rect_of = |p: &Panel| {
            let s = views::size(st, &sh, cx.ctx, &p.what);
            match &p.what {
                What::Settings(_) if own => rect(0.0, 0.0, cx.ctx.w, cx.ctx.h),
                What::Spot => layout::search(st, cx.ctx, s),
                w if in_the_middle(w) => layout::middle(cx.ctx, s),
                // Only what belongs to an entry comes out of something with a size.
                What::Menu(_) if p.from.w > 0.0 => layout::beside(st, cx.ctx, root, p.from.y, s),
                What::Menu(_) => layout::at(st, cx.ctx, p.from.x, p.from.y, s),
                // It says itself where it is.
                What::Clips => layout::held(cx.ctx, rect(p.from.x, p.from.y, s.0, s.1)),
                // It grows upwards.
                What::Run => layout::held(cx.ctx, rect(p.from.x, p.from.bottom() - s.1, s.0, s.1)),
                _ if layout::in_top(st, p.from) => layout::below(st, cx.ctx, p.from, s),
                // Magnified apps reach above the bar.
                What::Tip(_) => layout::above(st, cx.ctx, p.from, s, if apps.is_some_and(|a| a.contains(p.from.cx(), p.from.cy())) { 19.0 } else { 9.0 }),
                w if st.cfg.bar.floating_panels && panel_owner(w).is_some() => layout::popover(st, cx.ctx, p.from, s),
                _ => layout::above(st, cx.ctx, p.from, s, 10.0),
            }
        };
        let k = self.scale;
        // The button something comes out of and goes back into.
        let mouth = |p: &Panel, r: Rect, anchor: (f32, f32)| {
            let at = match &p.what {
                What::Menu(_) if p.from.w > 0.0 => (if r.x < root.x { r.right() } else { r.x }, p.from.cy()),
                What::Menu(_) => (p.from.x, p.from.y),
                _ if anchor == (0.5, 0.5) => (r.cx(), r.cy()),
                _ => (p.from.cx(), if bottom && !layout::in_top(st, p.from) { r.bottom() } else { r.y }),
            };
            (at.0 * k, at.1 * k)
        };
        let slots = [(&mut self.pop, floating(&panel, false), edge), (&mut self.sheet, floating(&panel, true), (0.5, 0.5)), (&mut self.menu, menu, (0.0, 0.0)), (&mut self.sub, sub, (0.0, 0.0)), (&mut self.tip, tip, edge)];
        for (slot, want, anchor) in slots {
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => {
                    let r = rect_of(&p);
                    let jump = matches!(p.what, What::Menu(_)) && s.what != p.what;
                    let jump = jump || own && matches!(p.what, What::Settings(_));
                    s.update(&cx, &p.what, r, dirty, if jump { None } else { motion.follow().filter(|_| s.what == p.what).or(motion.panel()) })?;
                    s.glass.belongs_to(mouth(&p, r, anchor));
                }
                (None, Some(p)) => {
                    let r = rect_of(&p);
                    let anchor = match p.what {
                        What::Clips | What::Run => (0.5, 0.5),
                        _ if anchor == edge && layout::in_top(st, p.from) => (0.5, 0.0),
                        _ => anchor,
                    };
                    let s = Surface::new(&cx, &self.style, size, &p.what, r, anchor)?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    let time = if p.what == What::Switcher { motion.popover().mul_f32(0.6) } else { motion.popover() };
                    let at = mouth(&p, r, anchor);
                    // What belongs to a button comes out of it. Previews and hints only appear.
                    if own && matches!(p.what, What::Settings(_)) {
                        s.glass.show()?;
                    } else if matches!(p.what, What::Menu(_)) || anchor != (0.5, 0.5) && !matches!(p.what, What::Tip(_) | What::Windows(_) | What::Switcher) {
                        s.pour(&cx, at)?;
                    } else {
                        s.glass.pop_in(at, time)?;
                    }
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    s.glass.pop_out(motion.popover().mul_f32(0.8))?;
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        if own {
            return Ok(());
        }
        if st.volume_shows() {
            let pill = places.iter().find(|p| p.0 == Island::Pill).map(|p| p.1);
            // That of an app belongs to its icon, and to its windows once they are shown.
            let app = st.volume_of.as_ref().map(|h| &h.id);
            let icon = self.bar.iter().find(|b| b.0 == Island::Apps && app.is_some()).and_then(|(_, s)| {
                let spot = s.page.out.spots.iter().find(|p| matches!(&p.act, Act::App(id) if Some(id) == app))?;
                Some(spot.r.offset(s.rect.x, s.rect.y))
            });
            let windows = self.pop.as_ref().filter(|s| matches!(&s.what, What::Windows(id) if Some(id) == app)).map(|s| s.rect);
            let from = icon.or(pill).or_else(|| self.row()).unwrap_or(rect(self.ctx.w / 2.0, 0.0, 0.0, 0.0));
            let mut r = layout::popover(st, self.ctx, from, views::size(st, &sh, self.ctx, &What::Volume));
            // It lies over an open panel as if it were a part of it. That of an app stays with its icon, unless the panel is in the way.
            let panel = self.pop.as_ref().filter(|s| panel_owner(&s.what).is_some()).map(|s| s.rect).filter(|p| icon.is_none() || p.x < r.right() && r.x < p.right());
            if let Some(w) = windows.or(panel) {
                (r.x, r.w) = (w.x, w.w);
            }
            // A panel may have grown out of the pill, or float above it.
            let open: Vec<Rect> = pill.filter(|_| grown.is_some()).into_iter().chain([&self.tip, &self.pop, &self.menu, &self.sub].into_iter().flatten().map(|s| s.rect)).collect();
            let r = layout::past(st, self.ctx, r, &open);
            match self.volume.as_mut() {
                Some(s) => s.update(&cx, &What::Volume, r, dirty, motion.follow().or(motion.panel()))?,
                None => {
                    let s = Surface::new(&cx, &self.style, size, &What::Volume, r, edge)?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    let y = if bottom { r.bottom() } else { r.y };
                    s.glass.pop_in((r.cx() * self.scale, y * self.scale), motion.popover())?;
                    self.volume = Some(s);
                }
            }
        } else if let Some(s) = self.volume.take() {
            s.glass.pop_out(motion.popover().mul_f32(0.8))?;
            self.leaving.push((s, None));
        }
        self.dynamic(st, motion, shown.placing, dirty)?;
        self.offer(st, motion, dirty)?;
        self.haul(st, motion, shown.cargo.as_ref(), dirty)?;
        if self.cargo.is_none() {
            self.pictures(motion);
        }
        self.mask(st);
        Ok(())
    }

    /// Where the layouts are: at the top, below what is there already.
    pub fn zones_at(&self, st: &State) -> Rect {
        let s = views::zones::size(self.ctx);
        let top = st.cfg.top_height();
        let mut r = rect(((self.ctx.w - s.0) / 2.0).round(), if top > 0.0 { top + 8.0 } else { layout::MARGIN }, s.0, s.1);
        let bar = self.row().filter(|_| st.cfg.bar.edge == Edge::Top && self.side == Side::Here);
        for o in [self.isle_rect(), bar].into_iter().flatten() {
            if o.x < r.right() && r.x < o.right() && o.y < r.bottom() && o.bottom() < self.ctx.h / 3.0 {
                r.y = r.y.max(o.bottom() + 8.0);
            }
        }
        r
    }
    fn offer(&mut self, st: &State, motion: Motion, dirty: u32) -> Result<()> {
        if st.zone.as_ref().is_some_and(|z| z.monitor == self.m.id) {
            let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
            match self.zones.as_mut() {
                // It stays where it came, whatever the island does meanwhile.
                Some(s) => {
                    let r = s.rect;
                    s.update(&cx, &What::Zones, r, dirty, motion.panel())?
                }
                None => {
                    let r = self.zones_at(st);
                    let s = Surface::new(&cx, &self.style, (self.m.w as f32, self.m.h as f32), &What::Zones, r, (0.5, 0.0))?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    s.glass.pop_in((r.cx() * self.scale, r.y * self.scale), motion.popover())?;
                    self.zones = Some(s);
                }
            }
        } else if let Some(s) = self.zones.take() {
            s.glass.pop_out(motion.popover().mul_f32(0.8))?;
            self.leaving.push((s, None));
        }
        Ok(())
    }

    /// The gap that the island needs in the border of the top bar.
    pub fn mouth(&self) -> Option<Mouth> {
        self.isle.as_ref()?.glass.mouth()
    }
    /// Something of another colour is behind the island.
    pub fn shade_isle(&mut self, st: &State) -> Result<()> {
        self.pane = GlassStyle::new(&self.gfx, self.style.backdrop.clone(), self.scale * self.zoom, st.isle_shadow(), 1.0)?;
        self.isle.as_ref().map_or(Ok(()), |s| s.glass.darken(&self.pane, st.isle_shadow()))
    }
    /// What is on both sides of the island, just beyond its shadow: `left, top, width, height` on the desktop.
    pub fn beside_isle(&self) -> Option<[(i32, i32, i32, i32); 2]> {
        let k = self.scale * self.zoom;
        let r = px(self.isle.as_ref()?.rect, k);
        let (m, wide) = (&self.m, (24.0 * k) as i32);
        let away = (40.0 * k) as i32;
        let (y, h) = (m.y + r.y.max(0.0) as i32, (r.h + 20.0 * k) as i32);
        Some([m.x + r.x as i32 - away - wide, m.x + r.right() as i32 + away].map(|x| (x.clamp(m.x, m.x + m.w - wide), y, wide, h)))
    }
    /// Where the island begins, in pixels of this screen.
    pub fn isle_top(&self) -> Option<f32> {
        self.isle.as_ref().map(|s| s.rect.y * self.scale * self.zoom)
    }
    /// The dynamic island is on the main screen only.
    fn dynamic(&mut self, st: &State, motion: Motion, placing: bool, dirty: u32) -> Result<()> {
        let shows = self.m.id == st.main && st.isle().is_some();
        if !shows {
            if let Some(s) = self.isle.take() {
                s.glass.pop_out(motion.popover())?;
                self.leaving.push((s, None));
                if self.side == Side::Gone {
                    self.hide_at = Some(Instant::now() + motion.popover() + Duration::from_millis(60));
                }
            }
            return Ok(());
        }
        // The bar was hidden, and the window with it.
        if self.side == Side::Gone && self.isle.is_none() {
            self.wake();
        }
        let z = st.cfg.island.size;
        if z != self.zoom {
            self.zoom = z;
            self.pane = GlassStyle::new(&self.gfx, self.style.backdrop.clone(), self.scale * z, st.isle_shadow(), 1.0)?;
            if let Some(s) = self.isle.take() {
                self.panels.Children()?.Remove(&s.glass.root)?;
            }
        }
        let (w, h) = views::dynamic::size(st);
        let s = ((w * z).min(self.ctx.w - 2.0 * layout::MARGIN), h * z);
        let up = layout::lift(st, self.ctx);
        let joined = st.attached();
        let r = match st.cfg.island.place.filter(|_| !st.cfg.docked()) {
            Some(p) => layout::put(self.ctx, p, s),
            // In the second bar. What is higher hangs out of it.
            None if st.cfg.docked() => {
                let from = st.cfg.top.begins();
                let y = from + ((st.cfg.top.height + if joined { BULGE } else { 0.0 } - s.1) / 2.0).max(2.0);
                // Without the bar it is where it is when there is none.
                rect(((self.ctx.w - s.0) / 2.0).round(), if st.in_bar() { y } else { 8.0 }, s.0, s.1)
            }
            // Below the bar, if that is up there.
            None => rect(((self.ctx.w - s.0) / 2.0).round(), if st.cfg.bar.edge == Edge::Top && up < 60.0 { 76.0 + up } else { 8.0 }, s.0, s.1),
        };
        let from = if r.cy() > self.ctx.h / 2.0 { r.bottom() } else { r.y };
        let r = px(r, 1.0 / z);
        let ctx = Ctx { w: self.ctx.w / z, h: self.ctx.h / z, ..self.ctx };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx, scale: self.scale * z, lens: &self.lens };
        match self.isle.as_mut() {
            Some(s) => {
                let spring = if placing { None } else if r.w * r.h < s.rect.w * s.rect.h { motion.retreat() } else { motion.panel() };
                s.update(&cx, &What::Dynamic, r, dirty, spring)?
            }
            None => {
                let s = Surface::new(&cx, &self.pane, (self.m.w as f32, self.m.h as f32), &What::Dynamic, r, (0.5, 0.0))?;
                self.panels.Children()?.InsertAtBottom(&s.glass.root)?;
                s.glass.pop_in((r.cx() * cx.scale, from * self.scale), motion.popover())?;
                self.isle = Some(s);
                if self.kept_off {
                    self.raise();
                }
            }
        }
        if let Some(s) = &self.isle {
            s.glass.bare(joined)?;
            // The bar goes around it, in its own glass and with its own border.
            let k = self.scale;
            let edge = ((st.cfg.top.begins() + st.cfg.top.height) * k).round();
            // As round as the island is set to be, square ones too. A curve needs a little of a size.
            let round = st.cfg.island.round();
            let of = |w: f32, h: f32| ((w * round).max(0.5) * k, (h * round).max(0.5) * k);
            s.glass.notch(joined.then(|| {
                let n = Notch { edge, tall: (BULGE * k).round(), flare: of(12.0, BULGE / 2.0), least: of(12.0, BULGE / 2.0), room: 6.0 * k, tint: st.pal.tint.1, line: st.pal.edge().0[3].1 };
                (n, &self.bar_y)
            }))?;
        }
        Ok(())
    }

    /// The panel follows the pointer that holds it. Where clicks count is set when it is let go.
    pub fn move_pop(&mut self, st: &State, motion: Motion, slot: Slot, r: Rect) {
        let _ = self.with(st, motion, slot, |cx, s| s.move_to(cx, r));
    }
    pub fn drop_pop(&mut self, st: &State) {
        self.mask(st);
    }

    /// The picture of a carried window, if any of it is on this screen.
    fn card(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = views::widgets::PREVIEW;
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.monitor == self.m.id) || self.card(c).is_some()
    }
    /// The pointer moves with a window, or without one again. Screens next to each other each show
    /// their part of the picture.
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, dirty: u32) -> Result<()> {
        let zone = st.zone.as_ref().and_then(|z| z.to);
        if cargo.is_none() && zone.is_none() && self.cargo.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.card(c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                // At once: it takes the place of what the pointer was on.
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.show()?;
                self.cargo = Some(s);
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                s.glass.pop_out(motion.popover())?;
                self.leaving.push((s, None));
                self.thumbs.clear();
            }
            (None, None) => {}
        }
        if self.cargo.is_some() {
            self.thumbs_at = None;
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale * self.style.round);
        }

        let k = self.scale;
        let to = cargo.and_then(|c| c.to).or(zone).filter(|l| l.monitor == self.m.id).map(|l| l.seen.offset(-self.m.x as f32, -self.m.y as f32).inset(3.0 * k, 3.0 * k));
        match (to, &self.target) {
            (Some(to), t) => {
                if t.is_none() {
                    let accent = st.pal.accent;
                    let f = [Frame::new(&self.gfx, size, (2.0 * k).round(), accent)?, Frame::new(&self.gfx, size, 0.0, accent.alpha(0.12))?];
                    for f in &f {
                        self.panels.Children()?.InsertAtBottom(&f.visual)?;
                    }
                    self.target = Some(f);
                }
                for f in self.target.iter().flatten() {
                    // It opens out of the picture, or out of the layouts.
                    if let (None, Some(r)) = (f.at(), card.as_ref().map(|c| c.1).or(self.zones.as_ref().map(|s| s.rect))) {
                        f.go(px(r, k), 15.0 * k, None, motion.popover())?;
                    }
                    f.go(to, 11.0 * k, motion.follow(), motion.popover())?;
                }
            }
            (None, Some(t)) => {
                for f in t {
                    f.hide(motion.popover())?;
                }
            }
            (None, None) => {}
        }
        Ok(())
    }
    /// The open popover and what is between it and the edge, on the desktop.
    pub fn nest(&self, st: &State) -> Option<Rect> {
        let r = self.pop.as_ref()?.rect;
        let up = layout::lift(st, self.ctx);
        let r = if st.cfg.bar.edge == Edge::Bottom { rect(r.x, r.y, r.w, (self.ctx.h - up - r.y).max(r.h)) } else { rect(r.x, up.min(r.y), r.w, r.bottom() - up.min(r.y)) };
        Some(px(r, self.scale).offset(self.m.x as f32, self.m.y as f32))
    }
    /// Live pictures of windows belong to the compositor, not to our glass, so they are placed by hand.
    fn pictures(&mut self, motion: Motion) {
        let list = self.wanted_pictures();
        if list.is_empty() {
            self.thumbs.clear();
            self.thumbs_at = None;
        } else {
            self.thumbs_at = Some(Instant::now() + if self.sheet.is_some() { motion.content_out() / 2 } else { motion.popover() });
        }
    }
    fn wanted_pictures(&self) -> Vec<(isize, Rect)> {
        let k = self.scale;
        [&self.sheet, &self.pop, &self.cargo].into_iter().flatten().flat_map(|s| s.page.out.thumbs.iter().map(move |(h, r)| (*h, px(r.offset(s.rect.x, s.rect.y), k)))).collect()
    }

    /// Take clicks exactly where there is glass.
    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if self.whole {
            v.push((0, 0, self.m.w, self.m.h, 0));
        }
        if self.side != Side::Here && !self.kept_off && !self.sealed {
            // A thread at the edge brings the bar back.
            let strip = (2.0 * k).round().max(2.0) as i32;
            let y = if st.cfg.bar.edge == Edge::Bottom { self.m.h - strip } else { 0 };
            v.push((0, y, self.m.w, y + strip, 0));
        }
        let resting: Vec<Rect> = self.bar.iter().filter(|b| self.side.shows(b.0) && matches!(b.1.what, What::Island(_))).map(|b| b.1.rect).collect();
        for r in resting {
            let r = px(self.to_the_edge(st, r), k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        for s in self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1).chain([&self.pop, &self.sheet, &self.menu, &self.sub, &self.isle].into_iter().flatten()) {
            let k = if s.what == What::Dynamic { k * self.zoom } else { k };
            let r = px(s.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (views::radius(st, &s.what, s.rect.h) * k) as i32));
        }
        if v != self.region {
            win::region(self.input, &v);
            self.region = v;
            self.tell_layer();
        }
    }

    /// The part between the middle of an island and the edge of the screen. It belongs to the island
    /// too: the edge is easy to hit, and the pointer is there when it has called the bar.
    fn to_the_edge(&self, st: &State, r: Rect) -> Rect {
        match st.cfg.bar.edge {
            _ if layout::lift(st, self.ctx) > 4.0 => r,
            Edge::Bottom => rect(r.x, r.cy(), r.w, self.ctx.h - r.cy()),
            Edge::Top => rect(r.x, 0.0, r.w, r.cy()),
        }
    }

    /// The places whose list changed under its chrome since anyone asked.
    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Sheet, &mut self.sheet), (Slot::Menu, &mut self.menu), (Slot::Sub, &mut self.sub), (Slot::Isle, &mut self.isle)] {
            if let Some(s) = s {
                if std::mem::take(&mut s.swapped) {
                    out.push(slot);
                }
            }
        }
        for s in [&mut self.tip, &mut self.volume, &mut self.zones, &mut self.cargo].into_iter().flatten() {
            s.swapped = false;
        }
        out
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Sub => self.sub.as_ref(),
            Slot::Menu => self.menu.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Isle => self.isle.as_ref(),
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
            Slot::Card => None,
        }
    }
    /// Do something to a surface that may paint.
    pub fn with<R>(&mut self, st: &State, motion: Motion, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let scale = if s == Slot::Isle { self.scale * self.zoom } else { self.scale };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale, lens: &self.lens };
        let surface = match s {
            Slot::Sub => self.sub.as_mut(),
            Slot::Menu => self.menu.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Isle => self.isle.as_mut(),
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
            Slot::Card => None,
        }?;
        Some(f(&cx, surface))
    }
    /// What is at a point, from the top layer down.
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        let mut slots = vec![Slot::Sub, Slot::Menu, Slot::Sheet, Slot::Pop, Slot::Isle];
        // An open panel covers its neighbours.
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.side.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        slots.extend(open.into_iter().chain(rest).map(|b| Slot::Bar(b.0)));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            let z = if s == Slot::Isle { self.zoom } else { 1.0 };
            let (x, y) = (x / z, y / z);
            let below = || matches!(f.what, What::Island(_)).then(|| self.to_the_edge(st, f.rect)).filter(|e| e.contains(x, y)).map(|_| (x - f.rect.x, f.rect.h / 2.0));
            let (lx, ly) = f.local(x, y).or_else(below)?;
            Some((s, f.page.hit(lx, ly)))
        })
    }
    pub fn spot(&self, s: Slot, p: Place) -> Option<(&Spot, Rect)> {
        let f = self.surface(s)?;
        let r = f.page.place(p)?.offset(f.rect.x, f.rect.y);
        Some((f.page.spot(p)?, if s == Slot::Isle { px(r, self.zoom) } else { r }))
    }
    pub fn island(&self, i: Island) -> Option<Rect> {
        self.bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)
    }

    /// The pointer is over the apps, at `x` in units of the interface, or no longer there.
    pub fn magnify(&self, x: Option<f32>, motion: Motion) {
        let _ = match x {
            Some(x) => {
                let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
                self.lens.follow((x - left) * self.scale)
            }
            None => Ok(()),
        }
        .and_then(|_| self.lens.strength(x.is_some() as u8 as f32, motion.popover()));
    }
    pub fn lens_to(&self, x: f32) {
        let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
        let _ = self.lens.follow((x - left) * self.scale);
    }

    pub fn levels(&self, of: Of, v: &[f32; 5], time: Duration) {
        for s in self.bar.iter().map(|b| &b.1).chain(&self.isle).chain(&self.sheet) {
            s.page.levels(of, v, time);
        }
    }
    /// Whose bars are to be seen here.
    pub fn waves(&self) -> impl Iterator<Item = Of> + '_ {
        self.isle.iter().chain(&self.sheet).chain(self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1)).flat_map(|s| s.page.waves())
    }

    /// Send islands over the edge (`false`) or bring them back (`true`), in a wave that starts at
    /// `from`, a place along the bar, or ends there. Returns how long the last one is on its way.
    fn carry(&self, st: &State, motion: Motion, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let x = from.unwrap_or(self.ctx.w / 2.0);
        let dy = if st.cfg.bar.edge == Edge::Bottom { 76.0 + layout::lift(st, self.ctx) } else { -76.0 - layout::lift(st, self.ctx) } * self.scale;
        // The pill alone comes out from below itself.
        let far = |r: Rect| if self.alone { 0.0 } else { (r.x - x).max(x - r.right()).max(0.0) };
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let (first, last) = list.iter().map(|l| far(l.1.rect)).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        for (i, s, c, on) in list {
            let f = far(s.rect);
            // Gathered under the pointer, from where they spread out.
            let pull = if self.alone { 0.0 } else { ((x - s.rect.cx()) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let _ = if on {
                let after = motion.wave(f - first);
                if i == Island::Apps {
                    let _ = s.page.emerge(&cx, x - s.rect.x, after);
                }
                // What grows from less swings further, so the place of the pointer stands out.
                let near = (1.0 - f / 600.0).max(0.0);
                c.enter(Away { x: pull, y: dy, scale: 0.66 - 0.36 * near }, motion.emerge(near), after, motion.content_out())
            } else {
                // The furthest go first, the last one is where the pointer was.
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                c.leave(Away { x: pull * 0.6, y: dy, scale: 0.72 }, motion.sink(), after, motion.popover())
            };
        }
        longest + motion.popover()
    }

    /// Step aside, or come back. `from`: where along the bar the pointer is, if it is on this screen.
    pub fn step_aside(&mut self, st: &State, motion: Motion, side: Side, from: Option<f32>) {
        let was = std::mem::replace(&mut self.side, side);
        if was == side {
            return;
        }
        if side.shows(Island::Pill) {
            let alone = side == Side::Pill;
            self.unseen |= !was.shows(Island::Pill) && self.alone != alone;
            self.alone = alone;
        }
        let time = self.carry(st, motion, from, |i| Some(side.shows(i)).filter(|on| *on != was.shows(i)));
        if side == Side::Gone {
            // Gone from the screen altogether, so the system can hand it to the video or the game.
            self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
            if !self.kept_off {
                win::raise(self.input);
            }
        } else if was == Side::Gone {
            self.wake();
        }
        self.mask(st);
    }
    fn wake(&mut self) {
        self.hide_at = None;
        win::visible(self.show, true);
        win::raise(self.show);
        win::raise(self.input);
    }
    /// Leave the edge to what is full screen: neither the pointer nor clicks end up with us there.
    /// Whether that is new.
    pub fn keep_off(&mut self, st: &State, on: bool, sealed: bool) -> bool {
        let new = std::mem::replace(&mut self.kept_off, on) != on;
        if std::mem::replace(&mut self.sealed, sealed) != sealed || new {
            self.mask(st);
        }
        new
    }
    pub fn take_whole(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.whole, on) != on {
            self.mask(st);
        }
    }
    /// The island stays over what is full screen, even if that has put itself on top.
    pub fn keep_over(&self, front: isize, top: bool) {
        if top || self.isle.is_some() && styled_platform::wins::lies_over(front, self.show) {
            self.raise();
        }
    }
    /// The pointer touches the edge where the bar is hidden: answer at once.
    pub fn touched(&mut self, st: &State, motion: Motion, x: f32) {
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        if self.side == Side::Gone {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let _ = self.touch.at(x * self.scale, if st.cfg.bar.edge == Edge::Bottom { self.m.h as f32 } else { 0.0 }, time);
    }
    /// An island rises to meet the pointer.
    pub fn lift(&self, st: &State, i: Island, up: bool, motion: Motion) {
        let Some(s) = self.surface(Slot::Bar(i)).filter(|s| i != Island::Apps && (!up || matches!(s.what, What::Island(_)))) else { return };
        let dy = if st.cfg.bar.edge == Edge::Bottom { -3.0 } else { 3.0 } * self.scale;
        let _ = s.glass.lift(if up && !motion.reduced { dy.round() } else { 0.0 }, motion.follow());
    }
    /// Would something of this size show here, with the pointer there on the desktop?
    pub fn touches(&self, (w, h): (f32, f32), at: (i32, i32)) -> bool {
        // As it leans, it takes a little more.
        let (x, y, r) = (at.0 - self.m.x, at.1 - self.m.y, (w.max(h) * self.scale) as i32 + 40);
        x > -r && x < self.m.w + r && y > -r && y < self.m.h + r
    }
    /// Something of the stash hangs on the pointer. Screens next to each other show their part of it.
    pub fn hold(&mut self, motion: Motion, b: &Bitmap, size: (f32, f32), at: (i32, i32), lean: f32) -> Result<()> {
        let k = self.scale;
        if self.held.is_none() {
            if !self.touches(size, at) {
                return Ok(());
            }
            let (w, h) = ((size.0 * k).round(), (size.1 * k).round());
            // By its lower part, so that the place it goes to can be seen.
            let v = Held::new(&self.gfx, b, (w, h), (w / 2.0, h * 0.86), k, motion.follow())?;
            self.panels.Children()?.InsertAtTop(&v.root)?;
            self.held = Some(v);
            // Over windows that stay on top as well.
            self.raise();
        }
        let v = self.held.as_ref().unwrap();
        v.at((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32)?;
        v.lean(lean, motion.swing())
    }
    /// The button is up. What was held goes into the program below, or is gone at once.
    pub fn let_go(&mut self, motion: Motion, gently: bool) {
        let Some(v) = self.held.take() else { return };
        let time = if gently { motion.popover() } else { Duration::ZERO };
        if !time.is_zero() {
            let _ = v.leave(motion.retreat(), time);
        }
        self.fading_drags.push((v.root, Instant::now() + time));
    }
    pub fn end_flight(&mut self) -> bool {
        let Some(v) = self.shot_flight.take() else { return false };
        let _ = self.panels.Children().and_then(|c| c.Remove(&v));
        true
    }
    /// The picture of a screenshot flies from the pointer into the pill. Says when it is there; `None`
    /// if it cannot go.
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        if st.pill() != Pill::Shot {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let pill = self.surface(Slot::Bar(Island::Pill)).filter(|s| !time.is_zero() && self.side.shows(Island::Pill) && matches!(s.what, What::Island(_)))?.rect;
        let to = px(views::bar::shot_place(st)?.offset(pill.x, pill.y), k);
        // As large as the pointer can hold, and all of it on the screen.
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).clamp(12.0 * k, (all as f32 - size - 12.0 * k).max(12.0 * k));
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = styled_compose::play::fly(&self.gfx, b, k, from, to, views::bar::SHOT_ROUND * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.shot_flight = Some(v);
        Some(time)
    }
    /// Where the icon of an app is, in pixels of the screen.
    fn icon_of(&self, id: &str) -> Option<Rect> {
        let s = self.surface(Slot::Bar(Island::Apps))?;
        // An app without an icon of its own here comes out of the middle of the others.
        let r = s.page.picture(id).map_or(rect(s.rect.cx() - 14.0, s.rect.cy() - 14.0, 28.0, 28.0), |r| r.offset(s.rect.x, s.rect.y));
        Some(px(r, self.scale))
    }
    /// The corners of a window at `to`. One that is as wide as the screen has none.
    fn window_round(&self, to: Rect) -> f32 {
        if to.w >= self.m.w as f32 - 2.0 {
            0.0
        } else {
            8.0 * self.m.scale
        }
    }
    /// A window at `place` on the desktop slips into its icon, or with `back` comes out of it and then stays until `landed`.
    pub fn tuck(&mut self, motion: Motion, id: &str, h: isize, place: Rect, back: bool) -> Option<Duration> {
        let time = motion.tuck();
        if time.is_zero() || self.kept_off || place.w < 40.0 || place.h < 40.0 {
            return None;
        }
        let icon = self.icon_of(id)?;
        let win = place.offset(-self.m.x as f32, -self.m.y as f32);
        let round = self.window_round(win);
        if self.side == Side::Gone && self.isle.is_none() {
            self.wake();
        } else {
            self.raise();
        }
        let ok = self.thumbs.tuck(h, win, icon, back, round, time);
        self.tucks.retain(|r| r.0 != h);
        if !ok {
            self.rest();
            return None;
        }
        self.tucks.push((h, (!back).then(|| Instant::now() + time)));
        Some(time)
    }
    /// It is about to go there: until its program has put it away, its picture lies over it. Where on the screen.
    pub fn lay_over(&mut self, motion: Motion, id: &str, h: isize, place: Rect) -> Option<Rect> {
        if motion.tuck().is_zero() || self.kept_off || place.w < 40.0 || place.h < 40.0 || self.icon_of(id).is_none() {
            return None;
        }
        let win = place.offset(-self.m.x as f32, -self.m.y as f32);
        let round = self.window_round(win);
        if self.side == Side::Gone && self.isle.is_none() {
            self.wake();
        } else {
            self.raise();
        }
        self.tucks.retain(|r| r.0 != h);
        let lies = self.thumbs.hold(h, win, round);
        if lies.is_some() {
            self.tucks.push((h, None));
        } else {
            self.rest();
        }
        lies.map(|r| r.offset(self.m.x as f32, self.m.y as f32))
    }
    /// Stills are laid under what we show here, not over it.
    fn tell_layer(&self) {
        let (x, y) = (self.m.x, self.m.y);
        let spared = self.region.iter().map(|b| [b.0 + x, b.1 + y, b.2 + x, b.3 + y, b.4]).collect();
        styled_platform::still::layer(self.m.id, [x, y, x + self.m.w, y + self.m.h], self.under, spared);
    }
    /// A window that was maximised, or got its size back, gets there.
    pub fn grow(&mut self, motion: Motion, g: &styled_platform::still::Grown) -> Option<Duration> {
        let time = motion.grow();
        if time.is_zero() || self.kept_off {
            return None;
        }
        let near = |r: Rect| r.offset(-self.m.x as f32, -self.m.y as f32);
        let (from, to) = (near(g.from), near(g.to));
        let round = |r: Rect, full: bool| if full { 0.0 } else { self.window_round(r) };
        let (a, b) = ((from, round(from, !g.maximized)), (to, round(to, g.maximized)));
        self.tucks.retain(|r| r.0 != g.window);
        if !self.thumbs.grow(g.window, a, b, time) {
            return None;
        }
        // The still goes first, and the picture when the window itself is to be seen below it.
        self.tucks.push((g.window, Some(Instant::now() + time + Duration::from_millis(50))));
        Some(time)
    }
    pub fn has_tuck(&self, h: isize) -> bool {
        self.tucks.iter().any(|r| r.0 == h)
    }
    pub fn tuck_count(&self) -> usize {
        self.tucks.len()
    }
    pub fn landed(&mut self, h: isize) {
        self.thumbs.land(h);
        self.tucks.retain(|r| r.0 != h);
        self.rest();
    }
    /// Nothing is left to be seen, maybe.
    fn rest(&mut self) {
        if self.side == Side::Gone && self.hide_at.is_none() {
            self.hide_at = Some(Instant::now());
        }
    }
    /// An app was started, and its window is expected at `to` on the desktop: a sheet grows over that place.
    pub fn cover(&mut self, st: &State, motion: Motion, id: &str, to: Rect) -> bool {
        let time = motion.cover();
        if time.is_zero() || self.kept_off || to.w < 40.0 || to.h < 40.0 {
            return false;
        }
        let Some(from) = self.icon_of(&st.stands_for(id)) else { return false };
        self.uncover(id, Duration::ZERO);
        let to = to.offset(-self.m.x as f32, -self.m.y as f32);
        let size = (72.0 * self.scale).round();
        let made = Cover::new(&self.gfx, st.icon(id).as_deref(), self.scale, (self.m.w as f32, self.m.h as f32), from, size, (st.pal.solid, st.pal.accent.alpha(0.35)));
        let Ok(v) = made.and_then(|v| {
            v.go(to, self.window_round(to), time)?;
            styled_compose::glass::fade(&v.root, Some(0.0), 1.0, time / 5, Duration::ZERO)?;
            self.panels.Children()?.InsertAtBottom(&v.root)?;
            Ok(v)
        }) else {
            return false;
        };
        self.covers.push((id.into(), v));
        if self.side == Side::Gone && self.isle.is_none() {
            self.wake();
        }
        true
    }
    /// Its window opened somewhere else.
    pub fn cover_goes(&self, id: &str, to: Rect, time: Duration) {
        let to = to.offset(-self.m.x as f32, -self.m.y as f32);
        if let Some((_, v)) = self.covers.iter().find(|c| c.0 == id) {
            let _ = v.go(to, self.window_round(to), time);
        }
    }
    /// The window is there: the sheet clears.
    pub fn uncover(&mut self, id: &str, time: Duration) {
        let Some(n) = self.covers.iter().position(|c| c.0 == id) else { return };
        let (_, v) = self.covers.remove(n);
        let _ = styled_compose::glass::fade(&v.root, None, 0.0, time, Duration::ZERO);
        let until = Instant::now() + time;
        self.fading_drags.push((v.root, until));
        if self.side == Side::Gone {
            self.hide_at = Some(self.hide_at.map_or(until, |t| t.max(until)));
        }
    }
    /// Something has landed in an island: it gives way for a moment.
    pub fn land(&self, i: Island, motion: Motion) {
        if let Some(s) = self.surface(Slot::Bar(i)).filter(|_| !motion.reduced && self.side.shows(i)) {
            let _ = s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.bounce()));
        }
    }
    /// For games: not even the thread at the edge stays.
    pub fn vanish(&self, gone: bool) {
        win::visible(self.input, !gone);
    }

    /// Finish what was scheduled. Returns when to look again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.sub, &mut self.tip, &mut self.volume, &mut self.zones, &mut self.isle, &mut self.cargo].into_iter().flatten()) {
            soon(s.tick(now));
        }
        self.leaving.retain_mut(|(s, c)| {
            let t = s.tick(now);
            soon(t);
            // A surface on its way out lives until its glass is hidden.
            let keep = s.glass.leaving();
            if !keep {
                let _ = match c {
                    Some(c) => self.bars.Children().and_then(|k| k.Remove(&c.visual)),
                    None => self.panels.Children().and_then(|k| k.Remove(&s.glass.root)),
                };
            }
            keep
        });
        if self.thumbs_at.is_some_and(|t| now >= t) {
            self.thumbs_at = None;
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale * self.style.round);
        }
        soon(self.thumbs_at);
        let panels = &self.panels;
        self.fading_drags.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.fading_drags.iter().map(|f| f.1).min());
        while let Some(h) = self.tucks.iter().find(|r| r.1.is_some_and(|t| now >= t)).map(|r| r.0) {
            self.landed(h);
        }
        soon(self.tucks.iter().filter_map(|r| r.1).min());
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            if self.isle.is_none() && self.covers.is_empty() && self.tucks.is_empty() {
                win::visible(self.show, false);
            }
        }
        soon(self.hide_at);
        next
    }
    pub fn raise(&self) {
        if self.side != Side::Gone || self.isle.is_some() || !self.covers.is_empty() || !self.tucks.is_empty() {
            win::raise(self.show);
            win::raise(self.input);
        } else if !self.kept_off {
            win::raise(self.input);
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.thumbs = Thumbs::new(self.show, self.under);
        styled_platform::still::no_layer(self.under);
        win::destroy(self.under);
        self.strip = None;
        crate::uia::forget(self.input);
        if self.own {
            return;
        }
        crate::drop::refuse(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn floating_panels_leave_their_islands_in_place() {
        let look = styled_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None };
        let mut st = State::new(Default::default(), look);
        for floating in [false, true, false] {
            st.cfg.bar.floating_panels = floating;
            for what in [What::Start, What::Home, What::Code, What::Shot, What::Update] {
                assert_eq!(grows_from(&st, &what), (!floating).then_some(Island::Pill));
            }
            assert_eq!(grows_from(&st, &What::Quick(Quick::Main)), (!floating).then_some(Island::Status));
            assert_eq!(grows_from(&st, &What::Widget(Island::Github)), None);
            assert_eq!(grows_from(&st, &What::Clips), None);
        }
    }
    #[test]
    fn the_bar_leaves_only_when_nobody_needs_it() {
        let away = Scene { away: true, ..Default::default() };
        assert_eq!(Side::of(Scene { news: true, middle: true, ..Default::default() }), Side::Here);
        assert_eq!(Side::of(away), Side::Gone);
        assert_eq!(Side::of(Scene { revealed: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { used: true, news: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { news: true, middle: true, ..away }), Side::Pill);
        assert_eq!(Side::of(Scene { middle: true, ..away }), Side::Panel);
        assert!(Side::Pill.shows(Island::Pill) && !Side::Pill.shows(Island::Apps));
    }
}
