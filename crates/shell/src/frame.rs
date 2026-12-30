//! The settings are a window like those of other programs: others go in front of it, it is on the bar and in
//! Alt + Tab, and Windows moves, sizes and snaps it.
//!
//! It has a thread of its own. While Windows moves or sizes a window, its thread does nothing else, and
//! everything on the screen would stand still for as long. What is in the window is drawn by the program all the same.
use crate::app::App;
use crate::overlay::{Overlay, Panel, Shown};
use crate::state::*;
use crate::views::{settings, topic};
use crate::win::{self, Button, Ev};
use styled_core::edit::TextBox;
use styled_core::i18n::tr;
use styled_core::{rect, Rect};
use styled_platform::util::{self, hwnd, id, Monitor};
use styled_platform::wins;
use std::ops::{Deref, DerefMut, Index, IndexMut};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// It stands among the screens with this number, and with this one for an index.
pub const ID: isize = -7;
pub const N: usize = usize::MAX;
const CLASS: PCWSTR = w!("StyledSettings");
/// In units of the interface.
const LEAST: (f32, f32) = (720.0, 440.0);
/// To the window: go. Only its own thread may take it away.
const GO: u32 = WM_APP + 21;
/// To the program: a screen reader asks the window.
pub const READER: u32 = WM_APP + 22;

/// What the window has to know to answer Windows at once, in its pixels.
struct Zones {
    /// Down to here it is held to be moved, except on these.
    head: i32,
    but: Vec<RECT>,
    /// The button that makes it large, where Windows offers its layouts.
    large: Option<RECT>,
    least: (i32, i32),
}
static ZONES: Mutex<Zones> = Mutex::new(Zones { head: 0, but: vec![], large: None, least: (0, 0) });
static HOST: AtomicIsize = AtomicIsize::new(0);
/// It glides when it becomes large or small again.
static GLIDES: AtomicBool = AtomicBool::new(false);
/// How often the window had another size, and up to which of them the program has drawn it.
static SIZES: (Mutex<(u64, u64)>, Condvar) = (Mutex::new((0, 0)), Condvar::new());
/// The window waits no longer than this for what is in it.
const PATIENCE: Duration = Duration::from_millis(50);
const GLIDE: Duration = Duration::from_millis(240);
/// It has the keyboard.
pub static KEYED: AtomicBool = AtomicBool::new(false);

fn zones<R>(f: impl FnOnce(&mut Zones) -> R) -> R {
    f(&mut ZONES.lock().unwrap_or_else(|e| e.into_inner()))
}

/// The screens, and next to them the settings as if they were one. Going through all of them leaves the settings out.
#[derive(Default)]
pub struct Screens {
    all: Vec<Overlay>,
    pub frame: Option<Overlay>,
}
impl Screens {
    pub fn with_frame(&self) -> impl Iterator<Item = &Overlay> {
        self.all.iter().chain(&self.frame)
    }
    pub fn with_frame_mut(&mut self) -> impl Iterator<Item = &mut Overlay> {
        self.all.iter_mut().chain(&mut self.frame)
    }
    /// By its number among the screens of Windows.
    pub fn nth(&self, id: isize) -> Option<usize> {
        if id == ID {
            return self.frame.as_ref().map(|_| N);
        }
        self.all.iter().position(|s| s.m.id == id)
    }
}
impl Deref for Screens {
    type Target = Vec<Overlay>;
    fn deref(&self) -> &Vec<Overlay> {
        &self.all
    }
}
impl DerefMut for Screens {
    fn deref_mut(&mut self) -> &mut Vec<Overlay> {
        &mut self.all
    }
}
impl Index<usize> for Screens {
    type Output = Overlay;
    fn index(&self, n: usize) -> &Overlay {
        match &self.frame {
            Some(f) if n == N => f,
            _ => &self.all[n],
        }
    }
}
impl IndexMut<usize> for Screens {
    fn index_mut(&mut self, n: usize) -> &mut Overlay {
        match &mut self.frame {
            Some(f) if n == N => f,
            _ => &mut self.all[n],
        }
    }
}
impl<'a> IntoIterator for &'a Screens {
    type Item = &'a Overlay;
    type IntoIter = std::slice::Iter<'a, Overlay>;
    fn into_iter(self) -> Self::IntoIter {
        self.all.iter()
    }
}
impl<'a> IntoIterator for &'a mut Screens {
    type Item = &'a mut Overlay;
    type IntoIter = std::slice::IterMut<'a, Overlay>;
    fn into_iter(self) -> Self::IntoIter {
        self.all.iter_mut()
    }
}

