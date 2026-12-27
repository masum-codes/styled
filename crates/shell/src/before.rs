//! Before it was Styled, this program was called Smooth. Whoever has that one keeps their settings, notes and lists, and only
//! one of the two runs: both would hide the taskbar and take the same keys.
use crate::guard;
use crate::win::{self, Call};
use std::path::{Path, PathBuf};
use std::time::Duration;
use styled_core::release::Version;
use styled_platform::util;
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const APP: &str = "Smooth";

fn local(rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(rest)
}
fn data() -> PathBuf {
    local(APP)
}
/// With a folder of its own this is a test, or somebody keeps two of them on purpose.
fn apart() -> bool {
    std::env::var_os("STYLED_HOME").is_some()
}
/// Its program, if it is installed.
pub fn file() -> Option<PathBuf> {
    Some(local(r"Programs\Smooth\smooth.exe")).filter(|f| !apart() && f.is_file())
}
pub fn version() -> Option<Version> {
    Version::parse(crate::update::says(&file()?)?.strip_prefix(APP)?)
}

/// Ask it to leave, and wait until it has.
pub fn leave() {
    unsafe {
        let mut h = HWND::default();
        while let Ok(n) = FindWindowExW(None, Some(h).filter(|h| !h.is_invalid()), w!("SmoothFiles"), None) {
            let _ = PostMessageW(Some(n), WM_CLOSE, WPARAM(0), LPARAM(0));
            h = n;
        }
        let Ok(h) = FindWindowW(w!("SmoothShellHost"), &HSTRING::from(data().as_os_str())) else { return };
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if PostMessageW(Some(h), RegisterWindowMessageW(w!("SmoothShellCall")), WPARAM(Call::Quit as usize), LPARAM(0)).is_ok() {
            guard::ended(pid, Duration::from_secs(10));
        }
    }
}
/// Called before anything of ours is read or written: that one ends, and what it kept is here from the first moment on.
/// Whoever only tries this one keeps the other running.
pub fn take_over(trial: bool) {
    if apart() || !data().is_dir() || win::there() {
        return;
    }
    if !trial {
        leave();
    }
    let _ = carry(&data(), &util::data_dir());
}

/// Copy everything to our folder, once. The old folder stays as it is.
fn carry(from: &Path, to: &Path) -> std::io::Result<()> {
    const LAST: &str = "config.toml";
    if to.join(LAST).exists() || !from.join(LAST).is_file() {
        return Ok(());
    }
    // Lists know their pictures by the whole path.
    let (old, new) = (from.to_string_lossy().into_owned(), to.to_string_lossy().into_owned());
    let escaped = |s: &str| s.replace('\\', "\\\\");
    let words = |t: String| t.replace(&format!("{}\\\\", escaped(&old)), &format!("{}\\\\", escaped(&new))).replace(&format!("{old}\\"), &format!("{new}\\"));
    fn tree(from: &Path, to: &Path, words: &dyn Fn(String) -> String) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? {
            let (p, name) = { let e = e?; (e.path(), e.file_name()) };
            // What belongs to the running program, and not to the user.
            if ["settings-style", "explorer-style", "taskbar.txt", "crash.txt", LAST].iter().any(|s| name == *s) {
                continue;
            }
            // One file that cannot be read is no reason to lose the others.
            let _ = if p.is_dir() { tree(&p, &to.join(name), words) } else { one(&p, &to.join(name), words) };
        }
        Ok(())
    }
    fn one(from: &Path, to: &Path, words: &dyn Fn(String) -> String) -> std::io::Result<()> {
        if from.extension().is_some_and(|e| e == "json" || e == "toml" || e == "txt") {
            if let Ok(t) = std::fs::read_to_string(from) {
                return std::fs::write(to, words(t));
            }
        }
        std::fs::copy(from, to).map(drop)
    }
    tree(from, to, &words)?;
    // This one says that the rest is there.
    one(&from.join(LAST), &to.join(LAST), &words)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn everything_comes_along_once() {
        let d = std::env::temp_dir().join(format!("styled-before-{}", std::process::id()));
        let (from, to) = (d.join("Smooth"), d.join("Styled"));
        std::fs::create_dir_all(from.join("stash")).unwrap();
        // Nothing to take yet.
        carry(&from, &to).unwrap();
        assert!(!to.exists());
        let path = from.join(r"stash\1.png").to_string_lossy().into_owned();
        std::fs::write(from.join(r"stash\1.png"), [0u8, 159, 146, 150]).unwrap();
        std::fs::write(from.join("stash.json"), serde_json::json!([{ "path": path, "text": "Smooth" }]).to_string()).unwrap();
        std::fs::write(from.join("config.toml"), format!("[look]\nfinish = \"smooth\"\n[bar]\nx = '{path}'")).unwrap();
        std::fs::write(from.join("gemini.key"), [1u8, 200, 3]).unwrap();
        std::fs::write(from.join("taskbar.txt"), "1").unwrap();
        carry(&from, &to).unwrap();
        let now = to.join(r"stash\1.png").to_string_lossy().into_owned();
        let list: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(to.join("stash.json")).unwrap()).unwrap();
        assert_eq!((list[0]["path"].as_str(), list[0]["text"].as_str()), (Some(&*now), Some("Smooth")));
        assert!(std::fs::read_to_string(to.join("config.toml")).unwrap().contains(&now));
        assert_eq!(std::fs::read(&now).unwrap(), [0, 159, 146, 150]);
        assert_eq!(std::fs::read(to.join("gemini.key")).unwrap(), [1, 200, 3]);
        assert!(!to.join("taskbar.txt").exists() && from.join("config.toml").exists());
        // What was changed since then is not written over.
        std::fs::write(to.join("config.toml"), "new").unwrap();
        carry(&from, &to).unwrap();
        assert_eq!(std::fs::read_to_string(to.join("config.toml")).unwrap(), "new");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
