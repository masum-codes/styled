//! Where the widgets on the desktop go.
use crate::config::{Card, Extent};
use crate::{rect, Rect};

/// The side of a small one, and what is left free between two.
pub const CELL: f32 = 156.0;
pub const GAP: f32 = 16.0;
/// How far an edge reaches for others while one is put down.
const PULL: f32 = 18.0;

pub fn extent(e: Extent) -> (f32, f32) {
    let two = CELL * 2.0 + GAP;
    match e {
        Extent::Small => (CELL, CELL),
        Extent::Medium => (two, CELL),
        Extent::Large => (two, two),
    }
}

fn clear(r: Rect, others: &[Rect]) -> bool {
    let g = GAP - 1.0;
    others.iter().all(|o| r.x >= o.right() + g || o.x >= r.right() + g || r.y >= o.bottom() + g || o.y >= r.bottom() + g)
}
fn within(r: Rect, area: Rect) -> Rect {
    rect(r.x.min(area.right() - r.w).max(area.x), r.y.min(area.bottom() - r.h).max(area.y), r.w, r.h)
}

/// The first free place: down along the right side of the screen, two small ones next to each other, then further left.
fn free((w, h): (f32, f32), others: &[Rect], area: Rect) -> Rect {
    let (step, two) = (CELL + GAP, CELL * 2.0 + GAP);
    let last = rect(area.right() - w, area.y, w, h);
    let (rows, blocks) = (((area.h + GAP) / step).max(1.0) as usize, ((area.w + GAP) / (two + GAP)).max(1.0) as usize);
    for block in 0..blocks {
        let left = area.right() - two - block as f32 * (two + GAP);
        for row in 0..rows {
            for col in 0..if w > CELL { 1 } else { 2 } {
                let r = rect(left + col as f32 * step, area.y + row as f32 * step, w, h);
                if r.bottom() <= area.bottom() + 0.5 && r.x >= area.x - 0.5 && clear(r, others) {
                    return r;
                }
            }
        }
    }
    within(last, area)
}

/// The places of all of them, in their order. Those nobody has put anywhere take what the others leave.
pub fn places(list: &[Card], area: Rect) -> Vec<Rect> {
    let mut out: Vec<Option<Rect>> = vec![];
    for c in list {
        out.push(c.at.map(|(right, top)| {
            let (w, h) = extent(c.size);
            let r = within(rect(area.right() - right - w, area.y + top, w, h), area);
            let taken: Vec<Rect> = out.iter().flatten().copied().collect();
            // One that has grown pushes the others aside.
            if clear(r, &taken) { r } else { snap(r, &taken, area) }
        }));
    }
    for (i, c) in list.iter().enumerate() {
        if out[i].is_none() {
            let taken: Vec<Rect> = out.iter().flatten().copied().collect();
            out[i] = Some(free(extent(c.size), &taken, area));
        }
    }
    // A small one that has nobody next to it stands at the edge, not in front of a gap.
    for (i, c) in list.iter().enumerate() {
        if let (None, Extent::Small, Some(r)) = (c.at, c.size, out[i]) {
            let to = rect(r.x + CELL + GAP, r.y, r.w, r.h);
            let others: Vec<Rect> = out.iter().enumerate().filter(|o| o.0 != i).filter_map(|o| *o.1).collect();
            if to.right() <= area.right() + 0.5 && (area.right() - to.right()) % (2.0 * (CELL + GAP)) < 1.0 && clear(to, &others) {
                out[i] = Some(to);
            }
        }
    }
    out.into_iter().flatten().collect()
}
/// What is kept of a place: how far it is from the right and from the top, so that another screen changes little.
pub fn keep(r: Rect, area: Rect) -> (f32, f32) {
    ((area.right() - r.right()).round(), (r.y - area.y).round())
}

