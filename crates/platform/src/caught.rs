//! A window of Windows' explorer that another program has opened: what it shows, so that ours can show it instead.
use crate::folder::BIN;
use crate::util::{hwnd, take};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Whether they are to be caught.
pub static CATCH: AtomicBool = AtomicBool::new(false);
/// The same for the window to run something.
pub static RUN: AtomicBool = AtomicBool::new(false);
/// Those that show something only Windows can show. They stay.
static LEFT: Mutex<Vec<isize>> = Mutex::new(vec![]);
/// Those that were left to Windows, and since when.
static STAY: Mutex<Vec<(isize, Instant)>> = Mutex::new(vec![]);
/// Those nobody can see at the moment.
static HELD: Mutex<Vec<isize>> = Mutex::new(vec![]);
fn with<R>(v: &Mutex<Vec<isize>>, f: impl FnOnce(&mut Vec<isize>) -> R) -> R {
    f(&mut v.lock().unwrap_or_else(|e| e.into_inner()))
}
/// It is there, but not for the user.
pub fn held(h: isize) -> bool {
    with(&HELD, |v| v.contains(&h))
}
/// It was left to Windows, was closed, and is shown again. Windows keeps such windows, and then shows something else in them.
fn back(h: isize) -> bool {
    let mut v = STAY.lock().unwrap_or_else(|e| e.into_inner());
    // Shown several times at once, it is still the same.
    let again = v.iter().any(|x| x.0 == h && x.1.elapsed() > Duration::from_secs(1));
    if again {
        v.retain(|x| x.0 != h);
    }
    again
}
fn visible(h: isize) -> bool {
    unsafe { IsWindowVisible(hwnd(h)) }.as_bool()
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shown {
    /// Where the explorer begins.
    Home,
    Folder(String),
    /// A folder with this in it chosen.
    Chosen(String),
}

/// Keep it from being seen while it is not known what it shows, or let it be seen again.
fn seen(h: isize, on: bool) {
    with(&HELD, |v| {
        v.retain(|x| *x != h);
        if !on {
            v.push(h);
        }
    });
    // No fading in or out either.
    crate::wins::still(h, !on);
    unsafe {
        let h = hwnd(h);
        let style = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let layered = WS_EX_LAYERED.0 as isize;
        if on {
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
            SetWindowLongPtrW(h, GWL_EXSTYLE, style & !layered);
        } else {
            SetWindowLongPtrW(h, GWL_EXSTYLE, style | layered);
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA);
        }
    }
}
/// Windows is about to show a window of its explorer. Once it is on the screen it is too late to hide it: that flickers.
pub fn early(h: isize) {
    if visible(h) || held(h) || with(&LEFT, |v| v.contains(&h)) {
        return;
    }
    seen(h, false);
    crate::util::thread("early", move || {
        std::thread::sleep(Duration::from_secs(3));
        // It is kept for later. Nobody may be there then to let it be seen.
        if held(h) && !visible(h) && !with(&LEFT, |v| v.contains(&h)) {
            seen(h, true);
        }
    });
}
/// It is shown, and not to be caught after all.
pub fn let_go(h: isize) {
    if held(h) && !with(&LEFT, |v| v.contains(&h)) {
        seen(h, true);
    }
}
/// A new window of Windows' explorer: hidden from now on, if it is to be caught.
pub fn take_hold(h: isize) -> bool {
    let again = back(h);
    let mut left = LEFT.lock().unwrap_or_else(|e| e.into_inner());
    left.retain(|x| unsafe { IsWindow(Some(hwnd(*x))) }.as_bool());
    if again {
        left.retain(|x| *x != h);
    }
    if left.contains(&h) {
        return false;
    }
    // Shown once more while it is looked at, it must not be taken twice.
    left.push(h);
    seen(h, false);
    true
}
/// It stays as it is.
pub fn leave(h: isize) {
    let mut v = STAY.lock().unwrap_or_else(|e| e.into_inner());
    v.retain(|x| x.0 != h && unsafe { IsWindow(Some(hwnd(x.0))) }.as_bool());
    v.push((h, Instant::now()));
    drop(v);
    seen(h, true);
    unsafe {
        let _ = SetForegroundWindow(hwnd(h));
    }
}
pub fn close(h: isize) {
    unsafe {
        let _ = PostMessageW(Some(hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0));
        let until = |most: u64, done: &dyn Fn() -> bool| {
            let since = Instant::now();
            while !done() && since.elapsed() < Duration::from_millis(most) {
                std::thread::sleep(Duration::from_millis(20));
            }
            done()
        };
        let gone = || !IsWindow(Some(hwnd(h))).as_bool();
        if !until(10_000, &|| gone() || !visible(h)) {
            // It does not want to go. Perhaps it asks something.
            return leave(h);
        }
        // Windows may only hide it, to show it again another time. Then it must be a new one, and one that is seen.
        // But not at once: it goes in several steps, and would flicker.
        with(&LEFT, |v| v.retain(|x| *x != h));
        until(1500, &|| gone() || visible(h));
        if gone() {
            with(&HELD, |v| v.retain(|x| *x != h));
        } else if !visible(h) {
            seen(h, true);
        }
    }
}

