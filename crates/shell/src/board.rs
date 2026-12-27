//! The widgets on the desktop: a pair of windows below all others, with a piece of glass for each widget.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::layout;
use crate::overlay::{Overlay, Slot};
use crate::state::*;
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::Ctx;
use crate::views::{self, topic};
use crate::win::{self, Button, Ev};
use styled_compose::parts::Lens;
use styled_compose::{Backdrop, Bitmap, Gfx, GlassStyle, Layer};
use styled_core::board::{extent, keep, places, snap};
use styled_core::config::{Edge, Gadget};
use styled_core::{rect, Rect};
use styled_motion::Motion;
use styled_platform::util::Monitor;
use styled_platform::wins;
use std::rc::Rc;
use std::time::Instant;
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;

/// Pointer travel that turns a click into moving it.
const DRAG: f32 = 6.0;

/// What the held button is doing.
#[derive(Clone, Debug, PartialEq)]
enum Hold {
    None,
    Press { id: u32, place: Place, label: String, button: Button, x: f32, y: f32 },
    /// Moved, held this far from its corner.
    Move { id: u32, dx: f32, dy: f32 },
}

pub struct Board {
    m: Monitor,
    scale: f32,
    ctx: Ctx,
    show: isize,
    pub input: isize,
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    style: GlassStyle,
    wall: Option<Layer>,
    lens: Lens,
    cards: Vec<(u32, Surface)>,
    leaving: Vec<Surface>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    hover: Option<(u32, Option<Place>)>,
    hold: Hold,
    /// The desktop was brought to the front, so they went above it.
    raised: bool,
}

