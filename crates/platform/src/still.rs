//! Still pictures of the screen, laid over it for a moment. Under one a window can change without anybody seeing it blink:
//! Windows shows the new state at once, and black for as long as the program has not drawn itself.
use crate::util::{hwnd, id};
use crate::wins;
use crate::Post;
use styled_shapes::{rect, Rect};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// What a still has to know about a screen.
struct Layer {
    monitor: isize,
    /// Left, top, right, bottom.
    screen: [i32; 4],
    /// Our window that a still goes under.
    under: isize,
    /// What stays above it and is not covered: left, top, right, bottom and radius, on the screen.
    spared: Vec<[i32; 5]>,
}
static LAYERS: Mutex<Vec<Layer>> = Mutex::new(vec![]);
/// Whether windows that are maximised get an effect of ours.
pub static GROW: AtomicBool = AtomicBool::new(false);

pub fn layer(monitor: isize, screen: [i32; 4], under: isize, spared: Vec<[i32; 5]>) {
    let mut l = LAYERS.lock().unwrap_or_else(|e| e.into_inner());
    l.retain(|l| l.monitor != monitor);
    l.push(Layer { monitor, screen, under, spared });
}
pub fn no_layer(under: isize) {
    LAYERS.lock().unwrap_or_else(|e| e.into_inner()).retain(|l| l.under != under);
}