/// What was asked in it is answered, or it has to ask by itself after all.
pub fn asked(h: isize) {
    if unsafe { IsWindow(Some(hwnd(h))) }.as_bool() && visible(h) {
        return leave(h);
    }
    with(&HELD, |v| v.retain(|x| *x != h));
    with(&LEFT, |v| v.retain(|x| *x != h));
}

fn browser(h: isize) -> Result<IShellBrowser> {
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        for i in 0..all.Count()? {
            let one = || -> Result<IShellBrowser> { all.Item(&VARIANT::from(i))?.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser) };
            let Ok(b) = one() else { continue };
            if b.GetWindow().is_ok_and(|w| GetAncestor(w, GA_ROOT) == hwnd(h)) {
                return Ok(b);
            }
        }
        Err(E_FAIL.into())
    }
}
/// What a name of Windows for a place is to us.
fn place(name: &str) -> Option<Shown> {
    // This PC, and the page the explorer begins with.
    const HOMES: [&str; 3] = ["::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}", "::{679F85CB-0220-4080-B29B-5540CC05AAB6}"];
    let name = name.strip_prefix("shell:").unwrap_or(name);
    if HOMES.iter().any(|h| h.eq_ignore_ascii_case(name)) {
        return Some(Shown::Home);
    }
    if name.eq_ignore_ascii_case(BIN) {
        return Some(Shown::Folder(BIN.into()));
    }
    // Archives are files, and only Windows opens them like folders. Of what only the shell knows, phones are ours; they have the name of a device.
    (std::path::Path::new(name).is_dir() || crate::drives::is_shell(name) && name.contains(r"\\?\")).then(|| Shown::Folder(name.into()))
}
/// The folder of a view.
fn item_of(v: &IShellView) -> Result<IShellItem> {
    unsafe {
        let v = v.cast::<IFolderView>()?;
        if let Ok(i) = v.GetFolder::<IShellItem>() {
            return Ok(i);
        }
        let p = v.GetFolder::<IPersistFolder2>()?.GetCurFolder()?;
        let i = SHCreateItemFromIDList(p);
        CoTaskMemFree(Some(p as _));
        i
    }
}
/// A library is several folders as one. We show the one where new files go.
fn library(i: &IShellItem) -> Option<String> {
    unsafe {
        let l: IShellLibrary = CoCreateInstance(&ShellLibrary, None, CLSCTX_INPROC_SERVER).ok()?;
        l.LoadLibraryFromItem(i, STGM_READ.0).ok()?;
        l.GetDefaultSaveFolder::<IShellItem>(DSFT_DETECT).ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok().map(take)
    }
}
/// What it shows. `None` for what we have no window for. Takes until Windows knows it itself, on a thread that may show windows.
pub fn look(h: isize) -> Option<Shown> {
    let since = Instant::now();
    let nap = || std::thread::sleep(Duration::from_millis(12));
    let (view, item, name) = loop {
        let one = || -> Result<_> {
            let v = unsafe { browser(h)?.QueryActiveShellView() }?;
            let i = item_of(&v)?;
            let n = unsafe { i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING) }.map(take)?;
            Ok((v, i, n))
        };
        if let Ok(v) = one() {
            break v;
        }
        // While the computer is busy it takes longer than one would think.
        if since.elapsed() > Duration::from_secs(8) || !unsafe { IsWindow(Some(hwnd(h))) }.as_bool() {
            return None;
        }
        nap();
    };
    let at = place(&name).or_else(|| library(&item).and_then(|p| place(&p)))?;
    let Shown::Folder(folder) = &at else { return Some(at) };
    // Whoever wants to show a file chooses it a moment later.
    let v: IFolderView2 = view.cast().ok()?;
    let until = Instant::now() + CHOSEN;
    loop {
        let one = unsafe { v.GetSelection(false).and_then(|s| s.GetItemAt(0)).and_then(|i| i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)) };
        if let Ok(p) = one.map(take) {
            if crate::folder::parent(&p).is_some_and(|d| crate::folder::same(&d, folder)) {
                return Some(Shown::Chosen(p));
            }
        }
        if Instant::now() > until {
            return Some(at);
        }
        nap();
    }
}
const CHOSEN: Duration = Duration::from_millis(260);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn places_are_known() {
        assert_eq!(place("::{20d04fe0-3aea-1069-a2d8-08002b30309d}"), Some(Shown::Home));
        assert_eq!(place(BIN), Some(Shown::Folder(BIN.into())));
        assert_eq!(place(r"C:\Windows"), Some(Shown::Folder(r"C:\Windows".into())));
        // The Control Panel and its pages stay with Windows. So does a file.
        assert_eq!(place("::{26EE0668-A00A-44D7-9371-BEB064C98683}"), None);
        assert_eq!(place("::{21EC2020-3AEA-1069-A2DD-08002B30309D}"), None);
        assert_eq!(place(r"::{26EE0668-A00A-44D7-9371-BEB064C98683}\0\::{7B81BE6A-CE2B-4676-A29E-EB907A5126C5}"), None);
        assert!(place(r"::{20D04FE0-3AEA-1069-A2D8-08002B30309D}\\\?\usb#vid_04e8").is_some());
        assert_eq!(place(r"C:\Windows\explorer.exe"), None);
    }
    #[test]
    fn one_that_was_left_is_new_when_it_comes_back() {
        let ago = |s| Instant::now().checked_sub(Duration::from_secs(s)).unwrap();
        STAY.lock().unwrap().extend([(-5, ago(3)), (-6, ago(0))]);
        assert_eq!([back(-5), back(-5), back(-6), back(-7)], [true, false, false, false]);
    }
    /// What the window whose number is in `STYLED_LOOK` shows.
    #[test]
    #[ignore]
    fn what_a_window_shows() {
        let Some(h) = std::env::var("STYLED_LOOK").ok().and_then(|v| v.parse().ok()) else { return };
        let s = std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            look(h)
        });
        println!("shows {:?}", s.join().unwrap().map(|s| format!("{s:?}").rsplit('\\').next().map(String::from)));
    }
    /// Opens windows of Windows' explorer and says how long it takes to know what they show.
    #[test]
    #[ignore]
    fn what_windows_opens_is_known() {
        std::thread::spawn(|| unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let all = || {
                let (mut v, mut after) = (vec![], None);
                while let Ok(w) = FindWindowExW(None, after, w!("CabinetWClass"), None) {
                    v.push(w.0 as isize);
                    after = Some(w);
                }
                v
            };
            for (args, want) in [
                (r#""C:\Windows\Web""#, Shown::Folder(r"C:\Windows\Web".into())),
                (r#"/select,"C:\Windows\regedit.exe""#, Shown::Chosen(r"C:\Windows\regedit.exe".into())),
                (r#"/select,"C:\Windows\Web""#, Shown::Chosen(r"C:\Windows\Web".into())),
                ("", Shown::Home),
                ("shell:VideosLibrary", crate::folder::known_folder(&FOLDERID_Videos).map(Shown::Folder).unwrap()),
            ] {
                let before = all();
                let since = Instant::now();
                crate::util::run("explorer.exe", args, false);
                let h = loop {
                    if let Some(h) = all().into_iter().find(|h| !before.contains(h)) {
                        break h;
                    }
                    assert!(since.elapsed().as_secs() < 8);
                    std::thread::sleep(Duration::from_millis(5));
                };
                let made = since.elapsed();
                assert!(take_hold(h) && !take_hold(h));
                let s = look(h);
                println!("{args}: window after {made:?}, known after {:?}: {s:?}", since.elapsed());
                close(h);
                assert_eq!(s, Some(want));
            }
        })
        .join()
        .unwrap();
    }
}