impl App {
    /// The page the settings show, if they are open.
    pub fn settings(&self) -> Option<Page> {
        match self.shown.frame.as_ref()?.what {
            What::Settings(p) => Some(p),
            _ => None,
        }
    }
    /// Somebody can see them.
    pub fn settings_seen(&self) -> Option<Page> {
        let h = self.screens.frame.as_ref()?.input;
        self.settings().filter(|_| unsafe { !IsIconic(hwnd(h)).as_bool() })
    }
    /// What has the keyboard: the settings or the panel that is open.
    pub fn used(&self) -> Option<&Panel> {
        if self.keyed { self.shown.frame.as_ref() } else { self.shown.panel.as_ref() }
    }

    pub fn open_settings(&mut self, p: Page) {
        self.close_menu();
        self.hide_tip();
        let fresh = self.shown.frame.is_none();
        let turned = self.settings() != Some(p);
        if self.shown.panel.is_some() {
            self.close(false);
        }
        if turned {
            self.set_field(None);
            self.show_focus(None);
            self.st.drafts.insert(Field::Setting, TextBox::default());
        }
        self.shown.frame = Some(Panel { what: What::Settings(p), monitor: ID, from: Rect::default() });
        if fresh && !self.frame_opens() {
            self.shown.frame = None;
            return;
        }
        if turned {
            self.prepare(&What::Settings(p));
        }
        self.dirty |= topic::VIEW;
        self.keyed = true;
        KEYED.store(true, Relaxed);
        if fresh {
            // It comes with everything in it.
            self.frame_there(true);
        } else if let Some(h) = self.screens.frame.as_ref().map(|f| f.input).filter(|h| *h != wins::foreground()) {
            if self.run.hands_off {
                win::visible(h, true);
            } else {
                wins::activate(h);
            }
        }
    }
    pub fn shut_settings(&mut self) {
        let Some(f) = self.screens.frame.take() else { return };
        self.frame_rests();
        self.shown.frame = None;
        self.hover = self.hover.filter(|h| h.0 != f.input);
        self.pointer = self.pointer.filter(|h| h.0 != f.input);
        self.grab = crate::input::Grab::None;
        self.frame_at = place(f.input);
        self.forget_password();
        send_off(f.input);
        self.dirty |= topic::VIEW | topic::APPS;
        self.later(crate::app::Tick::Trim, 5000);
        self.after(crate::app::Tick::Windows, 60);
    }
    /// The keyboard goes elsewhere.
    pub fn frame_rests(&mut self) {
        if !std::mem::take(&mut self.keyed) {
            return;
        }
        KEYED.store(false, Relaxed);
        self.choose_keys(None);
        self.set_field(None);
        self.show_focus(None);
        self.hide_tip();
    }
    pub fn frame_active(&mut self, on: bool) {
        if on {
            self.keyed = true;
            KEYED.store(true, Relaxed);
        } else {
            self.frame_rests();
        }
    }

