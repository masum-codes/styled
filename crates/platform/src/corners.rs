//! Hot corners: the pointer is pushed into a corner of a screen and stays there for a moment. Only looks where it is, and
//! only while a corner has something to do. The idea and its numbers are those of Flipside (MIT).
use crate::Post;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How often it is looked, how long to stay, how close counts, and how far to go before it can happen again.
const LOOK: Duration = Duration::from_millis(40);
const HOLD: Duration = Duration::from_millis(160);
const NEAR: i32 = 2;
const AWAY: i32 = 60;

type Box4 = (i32, i32, i32, i32);

/// Which of the four corners of the screen this is: left or right, below that the same at the bottom.
fn corner((x, y): (i32, i32), (l, t, r, b): Box4) -> Option<usize> {
    let (left, right, top, bottom) = (x - l < NEAR, r - 1 - x < NEAR, y - t < NEAR, b - 1 - y < NEAR);
    ((left || right) && (top || bottom)).then_some(if top { 0 } else { 2 } + if left { 0 } else { 1 })
}
/// One step to the side and one up or down from it. Where those lead on to another screen, people only pass through.
fn beyond(i: usize, (l, t, r, b): Box4) -> [(i32, i32); 2] {
    let (left, top) = (i % 2 == 0, i < 2);
    let (x, y) = (if left { l } else { r - 1 }, if top { t } else { b - 1 });
    [(if left { l - 1 } else { r }, y), (x, if top { t - 1 } else { b })]
}

/// Has it been reached, held, and left since?
#[derive(Default)]
struct Wait {
    at: Option<(usize, Instant)>,
    fired: Option<(i32, i32)>,
}
impl Wait {
    fn step(&mut self, p: (i32, i32), i: Option<usize>, now: Instant) -> Option<usize> {
        if let Some(f) = self.fired {
            if (p.0 - f.0).abs() < AWAY && (p.1 - f.1).abs() < AWAY {
                return None;
            }
            self.fired = None;
        }
        let Some(i) = i else {
            self.at = None;
            return None;
        };
        match self.at {
            Some((was, since)) if was == i => {
                if now - since < HOLD {
                    return None;
                }
                (self.at, self.fired) = (None, Some(p));
                Some(i)
            }
            _ => {
                self.at = Some((i, now));
                None
            }
        }
    }
}

/// The pointer, unless a game has hidden it or a button is down.
fn pointer() -> Option<(i32, i32)> {
    unsafe {
        let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
        GetCursorInfo(&mut c).ok()?;
        let down = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0);
        (c.flags.0 & CURSOR_SHOWING.0 != 0 && !down).then_some((c.ptScreenPos.x, c.ptScreenPos.y))
    }
}
fn find(p: (i32, i32)) -> Option<(isize, usize)> {
    unsafe {
        let m = MonitorFromPoint(POINT { x: p.0, y: p.1 }, MONITOR_DEFAULTTONULL);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if m.is_invalid() || !GetMonitorInfoW(m, &mut i).as_bool() {
            return None;
        }
        let r = i.rcMonitor;
        let r = (r.left, r.top, r.right, r.bottom);
        let at = corner(p, r)?;
        beyond(at, r).iter().all(|q| MonitorFromPoint(POINT { x: q.0, y: q.1 }, MONITOR_DEFAULTTONULL).is_invalid()).then_some((m.0 as isize, at))
    }
}

static ON: AtomicBool = AtomicBool::new(false);
static USED: Mutex<[bool; 4]> = Mutex::new([false; 4]);

/// These corners have something to do. `post`: which one it was, and on which screen.
pub fn watch(used: [bool; 4], post: Post<(isize, usize)>) {
    static THREAD: OnceLock<Option<std::thread::Thread>> = OnceLock::new();
    *USED.lock().unwrap_or_else(|e| e.into_inner()) = used;
    let on = used.contains(&true);
    ON.store(on, Relaxed);
    if !on && THREAD.get().is_none() {
        return;
    }
    let t = THREAD.get_or_init(|| std::thread::Builder::new().name("corners".into()).stack_size(256 * 1024).spawn(move || run(post)).ok().map(|h| h.thread().clone()));
    if let Some(t) = t {
        t.unpark();
    }
}
fn run(post: Post<(isize, usize)>) {
    let mut w = Wait::default();
    loop {
        if !ON.load(Relaxed) {
            w = Wait::default();
            std::thread::park();
            continue;
        }
        std::thread::sleep(LOOK);
        let Some(p) = pointer() else {
            w.at = None;
            continue;
        };
        let used = *USED.lock().unwrap_or_else(|e| e.into_inner());
        let f = find(p).filter(|f| used[f.1]);
        if let (Some(i), Some((m, _))) = (w.step(p, f.map(|f| f.1), Instant::now()), f) {
            post((m, i));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCREEN: Box4 = (0, 0, 1920, 1080);
    #[test]
    fn corners_are_told_apart() {
        for (p, i) in [((0, 0), Some(0)), ((1919, 1), Some(1)), ((1, 1079), Some(2)), ((1918, 1078), Some(3)), ((0, 500), None), ((900, 0), None), ((3, 3), None)] {
            assert_eq!(corner(p, SCREEN), i, "{p:?}");
        }
        assert_eq!(beyond(1, SCREEN), [(1920, 0), (1919, -1)]);
        assert_eq!(beyond(2, SCREEN), [(-1, 1079), (0, 1080)]);
    }
    #[test]
    fn it_happens_once_and_only_after_a_moment() {
        let (mut w, t) = (Wait::default(), Instant::now());
        let ms = |n| t + Duration::from_millis(n);
        assert_eq!(w.step((0, 0), Some(0), ms(0)), None);
        assert_eq!(w.step((0, 0), Some(0), ms(100)), None);
        assert_eq!(w.step((0, 0), Some(0), ms(170)), Some(0));
        // Staying there, or shaking a little, is not another time.
        assert_eq!(w.step((0, 0), Some(0), ms(900)), None);
        assert_eq!(w.step((30, 30), None, ms(950)), None);
        assert_eq!(w.step((0, 0), Some(0), ms(1500)), None);
        assert_eq!(w.step((200, 200), None, ms(1600)), None);
        assert_eq!(w.step((0, 0), Some(0), ms(1700)), None);
        assert_eq!(w.step((0, 0), Some(0), ms(1900)), Some(0));
        // Who only passes by sets nothing off.
        let mut w = Wait::default();
        w.step((0, 0), Some(0), ms(0));
        w.step((0, 300), None, ms(80));
        assert_eq!(w.step((0, 0), Some(0), ms(200)), None);
    }
}
