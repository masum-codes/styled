//! The layouts that are offered to a window on its way, at the top of the screen.
use crate::ui::*;
use styled_core::zones::{place, turned, LAYOUTS};
use styled_core::{rect, Rect};

const PAD: f32 = 14.0;
const GAP: f32 = 10.0;
const WIDE: (f32, f32) = (94.0, 56.0);
const TALL: (f32, f32) = (52.0, 82.0);

fn upright(ctx: Ctx) -> bool {
    ctx.h > ctx.w
}
fn tile(ctx: Ctx) -> (f32, f32) {
    if upright(ctx) { TALL } else { WIDE }
}
pub fn size(ctx: Ctx) -> (f32, f32) {
    let (w, h) = tile(ctx);
    let n = LAYOUTS.len() as f32;
    (2.0 * PAD + n * w + (n - 1.0) * GAP, 2.0 * PAD + h)
}
/// All parts, in the panel: of which layout, which one, and where.
fn parts(ctx: Ctx) -> impl Iterator<Item = ((usize, usize), Rect)> {
    let (w, h) = tile(ctx);
    LAYOUTS.iter().enumerate().flat_map(move |(i, l)| {
        let t = rect(PAD + i as f32 * (w + GAP), PAD, w, h);
        l.iter().enumerate().map(move |(n, p)| ((i, n), place(t, turned(*p, upright(ctx)), 0.0)))
    })
}
/// Which part is at a point of the panel. Between two of them the closer one counts, but outside there is none.
pub fn hit(ctx: Ctx, x: f32, y: f32) -> Option<(usize, usize)> {
    let far = |r: Rect| (r.x - x).max(x - r.right()).max(0.0).hypot((r.y - y).max(y - r.bottom()).max(0.0));
    parts(ctx).map(|(n, r)| (n, far(r))).filter(|p| p.1 < PAD).min_by(|a, b| a.1.total_cmp(&b.1)).map(|p| p.0)
}

pub fn draw(ui: &mut Ui) {
    let (at, c) = (ui.st.zone.as_ref().and_then(|z| z.at), ui.c);
    for (n, r) in parts(ui.ctx) {
        let r = r.inset(1.5, 1.5);
        let mine = at.is_some_and(|a| a.0 == n.0);
        ui.p.fill(r, 6.0, if at == Some(n) { c.accent } else if mine { c.accent.alpha(0.28) } else { c.track });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_part_can_be_hit() {
        for (w, h) in [(1920.0, 1080.0), (1080.0, 1920.0), (1280.0, 720.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            let s = size(ctx);
            assert!(s.0 < w - 16.0 && s.1 < 120.0, "{s:?}");
            assert_eq!(parts(ctx).count(), LAYOUTS.iter().map(|l| l.len()).sum::<usize>());
            for (n, r) in parts(ctx) {
                assert_eq!(hit(ctx, r.cx(), r.cy()), Some(n));
                assert!(r.x >= PAD - 0.1 && r.right() <= s.0 - PAD + 0.1 && r.bottom() <= s.1 - PAD + 0.1 && r.w > 11.0 && r.h > 18.0, "{r:?}");
            }
            assert_eq!(hit(ctx, -20.0, 20.0), None);
        }
    }
}