    fn frame_opens(&mut self) -> bool {
        let all = util::monitors();
        let here = self.here();
        let Some(m) = all.iter().find(|m| m.id == here).or(all.first()) else { return false };
        let k = m.scale * self.st.cfg.general.size.factor();
        let at = self.frame_at.filter(|a| all.iter().any(|m| rect(m.x as f32, m.y as f32, m.w as f32, m.h as f32).contains(a.0.cx(), a.0.y + 20.0)));
        let at = at.unwrap_or_else(|| (middle(m, k), false));
        self.frame_at = Some(at);
        HOST.store(self.link_host(), Relaxed);
        let Some(h) = make(at.0) else { return false };
        self.frame_made(h)
    }
    fn frame_made(&mut self, h: isize) -> bool {
        self.screens.frame = whole(h).and_then(|m| Overlay::frame(&self.gfx, &self.st, &m, h).inspect_err(|e| eprintln!("the window for the settings: {e}")).ok());
        if self.screens.frame.is_none() {
            send_off(h);
            return false;
        }
        self.frame_style();
        true
    }
    /// Draw it, and only then show it.
    fn frame_there(&mut self, first: bool) {
        let Some(h) = self.screens.frame.as_ref().map(|f| f.input) else { return };
        self.refresh_frame(topic::ALL);
        let large = first && self.frame_at.is_some_and(|a| a.1);
        unsafe {
            let how = if self.run.hands_off { SW_SHOWNOACTIVATE } else if large { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL };
            let _ = ShowWindow(hwnd(h), how);
        }
        if !self.run.hands_off {
            win::focus(h);
        }
        self.after(crate::app::Tick::Windows, 60);
    }
    /// Sizes changed or the graphics were lost: the same window, with everything in it made anew.
    pub fn frame_again(&mut self) {
        let Some(f) = self.screens.frame.take() else { return };
        let h = f.input;
        drop(f);
        if self.frame_made(h) {
            self.dirty = topic::ALL;
        } else {
            self.shown.frame = None;
            self.frame_rests();
        }
    }
    /// In Alt + Tab of Windows it has the colour of Start as well.
    fn frame_icon(&self, h: isize) {
        static NOW: Mutex<(String, Vec<isize>)> = Mutex::new((String::new(), vec![]));
        let col = self.st.icon_colour();
        let key = format!("{h} {}", col.hex());
        let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
        if now.0 == key {
            return;
        }
        now.0 = key;
        let p = crate::ui::mark(col, 64);
        // Icons are not multiplied with how far they can be seen through.
        let plain: Vec<u8> = p.bgra.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2], 255].map(|v| (v as u32 * 255 / c[3].max(1) as u32).min(255) as u8).into_iter().take(3).chain([c[3]])).collect();
        let none = vec![0u8; (p.w * p.h / 8) as usize];
        if let Ok(i) = unsafe { CreateIcon(None, p.w as i32, p.h as i32, 1, 32, none.as_ptr(), plain.as_ptr()) } {
            unsafe {
                for kind in [ICON_BIG, ICON_SMALL] {
                    let _ = PostMessageW(Some(hwnd(h)), WM_SETICON, WPARAM(kind as usize), LPARAM(i.0 as isize));
                }
            }
            // The one before may still be on its way.
            now.1.push(i.0 as isize);
            if now.1.len() > 2 {
                let _ = unsafe { DestroyIcon(HICON(now.1.remove(0) as _)) };
            }
        }
    }
    /// Its glass and its corners.
    pub fn frame_style(&mut self) {
        GLIDES.store(!self.motion.reduced, Relaxed);
        let Some((h, under)) = self.screens.frame.as_ref().map(|f| (f.input, f.on)) else { return };
        self.frame_icon(h);
        let (solid, wall) = self.ground(under);
        let square = self.st.cfg.look.round() < 0.1;
        let corner = if square { DWMWCP_DONOTROUND } else { DWMWCP_ROUND };
        unsafe {
            let _ = DwmSetWindowAttribute(hwnd(h), DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as _, 4);
            let _ = DwmSetWindowAttribute(hwnd(h), DWMWA_USE_IMMERSIVE_DARK_MODE, &BOOL::from(self.st.pal.dark) as *const _ as _, 4);
        }
        if let Some(f) = &mut self.screens.frame {
            let _ = f.restyle(&self.st, self.motion, solid, wall.as_ref());
        }
    }
    /// It has another size or place. The window waits until that is drawn.
    pub fn frame_sized(&mut self) {
        let asked = SIZES.0.lock().unwrap_or_else(|e| e.into_inner()).0;
        self.frame_fits();
        SIZES.0.lock().unwrap_or_else(|e| e.into_inner()).1 = asked;
        SIZES.1.notify_all();
    }
    fn frame_fits(&mut self) {
        let Some(h) = self.screens.frame.as_ref().map(|f| f.input) else { return };
        if unsafe { IsIconic(hwnd(h)).as_bool() } {
            return;
        }
        let Some(m) = whole(h) else { return };
        let maxed = unsafe { IsZoomed(hwnd(h)).as_bool() };
        if std::mem::replace(&mut self.st.maxed, maxed) != maxed {
            self.dirty |= topic::VIEW;
        }
        let f = self.screens.frame.as_mut().unwrap();
        if f.m.scale != m.scale {
            return self.frame_again();
        }
        let on = wins::monitor_of(h);
        let (moved, sized) = (std::mem::replace(&mut f.on, on) != on, (f.m.w, f.m.h) != (m.w, m.h));
        f.fit(m);
        if moved {
            self.frame_style();
        }
        if moved || sized {
            // At once: the edge of the window does not wait.
            self.refresh_frame(topic::VIEW);
        }
    }
    pub fn refresh_frame(&mut self, dirty: u32) -> bool {
        let shown = &self.shown;
        let Some(f) = &mut self.screens.frame else { return true };
        let good = f.refresh(&self.st, self.motion, shown, dirty).is_ok();
        let k = f.scale;
        let free = shown.menu.as_ref().is_none_or(|m| m.monitor != ID);
        let spots: Vec<(RECT, bool)> = f
            .surface(crate::overlay::Slot::Sheet)
            .map(|s| s.page.out.spots.iter().map(|x| (whole_px(x.r, k), matches!(x.act, Act::Enlarge))).collect())
            .unwrap_or_default();
        zones(|z| {
            z.head = if free { (settings::HEAD * k) as i32 } else { 0 };
            z.large = spots.iter().find(|s| s.1).map(|s| s.0);
            z.but = spots.into_iter().map(|s| s.0).collect();
            z.least = ((LEAST.0 * k) as i32, (LEAST.1 * k) as i32);
        });
        good
    }
    /// The buttons at its top.
    pub fn frame_large(&self) {
        if let Some(f) = &self.screens.frame {
            unsafe {
                let how = if IsZoomed(hwnd(f.input)).as_bool() { SC_RESTORE } else { SC_MAXIMIZE };
                let _ = PostMessageW(Some(hwnd(f.input)), WM_SYSCOMMAND, WPARAM(how as usize), LPARAM(0));
            }
        }
    }
    pub fn frame_small(&mut self) {
        let Some(h) = self.screens.frame.as_ref().map(|f| f.input) else { return };
        self.put_away(h);
    }
    /// What stays when everything else starts over.
    pub fn frame_kept(&mut self) -> Shown {
        Shown { frame: self.shown.frame.take(), ..Shown::default() }
    }
}

