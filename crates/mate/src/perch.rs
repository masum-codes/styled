//! The upper edges of other windows, as seats. Nothing is done to those windows; they are only looked at from outside.
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use std::cell::RefCell;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! {
    /// How much of each screen the bars of Styled take at the moment, above and below, as Styled says.
    static BARS: RefCell<Vec<(isize, i32, i32)>> = const { RefCell::new(Vec::new()) };
}
pub fn bars(screen: isize, above: i32, below: i32) {
    BARS.with_borrow_mut(|b| {
        b.retain(|b| b.0 != screen);
        b.push((screen, above, below));
    });
}
/// What is left of a screen between the bars: those of Windows, which take room for good, and those of Styled, which come and go.
fn between(work: RECT, all: RECT, above: i32, below: i32) -> RECT {
    let r = RECT { top: work.top.max(all.top + above), bottom: work.bottom.min(all.bottom - below), ..work };
    if r.bottom - r.top > (all.bottom - all.top) / 3 { r } else { work }
}
fn free(m: HMONITOR) -> RECT {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        let _ = GetMonitorInfoW(m, &mut i);
    }
    let (above, below) = BARS.with_borrow(|b| b.iter().find(|b| b.0 == m.0 as isize).map_or((0, 0), |b| (b.1, b.2)));
    between(i.rcWork, i.rcMonitor, above, below)
}
/// The part of the screen at `p` where one can be seen.
pub fn space(p: POINT) -> RECT {
    free(unsafe { MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) })
}
/// Where a window is seen, if it is seen at all.
pub fn bounds(h: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    let mut cloaked = 0u32;
    unsafe {
        if !IsWindow(Some(h)).as_bool() || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return None;
        }
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
        if cloaked != 0 {
            return None;
        }
        // Without the invisible frame around it.
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut r).cast(), size_of::<RECT>() as u32).is_err() {
            GetWindowRect(h, &mut r).ok()?;
        }
    }
    Some(r)
}
fn style(h: HWND) -> u32 {
    unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 }
}
fn class(h: HWND) -> String {
    let mut name = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut name) }.max(0) as usize;
    String::from_utf16_lossy(&name[..n])
}
fn desktop(h: HWND) -> bool {
    matches!(class(h).as_str(), "Progman" | "WorkerW")
}
/// A window one works with, not a bar, a tip or the desktop.
fn proper(h: HWND) -> bool {
    if style(h) & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_TRANSPARENT.0) != 0 {
        return false;
    }
    !desktop(h) && !matches!(class(h).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}
