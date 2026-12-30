//! The Settings app of Windows gets a style: a library of ours is loaded into SystemSettings.exe, and into no other
//! program, through the XAML diagnostics Windows has for that. What it does there is in
//! `crates/shell/styler`.
use crate::still::Still;
use crate::util::{self, data_dir, hwnd, process_path};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const FRAME: &str = "ApplicationFrameWindow";
const CORE: &str = "Windows.UI.Core.CoreWindow";
/// The app that has a style, as Windows calls it.
const APP: &str = "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";
/// Nobody waits longer than this for a style before the window is shown as it is.
const LONGEST: Duration = Duration::from_millis(1800);
/// So long one look may take to follow another.
const CHANGES: Duration = Duration::from_millis(700);
/// How long a frame may stand there without its app.
const EMPTY: Duration = Duration::from_secs(4);

enum Word {
    Seen(isize),
    Style(Option<String>),
}
/// A program of Windows that can have a style.
pub struct Target {
    program: &'static str,
    /// For its files and its thread.
    name: &'static str,
    /// What the library listens to, before the number of the process.
    signal: &'static str,
    /// What the library calls itself.
    tap: GUID,
    classes: &'static [&'static str],
    /// What its interface calls the way in.
    door: &'static str,
    to: OnceLock<Sender<Word>>,
    on: AtomicBool,
}
pub static SETTINGS: Target = Target {
    program: "SystemSettings.exe",
    name: "settings-style",
    signal: "StyledSettingsStyleEnd",
    tap: GUID::from_u128(0x5e1b7c0a_2d64_4f39_9b11_536d6f6f7468),
    classes: &[FRAME, CORE],
    door: "VisualDiagConnection",
    to: OnceLock::new(),
    on: AtomicBool::new(false),
};
/// Frames that have been looked at, and those of them nobody can see yet: until the style is on, they would look like Windows.
static KNOWN: Mutex<Vec<isize>> = Mutex::new(vec![]);
static HELD: Mutex<Vec<isize>> = Mutex::new(vec![]);
fn with<R>(v: &Mutex<Vec<isize>>, f: impl FnOnce(&mut Vec<isize>) -> R) -> R {
    f(&mut v.lock().unwrap_or_else(|e| e.into_inner()))
}
/// It is there, but not for the user yet.
pub fn held(h: isize) -> bool {
    with(&HELD, |v| v.contains(&h))
}
fn alpha(h: isize, a: u8) {
    unsafe {
        let _ = SetLayeredWindowAttributes(hwnd(h), COLORREF(0), a, LWA_ALPHA);
    }
}
/// A new frame of the app is kept from being seen.
fn hold(h: isize) {
    if with(&KNOWN, |v| v.contains(&h)) || !crate::wins::window_aumid(hwnd(h)).is_some_and(|i| i.eq_ignore_ascii_case(APP)) {
        return;
    }
    with(&KNOWN, |v| {
        v.retain(|x| unsafe { IsWindow(Some(hwnd(*x))) }.as_bool());
        v.push(h);
    });
    with(&HELD, |v| v.push(h));
    crate::wins::still(h, true);
    unsafe {
        let style = GetWindowLongPtrW(hwnd(h), GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd(h), GWL_EXSTYLE, style | WS_EX_LAYERED.0 as isize);
    }
    alpha(h, 0);
    // Whatever happens to the style, the window comes.
    util::thread("held", move || {
        std::thread::sleep(LONGEST);
        show(h);
    });
}
/// A picture of the window as it is now, over it. None if nobody sees the window.
fn cover(h: isize) -> Option<Still> {
    unsafe {
        let top = GetAncestor(hwnd(h), GA_ROOT);
        let h = util::id(top);
        if held(h) || !IsWindowVisible(top).as_bool() || crate::wins::away(h) {
            return None;
        }
        let s = Still::take(crate::wins::seen(h)?)?;
        s.cover(h);
        crate::still::settle();
        Some(s)
    }
}
/// It comes into view, softly.
fn show(h: isize) {
    if !with(&HELD, |v| v.iter().position(|x| *x == h).map(|i| v.remove(i)).is_some()) {
        return;
    }
    for i in 1..=8u32 {
        alpha(h, (i * 255 / 8) as u8);
        std::thread::sleep(Duration::from_millis(14));
    }
    unsafe {
        let style = GetWindowLongPtrW(hwnd(h), GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd(h), GWL_EXSTYLE, style & !(WS_EX_LAYERED.0 as isize));
    }
    crate::wins::still(h, false);
}
/// One that a Styled which did not end properly has left unseen comes back.
fn mend() {
    for h in SETTINGS.windows().into_iter().filter(|h| !held(*h)) {
        let mut a = 255;
        unsafe {
            let layered = GetWindowLongPtrW(hwnd(h), GWL_EXSTYLE) & WS_EX_LAYERED.0 as isize != 0;
            if !layered || GetLayeredWindowAttributes(hwnd(h), None, Some(&mut a), None).is_err() || a == 255 {
                continue;
            }
        }
        if crate::wins::window_aumid(hwnd(h)).is_some_and(|i| i.eq_ignore_ascii_case(APP)) && !held(h) {
            with(&HELD, |v| v.push(h));
            show(h);
        }
    }
}
/// A window came up; `class` is what kind it is.
pub fn seen(h: isize, class: &str) {
    let t = &SETTINGS;
    if t.on.load(Relaxed) && t.classes.contains(&class) {
        if class == FRAME {
            hold(h);
        }
        if let Some(to) = t.to.get() {
            let _ = to.send(Word::Seen(h));
        }
    }
}
/// Everything that is open looks like Windows again. Does not wait for it.
pub fn end() {
    SETTINGS.end();
    with(&HELD, |v| v.clone()).into_iter().for_each(show);
}
/// 0.9.28 and 0.9.29 put a style on the File Explorer of Windows too. What they left there goes, and so do its files.
pub fn tidy() {
    let dir = data_dir().join("explorer-style");
    if !dir.is_dir() {
        return;
    }
    util::thread("tidy", move || {
        if running("explorer.exe").into_iter().filter(|p| leave("SmoothExplorerStyleEnd", *p)).count() > 0 {
            std::thread::sleep(Duration::from_secs(3));
        }
        // A library stays loaded until that explorer ends. Then it goes the next time.
        for f in std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()) {
            if f.extension().is_some_and(|e| e == "dll" || e == "txt") {
                let _ = std::fs::remove_file(f);
            }
        }
        let _ = std::fs::remove_dir(&dir);
    });
}
/// Every copy of the library there gives back what it changed. Whether there is one.
fn leave(signal: &str, pid: u32) -> bool {
    each(signal, pid, |e| _ = unsafe { SetEvent(e) }) > 0
}
/// How many copies of the library have been there. They stay loaded, whether they have a style on or not.
fn copies(signal: &str, pid: u32) -> usize {
    each(signal, pid, |_| ())
}
fn each(signal: &str, pid: u32, f: impl Fn(HANDLE)) -> usize {
    let copies = (0..16).map_while(|n| unsafe {
        let e = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(format!(r"Local\{signal}{pid}.{n}"))).ok()?;
        f(e);
        let _ = CloseHandle(e);
        Some(())
    });
    copies.count()
}
/// Whether the process has this library.
fn loaded(pid: u32, lib: &Path) -> bool {
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid) else { return false };
        let mut m = MODULEENTRY32W { dwSize: size_of::<MODULEENTRY32W>() as u32, ..Default::default() };
        let mut more = Module32FirstW(s, &mut m).is_ok();
        let mut found = false;
        while more && !found {
            found = lib.as_os_str().eq_ignore_ascii_case(util::text(&m.szExePath));
            more = Module32NextW(s, &mut m).is_ok();
        }
        let _ = CloseHandle(s);
        found
    }
}

