//! The bar with layouts that Windows shows for a window dragged to the top. It would lie on ours, so it is hidden while
//! ours is wanted. Windows has a setting for it, but looks at that only when it starts. For the next drag it brings the
//! bar back by itself, so there is nothing to undo.
use crate::util::process_path;
use windows::core::w;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::UI::WindowsAndMessaging::*;

/// The one at the top of a screen: as wide as the screen, but not as high. It comes out where windows may begin, which is
/// further down when a bar keeps the top for itself.
fn is_bar(r: (i32, i32, i32, i32), screen: (i32, i32, i32, i32)) -> bool {
    let near = |a: i32, b: i32| (a - b).abs() <= 2;
    near(r.0, screen.0) && (-2..=screen.3 / 8).contains(&(r.1 - screen.1)) && near(r.2, screen.2) && r.3 > 0 && r.3 < screen.3 * 3 / 4
}
/// `screen`: left, top, width and height in pixels.
pub fn hide(screen: (i32, i32, i32, i32)) {
    let mut last: Option<HWND> = None;
    // The list may change meanwhile, so it is not followed for ever.
    for _ in 0..64 {
        let Ok(h) = (unsafe { FindWindowExW(None, last, w!("XamlExplorerHostIslandWindow"), None) }) else { return };
        last = Some(h);
        unsafe {
            let (mut r, mut cloaked) = (RECT::default(), 0u32);
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
            if cloaked != 0 || !IsWindowVisible(h).as_bool() || GetWindowRect(h, &mut r).is_err() || !is_bar((r.left, r.top, r.right - r.left, r.bottom - r.top), screen) {
                continue;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if process_path(pid).is_some_and(|p| p.to_lowercase().ends_with(r"\explorer.exe")) {
                let _ = ShowWindowAsync(h, SW_HIDE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_bar_at_the_top() {
        let s = (1920, -100, 2560, 1440);
        assert!(is_bar((1920, -100, 2560, 480), s));
        assert!(is_bar((1920, -68, 2560, 480), s), "below a bar at the top");
        // The task view fills the screen; others are elsewhere, or not as wide.
        for r in [(1920, -100, 2560, 1440), (0, 0, 1920, 360), (2400, -100, 900, 480), (1920, 800, 2560, 360), (1920, -100, 2560, 0)] {
            assert!(!is_bar(r, s), "{r:?}");
        }
    }
}