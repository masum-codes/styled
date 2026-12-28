//! Still pictures of the screen, laid over it for a moment. Under one a window can change without anybody seeing it blink:
//! Windows shows the new state at once, and black for as long as the program has not drawn itself.
use crate::util::{hwnd, id};
use crate::wins;
use crate::Post;
use styled_shapes::{rect, Rect};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentProcessId;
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
            let pic = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(dc, pic.into());
            let ok = BitBlt(dc, 0, 0, w, h, Some(screen), x, y, SRCCOPY).is_ok()
                && UpdateLayeredWindow(me, Some(screen), Some(&POINT { x, y }), Some(&SIZE { cx: w, cy: h }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&solid(255)), ULW_ALPHA).is_ok();
            SelectObject(dc, old);
            let _ = DeleteObject(pic.into());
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
    pub fn fade(&self, opacity: u8) {
        unsafe {
            let _ = UpdateLayeredWindow(hwnd(self.h), None, None, None, None, None, COLORREF(0), Some(&solid(opacity)), ULW_ALPHA);
        }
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
