//! Open windows: which there are, whose they are, and what can be done with them.
use crate::caught;
use crate::util::{file_stem, hwnd, id, process_path, reg_keys, reg_text, text};
use crate::Post;
use styled_core::layout::land;
use styled_core::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub hwnd: isize,
    pub title: String,
    /// The app's own id if it has one.
    pub aumid: String,
    pub exe: String,
    pub pid: u32,
    pub minimized: bool,
    pub maximized: bool,
    pub monitor: isize,
}

#[derive(Clone)]
struct Owner {
    aumid: String,
    exe: String,
    pid: u32,
}

/// Remembers who owns which window, so listing them is cheap.
#[derive(Default)]
pub struct Lister {
    owners: RefCell<HashMap<isize, Owner>>,
}

fn class(h: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
pub(crate) fn cloaked(h: HWND) -> bool {
    let mut v = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut v as *mut _ as _, 4);
    }
    v != 0
}
pub fn title(h: isize) -> String {
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd(h), &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

/// A transparent window that lets clicks through.
fn click_through(ex: WINDOW_EX_STYLE) -> bool {
    ex.contains(WS_EX_TRANSPARENT | WS_EX_LAYERED)
}
/// Overlays that never take focus or clicks do not count as full-screen apps.
fn overlay_style(ex: WINDOW_EX_STYLE) -> bool {
    click_through(ex) || ex.contains(WS_EX_NOACTIVATE)
}

/// Would the taskbar show it?
fn on_taskbar(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() {
            return false;
        }
        let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
        if click_through(ex) || caught::held(h.0 as isize) || crate::setstyle::held(h.0 as isize) {
            return false;
        }
        let forced = ex.contains(WS_EX_APPWINDOW);
        if !forced && (ex.contains(WS_EX_TOOLWINDOW) || ex.contains(WS_EX_NOACTIVATE) || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid())) {
            return false;
        }
        // Apps may ask the taskbar to leave a window out.
        if !GetPropW(h, w!("ITaskList_Deleted")).is_invalid() || cloaked(h) {
            return false;
        }
        !matches!(class(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
    }
}

pub(crate) fn window_aumid(h: HWND) -> Option<String> {
    unsafe {
        let s: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
        let v = s.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let t = v.to_string();
        (!t.is_empty()).then_some(t)
    }
}
pub(crate) fn process_aumid(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 256], 256u32);
        let r = GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr())));
        let _ = CloseHandle(p);
        r.is_ok().then(|| text(&b))
    }
}
/// `false`: a frame whose app has not moved in yet, so this is not to be remembered.
fn owner_of(h: HWND) -> (Owner, bool) {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let mut sure = true;
        // Store apps live inside a frame that belongs to someone else.
        if class(h) == "ApplicationFrameWindow" {
            if let Ok(c) = FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None) {
                GetWindowThreadProcessId(c, Some(&mut pid));
            } else {
                sure = false;
            }
        }
        let o = Owner { aumid: window_aumid(h).or_else(|| process_aumid(pid)).unwrap_or_default(), exe: process_path(pid).unwrap_or_default(), pid };
        (o, sure)
    }
}

impl Lister {
    /// Front to back.
    pub fn list(&self) -> Vec<Win> {
        unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
            unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
            true.into()
        }
        let mut all: Vec<HWND> = Vec::with_capacity(256);
        unsafe {
            let _ = EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize));
        }
        let mut owners = self.owners.borrow_mut();
        let out: Vec<Win> = all
            .into_iter()
            .filter(|h| on_taskbar(*h))
            .filter_map(|h| {
                let t = title(id(h));
                if t.is_empty() {
                    return None;
                }
                let o = owners.get(&id(h)).cloned().unwrap_or_else(|| {
                    let (o, sure) = owner_of(h);
                    if sure {
                        owners.insert(id(h), o.clone());
                    }
                    o
                });
                let monitor = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize };
                Some(Win { hwnd: id(h), title: t, aumid: o.aumid, exe: o.exe, pid: o.pid, minimized: unsafe { IsIconic(h).as_bool() }, maximized: unsafe { IsZoomed(h).as_bool() }, monitor })
            })
            .collect();
        let live: std::collections::HashSet<isize> = out.iter().map(|w| w.hwnd).collect();
        owners.retain(|h, _| live.contains(h));
        out
    }
}

/// Where the desktop is among the windows: whether it lies over `h`, and whether a program lies over it.
pub fn desk(h: isize) -> (bool, bool) {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let mut all: Vec<HWND> = Vec::with_capacity(256);
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize));
    }
    let (mut above, mut program) = (false, false);
    for w in all {
        if id(w) == h {
            above = true;
        } else if unsafe { IsWindowVisible(w).as_bool() } {
            if matches!(class(w).as_str(), "Progman" | "WorkerW") {
                return (!above, program);
            }
            program |= unsafe { !IsIconic(w).as_bool() } && on_taskbar(w);
        }
    }
    (false, program)
}

