//! The pop-up that Windows shows for a new notification. While the island tells of them it is cut down to nothing:
//! it is not to be seen and lets clicks through, yet it is there, and so are its buttons, which answer calls.
use crate::util::{file_stem, id, process_path, text};
use crate::wins;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};
use windows::Win32::UI::WindowsAndMessaging::*;

/// What Windows calls the window. In other languages the pop-up stays in sight.
const TITLES: [&str; 8] = ["New notification", "Nowe powiadomienie", "Neue Benachrichtigung", "Nueva notificaci\u{f3}n", "Nouvelle notification", "Nova notifica\u{e7}\u{e3}o", "Nuova notifica", "\u{41d}\u{43e}\u{432}\u{43e}\u{435} \u{443}\u{432}\u{435}\u{434}\u{43e}\u{43c}\u{43b}\u{435}\u{43d}\u{438}\u{435}"];

static HIDE: AtomicBool = AtomicBool::new(false);
/// Those that were cut.
static CUT: Mutex<Vec<isize>> = Mutex::new(vec![]);

fn is_one(h: HWND) -> bool {
    let mut b = [0u16; 128];
    let n = unsafe { GetWindowTextW(h, &mut b) };
    n > 0 && TITLES.contains(&text(&b).as_str()) && process_path(wins::pid(h)).is_some_and(|p| file_stem(&p).eq_ignore_ascii_case("ShellExperienceHost"))
}
fn all() -> Vec<HWND> {
    let (mut out, mut after) = (vec![], None);
    while let Ok(h) = unsafe { FindWindowExW(None, after, w!("Windows.UI.Core.CoreWindow"), None) } {
        if is_one(h) {
            out.push(h);
        }
        after = Some(h);
    }
    out
}
fn cut(h: HWND) {
    let mut done = CUT.lock().unwrap_or_else(|e| e.into_inner());
    // Windows owns the region from here on.
    if !done.contains(&id(h)) && unsafe { SetWindowRgn(h, Some(CreateRectRgn(0, 0, 0, 0)), true) } != 0 {
        done.push(id(h));
    }
}
/// Keep it out of sight, or no longer.
pub fn hide(on: bool) {
    if on {
        HIDE.store(true, Relaxed);
        // There is one for good, so it is seldom looked for.
        if !CUT.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|h| wins::exists(*h)) {
            all().into_iter().for_each(cut);
        }
    } else if HIDE.swap(false, Relaxed) {
        restore();
    }
}
/// A window was shown: Windows makes a new one after its interface was started again.
pub fn shown(h: HWND) {
    if HIDE.load(Relaxed) && is_one(h) {
        cut(h);
    }
}
/// Give it back, from any process, unless this one still wants it out of sight.
pub fn restore() {
    if HIDE.load(Relaxed) {
        return;
    }
    let mut done = CUT.lock().unwrap_or_else(|e| e.into_inner());
    done.clear();
    for h in all() {
        unsafe { SetWindowRgn(h, None, true) };
    }
}