type Init = unsafe extern "system" fn(PCWSTR, u32, PCWSTR, PCWSTR, GUID, PCWSTR) -> HRESULT;

impl Target {
    /// The style from now on, `None` for that of Windows. `lib` is the library that puts it on.
    pub fn set(&'static self, style: Option<String>, lib: &'static [u8]) {
        static FIRST: std::sync::Once = std::sync::Once::new();
        FIRST.call_once(mend);
        if !self.on.swap(style.is_some(), Relaxed) && style.is_none() {
            return;
        }
        let to = self.to.get_or_init(|| {
            let (tx, rx) = channel();
            util::thread(self.name, move || self.work(rx, lib));
            tx
        });
        let _ = to.send(Word::Style(style));
    }
    fn end(&self) {
        // One that was never on has nothing to end, but an earlier Styled may have left something.
        self.on.store(false, Relaxed);
        running(self.program).into_iter().for_each(|p| _ = leave(self.signal, p));
    }

    fn work(&self, rx: Receiver<Word>, lib: &'static [u8]) {
        let mut style: Option<String> = None;
        // Process and thread of the windows that have it.
        let mut done: Vec<(u32, u32)> = vec![];
        // Processes where the library that has the style on is ours.
        let mut ours: Vec<u32> = vec![];
        let mut files: Option<(PathBuf, PathBuf)> = None;
        // Windows to look at, and since when.
        let mut windows: Vec<(isize, Instant)> = vec![];
        loop {
            let mut new = None;
            let mut next = if windows.is_empty() { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { rx.recv_timeout(Duration::from_millis(12)) };
            loop {
                match next {
                    Ok(Word::Seen(h)) if windows.iter().any(|w| w.0 == h) => {}
                    Ok(Word::Seen(h)) => windows.push((h, Instant::now())),
                    Ok(Word::Style(s)) => new = Some(s),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                // While a slider is dragged there is one after another: the last one counts.
                next = rx.recv_timeout(Duration::from_millis(if new.is_some() { 250 } else { 0 }));
            }
            if let Some(s) = new.filter(|s| *s != style) {
                done.clear();
                style = s;
                files = style.as_ref().and_then(|s| self.write(s, lib));
                if style.is_none() {
                    self.end();
                } else {
                    // These are seen already. Hiding them now would be worse than the old look for a moment.
                    let there = self.windows();
                    with(&KNOWN, |v| v.extend(there.iter().filter(|h| !HELD.lock().is_ok_and(|x| x.contains(h)))));
                    windows.extend(there.into_iter().map(|h| (h, Instant::now())));
                }
            }
            let Some((lib, text)) = &files else {
                windows.clear();
                continue;
            };
            windows.retain(|(h, since)| match self.whose(*h, &done) {
                Whose::Ours(who) => {
                    if !done.contains(&who) {
                        let on = On::new(who.0);
                        // The user is looking at it: the look of before stays until the new one is there.
                        let still = cover(*h);
                        if self.enter(who.0, lib, text, ours.contains(&who.0)) {
                            done.push(who);
                            if !ours.contains(&who.0) {
                                ours.push(who.0);
                            }
                            // Only as long as somebody waits for the window.
                            if held(*h) {
                                on.wait(LONGEST);
                            } else if still.is_some() {
                                on.wait(CHANGES);
                            }
                        }
                        if let Some(s) = still {
                            for i in (0..8u32).rev() {
                                s.fade((i * 255 / 8) as u8);
                                std::thread::sleep(Duration::from_millis(14));
                            }
                        }
                    }
                    show(*h);
                    false
                }
                Whose::Nobody => since.elapsed() < EMPTY,
                Whose::Other => {
                    show(*h);
                    false
                }
            });
        }
    }

    /// Where the library and the style are. The library is loaded from there, so it has to be ours to the last byte.
    fn write(&self, style: &str, lib: &[u8]) -> Option<(PathBuf, PathBuf)> {
        let dir = data_dir().join(self.name);
        std::fs::create_dir_all(&dir).ok()?;
        let sum = util::sha256(lib);
        let file = dir.join(format!("{}.dll", sum.get(..16)?));
        if std::fs::read(&file).ok().as_deref() != Some(lib) {
            std::fs::write(&file, lib).ok()?;
        }
        // Those of earlier versions. One that is still in use stays until next time.
        for old in std::fs::read_dir(&dir).ok()?.flatten().map(|e| e.path()) {
            if old != file && old.extension().is_some_and(|e| e == "dll") {
                let _ = std::fs::remove_file(old);
            }
        }
        let text = dir.join("style.txt");
        std::fs::write(&text, style).ok()?;
        Some((file, text))
    }

    /// `done` has its style already.
    fn whose(&self, h: isize, done: &[(u32, u32)]) -> Whose {
        unsafe {
            let mut name = [0u16; 64];
            let n = GetClassNameW(hwnd(h), &mut name) as usize;
            let class = String::from_utf16_lossy(&name[..n]);
            let core = if class == CORE {
                hwnd(h)
            } else if let Ok(c) = FindWindowExW(Some(hwnd(h)), None, &HSTRING::from(CORE), None) {
                c
            } else if let Some(c) = held(h).then(|| self.alone(done)).flatten() {
                c
            } else {
                return if n > 0 && !IsIconic(hwnd(h)).as_bool() { Whose::Nobody } else { Whose::Other };
            };
            let mut pid = 0;
            let thread = GetWindowThreadProcessId(core, Some(&mut pid));
            let path = process_path(pid).filter(|_| thread != 0).unwrap_or_default();
            if self.is(&path) { Whose::Ours((pid, thread)) } else { Whose::Other }
        }
    }
    /// What the app draws in stands by itself at first, and only later in its frame. The style that comes now is there
    /// before anything is drawn. One that has its style is of a window from before.
    fn alone(&self, done: &[(u32, u32)]) -> Option<HWND> {
        let (class, mut last) = (HSTRING::from(CORE), None);
        unsafe {
            while let Ok(c) = FindWindowExW(None, last, &class, None) {
                let mut pid = 0;
                let thread = GetWindowThreadProcessId(c, Some(&mut pid));
                if !done.contains(&(pid, thread)) && process_path(pid).is_some_and(|p| self.is(&p)) {
                    return Some(c);
                }
                last = Some(c);
            }
        }
        None
    }
    fn is(&self, path: &str) -> bool {
        Path::new(path).file_name().is_some_and(|n| n.eq_ignore_ascii_case(self.program))
    }
    /// Windows that can be seen now. Apps sleep behind the others, and are seen when they come up.
    fn windows(&self) -> Vec<isize> {
        unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
            unsafe {
                let mut name = [0u16; 64];
                let n = GetClassNameW(h, &mut name) as usize;
                let class = String::from_utf16_lossy(&name[..n]);
                let (want, v) = &mut *(l.0 as *mut (&str, Vec<isize>));
                if class == *want && IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() {
                    v.push(h.0 as isize);
                }
                true.into()
            }
        }
        let mut v: (&str, Vec<isize>) = (self.classes[0], vec![]);
        unsafe {
            let _ = EnumWindows(Some(add), LPARAM(&mut v as *mut _ as isize));
        }
        v.1
    }
    /// Has the process load the library. Its interface may only just be starting. `ours`: it was us before, too.
    fn enter(&self, pid: u32, lib: &Path, style: &Path, ours: bool) -> bool {
        // One from before: of another version, or of this program under its old name.
        let before = leave("SmoothSettingsStyleEnd", pid);
        // This very library changes from one style to the next by itself. In between nobody sees that of Windows.
        let again = !before && (ours || copies(self.signal, pid) == 1) && loaded(pid, lib);
        if !again && (leave(self.signal, pid) || before) {
            std::thread::sleep(Duration::from_millis(300));
        }
        self.connect(pid, lib, style)
    }
    fn connect(&self, pid: u32, lib: &Path, style: &Path) -> bool {
        let (lib, style) = (HSTRING::from(lib.as_os_str()), HSTRING::from(style.as_os_str()));
        unsafe {
            let mut init: Option<Init> = None;
            for _ in 0..500 {
                init = init.or_else(way);
                // Others who look into the app take the first ones.
                for n in 1..=16 {
                    let Some(init) = init else { break };
                    let name = HSTRING::from(format!("{}{n}", self.door));
                    let r = init(PCWSTR(name.as_ptr()), pid, w!(""), PCWSTR(lib.as_ptr()), self.tap, PCWSTR(style.as_ptr()));
                    if r.is_ok() {
                        return true;
                    }
                    if r != ERROR_NOT_FOUND.to_hresult() {
                        break;
                    }
                }
                if !self.on.load(Relaxed) || process_path(pid).is_none() {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(8));
            }
        }
        false
    }
}
/// What the library says when everything it found has its style.
struct On(Option<HANDLE>);
impl On {
    fn new(pid: u32) -> On {
        On(unsafe { CreateEventW(None, false, false, &HSTRING::from(format!(r"Local\StyledSettingsStyleOn{pid}"))) }.ok())
    }
    fn wait(&self, most: Duration) {
        if let Some(e) = self.0 {
            unsafe { WaitForSingleObject(e, most.as_millis() as u32) };
        }
    }
}
impl Drop for On {
    fn drop(&mut self) {
        if let Some(e) = self.0 {
            unsafe {
                let _ = CloseHandle(e);
            }
        }
    }
}
/// The function that lets us in.
fn way() -> Option<Init> {
    unsafe {
        // It stays loaded: threads of its own may be left in it.
        let lib = LoadLibraryExW(w!("Windows.UI.Xaml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32);
        GetProcAddress(lib.ok()?, s!("InitializeXamlDiagnosticsEx")).map(|f| std::mem::transmute(f))
    }
}

enum Whose {
    /// Its process and thread.
    Ours((u32, u32)),
    /// A frame gets its app only a moment later.
    Nobody,
    Other,
}
fn running(program: &str) -> Vec<u32> {
    let mut v = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut p).is_ok();
        while more {
            if util::text(&p.szExeFile).eq_ignore_ascii_case(program) {
                v.push(p.th32ProcessID);
            }
            more = Process32NextW(s, &mut p).is_ok();
        }
        let _ = CloseHandle(s);
    }
    v
}