pub fn foreground() -> isize {
    unsafe { id(GetForegroundWindow()) }
}
/// The window itself, or the main one if it is a dialog of it.
pub fn root_owner(h: isize) -> isize {
    unsafe { id(GetAncestor(hwnd(h), GA_ROOTOWNER)) }
}
pub fn pid(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    p
}
/// The screen it is on, or is nearest to.
pub fn monitor_of(h: isize) -> isize {
    unsafe { MonitorFromWindow(hwnd(h), MONITOR_DEFAULTTONEAREST).0 as isize }
}
/// Whether `h` lies somewhere above `other`.
pub fn lies_over(h: isize, other: isize) -> bool {
    unsafe extern "system" fn add(w: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<isize>)).push(id(w)) };
        true.into()
    }
    // All at once: going from one to the next, those that change places meanwhile lead astray.
    let mut all: Vec<isize> = Vec::with_capacity(512);
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize));
    }
    let at = |h: isize| all.iter().position(|w| *w == h);
    at(h).zip(at(other)).is_some_and(|(a, b)| a < b)
}
/// Put `h` right below `other`. One that keeps itself on top no longer does then, unless `other` does as well.
pub fn put_below(h: isize, other: isize) {
    unsafe {
        let _ = SetWindowPos(hwnd(h), Some(hwnd(other)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
    }
}
pub fn exists(h: isize) -> bool {
    unsafe { IsWindow(Some(hwnd(h))).as_bool() }
}
pub fn activate(h: isize) {
    unsafe {
        let w = hwnd(h);
        // Windows refuses this for programs that run as administrator, but lets us switch to them,
        // which brings them back as well.
        if IsIconic(w).as_bool() && !ShowWindowAsync(w, SW_RESTORE).as_bool() {
            crate::util::earn_foreground();
            SwitchToThisWindow(w, true);
        }
    }
    front(h);
}
/// Give it the keyboard, whatever state it is in.
pub fn front(h: isize) {
    crate::util::earn_foreground();
    unsafe {
        // Bring its open dialog, if there is one.
        let _ = SetForegroundWindow(GetLastActivePopup(hwnd(h)));
    }
}

/// Let whoever wants to come to the front, as far as this is ours to give.
pub fn let_forward() {
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
}

/// Where a window ends up when it is dropped somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    pub monitor: isize,
    /// What will be seen of it, on the desktop.
    pub seen: Rect,
    /// Its real place, which includes the invisible edges that are there to be grabbed.
    place: Rect,
    maximized: bool,
}
impl Landing {
    pub fn maximized(&self) -> bool {
        self.maximized
    }
}
fn from(r: RECT) -> Rect {
    rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32)
}
/// Where window `h` goes when it is dropped at that point of the desktop. A maximised one stays
/// maximised and a full-screen one full-screen, so on the screen they are on they go nowhere.
/// Others keep their size.
pub fn landing(h: isize, x: i32, y: i32) -> Option<Landing> {
    unsafe {
        let w = hwnd(h);
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        GetWindowPlacement(w, &mut p).ok()?;
        let info = |m: HMONITOR| {
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            GetMonitorInfoW(m, &mut i).as_bool().then_some(i)
        };
        let dpi = |m: HMONITOR| {
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            x as f32
        };
        let (was, to) = (MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST));
        let (old, new) = (info(was)?, info(to)?);
        let hidden = IsIconic(w).as_bool();
        let maximized = IsZoomed(w).as_bool() || hidden && p.flags.contains(WPF_RESTORETOMAXIMIZED);
        if maximized && !hidden && was == to {
            return None;
        }
        let mut place = from(p.rcNormalPosition);
        let mut edges = [0.0; 4];
        if !hidden && !maximized {
            let mut r = RECT::default();
            GetWindowRect(w, &mut r).ok()?;
            place = from(r);
            if r == old.rcMonitor {
                let all = from(new.rcMonitor);
                return (was != to).then_some(Landing { monitor: id_of(to), seen: all, place: all, maximized });
            }
            let mut q = RECT::default();
            if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_ok() {
                edges = [q.left - r.left, q.top - r.top, r.right - q.right, r.bottom - q.bottom].map(|e| e.max(0) as f32);
            }
        }
        let k = dpi(to) / dpi(was);
        let [l, t, r, b] = edges;
        let seen = land(((place.w - l - r) * k, (place.h - t - b) * k), (x as f32, y as f32), from(new.rcWork));
        let place = rect(seen.x - l * k, seen.y - t * k, seen.w + (l + r) * k, seen.h + (t + b) * k);
        Some(Landing { monitor: id_of(to), seen: if maximized { from(new.rcWork) } else { seen }, place, maximized })
    }
}
/// What is seen of a window, or will be once it is back from the taskbar; on the desktop.
pub fn seen(h: isize) -> Option<Rect> {
    unsafe {
        let w = hwnd(h);
        let mut q = RECT::default();
        if !IsIconic(w).as_bool() {
            let r = DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32);
            return (r.is_ok() || GetWindowRect(w, &mut q).is_ok()).then(|| from(q));
        }
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        GetWindowPlacement(w, &mut p).ok()?;
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut i).as_bool() {
            return None;
        }
        let (work, all) = (from(i.rcWork), from(i.rcMonitor));
        // Windows counts such a place from the corner of the work area.
        Some(if p.flags.contains(WPF_RESTORETOMAXIMIZED) { work } else { from(p.rcNormalPosition).offset(work.x - all.x, work.y - all.y) })
    }
}
/// Move it there. `false` when Windows does not allow it, because the program
/// runs as administrator. A program that hangs moves when it is back.
pub fn move_to(h: isize, l: &Landing) -> bool {
    unsafe {
        let (w, r) = (hwnd(h), l.place);
        if IsIconic(w).as_bool() || IsZoomed(w).as_bool() {
            let p = WINDOWPLACEMENT {
                length: size_of::<WINDOWPLACEMENT>() as u32,
                flags: WPF_ASYNCWINDOWPLACEMENT,
                showCmd: SW_SHOWNOACTIVATE.0 as u32,
                rcNormalPosition: RECT { left: r.x as i32, top: r.y as i32, right: r.right() as i32, bottom: r.bottom() as i32 },
                ..Default::default()
            };
            if SetWindowPlacement(w, &p).is_err() {
                return false;
            }
        }
        // On a screen with another scale it changes its size by itself, so it is told twice.
        for _ in 0..2 {
            if SetWindowPos(w, None, r.x as i32, r.y as i32, r.w as i32, r.h as i32, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS).is_err() {
                return false;
            }
        }
        if l.maximized {
            let _ = ShowWindowAsync(w, SW_MAXIMIZE);
        }
        true
    }
}
/// Where a window is with its invisible edges, and whether it fills the screen.
pub fn frame(h: isize) -> Option<(Rect, bool)> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd(h), &mut r).ok()? };
    Some((from(r), maximized(h)))
}
/// Whether its size can be changed.
pub fn stretches(h: isize) -> bool {
    WINDOW_STYLE(unsafe { GetWindowLongW(hwnd(h), GWL_STYLE) } as u32).contains(WS_THICKFRAME)
}
/// The part of a screen that is free for windows, on the desktop.
pub fn work(monitor: isize) -> Option<Rect> {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(HMONITOR(monitor as _), &mut i) }.as_bool().then(|| from(i.rcWork))
}
/// The way to a certain place on a screen. What is seen of the window fills it exactly.
pub fn way_to(h: isize, monitor: isize, seen: Rect, maximized: bool) -> Option<Landing> {
    unsafe {
        let w = hwnd(h);
        let dpi = |m: HMONITOR| {
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            x
        };
        let to = HMONITOR(monitor as _);
        let (mut r, mut q) = (RECT::default(), RECT::default());
        let plain = !IsIconic(w).as_bool() && !IsZoomed(w).as_bool();
        let known = plain && GetWindowRect(w, &mut r).is_ok() && DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_ok();
        let [a, b, c, d] = if known {
            let k = dpi(to) as f32 / dpi(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST)) as f32;
            [q.left - r.left, q.top - r.top, r.right - q.right, r.bottom - q.bottom].map(|e| (e.max(0) as f32 * k).round())
        } else {
            // Most have these; whoever has others is put right once it is there.
            let e = (GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi(to)) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi(to)) - 1).max(0) as f32;
            if stretches(h) { [e, 0.0, e, e] } else { [0.0; 4] }
        };
        let place = rect(seen.x - a, seen.y - b, seen.w + a + c, seen.h + b + d);
        IsWindow(Some(w)).as_bool().then_some(Landing { monitor, seen, place, maximized })
    }
}
/// Lay it over the others without giving it the keyboard.
pub fn raise(h: isize) {
    unsafe {
        let _ = SetWindowPos(hwnd(h), Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
    }
}
fn id_of(m: HMONITOR) -> isize {
    m.0 as isize
}
/// Everything out of the way, or back again, as Win+D does it.
pub fn show_desktop() {
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    use windows::Win32::UI::Shell::{IShellDispatch4, Shell};
    let _ = unsafe { CoCreateInstance::<_, IShellDispatch4>(&Shell, None, CLSCTX_ALL).and_then(|s| s.ToggleDesktop()) };
}
pub fn minimize(h: isize) {
    unsafe {
        // A program that runs as administrator does not take this from us, but it does take the command of its own menu.
        if !ShowWindowAsync(hwnd(h), SW_MINIMIZE).as_bool() {
            let _ = PostMessageW(Some(hwnd(h)), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
        }
    }
}
pub fn close(h: isize) {
    unsafe {
        let _ = PostMessageW(Some(hwnd(h)), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
    }
}
/// Nothing of it is left on the screen. A slow program may be told to put its window away long before it does.
pub fn gone(h: isize) -> bool {
    let mut r = RECT::default();
    unsafe { !IsWindowVisible(hwnd(h)).as_bool() || IsIconic(hwnd(h)).as_bool() && GetWindowRect(hwnd(h), &mut r).is_ok() && r.left <= -30000 }
}
pub fn away(h: isize) -> bool {
    unsafe { IsIconic(hwnd(h)).as_bool() }
}
/// Windows shows what this window does without effects of its own, or with them again.
pub fn still(h: isize, on: bool) {
    let on = windows::core::BOOL::from(on);
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd(h), DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const _ as _, size_of_val(&on) as u32);
    }
}
/// All windows have the effects of Windows again. For when nobody knows any more which ones lost them.
pub fn stir_all() {
    unsafe extern "system" fn one(h: HWND, _: LPARAM) -> windows::core::BOOL {
        if unsafe { IsWindowVisible(h) }.as_bool() {
            still(h.0 as isize, false);
        }
        true.into()
    }
    unsafe {
        let _ = EnumWindows(Some(one), LPARAM(0));
    }
}
/// Does it take part in what happens, or is it still busy with starting?
pub fn answers(h: isize) -> bool {
    unsafe { SendMessageTimeoutW(hwnd(h), WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG | SMTO_BLOCK, 10, None).0 != 0 }
}
pub fn hung(h: isize) -> bool {
    unsafe { IsHungAppWindow(hwnd(h)).as_bool() }
}
/// The process that draws the desktop.
pub fn is_shell(pid: u32) -> bool {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&mut p)) };
    pid == 0 || pid == p
}
/// End a program, but never the desktop, nor the bar this comes from: the settings are one of its windows.
pub fn end_task(pid: u32) -> bool {
    !is_shell(pid) && pid != std::process::id() && end(pid)
}
pub fn end(pid: u32) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, pid) else { return false };
        let r = TerminateProcess(p, 1).is_ok();
        let _ = CloseHandle(p);
        r
    }
}
pub fn elevated(pid: u32) -> bool {
    use windows::Win32::Security::*;
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true };
        let mut t = HANDLE::default();
        let mut e = TOKEN_ELEVATION::default();
        let mut n = 0;
        let ok = OpenProcessToken(p, TOKEN_QUERY, &mut t).is_ok() && GetTokenInformation(t, TokenElevation, Some(&mut e as *mut _ as _), size_of::<TOKEN_ELEVATION>() as u32, &mut n).is_ok();
        let _ = CloseHandle(t);
        let _ = CloseHandle(p);
        !ok || e.TokenIsElevated != 0
    }
}

