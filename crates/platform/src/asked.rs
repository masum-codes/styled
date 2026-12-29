//! The window of Windows in which a program lets the user choose a file: what it asks for, so that ours can ask instead, and
//! the answer. It is told through its own field for the name, from outside. Nothing goes into the other program.
use crate::util::hwnd;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ask {
    /// The folder it begins in, if it is one with a path.
    pub at: Option<String>,
    /// What the names have to end with, as `jpg`. Nothing: any file.
    pub kinds: Vec<String>,
    /// Several at once.
    pub many: bool,
}

// Of its parts, the same since Windows Vista.
const NAME: i32 = 1148;
const KIND: i32 = 1136;
const TAKE: i32 = 1;
const CANCEL: i32 = 2;

fn part(h: HWND, id: i32) -> Option<HWND> {
    unsafe { GetDlgItem(Some(h), id) }.ok().filter(|h| !h.is_invalid())
}
fn class(h: HWND) -> String {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
fn seen(h: HWND) -> bool {
    // It is itself hidden from the user, so what it says of its parts counts.
    unsafe { GetWindowLongW(h, GWL_STYLE) as u32 & WS_VISIBLE.0 != 0 }
}
/// One that does not answer must not hold us up.
fn send(h: HWND, m: u32, w: usize, l: isize) -> Option<usize> {
    let mut r = 0;
    let ok = unsafe { SendMessageTimeoutW(h, m, WPARAM(w), LPARAM(l), SMTO_ABORTIFHUNG, 1500, Some(&mut r)) };
    (ok.0 != 0).then_some(r)
}
fn text(h: HWND) -> String {
    let mut b = [0u16; 1024];
    let n = send(h, WM_GETTEXT, b.len(), b.as_mut_ptr() as isize).unwrap_or(0).min(b.len());
    String::from_utf16_lossy(&b[..n])
}
fn below(h: HWND) -> Vec<HWND> {
    unsafe extern "system" fn one(h: HWND, l: LPARAM) -> BOOL {
        (*(l.0 as *mut Vec<HWND>)).push(h);
        true.into()
    }
    let mut v: Vec<HWND> = vec![];
    unsafe {
        let _ = EnumChildWindows(Some(h), Some(one), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

/// Whether it is such a window. Those to save something and those for folders have other fields; every message is a `#32770` too.
pub fn is(h: isize) -> bool {
    let h = hwnd(h);
    class(h) == "#32770" && part(h, NAME).is_some() && part(h, TAKE).is_some() && unsafe { FindWindowExW(Some(h), None, w!("DUIViewWndClassName"), None) }.is_ok()
}
/// From `Pictures (*.jpg;*.png)`. Nothing for any file, and for what is no plain ending.
fn kinds(text: &str) -> Vec<String> {
    let Some((_, list)) = text.trim_end_matches([')', ' ']).rsplit_once('(') else { return vec![] };
    let all: Vec<_> = list.split([';', ',']).map(str::trim).filter(|k| !k.is_empty()).collect();
    let ends: Vec<String> = all.iter().filter_map(|k| k.strip_prefix("*.")).filter(|k| !k.is_empty() && !k.contains(['*', '?'])).map(str::to_lowercase).collect();
    if ends.len() == all.len() { ends } else { vec![] }
}
/// From `Address: C:\Users`, in whatever language.
fn folder(text: &str) -> Option<String> {
    let at = text.find(":\\").and_then(|i| i.checked_sub(1)).or_else(|| text.find("\\\\"))?;
    let p = text.get(at..)?.trim();
    std::path::Path::new(p).is_dir().then(|| p.to_string())
}
/// Whether several can be chosen. Only its list knows.
fn many(list: HWND) -> Option<bool> {
    unsafe {
        let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let is_list = a.CreatePropertyCondition(UIA_ControlTypePropertyId, &windows::Win32::System::Variant::VARIANT::from(UIA_ListControlTypeId.0)).ok()?;
        let l = a.ElementFromHandle(list).ok()?.FindFirst(TreeScope_Subtree, &is_list).ok()?;
        Some(l.GetCurrentPatternAs::<IUIAutomationSelectionPattern>(UIA_SelectionPatternId).ok()?.CurrentCanSelectMultiple().ok()?.as_bool())
    }
}
/// What it asks for. `None` for one with things of its own in it, which only it can ask. For a thread with COM.
pub fn look(h: isize) -> Option<Ask> {
    let (h, since) = (hwnd(h), Instant::now());
    // It is built in several steps.
    let (all, list) = loop {
        let all = below(h);
        let list = all.iter().copied().find(|c| class(*c) == "SHELLDLL_DefView");
        let place = all.iter().any(|c| class(*c) == "Breadcrumb Parent");
        match list {
            Some(l) if place => break (all, l),
            _ if since.elapsed() > Duration::from_secs(4) || !unsafe { IsWindow(Some(h)) }.as_bool() => return None,
            _ => std::thread::sleep(Duration::from_millis(15)),
        }
    };
    // A question more than usual, like the one for an encoding.
    let own = |c: &&HWND| {
        let (id, up) = (unsafe { GetDlgCtrlID(**c) }, unsafe { GetParent(**c) }.map(class).unwrap_or_default());
        let k = class(**c);
        seen(**c) && (up == "FloatNotifySink" || up == "#32770" && matches!(k.as_str(), "Button" | "Edit" | "ComboBox" | "ComboBoxEx32" | "#32770") && ![NAME, KIND, TAKE, CANCEL].contains(&id))
    };
    if all.iter().any(|c| own(&c)) {
        return None;
    }
    // One of a program with more rights does not listen to us.
    send(part(h, NAME)?, WM_NULL, 0, 0)?;
    let at = loop {
        let at = all.iter().filter(|c| class(**c) == "ToolbarWindow32").find_map(|c| folder(&text(*c)));
        if at.is_some() || since.elapsed() > Duration::from_millis(900) {
            break at;
        }
        std::thread::sleep(Duration::from_millis(30));
    };
    Some(Ask { at, kinds: part(h, KIND).map(|k| kinds(&text(k))).unwrap_or_default(), many: many(list).unwrap_or(false) })
}

fn gone(h: HWND, most: u64) -> bool {
    let since = Instant::now();
    loop {
        if !unsafe { IsWindow(Some(h)) }.as_bool() || !seen(h) {
            return true;
        }
        if since.elapsed() > Duration::from_millis(most) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
/// These are the files; none: it was called off. Whether it was content with that.
pub fn answer(h: isize, files: &[String]) -> bool {
    let h = hwnd(h);
    let press = |id: i32| unsafe { PostMessageW(Some(h), WM_COMMAND, WPARAM(id as usize), LPARAM(0)) }.is_ok();
    if files.is_empty() {
        return press(CANCEL) && gone(h, 3000);
    }
    let field = below(h).into_iter().find(|c| class(*c) == "Edit" && unsafe { GetDlgCtrlID(*c) } == NAME);
    let Some(field) = field else { return false };
    let said = match files {
        [f] => f.clone(),
        v => v.iter().map(|f| format!("\"{f}\"")).collect::<Vec<_>>().join(" "),
    };
    let said = HSTRING::from(said);
    send(field, WM_SETTEXT, 0, said.as_ptr() as isize).is_some() && press(TAKE) && gone(h, 5000)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_a_program_asks_for() {
        assert_eq!(kinds("Pictures (*.jpg;*.PNG)"), ["jpg", "png"]);
        assert_eq!(kinds("Archives (old) (*.tar.gz, *.zip)"), ["tar.gz", "zip"]);
        for any in ["All files (*.*)", "Everything", "", "Mixed (*.jpg;*.*)", "Logs (log*.txt)", "Odd ("] {
            assert!(kinds(any).is_empty(), "{any}");
        }
    }
    #[test]
    fn where_it_begins() {
        let t = std::env::temp_dir().to_string_lossy().trim_end_matches('\\').to_string();
        assert_eq!(folder(&format!("Address: {t}")).as_deref(), Some(t.as_str()));
        assert_eq!((folder("Adres: Obrazy"), folder(":\\"), folder("Address: Q:\\not there")), (None, None, None));
    }
    #[test]
    fn a_message_is_no_question_for_a_file() {
        assert!(!is(0) && look(0).is_none());
    }
}
