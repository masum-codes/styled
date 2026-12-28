//! Layouts for windows: the parts a screen can be split into, and sets of windows that belong together.
use crate::{rect, Rect};
use serde::{Deserialize, Serialize};

/// A part of a screen: left, top, width and height, each from 0 to 1.
pub type Part = [f32; 4];

const THIRD: f32 = 1.0 / 3.0;
/// What the panel offers, from left to right.
pub const LAYOUTS: [&[Part]; 6] = [
    &[[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 0.5, 1.0]],
    &[[0.0, 0.0, 2.0 * THIRD, 1.0], [2.0 * THIRD, 0.0, THIRD, 1.0]],
    &[[0.0, 0.0, THIRD, 1.0], [THIRD, 0.0, THIRD, 1.0], [2.0 * THIRD, 0.0, THIRD, 1.0]],
    &[[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 0.5, 0.5], [0.5, 0.5, 0.5, 0.5]],
    &[[0.0, 0.0, 0.5, 0.5], [0.5, 0.0, 0.5, 0.5], [0.0, 0.5, 0.5, 0.5], [0.5, 0.5, 0.5, 0.5]],
    &[[0.0, 0.0, 0.25, 1.0], [0.25, 0.0, 0.5, 1.0], [0.75, 0.0, 0.25, 1.0]],
];
/// The space between windows, if there is to be any.
pub const GAP: f32 = 8.0;