/// Where one lands when it is let go at `r`: in line with its neighbours, and on none of them.
pub fn snap(r: Rect, others: &[Rect], area: Rect) -> Rect {
    let r = within(r, area);
    let mut xs = vec![area.x, area.right() - r.w];
    let mut ys = vec![area.y, area.bottom() - r.h];
    for o in others {
        xs.extend([o.x, o.right() - r.w, o.right() + GAP, o.x - GAP - r.w]);
        ys.extend([o.y, o.bottom() - r.h, o.bottom() + GAP, o.y - GAP - r.h]);
    }
    let near = |v: f32, all: &[f32]| all.iter().copied().filter(|a| (a - v).abs() <= PULL).min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs())).unwrap_or(v);
    let put = within(rect(near(r.x, &xs).round(), near(r.y, &ys).round(), r.w, r.h), area);
    if clear(put, others) {
        return put;
    }
    xs.push(r.x);
    ys.push(r.y);
    let all = xs.iter().flat_map(|x| ys.iter().map(|y| rect(x.round(), y.round(), r.w, r.h)));
    let far = |a: &Rect| (a.x - r.x).hypot(a.y - r.y);
    all.filter(|a| within(*a, area) == *a && clear(*a, others)).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(put)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Gadget;
    const AREA: Rect = Rect { x: 20.0, y: 68.0, w: 1880.0, h: 992.0 };
    fn card(id: u32, size: Extent, at: Option<(f32, f32)>) -> Card {
        Card { id, kind: Gadget::Clock, size, at }
    }
    fn apart(all: &[Rect]) -> bool {
        (0..all.len()).all(|i| clear(all[i], &all[i + 1..]))
    }

    #[test]
    fn they_fill_the_right_side_from_the_top() {
        use Extent::*;
        let v = places(&[card(1, Small, None), card(2, Small, None), card(3, Medium, None), card(4, Large, None)], AREA);
        assert_eq!((v[0].y, v[1].y), (68.0, 68.0));
        assert_eq!(v[1].right(), 1900.0);
        assert_eq!(v[1].x - v[0].right(), GAP);
        assert_eq!((v[2].x, v[2].y), (v[0].x, v[0].bottom() + GAP));
        assert_eq!(v[3].y, v[2].bottom() + GAP);
        assert!(apart(&v));
        // One alone in its row is at the edge.
        let v = places(&[card(1, Small, None), card(2, Medium, None), card(3, Small, None)], AREA);
        assert_eq!((v[0].right(), v[0].y), (1744.0 - GAP, 68.0));
        assert_eq!((v[2].right(), v[2].y), (1900.0, 68.0));
        let v = places(&[card(1, Small, None), card(2, Medium, None)], AREA);
        assert_eq!((v[0].right(), v[0].y), (1900.0, 68.0));
        // More than fit in one row of columns go on further left.
        let many: Vec<Card> = (0..14).map(|i| card(i, Medium, None)).collect();
        let v = places(&many, AREA);
        assert!(apart(&v) && v.iter().all(|r| within(*r, AREA) == *r));
        assert!(v[13].x < v[0].x);
    }
    #[test]
    fn what_was_put_somewhere_stays_there() {
        let v = places(&[card(1, Extent::Small, None), card(2, Extent::Small, Some((0.0, 0.0)))], AREA);
        assert_eq!((v[1].right(), v[1].y), (1900.0, 68.0));
        assert!(apart(&v));
        assert_eq!(keep(v[1], AREA), (0.0, 0.0));
        // One that has grown makes room for itself.
        let v = places(&[card(1, Extent::Large, Some((0.0, 0.0))), card(2, Extent::Small, Some((0.0, CELL + GAP)))], AREA);
        assert_eq!(v[0].right(), 1900.0);
        assert!(apart(&v));
        // A smaller screen than it was put on.
        let small = rect(20.0, 68.0, 900.0, 500.0);
        let v = places(&[card(1, Extent::Large, Some((1500.0, 900.0)))], small);
        assert_eq!(within(v[0], small), v[0]);
    }
    #[test]
    fn it_lands_in_line_and_never_on_another() {
        let o = rect(1000.0, 300.0, CELL, CELL);
        let s = snap(rect(1000.0 + CELL + 9.0, 311.0, CELL, CELL), &[o], AREA);
        assert_eq!((s.x, s.y), (o.right() + GAP, 300.0));
        let s = snap(rect(1050.0, 330.0, CELL, CELL), &[o], AREA);
        assert!(clear(s, &[o]));
        let s = snap(rect(500.0, 600.0, CELL, CELL), &[o], AREA);
        assert_eq!((s.x, s.y), (500.0, 600.0));
        assert_eq!(snap(rect(5000.0, -90.0, CELL, CELL), &[o], AREA).right(), 1900.0);
    }
}
