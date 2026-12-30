//! Where the islands of one screen go.
use crate::state::{Pill, State};
use crate::ui::Ctx;
use crate::views::bar;
use crate::views::start::SPOT;
use styled_compose::painter::Shared;
use styled_core::config::{Edge, Island};
use styled_core::layout::{fit_apps, grow, row, Item, Placed};
use styled_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;

/// How far the bar is from where it is when it lies at its edge.
pub fn lift(st: &State, ctx: Ctx) -> f32 {
    let Some((_, y)) = st.cfg.bar.place else { return 0.0 };
    let y = if st.cfg.bar.edge == Edge::Bottom { 1.0 - y } else { y };
    (y * free(ctx.h, bar::PILL_H)).round()
}
/// The room a thing of that size has to be moved in.
pub fn free(all: f32, size: f32) -> f32 {
    (all - 2.0 * MARGIN - size).max(0.0)
}
/// A thing at its place, which goes from 0 to 1 both ways. It grows away from the edges.
pub fn put(ctx: Ctx, (x, y): (f32, f32), s: (f32, f32)) -> Rect {
    rect((MARGIN + x * free(ctx.w, s.0)).round(), (MARGIN + y * free(ctx.h, s.1)).round(), s.0, s.1)
}
/// The other way round: the place of a thing whose corner is there. The middle and the edges attract it.
pub fn place_of(ctx: Ctx, at: (f32, f32), s: (f32, f32)) -> (f32, f32) {
    const PULL: f32 = 12.0;
    let one = |v: f32, room: f32| match (v - MARGIN).clamp(0.0, room) {
        _ if room < 1.0 => 0.5,
        v if v < PULL => 0.0,
        v if room - v < PULL => 1.0,
        v if (v - room / 2.0).abs() < PULL => 0.5,
        v => v / room,
    };
    (one(at.0, free(ctx.w, s.0)), one(at.1, free(ctx.h, s.1)))
}
/// From top to bottom, what belongs to the bar.
fn band(st: &State, ctx: Ctx) -> (f32, f32) {
    let up = lift(st, ctx);
    match st.cfg.bar.edge {
        Edge::Bottom => (ctx.h - STRIP - up, if up > 0.0 { ctx.h - up } else { f32::MAX }),
        Edge::Top => (if up > 0.0 { up } else { f32::MIN }, STRIP + up),
    }
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let order = &st.cfg.bar.order;
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    // What the second bar shows is not shown twice unless that is wanted, and nothing may be left of the status.
    items.retain(|i| !(matches!(i.kind, Island::Tray | Island::Status) && i.w <= 0.0) && !st.cfg.moved_up(i.kind));
    // A pill without news is not missed, unless a panel is to grow out of it.
    let silent = !st.cfg.bar.greeting && matches!(st.pill(), Pill::Idle) && grown.is_none_or(|g| g.0 != Island::Pill);
    items.retain(|i| i.kind != Island::Pill || !silent);
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        // Start is always there.
        let (least, room) = (10.0 + bar::SLOT, ctx.w - MARGIN * 2.0 - others);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    let mut placed = row(&items, ctx.w, GAP);
    let up = lift(st, *ctx);
    if let (Some((x, _)), Some(a), Some(b)) = (st.cfg.bar.place, placed.first().copied(), placed.last().copied()) {
        let w = b.x + b.w - a.x;
        if free(ctx.w, w) > 0.0 {
            let by = (MARGIN + x * free(ctx.w, w)).round() - a.x;
            placed.iter_mut().for_each(|p| p.x += by);
        }
    }
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, GAP, MARGIN);
    }
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = if bottom { ctx.h - MARGIN - up - bar::PILL_H / 2.0 } else { MARGIN + up + bar::PILL_H / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { bar::PILL_H } else { bar::H };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ => bar::H,
        };
        // Panels grow away from the edge, as far as the screen goes.
        let y = if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 };
        let y = if up > 0.0 { y.clamp(MARGIN, (ctx.h - h - MARGIN).max(MARGIN)) } else { y };
        (p.kind, rect(p.x, y, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let up = lift(st, ctx);
    let inset = MARGIN + up + bar::pill_height(st) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    // Away from the edge there may be too little room; then it covers the bar.
    let h = size.1.min((ctx.h - MARGIN - if up > 0.0 { MARGIN } else { inset }).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y.clamp(MARGIN, (ctx.h - h - MARGIN).max(MARGIN)), w, h)
}

/// Move what floats next to the bar further from the edge, past whatever is open there.
pub fn past(st: &State, ctx: Ctx, mut r: Rect, open: &[Rect]) -> Rect {
    const GAP: f32 = 8.0;
    for o in open {
        if o.x >= r.right() || r.x >= o.right() || o.y >= r.bottom() + GAP || r.y >= o.bottom() + GAP {
            continue;
        }
        r.y = if st.cfg.bar.edge == Edge::Bottom { r.y.min(o.y - GAP - r.h) } else { r.y.max(o.bottom() + GAP) };
    }
    rect(r.x, r.y.clamp(MARGIN, (ctx.h - r.h - MARGIN).max(MARGIN)), r.w, r.h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let up = lift(st, ctx);
    let bottom = ctx.h - MARGIN - up - bar::PILL_H;
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(MARGIN + up + bar::PILL_H - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// Whether something begins in the second bar, at the top.
pub fn in_top(st: &State, from: Rect) -> bool {
    let h = st.cfg.top_height();
    h > 0.0 && from.h > 0.0 && from.bottom() <= h + 1.0
}
/// A panel of size `s` below that bar.
pub fn below(st: &State, ctx: Ctx, from: Rect, s: (f32, f32)) -> Rect {
    let y = st.cfg.top_height() + 8.0;
    let (w, h) = (s.0.min((ctx.w - 2.0 * MARGIN).max(1.0)), s.1.min((ctx.h - y - MARGIN).max(1.0)));
    rect((from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN)), y, w, h)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let (top, end) = band(st, ctx);
    if if bottom { y > top && y <= end } else { y < end && y >= top } {
        return above(st, ctx, rect(x, if bottom { top } else { end }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu next to the entry of another it belongs to: `y` is the top of that entry.
pub fn beside(st: &State, ctx: Ctx, menu: Rect, y: f32, s: (f32, f32)) -> Rect {
    const OFF: f32 = 4.0;
    let (right, left) = (menu.right() + OFF, menu.x - OFF - s.0);
    let x = if right + s.0 <= ctx.w - MARGIN || left < MARGIN { right } else { left };
    // Clear of the bar, unless the menu itself is not.
    let (top, end) = band(st, ctx);
    let y = y - 7.0;
    let y = if st.cfg.bar.edge == Edge::Bottom { y.min(menu.bottom().max(top - 4.0) - s.1) } else { y.max(menu.y.min(end + 4.0)) };
    held(ctx, rect(x, y, s.0, s.1))
}
/// A panel at the pointer: below it, or above where there is no room, and clear of the bar.
pub fn near(st: &State, ctx: Ctx, (x, y): (f32, f32), s: (f32, f32)) -> Rect {
    const OFF: f32 = 14.0;
    let (top, end) = match st.cfg.bar.edge {
        // In the middle of the screen it is in nobody's way.
        _ if lift(st, ctx) > STRIP => (MARGIN, ctx.h - MARGIN),
        Edge::Bottom => (MARGIN, ctx.h - STRIP),
        Edge::Top => (STRIP, ctx.h - MARGIN),
    };
    let y = if y + OFF + s.1 <= end { y + OFF } else if y - OFF - s.1 >= top { y - OFF - s.1 } else { (end - s.1).max(top) };
    // The pointer may be on the bar itself.
    held(ctx, rect(x + OFF, y.min(end - s.1).max(top), s.0, s.1))
}
/// In the lower left corner, beside or above the bar: there Windows has its window to run something.
pub fn corner(st: &State, ctx: Ctx, s: (f32, f32)) -> Rect {
    let end = if st.cfg.bar.edge == Edge::Bottom && lift(st, ctx) <= STRIP { ctx.h - STRIP } else { ctx.h - MARGIN };
    held(ctx, rect(MARGIN, end - s.1, s.0, s.1))
}
/// Where a panel may be moved to: anywhere, as long as all of it can be seen.
pub fn held(ctx: Ctx, r: Rect) -> Rect {
    rect(r.x.clamp(MARGIN, (ctx.w - r.w - MARGIN).max(MARGIN)), r.y.clamp(MARGIN, (ctx.h - r.h - MARGIN).max(MARGIN)), r.w, r.h)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

/// The search that stands alone. Its field stays where it was put, and what is found comes below it as long as there is room.
pub fn search(st: &State, ctx: Ctx, s: (f32, f32)) -> Rect {
    let Some(p) = st.cfg.search.place else { return middle(ctx, s) };
    let r = put(ctx, p, (s.0, SPOT));
    held(ctx, rect(r.x, r.y, s.0, s.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use styled_core::config::Piece;
    use styled_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = styled_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None };
        let mut cfg = styled_core::config::Config::default();
        cfg.bar.greeting = true;
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(cfg, look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn the_pill_comes_with_news() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.greeting = false;
        let mut there = |st: &State, grown| islands(st, &sh, &mut ctx, grown).iter().any(|i| i.0 == Island::Pill);
        assert!(!there(&st, None));
        assert!(there(&st, Some((Island::Pill, (400.0, 500.0)))), "Home grows out of it");
        st.timer = Some(crate::state::Timer { total: 60, ends: std::time::Instant::now(), paused: None, focus: false });
        assert!(there(&st, None));
    }
    #[test]
    fn the_search_stays_where_it_was_put() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        let (small, big) = ((740.0, SPOT), (740.0, 500.0));
        assert_eq!(search(&st, ctx, small), middle(ctx, small), "in the middle until it is moved");
        st.cfg.search.place = Some(place_of(ctx, (300.0, 120.0), small));
        let (a, b) = (search(&st, ctx, small), search(&st, ctx, big));
        assert!((a.x - 300.0).abs() <= 1.0 && (a.y - 120.0).abs() <= 1.0, "{a:?}");
        assert_eq!((a.x, a.y), (b.x, b.y), "the field does not move when something is found");
        st.cfg.search.place = Some((1.0, 1.0));
        assert!(search(&st, ctx, big).bottom() <= ctx.h, "at the bottom it makes room");
    }
    #[test]
    fn the_bar_goes_anywhere() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let usual = islands(&st, &sh, &mut ctx, None);
        for (place, edge) in [((0.5, 1.0), Edge::Bottom), ((0.0, 0.3), Edge::Top), ((1.0, 0.6), Edge::Bottom), ((0.2, 0.5), Edge::Bottom)] {
            st.cfg.bar.place = Some(place);
            st.cfg.bar.settle();
            assert_eq!(st.cfg.bar.edge, edge);
            let v = islands(&st, &sh, &mut ctx, None);
            let (left, right) = (v[0].1.x, v[v.len() - 1].1.right());
            let pill = v.iter().find(|i| i.0 == Island::Pill).unwrap().1;
            let back = place_of(ctx, (left, pill.y), (right - left, bar::PILL_H));
            assert!((back.0 - place.0).abs() < 0.02 && (back.1 - place.1).abs() < 0.02, "{place:?} {back:?}");
            if place == (0.5, 1.0) {
                assert!(v == usual && st.cfg.bar.place.is_none(), "at its edge it is as if it had never been moved");
            }
            // Whatever opens can be seen, all of it.
            for s in [(400.0, 300.0), (420.0, 700.0)] {
                for r in [popover(&st, ctx, pill, s), above(&st, ctx, pill, s, 10.0), at(&st, ctx, pill.cx(), pill.cy(), s)] {
                    assert!(r.x >= MARGIN && r.y >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h - MARGIN, "{place:?} {r:?}");
                }
                for (_, r) in islands(&st, &sh, &mut ctx, Some((Island::Pill, s))) {
                    assert!(r.x >= 0.0 && r.y >= MARGIN && r.right() <= ctx.w && r.bottom() <= ctx.h, "{place:?} {r:?}");
                }
            }
        }
    }
    #[test]
    fn nothing_is_in_both_bars() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let has = |st: &State, ctx: &mut Ctx, i| islands(st, &sh, ctx, None).iter().any(|x| x.0 == i);
        assert!(has(&st, &mut ctx, Island::Status) && has(&st, &mut ctx, Island::Notifications));
        st.cfg.top.on = true;
        assert!(!has(&st, &mut ctx, Island::Status) && !has(&st, &mut ctx, Island::Notifications) && has(&st, &mut ctx, Island::Apps));
        st.cfg.top.items = vec![Piece::Wifi, Piece::Cpu];
        st.cfg.bar.order.push(Island::Cpu);
        assert!(has(&st, &mut ctx, Island::Status) && has(&st, &mut ctx, Island::Notifications) && !has(&st, &mut ctx, Island::Cpu), "only what was chosen");
        assert_eq!(crate::views::bar::quick_here(&st)[..2], [false, true]);
        st.cfg.put_on_bar(Piece::Cpu, true);
        st.cfg.put_on_bar(Piece::Wifi, true);
        assert!(has(&st, &mut ctx, Island::Cpu) && crate::views::bar::quick_here(&st)[..2] == [true, true], "in both, if somebody wants that");
        for p in [Piece::Wifi, Piece::Sound, Piece::Battery, Piece::Weather, Piece::Clock] {
            st.cfg.put_on_bar(p, false);
        }
        assert!(!has(&st, &mut ctx, Island::Status), "or none of it");
        st.cfg.bar.without.clear();
        // What opens from it opens below it, and all of it can be seen.
        let from = rect(1800.0, 3.0, 110.0, 26.0);
        let r = below(&st, ctx, from, (400.0, 2000.0));
        assert!(in_top(&st, from) && !in_top(&st, rect(1800.0, 1030.0, 100.0, 40.0)));
        assert!(r.y > st.cfg.top_height() && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h - MARGIN);
        st.cfg.bar.edge = Edge::Top;
        assert!(has(&st, &mut ctx, Island::Status), "with the bar at the top there is no second one");
    }
    #[test]
    fn the_tray_only_takes_space_while_there_are_icons() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = styled_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(styled_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        let pinned = bar::size(&st, &sh, ctx, Island::Tray).0;
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(bar::size(&st, &sh, ctx, Island::Tray).0, pinned - 32.0, "the button stays without any pins");
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn the_volume_makes_way_for_what_is_open() {
        let (ctx, mut st) = screen(1366.0, 768.0);
        for edge in [Edge::Bottom, Edge::Top] {
            st.cfg.bar.edge = edge;
            let free = popover(&st, ctx, rect(683.0, 0.0, 0.0, 0.0), (240.0, 32.0));
            assert_eq!(past(&st, ctx, free, &[]), free);
            let home = popover(&st, ctx, rect(683.0, 0.0, 0.0, 0.0), (456.0, 500.0));
            let r = past(&st, ctx, free, &[home]);
            assert_eq!(r.x, free.x);
            assert!(r.bottom() < home.y || r.y > home.bottom(), "{r:?} on {home:?}");
            // Something elsewhere is not in the way, and nothing pushes it off the screen.
            assert_eq!(past(&st, ctx, free, &[rect(0.0, home.y, 200.0, 500.0), rect(600.0, 300.0, 200.0, 50.0)]), free);
            let r = past(&st, ctx, free, &[rect(500.0, 0.0, 400.0, 768.0)]);
            assert!(r.y >= MARGIN && r.bottom() <= 768.0 - MARGIN);
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = Island::ALL.to_vec();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn a_panel_at_the_pointer_is_all_there_and_off_the_bar() {
        let (ctx, mut st) = screen(1366.0, 768.0);
        let s = (368.0, 456.0);
        for edge in [Edge::Bottom, Edge::Top] {
            st.cfg.bar.edge = edge;
            for x in [0.0, 700.0, 1366.0] {
                for y in [0.0, 200.0, 400.0, 768.0] {
                    let r = near(&st, ctx, (x, y), s);
                    assert_eq!((r.w, r.h), s);
                    assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() <= ctx.h - MARGIN, "{x} {y} {r:?}");
                    assert!(if edge == Edge::Bottom { r.bottom() <= ctx.h - STRIP } else { r.y >= STRIP }, "{x} {y} {r:?}");
                }
            }
        }
        // Beside the pointer, not under it.
        let r = near(&st, ctx, (300.0, 150.0), s);
        assert!(r.x > 300.0 && r.x < 330.0 && r.y > 150.0 && r.y < 180.0);
        assert_eq!(held(ctx, rect(-50.0, 9999.0, s.0, s.1)), rect(MARGIN, ctx.h - s.1 - MARGIN, s.0, s.1));
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
