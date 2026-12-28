//! Sets of windows that belong together, each window with its part of the screen.
use crate::{rect, Rect};
use serde::{Deserialize, Serialize};

/// A part of a screen: left, top, width and height, each from 0 to 1.
pub type Part = [f32; 4];

/// Where a part lies on a screen. Neighbours share their edge to the pixel.
pub fn place(work: Rect, p: Part) -> Rect {
    let along = |from: f32, size: f32, a: f32, len: f32| {
        let (l, r) = ((from + size * a).round(), (from + size * (a + len)).round());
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
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Windows {
    pub sets: Vec<Set>,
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
    fn neighbours_share_their_edge() {
        let third = 1.0 / 3.0;
        let v = [0.0, third, 2.0 * third].map(|x| place(WORK, [x, 0.0, third, 1.0]));
        assert_eq!((v[0].x, v[0].right(), v[1].right(), v[2].right()), (WORK.x, v[1].x, v[2].x, WORK.right()));
    }
    #[test]
    fn a_saved_place_comes_back() {
        let r = rect(-1000.0, 100.0, 700.0, 500.0);
        assert_eq!(place(WORK, part_of(WORK, r)), r);
        // Partly off the screen it comes back onto it.
        let p = part_of(WORK, rect(-200.0, 700.0, 700.0, 500.0));
        assert!(p[0] + p[2] <= 1.0001 && p[1] + p[3] <= 1.0001 && p[2] >= 0.04, "{p:?}");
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
