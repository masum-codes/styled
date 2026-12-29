//! The keys the shell answers instead of Windows. The hook has a thread to itself: whatever the
//! rest of the program does, typing stays immediate.
use crate::Post;
use std::cell::RefCell;
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use windows::Win32::Foundation::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub use styled_core::keys::Combo;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    /// What was pressed while new keys for a shortcut are being chosen.
    Pressed(Combo),
    /// The Windows key on its own.
    Win,
    /// Win+1…9, counted from 0; with Shift: a new window.
    App(usize, bool),
    Quick,
    Tray,
    Search,
    /// Win+Space: search from the middle of the screen.
    Spot,
    /// Win+V: what was copied.
    Clips,
    /// Win+E.
    Files,
    /// Win+R.
    Run,
    /// Alt+Tab pressed; true goes backwards.
    Switch(bool),
    /// Alt released: go to the chosen window.
    SwitchDone,
    /// A key pressed while the switcher is open.
    SwitchKey(u16),
    VolumeUp,
    VolumeDown,
    Mute,
    /// The microphone, on or off.
    Mic,
    /// Speak, and have it typed in English.
    Dictate,
    /// Caps Lock was pressed, or else Num Lock.
    Lock(bool),
}
/// Whether Caps Lock, or else Num Lock, is on. Asks in a thread of its own: only a new one is sure to know.
pub fn locked(caps: bool, post: impl FnOnce(bool) + Send + 'static) {
    crate::util::thread("locks", move || {
        std::thread::sleep(std::time::Duration::from_millis(40));
        post(unsafe { GetKeyState(if caps { VK_CAPITAL } else { VK_NUMLOCK }.0 as i32) } & 1 != 0);
    });
}

pub static WIN: AtomicBool = AtomicBool::new(false);
pub static ALT_TAB: AtomicBool = AtomicBool::new(false);
pub static VOLUME: AtomicBool = AtomicBool::new(false);
/// The next keys are not a shortcut but the choice of one.
pub static CHOOSING: AtomicBool = AtomicBool::new(false);
/// The shortcuts and what they do.
static BOUND: RwLock<Vec<(Combo, Key)>> = RwLock::new(vec![]);
pub fn bind(v: Vec<(Combo, Key)>) {
    *BOUND.write().unwrap_or_else(|e| e.into_inner()) = v;
}
/// Set by the shell while the window switcher is open.
pub static SWITCHING: AtomicBool = AtomicBool::new(false);
static THREAD: AtomicU32 = AtomicU32::new(0);
/// When keys for a screenshot were pressed last, in milliseconds since the start of Windows; 0 for never.
static SNIP: AtomicU64 = AtomicU64::new(0);

/// Seconds since keys for a screenshot were pressed: Print Screen or Win+Shift+S.
pub fn since_snip() -> Option<u64> {
    let t = SNIP.load(Relaxed);
    (t != 0).then(|| unsafe { GetTickCount64() }.saturating_sub(t) / 1000)
}

/// What to do with one key event. No system calls, so it can be tested.
#[derive(Debug)]
struct Machine {
    win: bool,
    /// Something else was pressed while Win was down, and Windows saw it.
    used: bool,
    /// Something was pressed and we kept it, so Windows thinks Win was pressed alone.
    kept: bool,
    alt: bool,
    shift: bool,
    alt_kept: bool,
    down: [bool; 256],
    /// Keys whose press never got to Windows.
    eaten: [bool; 256],
}
impl Default for Machine {
    fn default() -> Self {
        Self { win: false, used: false, kept: false, alt: false, shift: false, alt_kept: false, down: [false; 256], eaten: [false; 256] }
    }
}
#[derive(Debug, PartialEq, Default)]
struct Verdict {
    swallow: bool,
    /// Slip a meaningless key in, so that releasing Win or Alt does not count as pressing it alone.
    mask: bool,
    key: Option<Key>,
}
#[derive(Clone, Copy)]
struct On<'a> {
    win: bool,
    alt_tab: bool,
    volume: bool,
    switching: bool,
    choosing: bool,
    bound: &'a [(Combo, Key)],
}

/// The modifiers as Windows sees them.
struct Held {
    win: bool,
    alt: bool,
    shift: bool,
    ctrl: bool,
}

