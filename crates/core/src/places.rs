//! Where the window of each app was last, so that one can guess where the next one opens.
use crate::{rect, Rect};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// So many apps are remembered at most.
const MOST: usize = 300;

/// App → left, top, width and height on the desktop. All zero: it was started and no window came.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Places(BTreeMap<String, [i32; 4]>);

impl Places {
    fn put(&mut self, app: &str, at: [i32; 4]) -> bool {
        if self.0.get(app) == Some(&at) {
            return false;
        }
        if self.0.len() >= MOST && !self.0.contains_key(app) {
            self.0.pop_first();
        }
        self.0.insert(app.into(), at);
        true
    }
    /// Its window is here. Says whether that is new.
    pub fn see(&mut self, app: &str, r: Rect) -> bool {
        r.w >= 1.0 && r.h >= 1.0 && self.put(app, [r.x as i32, r.y as i32, r.w as i32, r.h as i32])
    }
    /// No window came, so none is expected the next time.
    pub fn missed(&mut self, app: &str) -> bool {
        self.put(app, [0; 4])
    }
    /// On which of these screens the app is going to open, and where. It is started from screen `here`.
    pub fn expect(&self, app: &str, screens: &[Rect], here: usize) -> Option<(usize, Rect)> {
        let last = self.0.get(app).map(|p| rect(p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32));
        if last.is_some_and(|r| r.w < 1.0) {
            return None;
        }
        // The screen it was on may be gone.
        if let Some(found) = last.and_then(|r| Some((screens.iter().position(|s| s.contains(r.cx(), r.cy()))?, r))) {
            return Some(found);
        }
        let s = screens.get(here)?;
        let (w, h) = ((s.w * 0.44).round(), (s.h * 0.52).round());
        Some((here, rect(s.x + ((s.w - w) / 2.0).round(), s.y + ((s.h - h) * 0.45).round(), w, h)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_window_is_expected_where_it_was() {
        let screens = [rect(0.0, 0.0, 1920.0, 1080.0), rect(1920.0, 0.0, 1280.0, 720.0)];
        let mut p = Places::default();
        // Never seen: in the middle of the screen it is started from.
        let (n, r) = p.expect("a", &screens, 1).unwrap();
        assert!(n == 1 && r.x > 1920.0 && r.right() < 3200.0 && r.bottom() < 720.0 && (r.cx() - 2560.0).abs() < 1.0);
        let at = rect(2000.0, 50.0, 600.0, 400.0);
        assert!(p.see("a", at) && !p.see("a", at));
        assert_eq!(p.expect("a", &screens, 0), Some((1, at)));
        // That screen was taken away.
        assert_eq!(p.expect("a", &screens[..1], 0).unwrap().0, 0);
        // It has no window of its own, until one is seen after all.
        assert!(p.missed("a") && p.expect("a", &screens, 0).is_none());
        assert!(!p.see("a", rect(5.0, 5.0, 0.0, 0.0)) && p.see("a", at) && p.expect("a", &screens, 0).is_some());
        assert_eq!(p.expect("b", &[], 0), None);
    }
    #[test]
    fn it_does_not_grow_for_ever() {
        let mut p = Places::default();
        (0..MOST + 50).for_each(|i| assert!(p.see(&i.to_string(), rect(0.0, 0.0, 9.0, 9.0))));
        assert_eq!(p.0.len(), MOST);
    }
}
