//! The single settings of Windows, from the list its own search uses.
use crate::sqlite::Db;
use crate::util;
use styled_core::options::{self, Setting, Way};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use windows::core::HSTRING;
use windows::Win32::UI::Shell::SHLoadIndirectString;

const APP: &str = "windows.immersivecontrolpanel_cw5n1h2txyewy";

fn windir() -> PathBuf {
    std::env::var_os("windir").map_or(r"C:\Windows".into(), PathBuf::from)
}
/// `@{…}` in the language of Windows; anything else stays.
pub(crate) fn said(s: &str) -> String {
    if !s.starts_with('@') {
        return s.into();
    }
    let mut b = vec![0u16; 8192];
    match unsafe { SHLoadIndirectString(&HSTRING::from(s), &mut b, None) } {
        Ok(()) => util::text(&b),
        Err(_) => String::new(),
    }
}
/// Which ones Windows has found to be there. Nothing if it has not looked yet.
fn here() -> HashSet<String> {
    let file = std::env::var_os("LOCALAPPDATA").map(|d| Path::new(&d).join(r"Packages").join(APP).join(r"LocalState\Search\settings.db"));
    let rows = file.filter(|f| f.is_file()).and_then(|f| Db::open(&f)).and_then(|d| d.rows(c"SELECT c0 FROM settings_content", 0));
    rows.unwrap_or_default().into_iter().flatten().collect()
}
/// `%windir%\system32\x.exe and more`, as program and the rest.
fn split(s: &str) -> Option<(String, String)> {
    let low = s.to_lowercase();
    if !low.starts_with(r"%windir%\") {
        return None;
    }
    let end = low.find(".exe")? + 4;
    let dir = windir().to_string_lossy().into_owned();
    let mut rest = s[end..].trim().to_string();
    while let Some(i) = rest.to_ascii_lowercase().find("%windir%") {
        rest.replace_range(i..i + 8, &dir);
    }
    Some((format!("{dir}{}", &s[8..end]), rest))
}

/// All there are. Takes a moment, so not for the thread with the windows.
pub fn all() -> Vec<Setting> {
    let files = std::fs::read_dir(windir().join(r"ImmersiveControlPanel\Settings")).into_iter().flatten().flatten();
    let lists = files.filter(|f| f.path().extension().is_some_and(|e| e == "xml")).filter_map(|f| std::fs::read_to_string(f.path()).ok());
    // There may be several, of which the longest has it all.
    let Some(list) = lists.max_by_key(|s| s.len()) else { return vec![] };
    let here = here();
    let mut v = options::parse(&list);
    v.retain(|e| (if here.is_empty() { !e.maybe } else { here.contains(&e.id) }) && match &e.way {
        // Some of the old programs are gone.
        Way::Run(s) => split(s).is_some_and(|p| Path::new(&p.0).is_file() && !p.0.to_lowercase().ends_with("msdt.exe")),
        _ => true,
    });
    for e in &mut v {
        (e.name, e.words) = (said(&e.name), said(&e.words));
    }
    options::settings(v, &here)
}

pub fn open(way: &Way) -> bool {
    match way {
        Way::Page(page, at) => {
            let args = if at.is_empty() { format!("page={page}") } else { format!("page={page}&target={at}") };
            crate::apps::activate(&format!("{APP}!microsoft.windows.immersivecontrolpanel"), &args)
        }
        Way::Panel(name, page) => util::run("control.exe", &if page.is_empty() { format!("/name {name}") } else { format!("/name {name} /page {page}") }, false),
        Way::Guard(page) => util::open(&format!("windowsdefender://{}", page.to_lowercase())),
        Way::Run(s) => split(s).is_some_and(|(exe, rest)| util::run(&exe, &rest, false)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn programs_of_windows_only() {
        let (exe, rest) = split(r"%windir%\System32\rundll32.exe shell32.dll,Control_RunDLL %windir%\system32\x.cpl").unwrap();
        assert!(exe.to_lowercase().ends_with(r"\system32\rundll32.exe") && !exe.contains('%'));
        assert!(rest.starts_with("shell32.dll,Control_RunDLL ") && !rest.contains('%'));
        assert_eq!(split(r"C:\other\x.exe"), None);
        assert_eq!(split("ms-contact-support://x"), None);
    }
    /// Reads the list of this very Windows.
    #[test]
    fn this_windows_has_settings() {
        let t = std::time::Instant::now();
        let v = all();
        println!("{} settings in {:?}, {} of them with a page", v.len(), t.elapsed(), v.iter().filter(|s| !s.place.is_empty()).count());
        // A server or a very old version may have no list.
        if v.is_empty() {
            return;
        }
        assert!(v.len() > 300);
        assert!(v.iter().all(|s| !s.name.is_empty() && !s.name.starts_with('@')));
        let t = std::time::Instant::now();
        for q in ["night light", "mouse speed", "bluetooth", "file extensions", "refresh rate", "how to change the time zone", "sudo", "hdr", "clipboard history", "proxy", "dns", "wallpaper", "uac", "environment variables", "taskbar left", "dark mode", "microphone", "zz"] {
            println!("{q}: {:?}", options::find(&v, q).iter().map(|x| format!("{} {} ({})", x.0, x.1.name, x.1.place)).collect::<Vec<_>>());
        }
        println!("searched in {:?}", t.elapsed());
    }
}