/// Whether there is room over the edge for one who is `tall`.
pub fn room(h: HWND, r: &RECT, tall: f32) -> bool {
    let top = free(unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) }).top;
    // Seated, that much of her is over it.
    (r.top - top) as f32 >= tall * 0.86
}
/// Which of the edges, from the front to the back, is meant by one let go at `x` with her hips at `hips` and her feet
/// at `feet`. An edge behind another window is none.
fn choose(list: &[RECT], x: i32, hips: i32, feet: i32, tall: f32) -> Option<usize> {
    let near = |a: i32, b: i32, s: f32| (a - b).abs() as f32 <= tall * s;
    let side = (tall * 0.06) as i32;
    list.iter().enumerate().position(|(n, r)| {
        (r.left + side..r.right - side).contains(&x)
            && (near(r.top, hips, 0.2) || near(r.top, feet, 0.09))
            && r.bottom - r.top > 60
            && !list[..n].iter().any(|o| (o.left..o.right).contains(&x) && (o.top..o.bottom).contains(&(r.top + 1)))
    })
}
/// The windows from the front to the back, up to `until`; and whether the desktop was brought to the front before that.
fn windows(me: HWND, until: Option<HWND>) -> (Vec<(HWND, RECT)>, bool) {
    let (mut list, mut desk): (Vec<(HWND, RECT)>, bool) = (Vec::new(), false);
    let mut at = unsafe { GetTopWindow(None) }.ok();
    let mut n = 0;
    while let Some(h) = at.filter(|h| n < 2000 && Some(*h) != until) {
        n += 1;
        if h != me && proper(h) {
            if let Some(r) = bounds(h) {
                list.push((h, r));
            }
        } else if h != me && desktop(h) && bounds(h).is_some() {
            desk = true;
        }
        at = unsafe { GetWindow(h, GW_HWNDNEXT) }.ok();
    }
    (list, desk)
}
/// The windows in front of her, and whether the whole desktop is.
pub fn ahead(me: HWND) -> (Vec<(HWND, RECT)>, bool) {
    windows(me, Some(me))
}
/// The window she is let go on.
pub fn under(me: HWND, x: i32, hips: i32, feet: i32, tall: f32) -> Option<HWND> {
    let list = windows(me, None).0;
    let rects: Vec<RECT> = list.iter().map(|w| w.1).collect();
    choose(&rects, x, hips, feet, tall).map(|n| list[n]).filter(|(h, r)| room(*h, r, tall)).map(|w| w.0)
}
/// Which edge one falls on whose hips go from the height `from` down to `to`: the highest that can be seen there.
fn meets(list: &[RECT], x: i32, from: i32, to: i32, tall: f32) -> Option<usize> {
    let side = (tall * 0.06) as i32;
    let open = |n: usize, r: &RECT| (r.left + side..r.right - side).contains(&x) && r.bottom - r.top > 60 && !list[..n].iter().any(|o| (o.left..o.right).contains(&x) && (o.top..o.bottom).contains(&(r.top + 1)));
    list.iter().enumerate().filter(|(n, r)| r.top > from && r.top <= to && open(*n, r)).min_by_key(|(_, r)| r.top).map(|(n, _)| n)
}
/// The window she falls on.
pub fn below(me: HWND, x: i32, from: i32, to: i32, tall: f32) -> Option<(HWND, RECT)> {
    let mut list = windows(me, None).0;
    let rects: Vec<RECT> = list.iter().map(|w| w.1).collect();
    meets(&rects, x, from, to, tall).map(|n| list.swap_remove(n)).filter(|(h, r)| room(*h, r, tall))
}
/// How much of her is behind these windows, from 0 to 1, when her feet are there.
pub fn hides(list: &[RECT], x: i32, feet: i32, tall: f32) -> f32 {
    let mut n = 0;
    for i in 0..5 {
        for k in 0..10 {
            let (px, py) = (x + (tall * (i as f32 - 2.0) * 0.07) as i32, feet - (tall * (k as f32 + 0.5) / 10.0) as i32);
            n += list.iter().any(|r| (r.left..r.right).contains(&px) && (r.top..r.bottom).contains(&py)) as u32;
        }
    }
    n as f32 / 50.0
}
/// Whether she can climb over the upper edge of `list[n]` at `x`: it is wide enough there and nothing lies over it.
pub fn climbs(list: &[RECT], n: usize, x: i32, tall: f32) -> bool {
    let (r, side) = (&list[n], (tall * 0.17) as i32);
    (r.left + side..r.right - side).contains(&x) && !list[..n].iter().any(|o| o.left < x + side && o.right > x - side && (o.top..o.bottom).contains(&(r.top + 1)))
}
/// The nearest place to the side where she can be seen.
pub fn aside(list: &[RECT], x: i32, feet: i32, tall: f32, screen: &RECT) -> Option<i32> {
    let edge = (tall * 0.22) as i32;
    (screen.left + edge..=screen.right - edge).step_by(8).filter(|to| [-edge / 2, 0, edge / 2].iter().all(|x| hides(list, *to + x, feet, tall) == 0.0)).min_by_key(|to| (to - x).abs())
}
/// Keeps her right in front of the window she sits on, so that what covers that window covers her too. False when Windows
/// does not let her there.
pub fn before(me: HWND, seat: HWND) -> bool {
    const STAY: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOACTIVATE.0 | SWP_NOOWNERZORDER.0);
    let front = |h: HWND| unsafe { GetWindow(h, GW_HWNDPREV) }.ok();
    let top = |h: HWND| style(h) & WS_EX_TOPMOST.0 != 0;
    let put = |after: HWND| unsafe { SetWindowPos(me, Some(after), 0, 0, 0, 0, STAY) }.is_ok();
    // What nobody sees may stay between them.
    let mut at = front(seat);
    while let Some(h) = at.filter(|h| *h != me && bounds(*h).is_none()) {
        at = front(h);
    }
    if at == Some(me) {
        return true;
    }
    // A program that runs as administrator, like the Task Manager, does not let her behind a window of its own, and mostly has an
    // unseen one before the one that is seen. Then she goes behind the next that lets her.
    let mut at = front(seat);
    for _ in 0..200 {
        match at.filter(|h| top(*h) == top(seat)) {
            Some(h) if h != me && put(h) => break,
            Some(h) => at = front(h),
            None => {
                put(if top(seat) { HWND_TOPMOST } else if top(me) { HWND_NOTOPMOST } else { HWND_TOP });
                break;
            }
        }
    }
    let mut at = front(seat);
    for _ in 0..2000 {
        match at {
            Some(h) if h == me => return true,
            Some(h) => at = front(h),
            None => break,
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }

    #[test]
    fn the_edge_one_can_see() {
        let front = r(100, 500, 600, 900);
        let back = r(0, 520, 1000, 1000);
        // Hips at the edge of the front one; its left neighbour is behind it but free beside it.
        assert_eq!(choose(&[front, back], 300, 510, 730, 420.0), Some(0));
        assert_eq!(choose(&[front, back], 800, 510, 730, 420.0), Some(1));
        // Standing on the edge means it too.
        assert_eq!(choose(&[front, back], 300, 290, 510, 420.0), Some(0));
        // Far from any edge, beside it, or behind another.
        assert_eq!(choose(&[front], 300, 700, 920, 420.0), None);
        assert_eq!(choose(&[front], 700, 510, 730, 420.0), None);
        assert_eq!(choose(&[r(0, 0, 1000, 1000), front], 300, 510, 730, 420.0), None);
    }

    #[test]
    fn stays_between_the_bars() {
        let all = r(0, 0, 1920, 1080);
        // One that takes its room for good and tells it too counts once, and one that only comes and goes as well.
        assert_eq!(between(r(0, 28, 1920, 1080), all, 28, 62), r(0, 28, 1920, 1018));
        assert_eq!(between(r(0, 0, 1920, 1032), all, 40, 0), r(0, 40, 1920, 1032));
        assert_eq!(between(all, all, 0, 0), all);
        // Something in the middle of the screen is no bar.
        assert_eq!(between(all, all, 0, 900), all);
    }

    #[test]
    fn falls_on_the_first_edge_that_is_seen() {
        let (low, high) = (r(100, 700, 900, 1000), r(100, 400, 900, 600));
        assert_eq!(meets(&[low, high], 500, 300, 420, 200.0), Some(1));
        assert_eq!(meets(&[low, high], 500, 300, 390, 200.0), None);
        // One great step meets the higher one, and one that began under it only the other.
        assert_eq!(meets(&[low, high], 500, 300, 1080, 200.0), Some(1));
        assert_eq!(meets(&[low, high], 500, 400, 1080, 200.0), Some(0));
        // Beside them, and where another window lies over the edge, there is nothing to sit on.
        assert_eq!(meets(&[low, high], 1000, 300, 1080, 200.0), None);
        assert_eq!(meets(&[r(400, 350, 600, 450), high], 500, 370, 1080, 200.0), None);
    }

    #[test]
    fn hidden_and_where_to_go() {
        let (screen, feet, tall) = (r(0, 0, 1920, 1080), 1080, 400.0);
        let w = r(500, 100, 1100, 1000);
        assert!(hides(&[w], 800, feet, tall) > 0.7);
        assert_eq!(hides(&[w], 1500, feet, tall), 0.0);
        assert_eq!(hides(&[], 800, feet, tall), 0.0);
        assert!(climbs(&[w], 0, 800, tall) && !climbs(&[w], 0, 510, tall));
        // Another one lies over the edge there.
        assert!(!climbs(&[r(700, 50, 900, 300), w], 1, 800, tall) && climbs(&[r(700, 300, 900, 500), w], 1, 800, tall));
        // To the nearer side, all of her beside it.
        let left = aside(&[w], 600, feet, tall, &screen).unwrap();
        assert!((380..410).contains(&left), "{left}");
        let right = aside(&[w], 1000, feet, tall, &screen).unwrap();
        assert!((1190..1220).contains(&right), "{right}");
        assert_eq!(aside(&[r(-8, -8, 1928, 1088)], 800, feet, tall, &screen), None);
    }

    /// With the Task Manager open: `cargo test -p styled-mate --lib -- --ignored before_an_administrator`
    #[test]
    #[ignore]
    fn before_an_administrator() {
        use windows::core::w;
        unsafe {
            let seat = FindWindowW(w!("TaskManagerWindow"), None).expect("the Task Manager is open");
            let me = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Static"), None, WS_POPUP, 0, 0, 1, 1, None, None, None, None).unwrap();
            SetWindowPos(me, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).unwrap();
            assert!(before(me, seat));
            assert!(before(me, seat));
            DestroyWindow(me).unwrap();
        }
    }
}