fn whole_px(r: Rect, k: f32) -> RECT {
    RECT { left: (r.x * k) as i32, top: (r.y * k) as i32, right: (r.right() * k).ceil() as i32, bottom: (r.bottom() * k).ceil() as i32 }
}
/// The middle of what the bar leaves of a screen.
fn middle(m: &Monitor, k: f32) -> Rect {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let w = unsafe {
        let _ = GetMonitorInfoW(HMONITOR(m.id as _), &mut i);
        i.rcWork
    };
    let (ww, wh) = ((w.right - w.left) as f32, (w.bottom - w.top) as f32);
    let edge = 8.0 * m.scale;
    let (a, b) = ((settings::W * k + 2.0 * edge).min(ww), (settings::H * k + edge).min(wh));
    rect((w.left as f32 + (ww - a) / 2.0).round(), (w.top as f32 + (wh - b) / 2.0).round(), a.round(), b.round())
}
/// The inside of the window as if it were a screen.
fn whole(h: isize) -> Option<Monitor> {
    unsafe {
        let (mut r, mut p) = (RECT::default(), POINT::default());
        GetClientRect(hwnd(h), &mut r).ok()?;
        let _ = ClientToScreen(hwnd(h), &mut p);
        let scale = GetDpiForWindow(hwnd(h)) as f32 / 96.0;
        (r.right > 40 && r.bottom > 40).then(|| Monitor { id: ID, name: String::new(), x: p.x, y: p.y, w: r.right, h: r.bottom, scale, primary: false })
    }
}
/// Where it is when it is neither large nor away, and whether it is large.
fn place(h: isize) -> Option<(Rect, bool)> {
    unsafe {
        let mut r = RECT::default();
        if !IsIconic(hwnd(h)).as_bool() && !IsZoomed(hwnd(h)).as_bool() {
            GetWindowRect(hwnd(h), &mut r).ok()?;
            return Some((rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32), false));
        }
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        GetWindowPlacement(hwnd(h), &mut p).ok()?;
        // Windows counts it from the corner of the work area.
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(hwnd(h), MONITOR_DEFAULTTONEAREST), &mut i);
        let (dx, dy, r) = (i.rcWork.left - i.rcMonitor.left, i.rcWork.top - i.rcMonitor.top, p.rcNormalPosition);
        let large = IsZoomed(hwnd(h)).as_bool() || p.flags.contains(WPF_RESTORETOMAXIMIZED);
        Some((rect((r.left + dx) as f32, (r.top + dy) as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32), large))
    }
}
fn send_off(h: isize) {
    unsafe {
        let _ = PostMessageW(Some(hwnd(h)), GO, WPARAM(0), LPARAM(0));
    }
}