/// On a screen that stands upright, what was side by side lies one above the other.
pub fn turned(p: Part, upright: bool) -> Part {
    if upright { [p[1], p[0], p[3], p[2]] } else { p }
}
/// Where a part lies on a screen. Neighbours share their edge to the pixel, and the space around each window is the same.
pub fn place(work: Rect, p: Part, gap: f32) -> Rect {
    let along = |from: f32, size: f32, a: f32, len: f32| {
        let edge = |v: f32, inwards: f32| {
            let half = if v < 0.001 || v > 0.999 { gap } else { gap / 2.0 };
            (from + size * v + half * inwards).round()
        };
        let (l, r) = (edge(a, 1.0), edge(a + len, -1.0));
        (l, r - l)
    };
    let ((x, w), (y, h)) = (along(work.x, work.w, p[0], p[2]), along(work.y, work.h, p[1], p[3]));
    rect(x, y, w, h)
}
/// The other way round: which part of a screen this is.
pub fn part_of(work: Rect, r: Rect) -> Part {
    let (w, h) = (work.w.max(1.0), work.h.max(1.0));
    let (x, y) = (((r.x - work.x) / w).clamp(0.0, 0.95), ((r.y - work.y) / h).clamp(0.0, 0.95));
    [x, y, ((r.right() - work.x) / w - x).clamp(0.05, 1.0 - x), ((r.bottom() - work.y) / h - y).clamp(0.05, 1.0 - y)]
}
/// Has a window been moved, and not made larger or smaller by one of its edges? The edge across stays then.
/// One that filled the screen gets another size when it is taken away from there.
pub fn moved(was: Rect, now: Rect, filled: bool) -> bool {
    let far = |a: f32, b: f32| (a - b).abs() > 2.0;
    filled && was != now || far(was.x, now.x) && far(was.right(), now.right()) || far(was.y, now.y) && far(was.bottom(), now.bottom())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Windows {
    /// A window that is dragged to the top of the screen is offered the layouts.
    pub panel: bool,
    /// Leave a little space between them.
    pub gap: bool,
    pub sets: Vec<Set>,
}
impl Default for Windows {
    fn default() -> Self {
        Self { panel: true, gap: false, sets: vec![] }
    }
}
/// Windows that are opened together, each at its place.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Set {
    pub name: String,
    pub windows: Vec<Member>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Member {
    pub app: String,
    /// What Windows calls the screen. One that is gone is replaced by the main one.
    pub screen: String,
    pub part: Part,
    pub maximized: bool,
}
impl Windows {
    /// So many sets, and so many windows in one.
    pub const MOST: usize = 12;
    pub const WINDOWS: usize = 12;
    pub fn repair(&mut self) {
        self.sets.retain(|s| !s.name.trim().is_empty() && !s.windows.is_empty());
        self.sets.truncate(Self::MOST);
        for s in &mut self.sets {
            s.windows.truncate(Self::WINDOWS);
            for m in &mut s.windows {
                let ok = m.part.iter().all(|v| v.is_finite() && (0.0..=1.001).contains(v)) && m.part[2] > 0.01 && m.part[3] > 0.01;
                m.part = if ok { m.part } else { [0.0, 0.0, 1.0, 1.0] };
            }
        }
    }
    /// Keep a set; one with the same name is replaced.
    pub fn keep(&mut self, s: Set) {
        match self.sets.iter().position(|o| o.name == s.name) {
            Some(i) => self.sets[i] = s,
            None if self.sets.len() < Self::MOST => self.sets.push(s),
            None => {}
        }
    }
}
/// Which open window takes which place, and which places are still empty. `open` is from front to back.
pub fn cast(set: &Set, open: &[(isize, String)]) -> (Vec<(isize, usize)>, Vec<usize>) {
    let (mut taken, mut empty) = (vec![], vec![]);
    for (i, m) in set.windows.iter().enumerate() {
        match open.iter().find(|(h, app)| *app == m.app && !taken.iter().any(|(t, _)| t == h)) {
            Some((h, _)) => taken.push((*h, i)),
            None => empty.push(i),
        }
    }
    (taken, empty)
}

#[cfg(test)]
mod tests {
    use super::*;
    const WORK: Rect = Rect { x: -1366.0, y: 40.0, w: 1366.0, h: 728.0 };

    #[test]
    fn every_layout_fills_the_screen_without_overlapping() {
        for (upright, gap) in [(false, 0.0), (true, 0.0)] {
            for l in LAYOUTS {
                let v: Vec<Rect> = l.iter().map(|p| place(WORK, turned(*p, upright), gap)).collect();
                assert_eq!(v.iter().map(|r| r.w * r.h).sum::<f32>(), WORK.w * WORK.h, "{v:?}");
                for (i, a) in v.iter().enumerate() {
                    assert!(v[i + 1..].iter().all(|b| a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y), "{v:?}");
                }
            }
        }
    }
    #[test]
    fn the_space_is_the_same_everywhere() {
        let v: Vec<Rect> = LAYOUTS[2].iter().map(|p| place(rect(0.0, 0.0, 1920.0, 1040.0), *p, 8.0)).collect();
        assert_eq!((v[0].x, v[0].y, v[0].h), (8.0, 8.0, 1024.0));
        assert_eq!((v[1].x - v[0].right(), v[2].x - v[1].right(), 1920.0 - v[2].right()), (8.0, 8.0, 8.0));
    }
    #[test]
    fn a_saved_place_comes_back() {
        let r = rect(-1000.0, 100.0, 700.0, 500.0);
        assert_eq!(place(WORK, part_of(WORK, r), 0.0), r);
        // Partly off the screen it comes back onto it.
        let p = part_of(WORK, rect(-200.0, 700.0, 700.0, 500.0));
        assert!(p[0] + p[2] <= 1.0001 && p[1] + p[3] <= 1.0001 && p[2] >= 0.04, "{p:?}");
    }
    #[test]
    fn moving_is_not_resizing() {
        let was = rect(100.0, 100.0, 800.0, 600.0);
        assert!(moved(was, rect(140.0, 90.0, 800.0, 600.0), false));
        assert!(moved(was, rect(100.0, 60.0, 800.0, 600.0), false));
        for resized in [rect(100.0, 60.0, 800.0, 640.0), rect(60.0, 60.0, 840.0, 640.0), rect(100.0, 100.0, 900.0, 700.0), was] {
            assert!(!moved(was, resized, false), "{resized:?}");
        }
        assert!(moved(rect(0.0, 0.0, 1920.0, 1040.0), rect(300.0, 0.0, 900.0, 600.0), true) && !moved(was, was, true));
    }
    #[test]
    fn each_window_gets_one_place() {
        let m = |app: &str| Member { app: app.into(), ..Default::default() };
        let set = Set { name: "Work".into(), windows: vec![m("edge"), m("chat"), m("edge"), m("notes")] };
        let open = [(1, "mail".to_string()), (2, "edge".into()), (3, "edge".into()), (4, "edge".into()), (5, "chat".into())];
        assert_eq!(cast(&set, &open), (vec![(2, 0), (5, 1), (3, 2)], vec![3]));
        assert_eq!(cast(&set, &[]).1, [0, 1, 2, 3]);
    }
    #[test]
    fn sets_are_kept_by_name() {
        let mut w = Windows::default();
        let s = |n: String, app: &str| Set { name: n, windows: vec![Member { app: app.into(), ..Default::default() }] };
        w.keep(s("A".into(), "x"));
        w.keep(s("A".into(), "y"));
        assert_eq!((w.sets.len(), w.sets[0].windows[0].app.as_str()), (1, "y"));
        (0..40).for_each(|n| w.keep(s(n.to_string(), "z")));
        assert_eq!(w.sets.len(), Windows::MOST);
    }
}