fn is_fullscreen_window(class: &str, style: WINDOW_STYLE, zoomed: bool, r: RECT, q: RECT) -> bool {
    if matches!(class, "Progman" | "WorkerW" | "Shell_TrayWnd" | "XamlExplorerHostIslandWindow" | "IslandWindow" | "Windows.UI.Core.CoreWindow" | "ForegroundStaging" | "MultitaskingViewFrame") {
        return false;
    }
    // Programs that draw their own title bar clear `WS_CAPTION`, or resize to `rcWork` without
    // `WS_MAXIMIZE`, and while the taskbar is hidden `rcWork` is the whole screen.
    // Being maximised alone says nothing: a browser that was maximised still is while it plays a video in full
    // screen, but it has taken its frame off.
    let resizable = style.contains(WS_THICKFRAME);
    let maximised = zoomed || style.contains(WS_MAXIMIZE);
    if maximised && (resizable || style.contains(WS_CAPTION)) || resizable && !style.contains(WS_POPUP) {
        return false;
    }
    r.left <= q.left && r.top <= q.top && r.right >= q.right && r.bottom >= q.bottom
}

/// The monitor a window covers completely, taskbar area included.
pub fn fullscreen(h: isize) -> Option<isize> {
    unsafe {
        let w = hwnd(h);
        if h == 0 || !IsWindowVisible(w).as_bool() || cloaked(w) {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(w, Some(&mut pid));
        if pid == GetCurrentProcessId() {
            return None;
        }
        let ex = WINDOW_EX_STYLE(GetWindowLongW(w, GWL_EXSTYLE) as u32);
        if overlay_style(ex) {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(w, &mut r).ok()?;
        let m = MonitorFromWindow(w, MONITOR_DEFAULTTONULL);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(m, &mut i).as_bool() {
            return None;
        }
        let style = WINDOW_STYLE(GetWindowLongW(w, GWL_STYLE) as u32);
        is_fullscreen_window(&class(w), style, IsZoomed(w).as_bool(), r, i.rcMonitor).then_some(m.0 as isize)
    }
}
/// The monitors of which nothing is to be seen: a window fills them or is maximised there.
pub fn filled() -> Vec<isize> {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let out = &mut *(l.0 as *mut Vec<isize>);
            let m = if IsWindowVisible(h).as_bool() && IsZoomed(h).as_bool() && !cloaked(h) { Some(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize) } else { fullscreen(id(h)) };
            out.extend(m);
            true.into()
        }
    }
    let mut v = vec![];
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&mut v as *mut _ as isize));
    }
    v
}
pub fn maximized(h: isize) -> bool {
    unsafe { IsZoomed(hwnd(h)).as_bool() }
}
/// Does what is visible of a window reach into this part of a monitor (`left, top, right, bottom`)?
pub fn reaches(h: isize, monitor: isize, (l, t, r, b): (i32, i32, i32, i32)) -> bool {
    unsafe {
        let w = hwnd(h);
        // A maximised window hangs a little over the edges, into the next monitor.
        if IsZoomed(w).as_bool() && MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST).0 as isize != monitor {
            return false;
        }
        let mut q = RECT::default();
        // Without the invisible edges that are there to be grabbed.
        if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_err() && GetWindowRect(w, &mut q).is_err() {
            return false;
        }
        q.left < r && q.right > l && q.top < b && q.bottom > t
    }
}
/// Windows itself says a full-screen game is running.
pub fn game_running() -> bool {
    unsafe { SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN) }
}
/// How sure it is that a window belongs to a game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Playing {
    Game,
    /// Nothing speaks against it: it is one if it fills the screen and shows frames.
    Perhaps,
    No,
}
/// The windows that game engines make.
const ENGINES: [&str; 14] = [
    "grcwindow", "unrealwindow", "unitywndclass", "sdl_app", "glfw30", "lwjgl", "valve001", "cryengine", "crytek", "riotwindowclass", "godot", "yygamemakeryy", "engine_window", "w3dwindow",
];
/// Folders in which the shops put games.
const SHOPS: [&str; 8] = ["\\steamapps\\common\\", "\\epic games\\", "\\xboxgames\\", "\\gog galaxy\\games\\", "\\gog games\\", "\\ea games\\", "\\riot games\\", "\\ubisoft game launcher\\games\\"];
/// Programs that fill the screen or stand in such a folder, and are no games.
const OTHERS: [&str; 35] = [
    "brave", "chrome", "msedge", "msedgewebview2", "firefox", "opera", "opera_gx", "vivaldi", "arc", "zen", "librewolf", "vlc", "mpc-hc64", "mpc-be64", "mpv", "potplayermini64", "microsoft.media.player", "video.ui", "powerpnt", "obs64",
    "wallpaper32", "wallpaper64", "ui32", "epicgameslauncher", "epicwebhelper", "steam", "steamwebhelper", "ealauncher", "riotclientux", "riot client", "blender", "discord", "explorer", "code", "photos",
];
/// `exe` is a full path in small letters, `listed` are such paths of games that Windows knows.
fn playing_of(exe: &str, class: &str, listed: &[String]) -> Playing {
    let (folder, file) = exe.rsplit_once('\\').unwrap_or(("", exe));
    let name = file.strip_suffix(".exe").unwrap_or(file);
    if exe.is_empty() || OTHERS.contains(&name) || folder.contains("\\windows\\") {
        return Playing::No;
    }
    // What Windows knows is often only the launcher, and the game is another program somewhere below it. A folder such
    // as Downloads or Program Files has much else below it.
    let below = |l: &String| {
        l.rsplit_once('\\').is_some_and(|(home, _)| {
            let shared = ["downloads", "desktop", "documents", "program files", "program files (x86)", "programs", "games", "local", "roaming", "bin"];
            let last = home.rsplit('\\').next().unwrap_or("");
            home.matches('\\').count() >= 1 && !shared.contains(&last) && exe.strip_prefix(home).is_some_and(|r| r.starts_with('\\'))
        })
    };
    let engine = ENGINES.iter().any(|e| class.to_lowercase().starts_with(e));
    if engine || SHOPS.iter().any(|s| exe.contains(s)) || listed.iter().any(|l| l == exe || below(l)) {
        Playing::Game
    } else {
        Playing::Perhaps
    }
}
/// Whether a window belongs to a game. `exe` is the program it comes from.
pub fn playing(h: isize, exe: &str) -> Playing {
    /// A game started for the first time joins the list of Windows a moment later.
    const AGAIN: Duration = Duration::from_secs(5);
    thread_local!(static KNOWN: RefCell<HashMap<isize, (String, Playing, Instant)>> = RefCell::default());
    KNOWN.with_borrow_mut(|known| {
        if let Some(k) = known.get(&h).filter(|k| k.0 == exe && (k.1 != Playing::Perhaps || k.2.elapsed() < AGAIN)) {
            return k.1;
        }
        if known.len() > 200 {
            known.clear();
        }
        let is = playing_of(&exe.to_lowercase(), &class(hwnd(h)), &games_seen());
        known.insert(h, (exe.into(), is, Instant::now()));
        is
    })
}
const LIST: &str = r"System\GameConfigStore\Children";
fn games_seen() -> Vec<String> {
    reg_keys(HKEY_CURRENT_USER, LIST).iter().filter_map(|k| reg_text(HKEY_CURRENT_USER, &format!("{LIST}\\{k}"), "MatchedExeFullPath")).map(|p| p.to_lowercase()).collect()
}
/// Windows keeps a list of the games it has seen, for its Game Bar and Game Mode. It knows those that come from no shop
/// and those that fill the screen with an ordinary window. `exe` is a full path in small letters.
pub fn listed_game(exe: &str) -> bool {
    /// A game started for the first time may join the list a moment later, so a no is asked about again.
    const AGAIN: Duration = Duration::from_secs(5);
    thread_local!(static LAST: RefCell<(String, bool, Option<Instant>)> = const { RefCell::new((String::new(), false, None)) });
    if exe.is_empty() {
        return false;
    }
    LAST.with_borrow_mut(|last| {
        if last.0 != exe || !last.1 && last.2.is_none_or(|t| t.elapsed() > AGAIN) {
            let yes = games_seen().iter().any(|p| p == exe);
            *last = (exe.into(), yes, Some(Instant::now()));
        }
        last.1
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// Something appeared, disappeared, moved between desktops, was dropped somewhere or minimised.
    List,
    /// This window was put away.
    Minimized(isize),
    /// Somebody has taken hold of a window, to move it or to change its size, and has let go of it again.
    Taken(isize),
    Dropped(isize),
    /// Another process took the foreground.
    Foreground,
    /// The same, and it is the Start menu of Windows.
    Start,
    /// The window in front moved or changed size; only with `FOLLOW`.
    Moved,
    /// A program lets the user choose a file, in this window of Windows.
    Ask(isize),
    /// Windows shows the window to run something.
    Run(isize),
    /// A taskbar window of Explorer was shown.
    Taskbar,
    /// Another program has opened a window of Windows' explorer, which nobody sees yet.
    Folder(isize),
}

/// Whether this is the Start menu of Windows. Its search field belongs to another program, which has the keyboard then.
pub fn is_start(h: isize) -> bool {
    let of = |h: HWND, exe: &str| crate::util::process_path(pid(h)).is_some_and(|p| p.to_lowercase().ends_with(exe));
    const MENU: &str = "\\startmenuexperiencehost.exe";
    if class(hwnd(h)) != "Windows.UI.Core.CoreWindow" {
        return false;
    }
    if of(hwnd(h), MENU) {
        return true;
    }
    if !of(hwnd(h), "\\searchhost.exe") {
        return false;
    }
    let open = || {
        let mut after = None;
        while let Ok(w) = unsafe { FindWindowExW(None, after, w!("Windows.UI.Core.CoreWindow"), None) } {
            if of(w, MENU) && unsafe { IsWindowVisible(w) }.as_bool() && !cloaked(w) {
                return true;
            }
            after = Some(w);
        }
        false
    };
    // The menu may follow its search a moment later.
    (0..5).any(|n| {
        if n > 0 {
            std::thread::sleep(Duration::from_millis(25));
        }
        open()
    })
}

/// Report `Change::Moved` as well.
pub static FOLLOW: AtomicBool = AtomicBool::new(false);
/// While a window is dragged it moves with every step of the mouse; this often is enough.
const MOVES: Duration = Duration::from_millis(50);

thread_local! {
    static POST: RefCell<Option<Post<Change>>> = const { RefCell::new(None) };
    static FOLLOWED: Cell<Option<HWINEVENTHOOK>> = const { Cell::new(None) };
    static MADE: Cell<Option<(u32, HWINEVENTHOOK)>> = const { Cell::new(None) };
    static MOVED: Cell<Option<Instant>> = const { Cell::new(None) };
    static SHOWN: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Watch for what the shell hook does not report. Runs on its own thread; costs nothing while nothing happens.
pub fn watch(post: Post<Change>) {
    unsafe extern "system" fn hook(_: HWINEVENTHOOK, ev: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
        if obj != OBJID_WINDOW.0 || child != 0 || h.is_invalid() {
            return;
        }
        let what = match ev {
            EVENT_OBJECT_CREATE => return early(h),
            EVENT_SYSTEM_FOREGROUND => {
                early(h);
                crate::setstyle::seen(h.0 as isize, &class(h));
                follow(h);
                if is_start(h.0 as isize) { Change::Start } else { Change::Foreground }
            }
            EVENT_SYSTEM_MINIMIZESTART => Change::Minimized(h.0 as isize),
            EVENT_SYSTEM_MOVESIZESTART => Change::Taken(h.0 as isize),
            // It may be on another screen now, which changes the list.
            EVENT_SYSTEM_MOVESIZEEND => Change::Dropped(h.0 as isize),
            EVENT_OBJECT_LOCATIONCHANGE => {
                let now = Instant::now();
                if unsafe { GetAncestor(h, GA_ROOT) } != h || MOVED.get().is_some_and(|t| now - t < MOVES) {
                    return;
                }
                MOVED.set(Some(now));
                Change::Moved
            }
            EVENT_OBJECT_SHOW => {
                let kind = class(h);
                crate::setstyle::seen(h.0 as isize, &kind);
                match kind.as_str() {
                    "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" => made(),
                    "CabinetWClass" if caught::CATCH.load(Relaxed) && caught::take_hold(h.0 as isize) => {
                        POST.with_borrow(|p| p.iter().for_each(|p| p(Change::Folder(h.0 as isize))));
                        return;
                    }
                    "CabinetWClass" => return caught::let_go(h.0 as isize),
                    // A program lets the user choose a file.
                    "#32770" if caught::CATCH.load(Relaxed) && crate::asked::is(h.0 as isize) && caught::take_hold(h.0 as isize) => {
                        POST.with_borrow(|p| p.iter().for_each(|p| p(Change::Ask(h.0 as isize))));
                        return;
                    }
                    "#32770" if caught::RUN.load(Relaxed) && crate::run::is(h.0 as isize) && caught::take_hold(h.0 as isize) => {
                        POST.with_borrow(|p| p.iter().for_each(|p| p(Change::Run(h.0 as isize))));
                        return;
                    }
                    "#32770" => return caught::let_go(h.0 as isize),
                    _ => return,
                }
                // Explorer may show it as often as we hide it. Whoever hears of it looks again a little later.
                let now = Instant::now();
                if SHOWN.get().is_some_and(|t| now - t < MOVES) {
                    return;
                }
                SHOWN.set(Some(now));
                Change::Taskbar
            }
            _ => {
                if ev == EVENT_SYSTEM_MINIMIZEEND {
                    crate::still::returns(h.0 as isize);
                }
                if matches!(ev, EVENT_OBJECT_UNCLOAKED | EVENT_SYSTEM_MINIMIZEEND) {
                    crate::setstyle::seen(h.0 as isize, &class(h));
                }
                Change::List
            }
        };
        POST.with_borrow(|p| {
            if let Some(p) = p {
                p(what)
            }
        });
    }
    /// It comes to the front before it is shown.
    fn early(h: HWND) {
        fn ours(h: isize) -> bool {
            caught::CATCH.load(Relaxed) && (class(hwnd(h)) == "CabinetWClass" || crate::asked::is(h)) || caught::RUN.load(Relaxed) && crate::run::is(h)
        }
        /// So long such a window takes at most from its beginning until it is shown, on a slow computer.
        const FILLS: Duration = Duration::from_secs(4);
        let id = h.0 as isize;
        if ours(id) {
            return caught::early(id);
        }
        // One of these is still empty then, and what it is for shows only in what is put into it. That comes long before
        // it is seen. A question of a program has all of it at once, and is seen at once.
        let hidden = move || unsafe { IsWindow(Some(hwnd(id))).as_bool() && !IsWindowVisible(hwnd(id)).as_bool() };
        if (caught::CATCH.load(Relaxed) || caught::RUN.load(Relaxed)) && class(h) == "#32770" && hidden() {
            crate::util::thread("fills", move || {
                let since = Instant::now();
                while hidden() && since.elapsed() < FILLS {
                    if ours(id) {
                        return caught::early(id);
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
            });
        }
    }
    /// What the desktop's process makes. Everywhere it would be far too much; and it is another process once Explorer has started again.
    fn made() {
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(GetShellWindow(), Some(&mut pid));
            if pid == 0 || MADE.get().is_some_and(|m| m.0 == pid) {
                return;
            }
            if let Some((_, old)) = MADE.take() {
                let _ = UnhookWinEvent(old);
            }
            let e = EVENT_OBJECT_CREATE;
            MADE.set(Some((pid, SetWinEventHook(e, e, None, Some(hook), pid, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS))));
        }
    }
    /// Places are reported for everything that moves, the pointer included, so listen to one thread only.
    fn follow(h: HWND) {
        unsafe {
            if let Some(old) = FOLLOWED.take() {
                let _ = UnhookWinEvent(old);
            }
            if FOLLOW.load(Relaxed) {
                let thread = GetWindowThreadProcessId(h, None);
                if thread != 0 {
                    let e = EVENT_OBJECT_LOCATIONCHANGE;
                    FOLLOWED.set(Some(SetWinEventHook(e, e, None, Some(hook), 0, thread, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)));
                }
            }
        }
    }
    crate::util::thread("windows", move || unsafe {
        POST.set(Some(post));
        crate::still::hears();
        for (a, b) in [
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW),
        ] {
            SetWinEventHook(a, b, None, Some(hook), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
        made();
        follow(GetForegroundWindow());
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            crate::still::heard(&m);
            DispatchMessageW(&m);
        }
    });
}

/// A readable name for a program without one: its file description, else the file name.
pub fn describe(exe: &str) -> String {
    said(exe, "FileDescription").unwrap_or_else(|| file_stem(exe))
}
/// Who made a program.
pub fn maker(exe: &str) -> String {
    said(exe, "CompanyName").unwrap_or_default()
}
/// What a program says about itself.
fn said(exe: &str, what: &str) -> Option<String> {
    use windows::Win32::Storage::FileSystem::*;
    unsafe {
        let p = HSTRING::from(exe);
        let n = GetFileVersionInfoSizeW(&p, None);
        if n == 0 {
            return None;
        }
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(&p, None, n, b.as_mut_ptr() as _).ok()?;
        let (mut q, mut len) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(b.as_ptr() as _, w!(r"\VarFileInfo\Translation"), &mut q, &mut len).as_bool() || len < 4 {
            return None;
        }
        let t = std::slice::from_raw_parts(q as *const u16, 2);
        let key = HSTRING::from(format!(r"\StringFileInfo\{:04x}{:04x}\{what}", t[0], t[1]));
        if !VerQueryValueW(b.as_ptr() as _, &key, &mut q, &mut len).as_bool() || len < 2 {
            return None;
        }
        let s = text(std::slice::from_raw_parts(q as *const u16, len as usize));
        (!s.trim().is_empty()).then(|| s.trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_windows_never_saw_as_a_game_is_not_listed() {
        assert!(!listed_game(""));
        assert!(!listed_game(r"c:\windows\explorer.exe"));
    }
    #[test]
    #[ignore = "needs a computer that has played something"]
    fn games_windows_has_seen_are_listed() {
        let list = r"System\GameConfigStore\Children";
        let all: Vec<_> = reg_keys(HKEY_CURRENT_USER, list).iter().filter_map(|k| reg_text(HKEY_CURRENT_USER, &format!("{list}\\{k}"), "MatchedExeFullPath")).collect();
        assert!(!all.is_empty());
        for p in all {
            assert!(listed_game(&p.to_lowercase()), "{p}");
        }
    }
    #[test]
    fn a_game_below_its_launcher_is_one() {
        let seen = [r"c:\users\me\appdata\local\fivem\fivem.exe".to_string(), r"c:\users\me\downloads\small.exe".to_string()];
        let is = |exe: &str, class: &str| playing_of(exe, class, &seen);
        assert_eq!(is(r"c:\users\me\appdata\local\fivem\fivem.app\data\cache\subprocess\fivem_b3889_gtaprocess.exe", "x"), Playing::Game);
        assert_eq!(is(r"d:\else\gta5.exe", "grcWindow"), Playing::Game);
        assert_eq!(is(r"d:\steamapps\common\some\some.exe", "x"), Playing::Game);
        assert_eq!(is(r"c:\users\me\downloads\other\tool.exe", "x"), Playing::Perhaps, "that folder has everything in it");
        assert_eq!(is(r"c:\users\me\appdata\local\fivemore\a.exe", "x"), Playing::Perhaps);
        assert_eq!(is(r"c:\program files\brave\brave.exe", "Chrome_WidgetWin_1"), Playing::No);
        assert_eq!(is(r"d:\steamapps\common\wallpaper_engine\wallpaper64.exe", "x"), Playing::No);
        assert_eq!(is("", "UnityWndClass"), Playing::No);
    }
    #[test]
    #[ignore = "looks at the windows that are open"]
    fn games_that_are_open() {
        for w in Lister::default().list().iter().filter(|w| playing(w.hwnd, &w.exe) == Playing::Game) {
            let mut f = crate::frames::Frames::of(pid(hwnd(w.hwnd))).unwrap();
            f.read();
            std::thread::sleep(Duration::from_secs(1));
            println!("game {} {:?} full {:?}", w.exe.rsplit('\\').next().unwrap(), f.read(), fullscreen(w.hwnd).is_some());
        }
    }
    #[test]
    fn which_of_two_windows_is_on_top() {
        unsafe {
            // Neither is ever shown.
            let new = || CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, windows::core::w!("STATIC"), None, WS_POPUP, 0, 0, 9, 9, None, None, None, None).unwrap();
            let (a, b) = (new(), new());
            // The first window of a thread owns one for typing, and without the last of these that holds it back.
            let top = |h: HWND| SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER).unwrap();
            top(a);
            top(b);
            assert!(lies_over(id(b), id(a)) && !lies_over(id(a), id(b)));
            top(a);
            assert!(lies_over(id(a), id(b)) && !lies_over(id(b), id(a)));
            // A game on top, and a usual window that was called.
            SetWindowPos(b, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).unwrap();
            assert!(lies_over(id(a), id(b)));
            put_below(id(a), id(b));
            assert!(lies_over(id(b), id(a)));
            let _ = (DestroyWindow(a), DestroyWindow(b));
        }
    }
    #[test]
    fn borderless_maximised_windows_are_not_full_screen() {
        let screen = RECT { left: 0, top: 0, right: 2560, bottom: 1600 };
        let over = RECT { left: -7, top: -7, right: 2567, bottom: 1607 };
        assert!(is_fullscreen_window("Chrome_WidgetWin_1", WS_POPUP, false, screen, screen));
        assert!(is_fullscreen_window("UnityWndClass", WINDOW_STYLE(0), false, screen, screen));
        assert!(is_fullscreen_window("Chrome_WidgetWin_1", WS_MAXIMIZE | WS_SYSMENU, true, screen, screen), "a video in a browser that was maximised");
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_CAPTION | WS_THICKFRAME | WS_MAXIMIZE, true, over, screen));
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_POPUP | WS_THICKFRAME | WS_MAXIMIZE, true, screen, screen));
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_THICKFRAME, false, screen, screen));
        assert!(!is_fullscreen_window("IslandWindow", WS_POPUP, false, screen, screen));
        assert!(!is_fullscreen_window("Windows.UI.Core.CoreWindow", WS_POPUP, false, screen, screen));
    }
    #[test]
    fn click_through_and_overlay_styles() {
        assert!(click_through(WS_EX_TRANSPARENT | WS_EX_LAYERED));
        assert!(click_through(WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST));
        assert!(!click_through(WS_EX_TRANSPARENT));
        assert!(!click_through(WS_EX_LAYERED));
        assert!(!click_through(WINDOW_EX_STYLE(0)));
        assert!(overlay_style(WS_EX_TRANSPARENT | WS_EX_LAYERED));
        assert!(overlay_style(WS_EX_NOACTIVATE));
        assert!(!overlay_style(WS_EX_TOOLWINDOW));
        assert!(!overlay_style(WS_EX_TOPMOST));
    }
}