/// Not to be seen yet.
fn make(at: Rect) -> Option<isize> {
    let (tx, rx) = std::sync::mpsc::channel();
    let title = tr("Styled settings").to_string();
    util::thread("settings", move || unsafe {
        let made = || -> Result<HWND> {
            let hi = GetModuleHandleW(None)?;
            // The first icon of this file, which a build without the resource compiler lacks.
            let icon = LoadIconW(Some(hi.into()), PCWSTR(1 as _)).unwrap_or_default();
            // It is there already after the first time.
            RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: CLASS, hIcon: icon, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;
            let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW, CLASS, &HSTRING::from(title), style, at.x as i32, at.y as i32, at.w as i32, at.h as i32, None, None, Some(hi.into()), None)?;
            // Only now the title bar goes: the first size is given without a question.
            let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            let (on, none) = (BOOL(1), 0xFFFF_FFFEu32);
            let _ = DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
            let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &none as *const _ as _, 4);
            Ok(h)
        };
        let h = made().inspect_err(|e| eprintln!("the window for the settings: {e}")).ok();
        let _ = tx.send(h.map(id));
        if h.is_none() {
            return;
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    });
    rx.recv().ok().flatten()
}

fn edge_of(h: HWND) -> i32 {
    unsafe {
        let d = GetDpiForWindow(h);
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d)
    }
}
fn point(l: LPARAM) -> (i32, i32) {
    ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32)
}
fn zone(z: &Zones, x: i32, y: i32) -> u32 {
    let on = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
    if y >= z.head {
        HTCLIENT
    } else if z.large.as_ref().is_some_and(on) {
        HTMAXBUTTON
    } else if z.but.iter().any(on) {
        HTCLIENT
    } else {
        HTCAPTION
    }
}

/// Until what is in the window has its new size too, and has come to the screen.
fn drawn() {
    let mut s = SIZES.0.lock().unwrap_or_else(|e| e.into_inner());
    s.0 += 1;
    let mine = s.0;
    win::push(Ev::Frame(false));
    let _ = SIZES.1.wait_timeout_while(s, PATIENCE, |s| s.1 < mine);
    unsafe {
        let _ = DwmFlush();
    }
}
/// Quick at first, and it comes to rest gently.
fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}
fn between(a: &RECT, b: &RECT, t: f32) -> RECT {
    let m = |a: i32, b: i32| a + ((b - a) as f32 * t).round() as i32;
    RECT { left: m(a.left, b.left), top: m(a.top, b.top), right: m(a.right, b.right), bottom: m(a.bottom, b.bottom) }
}
/// It fills the screen, or has its own size again, step by step. False if Windows has to do it.
unsafe fn glide(h: HWND, large: bool) -> bool {
    unsafe {
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        if !GLIDES.load(Relaxed) || IsIconic(h).as_bool() || IsZoomed(h).as_bool() == large || !IsWindowVisible(h).as_bool() || GetWindowPlacement(h, &mut p).is_err() {
            return false;
        }
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let mut now = RECT::default();
        if !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i).as_bool() || GetWindowRect(h, &mut now).is_err() {
            return false;
        }
        let (w, f) = (i.rcWork, edge_of(h));
        // As large as it can be without being maximised: its sides are outside, and it has none at the top.
        let full = RECT { left: w.left - f, top: w.top, right: w.right + f, bottom: w.bottom + f };
        // Windows counts places from the corner of the work area.
        let (dx, dy) = (w.left - i.rcMonitor.left, w.top - i.rcMonitor.top);
        let moved = |r: RECT, x: i32, y: i32| RECT { left: r.left + x, top: r.top + y, right: r.right + x, bottom: r.bottom + y };
        let own = p.rcNormalPosition;
        let (from, to) = if large { (now, full) } else { (full, moved(own, dx, dy)) };
        let still = |on: bool| {
            let _ = DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &BOOL::from(on) as *const _ as _, 4);
        };
        still(true);
        if !large {
            p.rcNormalPosition = moved(full, -dx, -dy);
            p.showCmd = SW_SHOWNORMAL.0 as u32;
            let _ = SetWindowPlacement(h, &p);
        }
        let since = Instant::now();
        loop {
            let t = since.elapsed().as_secs_f32() / GLIDE.as_secs_f32();
            let r = between(&from, &to, ease(t));
            let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
            if t >= 1.0 {
                break;
            }
        }
        if large {
            // First this, or it would be seen in its own size once more. That is still the one from before.
            let _ = ShowWindow(h, SW_SHOWMAXIMIZED);
            p.rcNormalPosition = own;
            p.showCmd = SW_SHOWMAXIMIZED.0 as u32;
            let _ = SetWindowPlacement(h, &p);
        }
        still(false);
        true
    }
}