impl Board {
    /// On the same screen as `o`, and as large as everything there.
    fn new(gfx: &Rc<Gfx>, st: &State, o: &Overlay) -> Result<Board> {
        let m = o.m.clone();
        let (show, input) = win::low_pair(m.x, m.y, m.w, m.h)?;
        let make = || {
            let c = &gfx.compositor;
            let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(styled_platform::util::hwnd(show), false)? };
            let root = c.CreateContainerVisual()?;
            target.SetRoot(&root)?;
            Ok(Board {
                scale: o.scale,
                ctx: o.ctx,
                show,
                input,
                gfx: gfx.clone(),
                _target: target,
                root,
                style: GlassStyle::new(gfx, Backdrop::Solid, o.scale, st.pal.shadow, st.cfg.look.round())?,
                wall: None,
                lens: Lens::new(gfx)?,
                cards: vec![],
                leaving: vec![],
                region: vec![],
                hover: None,
                hold: Hold::None,
                raised: false,
                m: m.clone(),
            })
        };
        let b = make().inspect_err(|_: &Error| {
            win::destroy(input);
            win::destroy(show);
        })?;
        for h in [show, input] {
            win::sink(h);
            win::visible(h, true);
        }
        Ok(b)
    }

    /// The part of the screen they can be in.
    fn area(&self, st: &State) -> Rect {
        const EDGE: f32 = 20.0;
        let bar = layout::STRIP + 8.0;
        let top = if st.cfg.bar.edge == Edge::Top { bar } else { EDGE };
        // The taskbar of Windows is there while it is not replaced.
        let bottom = if st.cfg.bar.edge == Edge::Bottom || !st.cfg.general.replace_taskbar { bar } else { EDGE };
        rect(EDGE, top, self.ctx.w - 2.0 * EDGE, self.ctx.h - top - bottom)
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
        self.style = GlassStyle::new(&self.gfx, backdrop, self.scale, st.pal.shadow, st.cfg.look.round())?;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for (_, s) in &mut self.cards {
            s.redo(&cx, &self.style)?;
        }
        Ok(())
    }

    fn refresh(&mut self, st: &State, motion: Motion, dirty: u32) -> Result<()> {
        let area = self.area(st);
        let list = &st.cfg.widgets.list;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let held = match self.hold {
            Hold::Move { id, .. } => Some(id),
            _ => None,
        };
        let (gone, stay) = std::mem::take(&mut self.cards).into_iter().partition(|c| !list.iter().any(|l| l.id == c.0));
        self.cards = stay;
        for (_, s) in gone {
            s.glass.pop_out(motion.popover())?;
            self.leaving.push(s);
        }
        for (c, r) in list.iter().zip(places(list, area)) {
            let what = What::Card(c.kind, c.size);
            if let Some((_, s)) = self.cards.iter_mut().find(|x| x.0 == c.id) {
                let r = if held == Some(c.id) { rect(s.rect.x, s.rect.y, r.w, r.h) } else { r };
                s.update(&cx, &what, r, dirty, if held == Some(c.id) { None } else { motion.panel() })?;
            } else {
                let s = Surface::new(&cx, &self.style, size, &what, r, (0.5, 0.5))?;
                self.root.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.pop_in(px(r, self.scale).center_point(), motion.popover())?;
                self.cards.push((c.id, s));
            }
        }
        if self.hover.is_some_and(|h| !self.cards.iter().any(|c| c.0 == h.0)) {
            self.hover = None;
        }
        self.mask(st);
        Ok(())
    }
    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let one = |s: &Surface| {
            let r = px(s.rect, k);
            (r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (views::radius(st, &s.what, s.rect.h) * k) as i32)
        };
        let v: Vec<_> = self.cards.iter().map(|c| one(&c.1)).collect();
        if v != self.region {
            win::region(self.input, &v);
            self.region = v;
        }
    }

    fn with<R>(&mut self, st: &State, motion: Motion, id: u32, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        self.cards.iter_mut().find(|c| c.0 == id).map(|c| f(&cx, &mut c.1))
    }
    fn hit(&self, x: f32, y: f32) -> Option<(u32, Option<Place>)> {
        self.cards.iter().rev().find_map(|(id, s)| s.local(x, y).map(|(x, y)| (*id, s.page.hit(x, y))))
    }
    fn point(&mut self, st: &State, motion: Motion, at: Option<(f32, f32)>) {
        let hit = at.and_then(|(x, y)| self.hit(x, y));
        if hit == self.hover {
            return;
        }
        let was = std::mem::replace(&mut self.hover, hit);
        let same = matches!((was, hit), (Some(a), Some(b)) if a.0 == b.0);
        if let Some((id, _)) = was.filter(|_| !same) {
            self.with(st, motion, id, |cx, s| s.page.hover(cx, None).and_then(|_| s.glass.lift(0.0, motion.feedback())));
        }
        if let Some((id, place)) = hit {
            // It comes a little towards whoever points at it.
            let up = if motion.reduced { 0.0 } else { -2.0 * self.scale };
            self.with(st, motion, id, |cx, s| s.page.hover(cx, place).and_then(|_| if same { Ok(()) } else { s.glass.lift(up, motion.feedback()) }));
        }
    }
    /// What was pressed gives way there; `None` when it is let go.
    fn feel(&mut self, st: &State, motion: Motion, id: u32, place: Place, at: Option<(f32, f32)>) {
        self.with(st, motion, id, |cx, s| {
            // The card itself is no button.
            if s.page.spot(place).is_some_and(|p| p.glow.is_some()) {
                let _ = s.page.press(cx, place, at.map(|(x, y)| (x - s.rect.x, y - s.rect.y)));
            }
        });
    }

    fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Vec<Instant> = self.cards.iter_mut().filter_map(|c| c.1.tick(now)).collect();
        let root = &self.root;
        self.leaving.retain_mut(|s| {
            next.extend(s.tick(now));
            let keep = s.glass.leaving();
            if !keep {
                let _ = root.Children().and_then(|k| k.Remove(&s.glass.root));
            }
            keep
        });
        next.into_iter().min()
    }

    /// Below every program, yet above the desktop, also when that is brought to the front. `under`: what stays above them then.
    fn settle(&mut self, under: isize) {
        let (covered, program) = wins::desk(self.input);
        let raised = !program && (self.raised || covered);
        if raised && (covered || !self.raised) {
            win::under(self.input, under);
            win::under(self.show, self.input);
        } else if !raised {
            win::sink(self.input);
            win::sink(self.show);
        }
        self.raised = raised;
    }
}
impl Drop for Board {
    fn drop(&mut self) {
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

impl App {
    /// Have the widgets, or have them no longer.
    pub fn build_board(&mut self) {
        let w = &self.st.cfg.widgets;
        if !w.on || w.list.is_empty() {
            self.board = None;
        } else if self.board.is_none() {
            self.board = self.screens.first().and_then(|o| Board::new(&self.gfx, &self.st, o).ok());
            self.restyle_board();
            self.settle_board();
        }
    }
    pub fn restyle_board(&mut self) {
        let (solid, use_wall) = (self.solid(), self.wallpaper_glass());
        if let Some(b) = &mut self.board {
            let wall = self.walls.get(&b.m.id).filter(|_| use_wall);
            let _ = b.restyle(&self.st, self.motion, solid, wall);
        }
    }
    pub fn refresh_board(&mut self, dirty: u32) -> bool {
        self.board.as_mut().is_none_or(|b| b.refresh(&self.st, self.motion, dirty).is_ok())
    }
    pub fn tick_board(&mut self, now: Instant) -> Option<Instant> {
        self.board.as_mut()?.tick(now)
    }
    pub fn settle_board(&mut self) {
        let under = self.screens.first().map_or(0, |s| s.show);
        if let Some(b) = &mut self.board {
            b.settle(under);
        }
    }
    /// Whether one of these is there and can be seen.
    pub fn on_board(&self, k: Gadget) -> bool {
        let Some(b) = &self.board else { return false };
        self.visible && !self.game && (b.raised || !self.zoomed && !self.covered.contains(&b.m.id)) && self.st.cfg.widgets.has(k)
    }

    /// Whether it happened on one of them.
    pub fn board_input(&mut self, e: &Ev) -> bool {
        let Some(b) = &mut self.board else { return false };
        let (h, x, y) = match *e {
            Ev::Move(h, x, y) | Ev::Press(h, _, x, y) | Ev::Release(h, _, x, y) => (h, x, y),
            Ev::Leave(h) | Ev::Wheel(h, ..) => (h, 0, 0),
            Ev::Lost if b.hold != Hold::None && !win::captured() => {
                self.board_let_go();
                return true;
            }
            _ => return false,
        };
        if h != b.input {
            return false;
        }
        let (x, y) = (x as f32 / b.scale, y as f32 / b.scale);
        match *e {
            Ev::Move(..) => self.board_moved(x, y),
            Ev::Leave(_) if b.hold == Hold::None => b.point(&self.st, self.motion, None),
            Ev::Press(_, button, ..) => self.board_press(button, x, y),
            Ev::Release(_, button, ..) => self.board_release(button, x, y),
            _ => {}
        }
        true
    }
    fn board_moved(&mut self, x: f32, y: f32) {
        let Some(b) = &mut self.board else { return };
        let (st, motion) = (&self.st, self.motion);
        match b.hold.clone() {
            Hold::None => b.point(st, motion, Some((x, y))),
            Hold::Press { id, place, button: Button::Left, x: px, y: py, .. } if st.cfg.widgets.drag && (x - px).hypot(y - py) > DRAG => {
                b.feel(st, motion, id, place, None);
                let Some(r) = b.cards.iter().find(|c| c.0 == id).map(|c| c.1.rect) else { return };
                b.hold = Hold::Move { id, dx: px - r.x, dy: py - r.y };
                // The one that is moved lies above the others.
                if let Some(i) = b.cards.iter().position(|c| c.0 == id) {
                    let c = b.cards.remove(i);
                    let _ = b.root.Children().and_then(|k| k.Remove(&c.1.glass.root).and_then(|_| k.InsertAtTop(&c.1.glass.root)));
                    b.cards.push(c);
                }
                b.with(st, motion, id, |cx, s| {
                    let _ = s.page.hover(cx, None);
                    s.glass.press(true, motion.feedback())
                });
                self.close_menu();
                self.board_moved(x, y);
            }
            Hold::Press { .. } => {}
            Hold::Move { id, dx, dy } => {
                let ctx = b.ctx;
                b.with(st, motion, id, |cx, s| {
                    let r = rect((x - dx).clamp(0.0, (ctx.w - s.rect.w).max(0.0)), (y - dy).clamp(0.0, (ctx.h - s.rect.h).max(0.0)), s.rect.w, s.rect.h);
                    s.move_to(cx, r)
                });
                b.mask(st);
            }
        }
    }
    fn board_press(&mut self, button: Button, x: f32, y: f32) {
        // The menu was in the way: this click only closed it.
        if self.shown.menu.is_some() {
            return self.close_menu();
        }
        let Some(b) = &mut self.board else { return };
        if b.hold != Hold::None {
            return;
        }
        b.point(&self.st, self.motion, Some((x, y)));
        let Some((id, Some(place))) = b.hover else { return };
        let Some(label) = b.cards.iter().find(|c| c.0 == id).and_then(|c| c.1.page.spot(place)).map(|s| s.label.clone()) else { return };
        win::capture(Some(b.input));
        b.feel(&self.st, self.motion, id, place, Some((x, y)));
        b.hold = Hold::Press { id, place, label, button, x, y };
    }
    fn board_release(&mut self, button: Button, x: f32, y: f32) {
        let Some(b) = &mut self.board else { return };
        let (input, monitor) = (b.input, b.m.id);
        match b.hold.clone() {
            Hold::Press { id, place, label, button: was, .. } if was == button => {
                b.hold = Hold::None;
                win::capture(None);
                b.feel(&self.st, self.motion, id, place, None);
                let hit = b.hit(x, y);
                let Some((spot, r)) = b.cards.iter().find(|c| c.0 == id).and_then(|(_, s)| Some((s.page.spot(place)?.clone(), s.page.place(place)?.offset(s.rect.x, s.rect.y)))) else { return };
                if hit != Some((id, Some(place))) || spot.label != label {
                    return;
                }
                match button {
                    Button::Left => self.act(spot.act, At { monitor, slot: Slot::Card, from: r, x, y }),
                    Button::Right => self.open_menu(What::Menu(Menu::Card(id)), monitor, x, y),
                    Button::Middle => {}
                }
            }
            Hold::Move { .. } if button == Button::Left => self.board_let_go(),
            _ => return,
        }
        if let Some(b) = self.board.as_mut().filter(|b| b.input == input) {
            b.point(&self.st, self.motion, Some((x, y)));
        }
    }
    /// The one that is held stays here, in line with the others.
    fn board_let_go(&mut self) {
        let Some(b) = &mut self.board else { return };
        let hold = std::mem::replace(&mut b.hold, Hold::None);
        win::capture(None);
        let (st, motion) = (&self.st, self.motion);
        match hold {
            Hold::None => {}
            Hold::Press { id, place, .. } => b.feel(st, motion, id, place, None),
            Hold::Move { id, .. } => {
                b.with(st, motion, id, |_, s| s.glass.press(false, motion.bounce()));
                b.hover = None;
                let area = b.area(st);
                let Some(r) = b.cards.iter().find(|c| c.0 == id).map(|c| c.1.rect) else { return };
                let list = &st.cfg.widgets.list;
                let mut all: Vec<(u32, Rect)> = list.iter().map(|c| c.id).zip(places(list, area)).collect();
                let others: Vec<Rect> = all.iter().filter(|c| c.0 != id).map(|c| c.1).collect();
                let to = snap(r, &others, area);
                all.iter_mut().filter(|c| c.0 == id).for_each(|c| c.1 = to);
                // The others stay where they are, too, whoever put them there.
                self.set(|c| {
                    for card in &mut c.widgets.list {
                        card.at = all.iter().find(|a| a.0 == card.id).map(|a| keep(a.1, area));
                    }
                });
                self.dirty |= topic::VIEW;
            }
        }
    }
    /// How long until something on them changes by itself.
    pub fn board_demand(&mut self) {
        let hand = self.st.cfg.widgets.seconds && self.on_board(Gadget::Dial);
        let song = self.on_board(Gadget::Music) && self.st.track.as_ref().is_some_and(|t| t.playing && t.duration > 0.0);
        if hand || song {
            let past = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis()) as u64;
            self.after(Tick::Second, 1005 - past);
        }
    }
    /// The size of a widget changed: it grows into the screen, not out of it.
    pub fn resized(c: &mut styled_core::config::Card, to: styled_core::config::Extent) {
        let (was, is) = (extent(c.size), extent(to));
        c.size = to;
        // Its left edge stays, as far as there is room.
        c.at = c.at.map(|(right, top)| ((right + was.0 - is.0).max(0.0), top));
    }
}
