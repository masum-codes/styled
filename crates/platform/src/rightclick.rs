//! The right mouse button and the menu key on the desktop and in File Explorer, before Windows gets them.
use crate::context::Click;
use crate::util::{hwnd, id};
use crate::Post;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// On clicks that we give back to Windows.
const MARK: usize = 0x536d_6f6f;
const DONE: u32 = WM_APP + 1;
const DRAG: u32 = WM_APP + 2;
const DROP: u32 = WM_APP + 3;
const FRAME: u32 = WM_APP + 4;
const FRAMED: u32 = WM_APP + 5;
const BANDED: u32 = WM_APP + 6;
const UNBAND: u32 = WM_APP + 7;
/// A hurried click moves a little. Only what is held for longer than this is a drag.
const HELD: u32 = 250;

static THREAD: AtomicU32 = AtomicU32::new(0);
static POST: Mutex<Option<Post<Click>>> = Mutex::new(None);
/// Hears where a frame begins on the desktop, and that it is gone.
static BAND: Mutex<Option<Post<Option<Click>>>> = Mutex::new(None);
/// One of our menus is open. A right click beside it is about what lies there, and only the hook can keep both
/// halves of it from Windows: a release alone is enough for Windows to open its menu.
pub static OPEN: AtomicBool = AtomicBool::new(false);
/// The press with this number was on something that can be dragged.
static ITEM: AtomicU32 = AtomicU32::new(0);
/// The press with this number was on nothing, so moving draws a frame around files.
static BARE: AtomicU32 = AtomicU32::new(0);
static LOOK: Mutex<Option<Sender<(u32, POINT)>>> = Mutex::new(None);

#[derive(Clone, Copy)]
enum Button {
    Up,
    /// Went down on a place of ours; nobody else knows. With its number and time.
    Down(Click, u32, u32),
    /// It turned out to be a drag, and Windows is about to hear of it.
    Late,
    /// A frame is drawn. Windows does that with the left button, so it is told that this is the one.
    Frame(Click),
}
thread_local! {
    static BUTTON: Cell<Button> = const { Cell::new(Button::Up) };
    static COUNT: Cell<u32> = const { Cell::new(0) };
    /// The left button is down on the desktop: the number of that press, and whether it draws a frame. Windows has it all.
    static LEFT: Cell<Option<(Click, u32, bool)>> = const { Cell::new(None) };
    /// The key whose press Windows has not seen.
    static KEY: Cell<u32> = const { Cell::new(0) };
}