/// Belongs to the thread that took it.
pub struct Still {
    h: isize,
    under: isize,
}
impl Still {
    /// A picture of this part of the screen as it is now. Nobody sees it yet.
    pub fn take(r: Rect) -> Option<Still> {
        Still::of(r, None)
    }
    /// The same with a picture that was kept: it begins at the corner of `r`.
    fn of(r: Rect, kept: Option<HBITMAP>) -> Option<Still> {
        static CLASS: Once = Once::new();
        unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        let all = LAYERS.lock().unwrap_or_else(|e| e.into_inner());
        let (cx, cy) = (r.cx() as i32, r.cy() as i32);
        let on = all.iter().find(|l| cx >= l.screen[0] && cx < l.screen[2] && cy >= l.screen[1] && cy < l.screen[3])?;
        // One as large as the screen would pass for a full-screen program.
        let (x, y) = ((r.x as i32).max(on.screen[0]), (r.y as i32).max(on.screen[1]));
        let (w, h) = ((r.right() as i32).min(on.screen[2] - 1) - x, (r.bottom() as i32).min(on.screen[3]) - y);
        if w < 1 || h < 1 {
            return None;
        }
        unsafe {
            let hi = GetModuleHandleW(None).ok()?;
            CLASS.call_once(|| {
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: w!("StyledStill"), ..Default::default() });
            });
            let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            let me = CreateWindowExW(ex, w!("StyledStill"), w!(""), WS_POPUP, x, y, w, h, None, None, Some(hi.into()), None).ok()?;
            let s = Still { h: id(me), under: on.under };
            let open = CreateRectRgn(0, 0, w, h);
            for b in &on.spared {
                let hole = CreateRoundRectRgn(b[0] - x, b[1] - y, b[2] - x + 1, b[3] - y + 1, b[4] * 2, b[4] * 2);
                CombineRgn(Some(open), Some(open), Some(hole), RGN_DIFF);
                let _ = DeleteObject(hole.into());
            }
            // The region belongs to the window from here on.
            SetWindowRgn(me, Some(open), false);
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let pic = kept.unwrap_or_else(|| CreateCompatibleBitmap(screen, w, h));
            let old = SelectObject(dc, pic.into());
            let from = if kept.is_some() { POINT { x: x - r.x as i32, y: y - r.y as i32 } } else { POINT::default() };
            let ok = (kept.is_some() || BitBlt(dc, 0, 0, w, h, Some(screen), x, y, SRCCOPY).is_ok())
                && UpdateLayeredWindow(me, Some(screen), Some(&POINT { x, y }), Some(&SIZE { cx: w, cy: h }), Some(dc), Some(&from), COLORREF(0), Some(&solid(255)), ULW_ALPHA).is_ok();
            SelectObject(dc, old);
            if kept.is_none() {
                let _ = DeleteObject(pic.into());
            }
            let _ = DeleteDC(dc);
            ReleaseDC(None, screen);
            ok.then_some(s)
        }
    }
    pub fn show(&self) {
        unsafe {
            let _ = SetWindowPos(hwnd(self.h), Some(hwnd(self.under)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW);
        }
    }
    /// Directly over this window, and under everything that is over it.
    pub fn cover(&self, window: isize) {
        unsafe {
            let over = GetWindow(hwnd(window), GW_HWNDPREV).unwrap_or(HWND_TOP);
            let _ = SetWindowPos(hwnd(self.h), Some(over), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW);
        }
    }
    pub fn fade(&self, opacity: u8) {
        fade(self.h, opacity);
    }
    pub fn number(&self) -> isize {
        self.h
    }
}
impl Drop for Still {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(hwnd(self.h));
        }
    }
}
/// How a window looked when it was put away. Nobody but this program sees it, and it goes with the window.
struct Kept {
    window: isize,
    place: Rect,
    picture: Picture,
    /// Made and painted, but not shown: when it is needed, there is no time for that.
    still: Option<isize>,
}
struct Picture(isize);
impl Drop for Picture {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                let _ = DeleteObject(HGDIOBJ(self.0 as _));
            }
        }
    }
}
impl Drop for Kept {
    fn drop(&mut self) {
        if let Some(s) = self.still.take() {
            close(s);
        }
    }
}
/// The thread that hears first of a window that comes back. The stills for that have to be its own.
static HEARS: AtomicU32 = AtomicU32::new(0);
const PAINT: u32 = WM_APP + 1;
/// This thread calls `returns`. What it has to do with this message of its own is in `heard`.
pub(crate) fn hears() {
    HEARS.store(unsafe { GetCurrentThreadId() }, Relaxed);
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
    }
}
pub(crate) fn heard(m: &MSG) {
    if m.hwnd.is_invalid() && m.message == PAINT {
        kept(|k| {
            for k in k.iter_mut().filter(|k| k.still.is_none() && k.picture.0 != 0) {
                if let Some(s) = Still::of(k.place, Some(HBITMAP(k.picture.0 as _))) {
                    // Shown, but left out of the picture of the screen: so it is there at once.
                    cloak(s.h, true);
                    s.show();
                    k.still = Some(s.h);
                    std::mem::forget(s);
                }
                // The window manager has it now.
                k.picture = Picture(0);
            }
        });
    }
}
static KEPT: Mutex<Vec<Kept>> = Mutex::new(vec![]);
fn kept<R>(f: impl FnOnce(&mut Vec<Kept>) -> R) -> R {
    f(&mut KEPT.lock().unwrap_or_else(|e| e.into_inner()))
}
/// Keep what is to be seen at the place of this window, which is about to be put away. When it comes back without us,
/// by another program or by keys, it is black until it has drawn itself. This hides that.
pub fn keep(window: isize, place: Rect) {
    /// A picture is as large as its window. Those put away last are the ones that come back.
    const MOST: usize = 6;
    let (w, h) = (place.w as i32, place.h as i32);
    if w < 40 || h < 40 {
        return;
    }
    unsafe {
        // What was laid over it last has to be there.
        let _ = windows::Win32::Graphics::Dwm::DwmFlush();
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let pic = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(dc, pic.into());
        let ok = BitBlt(dc, 0, 0, w, h, Some(screen), place.x as i32, place.y as i32, SRCCOPY).is_ok();
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        let new = Kept { window, place, picture: Picture(pic.0 as isize), still: None };
        tidy();
        kept(|k| {
            k.retain(|k| k.window != window);
            if ok {
                k.push(new);
            }
            let many = k.len().saturating_sub(MOST);
            k.drain(..many);
        });
        let _ = PostThreadMessageW(HEARS.load(Relaxed), PAINT, WPARAM(0), LPARAM(0));
    }
}
/// It comes back with an effect of ours, or not at all.
pub fn forget(window: isize) {
    kept(|k| k.retain(|k| k.window != window));
}
/// Windows that are no more need no picture.
pub fn tidy() {
    kept(|k| k.retain(|k| unsafe { IsWindow(Some(hwnd(k.window))) }.as_bool()));
}
/// It comes back this moment. Has to be called from a thread that handles messages, as the picture belongs to it.
pub(crate) fn returns(window: isize) {
    /// So long a program takes to draw itself, and so long the picture takes to clear.
    const DRAWS: Duration = Duration::from_millis(110);
    const CLEARS: u32 = 6;
    let Some(mut k) = kept(|k| k.iter().position(|k| k.window == window).map(|i| k.remove(i))) else { return };
    let Some(h) = k.still.take() else { return };
    // Every millisecond counts: the black is on the screen with its next picture. So first it is covered, then looked at.
    cloak(h, false);
    // It may have got another size meanwhile, or the screen is another one. Where exactly it will be, Windows knows only
    // now, and one that fills the screen may be a little less tall than when nobody saw it.
    let was = k.place;
    let less = |a: f32, b: f32| (-3.0..40.0).contains(&(a - b));
    match wins::seen(window) {
        Some(now) if (now.x - was.x).abs() < 40.0 && (now.y - was.y).abs() < 40.0 && less(was.w, now.w) && less(was.h, now.h) => {
            if (now.x, now.y) != (was.x, was.y) {
                unsafe {
                    let _ = SetWindowPos(hwnd(h), None, now.x as i32, now.y as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
                }
            }
        }
        _ => return close(h),
    }
    crate::util::thread("returns", move || {
        std::thread::sleep(DRAWS);
        for i in (0..CLEARS).rev() {
            fade(h, (i * 255 / CLEARS) as u8);
            std::thread::sleep(Duration::from_millis(14));
        }
        close(h);
    });
}
fn cloak(still: isize, on: bool) {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
    let on = windows::core::BOOL::from(on);
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd(still), DWMWA_CLOAK, &on as *const _ as _, size_of_val(&on) as u32);
    }
}
fn fade(still: isize, opacity: u8) {
    unsafe {
        let _ = UpdateLayeredWindow(hwnd(still), None, None, None, None, None, COLORREF(0), Some(&solid(opacity)), ULW_ALPHA);
    }
}

