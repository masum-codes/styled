//! What is typed to be started, as in the Run window of Windows: how it is read, what was typed before, and that window itself,
//! so that ours can take its place.
use crate::util::{hwnd, reg_set_text, reg_text, reg_u32};
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

// Of its parts, the same since Windows 95.
const TEXT: i32 = 12298;
const BROWSE: i32 = 12288;

fn class(h: HWND) -> String {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
/// Whether it is that window, and the one of the desktop. Other programs show the same with more in it, such as the Task Manager.
pub fn is(h: isize) -> bool {
    let h = hwnd(h);
    let of = |h| {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        pid
    };
    let part = |id| unsafe { GetDlgItem(Some(h), id) }.ok().map(class);
    class(h) == "#32770" && part(TEXT).is_some_and(|c| c.starts_with("ComboBox")) && part(BROWSE).is_some_and(|c| c == "Button") && of(h) == of(unsafe { GetShellWindow() })
}

fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default()
}
fn expanded(s: &str) -> String {
    let s = HSTRING::from(s);
    let mut b = vec![0u16; 4096];
    let n = unsafe { ExpandEnvironmentStringsW(&s, Some(&mut b)) } as usize;
    if n == 0 || n > b.len() { s.to_string_lossy() } else { String::from_utf16_lossy(&b[..n - 1]) }
}
/// The program, or whatever else it is, and what is to be passed on to it.
fn parts(line: &str, there: &dyn Fn(&str) -> bool) -> (String, String) {
    let line = line.trim();
    let two = |a: &str, b: &str| (a.trim().to_string(), b.trim().to_string());
    if let Some((a, b)) = line.strip_prefix('"').and_then(|l| l.split_once('"')) {
        return two(a, b);
    }
    let first = line.split(' ').next().unwrap_or("");
    if first.starts_with("www.") {
        return two(&format!("http://{line}"), "");
    }
    // An address, or something of Windows as `shell:startup`; a drive has one letter.
    if first.find(':').is_some_and(|i| i > 1) || there(line) {
        return two(line, "");
    }
    // Names with spaces are often typed without quotes.
    let deep = first.contains('\\');
    let cut = line.match_indices(' ').map(|(i, _)| i).find(|i| deep && (there(&line[..*i]) || there(&format!("{}.exe", &line[..*i]))));
    let cut = cut.unwrap_or(first.len());
    two(&line[..cut], &line[cut..])
}
pub fn read(line: &str) -> (String, String) {
    parts(&expanded(line), &|p| Path::new(p).is_absolute() && Path::new(p).exists())
}
/// Starts it. `false`: the user did not want to after all. Else what Windows says, 0 for the text means that it is not there.
pub fn start(target: &str, args: &str, admin: bool) -> std::result::Result<bool, Option<String>> {
    let go = |target: &str| -> Result<()> {
        let (file, args, dir) = (HSTRING::from(target), HSTRING::from(args), HSTRING::from(home().as_path()));
        let mut i = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
            lpVerb: if admin { w!("runas") } else { PCWSTR::null() },
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(args.as_ptr()),
            lpDirectory: PCWSTR(dir.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        unsafe { ShellExecuteExW(&mut i) }
    };
    let gone = [ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_INVALID_NAME].map(HRESULT::from);
    let mut r = go(target);
    if r.as_ref().is_err_and(|e| gone.contains(&e.code())) {
        // A folder of the user by its name alone, or `..`.
        let p = home().join(target);
        if args.is_empty() && p.exists() {
            r = go(&p.to_string_lossy());
        }
    }
    match r {
        Ok(()) => Ok(true),
        Err(e) if e.code() == HRESULT::from(ERROR_CANCELLED) => Ok(false),
        Err(e) if gone.contains(&e.code()) => Err(None),
        Err(e) => Err(Some(e.message())),
    }
}

// What was typed before. It is the list of Windows, so that both know the same.
const LIST: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\RunMRU";
const ORDER: &str = "MRUList";
fn known() -> Vec<(char, String)> {
    let order = reg_text(HKEY_CURRENT_USER, LIST, ORDER).unwrap_or_default();
    order.chars().filter_map(|c| reg_text(HKEY_CURRENT_USER, LIST, &c.to_string()).map(|t| (c, t.strip_suffix("\\1").unwrap_or(&t).to_string()))).filter(|x| !x.1.is_empty()).collect()
}
/// The newest first.
pub fn before() -> Vec<String> {
    known().into_iter().map(|x| x.1).collect()
}
/// Under which letter it goes, and all of them in their new order.
fn place(known: &[(char, String)], line: &str) -> (char, String) {
    let same = known.iter().find(|x| x.1.eq_ignore_ascii_case(line)).map(|x| x.0);
    let free = || ('a'..='z').find(|c| !known.iter().any(|x| x.0 == *c));
    let c = same.or_else(free).or(known.last().map(|x| x.0)).unwrap_or('a');
    (c, std::iter::once(c).chain(known.iter().map(|x| x.0).filter(|x| *x != c)).collect())
}
pub fn remember(line: &str) {
    // Whoever does not want Windows to remember what was started does not want it from us.
    if reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackProgs") == Some(0) {
        return;
    }
    let (c, order) = place(&known(), line);
    let _ = reg_set_text(HKEY_CURRENT_USER, LIST, &c.to_string(), &format!("{line}\\1")).and_then(|_| reg_set_text(HKEY_CURRENT_USER, LIST, ORDER, &order));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_line_is_a_program_and_the_rest() {
        let there = |p: &str| [r"C:\Program Files\A b\c.exe", r"C:\My notes.txt", r"C:\Program Files"].contains(&p);
        let of = |l: &str| parts(l, &there);
        let two = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(of("  notepad  "), two("notepad", ""));
        assert_eq!(of("ping -n 1 localhost"), two("ping", "-n 1 localhost"));
        assert_eq!(of(r#""C:\a b\c.exe" /x "y z""#), two(r"C:\a b\c.exe", r#"/x "y z""#));
        assert_eq!(of(r"C:\Program Files\A b\c.exe /x"), two(r"C:\Program Files\A b\c.exe", "/x"));
        assert_eq!(of(r"C:\Program Files\A b\c /x"), two(r"C:\Program Files\A b\c", "/x"));
        assert_eq!(of(r"C:\My notes.txt"), two(r"C:\My notes.txt", ""));
        assert_eq!(of("https://example.com/a b"), two("https://example.com/a b", ""));
        assert_eq!(of("shell:startup"), two("shell:startup", ""));
        assert_eq!(of("www.example.com"), two("http://www.example.com", ""));
        assert_eq!(of(r"\\server\share"), two(r"\\server\share", ""));
        assert_eq!(expanded("%SystemRoot%").to_lowercase(), std::env::var("SystemRoot").unwrap().to_lowercase());
    }
    #[test]
    fn the_newest_comes_first() {
        let v = |s: &str| s.chars().map(|c| (c, format!("cmd {c}"))).collect::<Vec<_>>();
        assert_eq!(place(&[], "x"), ('a', "a".into()));
        assert_eq!(place(&v("ba"), "x"), ('c', "cba".into()));
        assert_eq!(place(&v("cba"), "CMD a"), ('a', "acb".into()));
        let all: String = ('a'..='z').collect();
        assert_eq!(place(&v(&all), "x"), ('z', format!("z{}", &all[..25])));
    }
    #[test]
    fn what_is_not_there_is_said() {
        assert_eq!(start("styled-has-no-such-program", "", false), Err(None));
    }
}