fn is(h: HWND, names: &[&str]) -> bool {
    let mut t = [0u16; 40];
    let n = unsafe { GetClassNameW(h, &mut t) }.max(0) as usize;
    String::from_utf16(&t[..n]).is_ok_and(|s| names.contains(&s.as_str()))
}
pub(crate) fn is_folder(root: HWND) -> bool {
    is(root, &["CabinetWClass"])
}
fn on_desktop(c: &Click) -> bool {
    c.root != 0 && is(hwnd(c.root), &["Progman", "WorkerW"])
}
/// Is this window a view of files, or the tree beside one?
fn place(h: HWND) -> Option<Click> {
    unsafe {
        let root = GetAncestor(h, GA_ROOT);
        if is(h, &["SysTreeView32"]) {
            let tree = is_folder(root) && is(GetAncestor(h, GA_PARENT), &["NamespaceTreeControl"]);
            return tree.then(|| Click { root: id(root), view: id(h), tree, ..Default::default() });
        }
        if !is(h, &["SysListView32", "DirectUIHWND", "SHELLDLL_DefView"]) || !is(root, &["Progman", "WorkerW", "CabinetWClass"]) {
            return None;
        }
        let mut v = h;
        for _ in 0..4 {
            if is(v, &["SHELLDLL_DefView"]) {
                return Some(Click { root: id(root), view: id(v), ..Default::default() });
            }
            v = GetAncestor(v, GA_PARENT);
        }
        None
    }
}
fn ours(h: HWND) -> bool {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
        pid == GetCurrentProcessId()
    }
}
fn at(p: POINT) -> Option<Click> {
    let h = unsafe { WindowFromPoint(p) };
    let c = if OPEN.load(SeqCst) && ours(h) { Click::default() } else { place(h)? };
    Some(Click { x: p.x, y: p.y, shift: unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) } < 0, ..c })
}
/// What has the keyboard, if that is a view of files. Names that are being written have it themselves.
fn focused() -> Option<Click> {
    unsafe {
        let front = GetForegroundWindow();
        let has = |h: HWND| {
            let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            GetGUIThreadInfo(GetWindowThreadProcessId(h, None), &mut g).map(|_| g.hwndFocus).unwrap_or_default()
        };
        let mut focus = has(front);
        if (focus.is_invalid() || focus == front) && is_folder(front) {
            // Each tab of File Explorer has a thread of its own, and only that one knows.
            unsafe extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL {
                let found = unsafe { IsWindowVisible(h) }.as_bool() && is(h, &["SHELLDLL_DefView"]);
                if found {
                    unsafe { *(l.0 as *mut HWND) = h };
                }
                (!found).into()
            }
            let mut view = HWND::default();
            let _ = EnumChildWindows(Some(front), Some(each), LPARAM(&mut view as *mut HWND as isize));
            if !view.is_invalid() {
                focus = has(view);
            }
        }
        let c = place(focus)?;
        let mut r = RECT::default();
        GetWindowRect(hwnd(c.view), &mut r).ok()?;
        Some(Click { x: r.left + 60, y: r.top + 60, keys: true, ..c })
    }
}
fn send(all: &[(MOUSE_EVENT_FLAGS, i32, i32)]) {
    unsafe {
        for (f, x, y) in all {
            let _ = SetCursorPos(*x, *y);
            let mi = MOUSEINPUT { dwFlags: *f, dwExtraInfo: MARK, ..Default::default() };
            SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }], size_of::<INPUT>() as i32);
        }
    }
}
/// Wait until nothing of ours is in the way there any more.
pub(crate) fn clear(p: POINT, pid: u32) -> bool {
    let since = Instant::now();
    loop {
        let mut there = 0;
        unsafe {
            GetWindowThreadProcessId(WindowFromPoint(p), Some(&mut there));
        }
        if there != pid {
            return true;
        }
        if since.elapsed() > Duration::from_millis(600) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
/// Let Windows have this click after all: for what only Windows has a menu for, or when it is asked for.
pub fn give_back(c: &Click) {
    let c = *c;
    crate::util::thread("click back", move || {
        if clear(POINT { x: c.x, y: c.y }, std::process::id()) {
            send(&[(MOUSEEVENTF_RIGHTDOWN, c.x, c.y), (MOUSEEVENTF_RIGHTUP, c.x, c.y)]);
        }
    });
}
/// A right click has closed one of our menus: now it is about what lies there.
pub fn again(c: &Click) {
    let c = *c;
    crate::util::thread("click again", move || {
        let p = POINT { x: c.x, y: c.y };
        if clear(p, std::process::id()) {
            if let Some(n) = place(unsafe { WindowFromPoint(p) }) {
                tell(Click { x: c.x, y: c.y, shift: c.shift, ..n });
            }
        }
    });
}
fn tell(c: Click) {
    let post = POST.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(post) = post {
        post(c);
    }
}
fn band(c: Option<Click>) {
    if c.is_some_and(|c| !on_desktop(&c)) {
        return;
    }
    let post = BAND.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(post) = post {
        post(c);
    }
}
fn look(n: u32, p: POINT) {
    if let Some(t) = &*LOOK.lock().unwrap_or_else(|e| e.into_inner()) {
        let _ = t.send((n, p));
    }
}
fn later(m: u32, c: Click) {
    let c = Box::into_raw(Box::new(c));
    unsafe {
        let _ = PostThreadMessageW(GetCurrentThreadId(), m, WPARAM(0), LPARAM(c as isize));
    }
}

/// So many times further than a click may move.
fn far(p: POINT, c: &Click, times: i32) -> bool {
    let (x, y) = unsafe { (GetSystemMetrics(SM_CXDRAG), GetSystemMetrics(SM_CYDRAG)) };
    (p.x - c.x).abs() > x * times || (p.y - c.y).abs() > y * times
}
/// The button that draws a frame, down and up. Windows exchanges them for whoever wants that, here too.
fn drawer() -> (MOUSE_EVENT_FLAGS, MOUSE_EVENT_FLAGS) {
    if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 { (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP) } else { (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP) }
}
unsafe extern "system" fn mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let m = w.0 as u32;
        let held = BUTTON.get();
        if code != HC_ACTION as i32 || !matches!(m, WM_RBUTTONDOWN | WM_LBUTTONDOWN) && matches!(held, Button::Up) && LEFT.get().is_none() {
            return CallNextHookEx(None, code, w, l);
        }
        let e = &*(l.0 as *const MSLLHOOKSTRUCT);
        if e.dwExtraInfo != MARK {
            match (m, LEFT.get()) {
                (WM_LBUTTONDOWN, _) => {
                    let n = COUNT.get().wrapping_add(1).max(1);
                    LEFT.set(at(e.pt).filter(on_desktop).map(|c| (c, n, false)));
                    if LEFT.get().is_some() {
                        COUNT.set(n);
                        look(n, e.pt);
                    }
                }
                (WM_LBUTTONUP, Some((c, _, drawn))) => {
                    LEFT.set(None);
                    if drawn {
                        later(UNBAND, c);
                    }
                }
                (WM_MOUSEMOVE, Some((c, n, false))) if BARE.load(SeqCst) == n && far(e.pt, &c, 1) => {
                    LEFT.set(Some((c, n, true)));
                    later(BANDED, c);
                }
                _ => {}
            }
            match (m, held) {
                (WM_RBUTTONDOWN, _) => {
                    BUTTON.set(Button::Up);
                    if let Some(c) = at(e.pt) {
                        let n = COUNT.get().wrapping_add(1).max(1);
                        COUNT.set(n);
                        BUTTON.set(Button::Down(c, n, e.time));
                        if c.root != 0 {
                            look(n, e.pt);

                        }
                        return LRESULT(1);
                    }
                }
                (WM_RBUTTONUP, Button::Down(c, ..)) => {
                    // At once, because the next press may come before the message does.
                    BUTTON.set(Button::Up);
                    later(DONE, c);
                    return LRESULT(1);
                }
                // It comes after the press Windows has not had yet.
                (WM_RBUTTONUP, Button::Late) => {
                    let _ = PostThreadMessageW(GetCurrentThreadId(), DROP, WPARAM(0), LPARAM(0));
                    return LRESULT(1);
                }
                (WM_RBUTTONUP, Button::Frame(c)) => {
                    BUTTON.set(Button::Up);
                    later(FRAMED, c);
                    return LRESULT(1);
                }
                (WM_MOUSEMOVE, Button::Down(c, n, t)) if c.root != 0 && !c.tree && BARE.load(SeqCst) == n && far(e.pt, &c, if e.time.wrapping_sub(t) >= HELD { 2 } else { 6 }) => {
                    BUTTON.set(Button::Frame(c));
                    later(FRAME, c);
                }
                (WM_MOUSEMOVE, Button::Down(c, n, t)) if ITEM.load(SeqCst) == n && e.time.wrapping_sub(t) >= HELD && far(e.pt, &c, 2) => {
                    BUTTON.set(Button::Late);
                    later(DRAG, c);
                }
                _ => {}
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}
/// The menu key, and Shift+F10, which is the same.
unsafe extern "system" fn keyboard(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let k = (*(l.0 as *const KBDLLHOOKSTRUCT)).vkCode;
            if k == VK_APPS.0 as u32 || k == VK_F10.0 as u32 {
                let held = |v: VIRTUAL_KEY| GetAsyncKeyState(v.0 as i32) < 0;
                if !matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN) {
                    if KEY.get() == k {
                        KEY.set(0);
                        return LRESULT(1);
                    }
                } else if KEY.get() == k {
                    return LRESULT(1);
                } else if (k == VK_APPS.0 as u32 || held(VK_SHIFT)) && ![VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN].into_iter().any(held) {
                    if let Some(c) = focused() {
                        KEY.set(k);
                        later(DONE, Click { shift: k == VK_APPS.0 as u32 && held(VK_SHIFT), ..c });
                        return LRESULT(1);
                    }
                }
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}

/// Look what is under each press, for drags. It takes a moment, and the hook cannot wait.
fn looker() -> Sender<(u32, POINT)> {
    let (tx, rx) = channel::<(u32, POINT)>();
    crate::util::thread("right click look", move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(ui) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_ALL) else { return };
        let item = |p: POINT| -> windows::core::Result<bool> {
            let up = ui.ControlViewWalker()?;
            let mut e = crate::context::element(&ui, p)?;
            for _ in 0..6 {
                let k = e.CurrentControlType()?;
                if [UIA_ListItemControlTypeId, UIA_DataItemControlTypeId, UIA_TreeItemControlTypeId].contains(&k) {
                    return Ok(true);
                }
                if [UIA_ListControlTypeId, UIA_TreeControlTypeId, UIA_PaneControlTypeId, UIA_WindowControlTypeId].contains(&k) {
                    break;
                }
                e = up.GetParentElement(&e)?;
            }
            Ok(false)
        };
        for (n, p) in rx {
            match item(p) {
                Ok(true) => ITEM.store(n, SeqCst),
                Ok(false) => BARE.store(n, SeqCst),
                Err(_) => {}
            }
        }
    });
    tx
}

/// Every right click on the desktop and in File Explorer goes to `post` from now on. The hooks are set again after
/// `every` milliseconds, because Windows takes them away without a word when the computer is very busy.
/// `frames` hears of every frame on the desktop.
pub fn start(post: Post<Click>, frames: Post<Option<Click>>, every: u32) {
    let mut p = POST.lock().unwrap_or_else(|e| e.into_inner());
    if p.replace(post).is_some() {
        return;
    }
    *BAND.lock().unwrap_or_else(|e| e.into_inner()) = Some(frames);
    *LOOK.lock().unwrap_or_else(|e| e.into_inner()) = Some(looker());
    crate::util::thread("right click", move || unsafe {
        let mut m = MSG::default();
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        THREAD.store(GetCurrentThreadId(), SeqCst);
        // Every movement of the mouse waits for this.
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let Ok(mut hook) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), None, 0) else {
            *POST.lock().unwrap_or_else(|e| e.into_inner()) = None;
            return;
        };
        let mut keys = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), None, 0);
        let again = SetTimer(None, 0, every, None);
        // It may have been switched off before it was even there.
        while POST.lock().unwrap_or_else(|e| e.into_inner()).is_some() && GetMessageW(&mut m, None, 0, 0).as_bool() {
            match m.message {
                DONE => tell(*Box::from_raw(m.lParam.0 as *mut Click)),
                DRAG => {
                    let c = Box::from_raw(m.lParam.0 as *mut Click);
                    let mut now = POINT::default();
                    let _ = GetCursorPos(&mut now);
                    send(&[(MOUSEEVENTF_RIGHTDOWN, c.x, c.y), (MOUSEEVENTF_MOVE, now.x, now.y)]);
                    // A release that came meanwhile is in the queue already.
                    let mut n = MSG::default();
                    if PeekMessageW(&mut n, None, DROP, DROP, PM_REMOVE).as_bool() {
                        send(&[(MOUSEEVENTF_RIGHTUP, now.x, now.y)]);
                    }
                    BUTTON.set(Button::Up);
                }
                FRAME => {
                    let c = Box::from_raw(m.lParam.0 as *mut Click);
                    let mut now = POINT::default();
                    let _ = GetCursorPos(&mut now);
                    send(&[(drawer().0, c.x, c.y), (MOUSEEVENTF_MOVE, now.x, now.y)]);
                    band(Some(*c));
                }
                BANDED => band(Some(*Box::from_raw(m.lParam.0 as *mut Click))),
                UNBAND => {
                    drop(Box::from_raw(m.lParam.0 as *mut Click));
                    band(None);
                }
                FRAMED => {
                    let c = *Box::from_raw(m.lParam.0 as *mut Click);
                    let mut now = POINT::default();
                    let _ = GetCursorPos(&mut now);
                    send(&[(drawer().1, now.x, now.y)]);
                    band(None);
                    // The menu is about what was chosen, wherever the pointer is.
                    crate::util::thread("framed", move || {
                        std::thread::sleep(Duration::from_millis(60));
                        tell(Click { x: now.x, y: now.y, keys: true, framed: true, ..c });
                    });
                }
                DROP => {
                    let mut now = POINT::default();
                    let _ = GetCursorPos(&mut now);
                    send(&[(MOUSEEVENTF_RIGHTUP, now.x, now.y)]);
                }
                WM_TIMER if m.wParam.0 == again => {
                    if let Ok(new) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), None, 0) {
                        let _ = UnhookWindowsHookEx(std::mem::replace(&mut hook, new));
                    }
                    if let Ok(new) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), None, 0) {
                        if let Ok(old) = std::mem::replace(&mut keys, Ok(new)) {
                            let _ = UnhookWindowsHookEx(old);
                        }
                    }
                }
                _ => {
                    DispatchMessageW(&m);
                }
            }
        }
        if matches!(BUTTON.replace(Button::Up), Button::Frame(_)) {
            let mut now = POINT::default();
            let _ = GetCursorPos(&mut now);
            send(&[(drawer().1, now.x, now.y)]);
        }
        LEFT.set(None);
        band(None);
        let _ = UnhookWindowsHookEx(hook);
        if let Ok(k) = keys {
            let _ = UnhookWindowsHookEx(k);
        }
        THREAD.store(0, SeqCst);
    });
}
/// Windows has its clicks back.
pub fn stop() {
    if POST.lock().unwrap_or_else(|e| e.into_inner()).take().is_some() {
        *LOOK.lock().unwrap_or_else(|e| e.into_inner()) = None;
        unsafe {
            let _ = PostThreadMessageW(THREAD.load(SeqCst), WM_NULL, WPARAM(0), LPARAM(0));
        }
    }
}