impl Machine {
    /// Some releases never arrive: after Win+L they go to the lock screen, and a program
    /// running as administrator keeps its keys to itself. Without this the letters typed next
    /// would be taken for shortcuts.
    fn agree(&mut self, vk: u16, h: Held) {
        if matches!(VIRTUAL_KEY(vk), VK_LWIN | VK_RWIN | VK_LMENU | VK_RMENU | VK_MENU | VK_LSHIFT | VK_RSHIFT | VK_SHIFT | VK_LCONTROL | VK_RCONTROL) {
            // These change with this very event.
            return;
        }
        self.win &= h.win;
        self.alt &= h.alt;
        self.shift &= h.shift;
        if !h.ctrl {
            self.down[VK_LCONTROL.0 as usize] = false;
            self.down[VK_RCONTROL.0 as usize] = false;
        }
        if !h.win {
            self.down[VK_LWIN.0 as usize] = false;
            self.down[VK_RWIN.0 as usize] = false;
        }
    }
    /// A release has to go where the press went. If Windows saw one and not the other, the key
    /// would stay down for every program.
    fn step(&mut self, vk: u16, down: bool, on: &On) -> Verdict {
        let i = vk as usize & 255;
        let was = std::mem::replace(&mut self.down[i], down);
        let mut out = self.decide(vk, down, was, on);
        if !down {
            out.swallow = std::mem::take(&mut self.eaten[i]);
        } else if !out.swallow {
            self.eaten[i] = false;
        } else if !was {
            self.eaten[i] = true;
        }
        out
    }
    fn decide(&mut self, vk: u16, down: bool, was: bool, on: &On) -> Verdict {
        let v = VIRTUAL_KEY(vk);
        let mut out = Verdict::default();
        match v {
            VK_LWIN | VK_RWIN => {
                if down {
                    if !was {
                        (self.win, self.used, self.kept) = (true, false, false);
                    }
                } else {
                    self.win = false;
                    if !self.used && (on.win || self.kept || on.choosing) {
                        out.mask = true;
                        if !self.kept && !on.choosing {
                            out.key = Some(Key::Win);
                        }
                    }
                }
                return out;
            }
            VK_LMENU | VK_RMENU | VK_MENU => {
                if !down {
                    if on.switching {
                        out.key = Some(Key::SwitchDone);
                    }
                    out.mask = std::mem::take(&mut self.alt_kept);
                }
                self.alt = down;
                if self.win {
                    self.used = true;
                }
                return out;
            }
            VK_LSHIFT | VK_RSHIFT | VK_SHIFT => {
                self.shift = down;
                return out;
            }
            VK_LCONTROL | VK_RCONTROL | VK_CONTROL => {
                self.used |= self.win && down;
                return out;
            }
            _ => {}
        }
        let ctrl = self.down[VK_LCONTROL.0 as usize] || self.down[VK_RCONTROL.0 as usize];
        let combo = Combo { win: self.win, ctrl, alt: self.alt, shift: self.shift, key: vk };
        let keep = |m: &mut Self, k: Key| {
            // Windows must not take Win or Alt for pressed alone.
            m.kept |= m.win;
            m.alt_kept |= m.alt;
            Verdict { swallow: true, mask: false, key: (down && !was).then_some(k) }
        };
        if on.choosing {
            return keep(self, Key::Pressed(combo));
        }
        if on.volume && !self.win {
            let k = match v {
                VK_VOLUME_UP => Some(Key::VolumeUp),
                VK_VOLUME_DOWN => Some(Key::VolumeDown),
                VK_VOLUME_MUTE => Some(Key::Mute),
                _ => None,
            };
            if let Some(k) = k {
                return Verdict { swallow: true, mask: false, key: (down && !(was && k == Key::Mute)).then_some(k) };
            }
        }
        if v == VK_TAB && self.alt && !self.win && on.alt_tab {
            self.alt_kept = true;
            return Verdict { swallow: true, mask: false, key: down.then_some(Key::Switch(self.shift)) };
        }
        if on.switching && self.alt {
            self.alt_kept = true;
            return Verdict { swallow: true, mask: false, key: down.then_some(Key::SwitchKey(vk)) };
        }
        // AltGr is Ctrl and Alt together, and types letters.
        let types = ctrl && self.down[VK_RMENU.0 as usize];
        if let Some((_, k)) = on.bound.iter().find(|b| b.0 == combo && !types) {
            return keep(self, *k);
        }
        if self.win {
            if on.win && !self.alt && !ctrl && matches!(vk, 0x31..=0x39) {
                return keep(self, Key::App(vk as usize - 0x31, self.shift));
            }
            if down {
                self.used = true;
            }
        }
        out
    }
}