/// The colour on average of parts of the screen: `left, top, width, height`. Nothing of them is kept.
pub fn mean(parts: &[(i32, i32, i32, i32)]) -> Option<[f32; 3]> {
    const N: i32 = 4;
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let pic = CreateCompatibleBitmap(screen, N, N);
        let old = SelectObject(dc, pic.into());
        SetStretchBltMode(dc, HALFTONE);
        let (mut sum, mut n) = ([0.0f32; 3], 0.0);
        for (x, y, w, h) in parts {
            if !StretchBlt(dc, 0, 0, N, N, Some(screen), *x, *y, *w, *h, SRCCOPY).as_bool() {
                continue;
            }
            for i in 0..N * N {
                let c = GetPixel(dc, i % N, i / N).0;
                (0..3).for_each(|k| sum[k] += (c >> (8 * k) & 255) as f32 / 255.0);
                n += 1.0;
            }
        }
        SelectObject(dc, old);
        let _ = DeleteObject(pic.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        (n > 0.0).then(|| sum.map(|v| v / n))
    }
}
fn solid(opacity: u8) -> BLENDFUNCTION {
    BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: opacity, ..Default::default() }
}
/// Wait until what was shown last is to be seen.
pub fn settle() {
    unsafe {
        let _ = windows::Win32::Graphics::Dwm::DwmFlush();
        let _ = windows::Win32::Graphics::Dwm::DwmFlush();
    }
}
/// Take away a still of another thread.
pub fn close(still: isize) {
    unsafe {
        let _ = PostMessageW(Some(hwnd(still)), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

/// A window was maximised, or got its size back. Until `close(still)` the screen looks as it did before.
#[derive(Clone, Debug)]
pub struct Grown {
    pub window: isize,
    pub from: Rect,
    pub to: Rect,
    pub maximized: bool,
    pub still: isize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    /// The button that maximises, or gives the size back.
    Button,
    Title,
}
/// Programs that draw their own title bar do not all say where the button is, but it is where everybody has it:
/// the second from the right. `x` from the right edge and `y` from the top, in units of 1/96 inch.
fn usual_place(x: f32, y: f32) -> bool {
    (46.0..94.0).contains(&x) && (0.0..36.0).contains(&y)
}
fn hit(p: POINT) -> Option<(isize, Hit)> {
    unsafe {
        let there = WindowFromPoint(p);
        let root = GetAncestor(there, GA_ROOT);
        if root.is_invalid() || GetWindowLongW(root, GWL_STYLE) as u32 & WS_MAXIMIZEBOX.0 == 0 || wins::fullscreen(id(root)).is_some() {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(root, Some(&mut pid));
        if pid == GetCurrentProcessId() {
            return None;
        }
        let ask = |h: HWND| {
            let mut r = 0usize;
            let at = LPARAM(((p.y as u16 as u32) << 16 | p.x as u16 as u32) as isize);
            (SendMessageTimeoutW(h, WM_NCHITTEST, WPARAM(0), at, SMTO_ABORTIFHUNG | SMTO_BLOCK, 30, Some(&mut r)).0 != 0).then_some(r as u32)
        };
        let said = [ask(there), if there == root { None } else { ask(root) }];
        if said.contains(&Some(HTMAXBUTTON)) {
            return Some((id(root), Hit::Button));
        }
        let (r, k) = (wins::seen(id(root))?, GetDpiForWindow(root).max(96) as f32 / 96.0);
        if !said.contains(&Some(HTCLOSE)) && !said.contains(&Some(HTMINBUTTON)) && usual_place((r.right() - p.x as f32) / k, (p.y as f32 - r.y) / k) {
            return Some((id(root), Hit::Button));
        }
        said.contains(&Some(HTCAPTION)).then_some((id(root), Hit::Title))
    }
}

/// A window that is about to change its size, if we are right.
struct Guess {
    window: isize,
    was: bool,
    from: Rect,
    still: Still,
    since: Instant,
    /// Since when the button is up again, so that it has to happen now.
    up: Option<Instant>,
    changed: Option<Instant>,
}
/// One click on a title bar. The second one maximises at once.
struct First {
    window: isize,
    at: POINT,
    up: Option<Instant>,
    guess: Option<Guess>,
}
fn guess(window: isize) -> Option<Guess> {
    let from = wins::seen(window)?;
    let screen = {
        let all = LAYERS.lock().unwrap_or_else(|e| e.into_inner());
        let (x, y) = (from.cx() as i32, from.cy() as i32);
        all.iter().map(|l| l.screen).find(|s| x >= s[0] && x < s[2] && y >= s[1] && y < s[3])?
    };
    let all = rect(screen[0] as f32, screen[1] as f32, (screen[2] - screen[0]) as f32, (screen[3] - screen[1]) as f32);
    Some(Guess { window, was: wins::maximized(window), from, still: Still::take(all)?, since: Instant::now(), up: None, changed: None })
}

/// Watch for clicks that maximise a window. Such a change is there the moment anybody hears of it, so the screen has
/// to be covered when the mouse goes down. Listens to the mouse without standing in its way.
pub fn watch(post: Post<Grown>) {
    crate::util::thread("maximise", move || unsafe {
        let Ok(hi) = GetModuleHandleW(None) else { return };
        let Ok(me) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Static"), w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hi.into()), None) else { return };
        let mouse = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: RIDEV_INPUTSINK, hwndTarget: me };
        if RegisterRawInputDevices(&[mouse], size_of::<RAWINPUTDEVICE>() as u32).is_err() {
            return;
        }
        let double = Duration::from_millis(GetDoubleClickTime() as u64);
        let (mut now, mut first): (Option<Guess>, Option<First>) = (None, None);
        // Stills somebody else should have taken away by then.
        let mut given: Vec<(Still, Instant)> = vec![];
        loop {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT {
                    return;
                }
                if m.message == WM_INPUT {
                    let flags = buttons(m.lParam);
                    if flags & RI_MOUSE_LEFT_BUTTON_DOWN != 0 && GROW.load(Relaxed) {
                        let mut p = POINT::default();
                        let _ = GetCursorPos(&mut p);
                        now = None;
                        let near = |a: &First| (a.at.x - p.x).abs() <= 4 && (a.at.y - p.y).abs() <= 4;
                        match first.take().filter(near).and_then(|f| f.guess) {
                            Some(mut g) => {
                                g.still.show();
                                g.since = Instant::now();
                                g.up = Some(g.since);
                                now = Some(g);
                            }
                            None => match hit(p) {
                                Some((h, Hit::Button)) => {
                                    now = guess(h).inspect(|g| g.still.show());
                                }
                                Some((window, Hit::Title)) => first = Some(First { window, at: p, up: None, guess: None }),
                                None => {}
                            },
                        }
                    }
                    if flags & RI_MOUSE_LEFT_BUTTON_UP != 0 {
                        let t = Instant::now();
                        if let Some(g) = &mut now {
                            g.up.get_or_insert(t);
                        }
                        let mut p = POINT::default();
                        let _ = GetCursorPos(&mut p);
                        // It was dragged.
                        first = first.filter(|f| (f.at.x - p.x).abs() <= 4 && (f.at.y - p.y).abs() <= 4);
                        if let Some(f) = &mut first {
                            f.up.get_or_insert(t);
                        }
                    }
                }
                DispatchMessageW(&m);
            }
            let t = Instant::now();
            let late = |s: Instant, ms: u64| t.saturating_duration_since(s) > Duration::from_millis(ms);
            if let Some(f) = &mut first {
                // The click itself may bring the window to the front, and that belongs into the picture.
                if f.guess.is_none() && f.up.is_some_and(|u| late(u, 45)) {
                    f.guess = guess(f.window);
                }
            }
            first = first.filter(|f| f.up.is_none_or(|u| t - u < double));
            if let Some(g) = &mut now {
                if g.changed.is_none() && wins::maximized(g.window) != g.was {
                    g.changed = Some(t);
                }
                // It gets a moment to draw itself in its new size.
                if g.changed.is_some_and(|c| late(c, 40)) {
                    let g = now.take().unwrap();
                    if let (Some(to), false) = (wins::seen(g.window), wins::away(g.window)) {
                        post(Grown { window: g.window, from: g.from, to, maximized: !g.was, still: g.still.number() });
                        given.push((g.still, t));
                    }
                } else if g.changed.is_none() && (g.up.is_some_and(|u| late(u, 250)) || late(g.since, 700)) {
                    now = None;
                }
            }
            given.retain(|g| !late(g.1, 1500));
            let wait = if now.is_some() || first.as_ref().is_some_and(|f| f.up.is_some() && f.guess.is_none()) {
                4
            } else if first.is_some() || !given.is_empty() {
                60
            } else {
                u32::MAX
            };
            MsgWaitForMultipleObjects(None, false, wait, QS_ALLINPUT);
        }
    });
}
/// Which buttons of the mouse this message is about.
fn buttons(l: LPARAM) -> u32 {
    unsafe {
        let mut r = RAWINPUT::default();
        let mut size = size_of::<RAWINPUT>() as u32;
        let n = GetRawInputData(HRAWINPUT(l.0 as _), RID_INPUT, Some(&mut r as *mut _ as *mut c_void), &mut size, size_of::<RAWINPUTHEADER>() as u32);
        if n == u32::MAX || r.header.dwType != RIM_TYPEMOUSE.0 {
            return 0;
        }
        r.data.mouse.Anonymous.Anonymous.usButtonFlags as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_button_is_the_second_from_the_right() {
        assert!(usual_place(69.0, 15.0));
        assert!(!usual_place(20.0, 15.0) && !usual_place(115.0, 15.0) && !usual_place(69.0, 60.0));
    }
}