/// Runs on the thread of the window. What concerns what is in it is only written down.
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let me = id(h);
        let inside = |l: LPARAM| {
            let (x, y) = point(l);
            let mut p = POINT { x, y };
            let _ = ScreenToClient(h, &mut p);
            (p.x, p.y)
        };
        match m {
            WM_NCCALCSIZE if w.0 != 0 => {
                let p = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
                let top = p.rgrc[0].top;
                DefWindowProcW(h, m, w, l);
                // The sides stay with Windows, for its shadow and for resizing; there is no title bar.
                p.rgrc[0].top = top + if IsZoomed(h).as_bool() { edge_of(h) } else { 0 };
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            // Without this it would paint a title bar now and then.
            WM_NCACTIVATE => return DefWindowProcW(h, m, w, LPARAM(-1)),
            WM_NCHITTEST => {
                let d = DefWindowProcW(h, m, w, l);
                if d.0 as u32 != HTCLIENT {
                    return d;
                }
                let (x, y) = inside(l);
                let mut r = RECT::default();
                let _ = GetClientRect(h, &mut r);
                let edge = edge_of(h) * 3 / 4;
                if y < edge && !IsZoomed(h).as_bool() {
                    return LRESULT(if x < edge * 2 { HTTOPLEFT } else if x > r.right - edge * 2 { HTTOPRIGHT } else { HTTOP } as isize);
                }
                return LRESULT(zones(|z| zone(z, x, y)) as isize);
            }
            WM_NCMOUSEMOVE | WM_NCLBUTTONDOWN | WM_NCLBUTTONUP | WM_NCLBUTTONDBLCLK if w.0 as u32 == HTMAXBUTTON => {
                let (x, y) = inside(l);
                win::push(match m {
                    WM_NCMOUSEMOVE => {
                        let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut t);
                        Ev::Move(me, x, y)
                    }
                    WM_NCLBUTTONUP => Ev::Release(me, Button::Left, x, y),
                    _ => Ev::Press(me, Button::Left, x, y),
                });
                return LRESULT(0);
            }
            // Over what it is moved by nothing lights up.
            WM_NCMOUSEMOVE => win::push(Ev::Leave(me)),
            WM_NCMOUSELEAVE => win::push(Ev::Leave(me)),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
                SetCapture(h);
                return win::written(h, m, w, l);
            }
            WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => {
                win::written(h, m, w, l);
                let _ = ReleaseCapture();
                return LRESULT(0);
            }
            WM_MOUSEMOVE | WM_MOUSELEAVE | WM_CAPTURECHANGED | WM_MOUSEWHEEL | WM_KEYDOWN | WM_CHAR | WM_ACTIVATE => return win::written(h, m, w, l),
            WM_SETCURSOR if (l.0 & 0xffff) as u32 == HTCLIENT => return win::written(h, m, w, l),
            // Shift with it opens a menu of ours, and alone it would open one of Windows.
            WM_SYSKEYDOWN if w.0 as u16 == VK_F10.0 => {
                win::push(Ev::Key(w.0 as u16));
                return LRESULT(0);
            }
            // Alt with a letter would only ring.
            WM_SYSCHAR if w.0 != 0x20 => return LRESULT(0),
            WM_GETMINMAXINFO => {
                let i = &mut *(l.0 as *mut MINMAXINFO);
                let (f, least) = (edge_of(h), zones(|z| z.least));
                i.ptMinTrackSize = POINT { x: least.0 + 2 * f, y: least.1 + f };
                return LRESULT(0);
            }
            WM_WINDOWPOSCHANGED => {
                let p = &*(l.0 as *const WINDOWPOS);
                if p.flags.contains(SWP_NOSIZE) || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
                    win::push(Ev::Frame(false));
                } else {
                    drawn();
                }
            }
            // The button, a double click on its top and its menu.
            WM_SYSCOMMAND if (w.0 & 0xfff0) as u32 == SC_MAXIMIZE && glide(h, true) => return LRESULT(0),
            WM_SYSCOMMAND if (w.0 & 0xfff0) as u32 == SC_RESTORE && glide(h, false) => return LRESULT(0),
            WM_DPICHANGED => {
                let r = &*(l.0 as *const RECT);
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                win::push(Ev::Frame(false));
                return LRESULT(0);
            }
            WM_GETOBJECT => {
                // The copy of what is shown is with the program.
                let (host, mut r) = (HOST.load(Relaxed), 0usize);
                if l.0 as i32 == windows::Win32::UI::Accessibility::UiaRootObjectId && SendMessageTimeoutW(hwnd(host), READER, w, LPARAM(me), SMTO_ABORTIFHUNG, 500, Some(&mut r)).0 != 0 && r != 0 {
                    return LRESULT(r as isize);
                }
            }
            // The layouts at the top are for this one too.
            WM_ENTERSIZEMOVE | WM_EXITSIZEMOVE => win::push(Ev::Held(me, m == WM_ENTERSIZEMOVE)),
            WM_CLOSE => {
                win::push(Ev::Frame(true));
                return LRESULT(0);
            }
            GO => {
                let _ = DestroyWindow(h);
                return LRESULT(0);
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(h, m, w, l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Windows leaves our own windows out of what it tells about others, so the settings say it themselves.
    #[test]
    fn the_layouts_hear_of_the_settings_too() {
        for (m, on) in [(WM_ENTERSIZEMOVE, true), (WM_EXITSIZEMOVE, false)] {
            unsafe { proc(HWND::default(), m, WPARAM(0), LPARAM(0)) };
            assert!(matches!(win::next(), Some(Ev::Held(0, now)) if now == on));
        }
        assert!(win::next().is_none());
    }
    #[test]
    fn it_glides_from_one_size_to_the_other() {
        let (a, b) = (RECT { left: 100, top: 50, right: 900, bottom: 650 }, RECT { left: -8, top: 0, right: 1928, bottom: 1048 });
        assert_eq!((between(&a, &b, ease(0.0)), between(&a, &b, ease(1.0)), between(&a, &b, ease(7.0))), (a, b, b));
        let widths: Vec<i32> = (0..=20).map(|n| between(&a, &b, ease(n as f32 / 20.0))).map(|r| r.right - r.left).collect();
        assert!(widths.windows(2).all(|w| w[0] <= w[1]), "{widths:?}");
    }
    #[test]
    fn it_is_moved_by_its_top_and_pressed_where_there_are_buttons() {
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        let z = Zones { head: 58, but: vec![r(700, 10, 730, 40), r(740, 10, 770, 40)], large: Some(r(700, 10, 730, 40)), least: (0, 0) };
        assert_eq!([(300, 20), (710, 20), (750, 20), (735, 20), (300, 58)].map(|p| zone(&z, p.0, p.1)), [HTCAPTION, HTMAXBUTTON, HTCLIENT, HTCAPTION, HTCLIENT]);
        // A menu lies over all of it.
        assert_eq!(zone(&Zones { head: 0, ..z }, 300, 20), HTCLIENT);
    }
}