thread_local! {
    static STATE: RefCell<(Machine, Option<Post<Key>>)> = RefCell::new((Machine::default(), None));
}

const OURS: usize = 0x534d_4f4f;
/// Tells the thread of the hook that Win has just gone down.
const WIN_DOWN: u32 = WM_APP;
/// When the hook heard the Windows key alone last, in milliseconds since the start of Windows.
static HEARD: AtomicU64 = AtomicU64::new(0);

/// The Start menu of Windows has come up although the key is ours. That happens while a program that runs as
/// administrator is in front, because Windows keeps its keys from us. Put it away; true if nobody has
/// answered the key yet.
pub fn shut_start() -> bool {
    unsafe {
        // It may be gone already, and then this would be for what is behind it.
        if crate::wins::is_start(crate::wins::foreground()) {
            SendInput(&[press(VK_ESCAPE, false), press(VK_ESCAPE, true)], size_of::<INPUT>() as i32);
        }
        GetTickCount64().saturating_sub(HEARD.load(Relaxed)) > 1000
    }
}

fn mask_key() {
    const NOTHING: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
    unsafe {
        SendInput(&[press(NOTHING, false), press(NOTHING, true)], size_of::<INPUT>() as i32);
    }
}

fn press(v: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: v, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, dwExtraInfo: OURS, ..Default::default() } } }
}
/// Press Ctrl+V for the user.
pub fn paste() {
    unsafe {
        SendInput(&[press(VK_CONTROL, false), press(VK_V, false), press(VK_V, true), press(VK_CONTROL, true)], size_of::<INPUT>() as i32);
    }
}
/// Type this, whatever letters the keyboard has.
pub fn write(t: &str) {
    let key = |c: u16, up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wScan: c, dwFlags: KEYEVENTF_UNICODE | if up { KEYEVENTF_KEYUP } else { Default::default() }, dwExtraInfo: OURS, ..Default::default() } } };
    let all: Vec<INPUT> = t.encode_utf16().flat_map(|c| [key(c, false), key(c, true)]).collect();
    if !all.is_empty() {
        unsafe { SendInput(&all, size_of::<INPUT>() as i32) };
    }
}
/// Is something held down that would turn Ctrl+V into something else, or Enter, which would repeat?
pub fn busy() -> bool {
    [VK_LWIN, VK_RWIN, VK_SHIFT, VK_CONTROL, VK_MENU, VK_RETURN, VK_V].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            if k.dwExtraInfo != OURS {
                let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                let bound = BOUND.read().unwrap_or_else(|e| e.into_inner());
                let on = On { win: WIN.load(Relaxed), alt_tab: ALT_TAB.load(Relaxed), volume: VOLUME.load(Relaxed), switching: SWITCHING.load(Relaxed), choosing: CHOOSING.load(Relaxed), bound: &bound };
                let v = STATE.with_borrow_mut(|(m, post)| {
                    let held = |v: VIRTUAL_KEY| GetAsyncKeyState(v.0 as i32) < 0;
                    let v = VIRTUAL_KEY(k.vkCode as u16);
                    if v == VK_SNAPSHOT || down && v == VK_S && held(VK_SHIFT) && (held(VK_LWIN) || held(VK_RWIN)) {
                        SNIP.store(GetTickCount64(), Relaxed);
                    }
                    if let (true, Some(p)) = (!down && matches!(v, VK_CAPITAL | VK_NUMLOCK), post.as_ref()) {
                        p(Key::Lock(v == VK_CAPITAL));
                    }
                    m.agree(k.vkCode as u16, Held { win: held(VK_LWIN) || held(VK_RWIN), alt: held(VK_MENU), shift: held(VK_SHIFT), ctrl: held(VK_CONTROL) });
                    if on.switching && !m.alt && !held(VK_MENU) {
                        // Alt was released where we could not see it.
                        SWITCHING.store(false, Relaxed);
                        if let Some(p) = post.as_ref() {
                            p(Key::SwitchDone);
                        }
                    }
                    let first = down && on.win && !m.win && matches!(v, VK_LWIN | VK_RWIN);
                    let v = m.step(k.vkCode as u16, down, &on);
                    if first {
                        // Once Windows has seen this press, another key makes sure that it is not for its Start menu.
                        let _ = PostThreadMessageW(GetCurrentThreadId(), WIN_DOWN, WPARAM(0), LPARAM(0));
                    }
                    if v.key == Some(Key::Win) {
                        HEARD.store(GetTickCount64(), Relaxed);
                    }
                    if let (Some(key), Some(p)) = (v.key, post.as_ref()) {
                        // Before the shell gets to it, so the next key already goes to the switcher.
                        if matches!(key, Key::Switch(_)) {
                            SWITCHING.store(true, Relaxed);
                        }
                        p(key);
                    }
                    v
                });
                if v.mask {
                    mask_key();
                }
                if v.swallow {
                    return LRESULT(1);
                }
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}

/// Install the hook. Does nothing if it is already there.
pub fn start(post: Post<Key>) {
    if THREAD.load(Relaxed) != 0 {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    crate::util::thread("keys", move || unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        STATE.set((Machine::default(), Some(post)));
        let mut h = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0);
        THREAD.store(GetCurrentThreadId(), Relaxed);
        let _ = tx.send(());
        let mut m = MSG::default();
        // When the computer is very busy, as in games, Windows takes a hook away without a word.
        let again = SetTimer(None, 0, 10_000, None);
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            match m.message {
                WIN_DOWN => mask_key(),
                WM_TIMER if m.wParam.0 == again => {
                    if let Ok(new) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0) {
                        if let Ok(old) = std::mem::replace(&mut h, Ok(new)) {
                            let _ = UnhookWindowsHookEx(old);
                        }
                    }
                }
                _ => {}
            }
        }
        if let Ok(h) = h {
            let _ = UnhookWindowsHookEx(h);
        }
        THREAD.store(0, Relaxed);
    });
    let _ = rx.recv_timeout(std::time::Duration::from_secs(2));
}
/// Remove the hook entirely, for example while a game runs.
pub fn stop() {
    let t = THREAD.load(Relaxed);
    if t != 0 {
        unsafe {
            let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        for _ in 0..50 {
            if THREAD.load(Relaxed) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        SWITCHING.store(false, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Types into a window of its own, and only while that is in front.
    #[test]
    #[ignore]
    fn letters_arrive() {
        use windows::core::w;
        unsafe {
            let h = CreateWindowExW(WS_EX_TOPMOST, w!("EDIT"), w!(""), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 200, 200, 500, 120, None, None, None, None).unwrap();
            crate::wins::activate(h.0 as isize);
            let _ = SetFocus(Some(h));
            let mut m = MSG::default();
            let mut turn = |ms: u64| {
                let t = std::time::Instant::now();
                while t.elapsed().as_millis() < ms as u128 {
                    while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                        let _ = TranslateMessage(&m);
                        DispatchMessageW(&m);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            };
            turn(400);
            assert_eq!(crate::wins::foreground(), h.0 as isize, "not in front, so nothing was typed");
            let t = "I’ll come – “soon”, OK? 100% আমি 🙂";
            write(t);
            turn(400);
            let mut b = [0u16; 200];
            let n = GetWindowTextW(h, &mut b);
            let _ = DestroyWindow(h);
            assert_eq!(String::from_utf16_lossy(&b[..n as usize]), t);
        }
    }
    /// Presses Caps Lock twice.
    #[test]
    #[ignore]
    fn caps_lock_is_told() {
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        start(std::sync::Arc::new(move |k| {
            let _ = tx.lock().unwrap().send(k);
        }));
        std::thread::sleep(std::time::Duration::from_millis(300));
        let mut seen = vec![];
        for _ in 0..2 {
            let mut keys = [press(VK_CAPITAL, false), press(VK_CAPITAL, true)];
            // Not marked as ours, or the hook would pass them by.
            keys.iter_mut().for_each(|k| k.Anonymous.ki.dwExtraInfo = 0);
            unsafe { SendInput(&keys, size_of::<INPUT>() as i32) };
            assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap(), Key::Lock(true));
            let (tx, on) = std::sync::mpsc::channel();
            locked(true, move |x| tx.send(x).unwrap());
            seen.push(on.recv().unwrap());
        }
        stop();
        assert_ne!(seen[0], seen[1]);
    }
    const BIND: &[(Combo, Key)] = &[(Combo::win(0x56), Key::Clips), (Combo::win(0x20), Key::Spot), (Combo::win(0x53), Key::Search)];
    const ALL: On = On { win: true, alt_tab: true, volume: true, switching: false, choosing: false, bound: BIND };
    fn run(m: &mut Machine, on: &On, keys: &[(u16, bool)]) -> Vec<Verdict> {
        keys.iter().map(|k| m.step(k.0, k.1, on)).collect()
    }
    const LWIN: u16 = VK_LWIN.0;
    const ALT: u16 = VK_LMENU.0;
    const TAB: u16 = VK_TAB.0;

    #[test]
    fn win_alone_opens_start_and_hides_it_from_windows() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (LWIN, true), (LWIN, false)]);
        assert_eq!(v[2], Verdict { swallow: false, mask: true, key: Some(Key::Win) });
        assert!(v.iter().all(|v| !v.swallow));
    }
    #[test]
    fn windows_shortcuts_stay_with_windows() {
        // Win+E, Win+Shift+S
        for keys in [&[(LWIN, true), (0x45, true), (0x45, false), (LWIN, false)][..], &[(LWIN, true), (VK_LSHIFT.0, true), (0x53, true), (0x53, false), (VK_LSHIFT.0, false), (LWIN, false)]] {
            assert!(run(&mut Machine::default(), &ALL, keys).iter().all(|v| *v == Verdict::default()));
        }
    }
    #[test]
    fn numbered_apps() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (0x33, true), (0x33, true), (0x33, false), (LWIN, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::App(2, false)) });
        assert_eq!(v[2], Verdict { swallow: true, ..Default::default() }, "holding the key does not repeat");
        assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None }, "start must not open afterwards");
    }
    #[test]
    fn what_was_copied() {
        const V: u16 = 0x56;
        let press = [(LWIN, true), (V, true), (V, true), (V, false), (LWIN, false)];
        // With and without the Windows key itself; neither opens the Start menu of Windows afterwards.
        for on in [ALL, On { win: false, ..ALL }] {
            let v = run(&mut Machine::default(), &on, &press);
            assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::Clips) });
            assert_eq!((v[2].key, v[2].swallow, v[3].swallow), (None, true, true));
            assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None });
        }
        // Otherwise the list of Windows opens, and Win+Shift+V is somebody else's.
        for (on, keys) in [(On { bound: &[], ..ALL }, &press[..]), (ALL, &[(LWIN, true), (VK_LSHIFT.0, true), (V, true), (V, false)])] {
            assert!(run(&mut Machine::default(), &on, keys).iter().all(|v| *v == Verdict::default()));
        }
        // Nothing else is touched when only this is on.
        let v = run(&mut Machine::default(), &On { win: false, ..ALL }, &[(LWIN, true), (0x33, true), (0x33, false), (LWIN, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn search_from_the_middle() {
        const SPACE: u16 = VK_SPACE.0;
        let press = [(LWIN, true), (SPACE, true), (SPACE, true), (SPACE, false), (LWIN, false)];
        for on in [ALL, On { win: false, ..ALL }] {
            let v = run(&mut Machine::default(), &on, &press);
            assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::Spot) });
            assert_eq!((v[2].key, v[2].swallow, v[3].swallow), (None, true, true));
            assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None }, "start must not open afterwards");
        }
        // Switched off, or just a space: neither is ours.
        for (on, keys) in [(On { bound: &[], ..ALL }, &press[..]), (ALL, &[(SPACE, true), (SPACE, false)])] {
            assert!(run(&mut Machine::default(), &on, keys).iter().all(|v| *v == Verdict::default()));
        }
    }
    #[test]
    fn keys_of_ones_own() {
        const CTRL: u16 = VK_LCONTROL.0;
        const SHIFT: u16 = VK_LSHIFT.0;
        const K: u16 = 0x4B;
        let bound = [(Combo::parse("ctrl+shift+k").unwrap(), Key::Spot), (Combo::parse("alt+space").unwrap(), Key::Clips), (Combo::parse("ctrl+alt+k").unwrap(), Key::Quick)];
        let on = On { win: false, bound: &bound, ..ALL };
        let v = run(&mut Machine::default(), &on, &[(CTRL, true), (SHIFT, true), (K, true), (K, false), (SHIFT, false), (CTRL, false)]);
        assert_eq!(v[2], Verdict { swallow: true, mask: false, key: Some(Key::Spot) });
        assert!(v[3].swallow && !v[4].swallow && !v[5].swallow);
        // More or fewer keys than that are something else.
        assert!(run(&mut Machine::default(), &on, &[(CTRL, true), (K, true), (K, false), (CTRL, false)]).iter().all(|v| *v == Verdict::default()));
        // Alt does not open the menu of a program afterwards.
        let v = run(&mut Machine::default(), &on, &[(ALT, true), (VK_SPACE.0, true), (VK_SPACE.0, false), (ALT, false)]);
        assert_eq!((v[1].key, v[3].mask), (Some(Key::Clips), true));
        // AltGr+K is a letter in some languages.
        let v = run(&mut Machine::default(), &on, &[(CTRL, true), (VK_RMENU.0, true), (K, true)]);
        assert_eq!(v[2], Verdict::default());
    }
    #[test]
    fn choosing_new_keys() {
        const K: u16 = 0x4B;
        let on = On { choosing: true, ..ALL };
        // Win+K belongs to Windows, but not now; neither do the shortcuts there are do anything.
        for vk in [K, 0x56, 0x31] {
            let v = run(&mut Machine::default(), &on, &[(LWIN, true), (vk, true), (vk, true), (vk, false), (LWIN, false)]);
            assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::Pressed(Combo::win(vk))) });
            assert_eq!((v[2].key, v[3].swallow), (None, true));
            assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None });
        }
        let v = run(&mut Machine::default(), &on, &[(LWIN, true), (LWIN, false)]);
        assert_eq!(v[1], Verdict { swallow: false, mask: true, key: None }, "the Windows key alone opens nothing");
    }
    #[test]
    fn alt_tab() {
        let mut m = Machine::default();
        let v = run(&mut m, &ALL, &[(ALT, true), (TAB, true)]);
        assert_eq!(v[1].key, Some(Key::Switch(false)));
        let on = On { switching: true, ..ALL };
        let v = run(&mut m, &on, &[(TAB, false), (0x31, true), (ALT, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::SwitchKey(0x31)) });
        assert_eq!(v[2], Verdict { swallow: false, mask: true, key: Some(Key::SwitchDone) });
    }
    #[test]
    fn releases_follow_their_presses() {
        const CTRL: u16 = VK_LCONTROL.0;
        const W: u16 = 0x57;
        let mut m = Machine::default();
        // AltGr is Ctrl and Alt together; W was held before.
        run(&mut m, &ALL, &[(W, true), (CTRL, true), (VK_RMENU.0, true), (TAB, true)]);
        let on = On { switching: true, ..ALL };
        let v = run(&mut m, &on, &[(W, true), (W, false), (CTRL, false), (TAB, false), (0x31, true), (VK_RMENU.0, false)]);
        assert!(v[0].swallow, "repeats belong to the switcher");
        assert!(!v[1].swallow && !v[2].swallow, "Windows saw these go down");
        assert!(v[3].swallow, "and this one it did not");
        assert!(run(&mut m, &ALL, &[(0x31, false)])[0].swallow, "even when the switcher is gone");
        // Win+3, and Win is let go first: what repeats now is typed.
        let v = run(&mut m, &ALL, &[(LWIN, true), (0x33, true), (LWIN, false), (0x33, true), (0x33, false)]);
        assert!(v[1].swallow && !v[3].swallow && !v[4].swallow);
    }
    #[test]
    fn a_release_that_never_came() {
        let mut m = Machine::default();
        // Win+L; Win is let go on the lock screen.
        run(&mut m, &ALL, &[(LWIN, true), (0x4C, true)]);
        m.agree(0x41, Held { win: false, alt: false, shift: false, ctrl: false });
        assert_eq!(m.step(0x41, true, &ALL), Verdict::default(), "just the letter a");
    }
    #[test]
    fn everything_off_changes_nothing() {
        let off = On { win: false, alt_tab: false, volume: false, switching: false, choosing: false, bound: &[] };
        let v = run(&mut Machine::default(), &off, &[(LWIN, true), (0x31, true), (0x56, true), (0x20, true), (LWIN, false), (ALT, true), (TAB, true), (ALT, false), (VK_VOLUME_UP.0, true)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
}
