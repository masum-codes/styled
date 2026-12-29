//! Everything written outside the data folder: starting with Windows, the installed copy, and
//! the connection to Claude Code. All of it belongs to the current user and can be undone.
use crate::before;
use crate::setup::{self, Mark, Stage, Talk};
use crate::ui::g;
use crate::win::{call, Call};
use styled_core::i18n::tr;
use styled_core::release::Version;
use styled_core::store::write_atomic;
use styled_core::APP;
use styled_platform::{apps, signin, taskbar, util};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use windows::core::{w, Error, HSTRING};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::*;

type Done = windows::core::Result<()>;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Styled";
const REMOVE_BEFORE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Smooth";

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
fn wrong(m: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, m.to_string())
}

pub fn autostart() -> bool {
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    !off && util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some() || signin::on(&task())
}
/// Tasks are in one list for everybody who uses the computer.
fn task() -> String {
    let user = std::env::var("USERNAME").unwrap_or_default();
    format!("{APP} ({})", user.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_"))
}
/// As early as possible, before the desktop comes into view. Where that is not allowed, with everything else Windows starts.
fn start_with(path: &str) -> Done {
    if signin::set(&task(), path, "--login").is_ok() {
        util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
        return Ok(());
    }
    util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{path}\" --login"))
}
pub fn set_autostart(on: bool) -> Done {
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    if on {
        start_with(&exe().to_string_lossy())
    } else {
        signin::remove(&task());
        util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
        Ok(())
    }
}

/// Uninstalling takes the entry away and may leave the settings. A file beside them says that it was there, so that it can come
/// back with the program.
fn starts() -> PathBuf {
    util::data_dir().join("starts.txt")
}
fn keep_in_mind(file: &Path, started: bool) {
    if started {
        let _ = std::fs::write(file, "Styled started with Windows when it was uninstalled.");
    } else {
        let _ = std::fs::remove_file(file);
    }
}
/// Said once only.
fn started_before(file: &Path) -> bool {
    std::fs::remove_file(file).is_ok()
}

fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}
fn home() -> PathBuf {
    folder("LOCALAPPDATA", r"Programs\Styled")
}
fn shortcut() -> PathBuf {
    folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\Styled.lnk")
}

fn file() -> PathBuf {
    home().join("styled.exe")
}
pub fn installed() -> bool {
    file().is_file()
}
/// The same file, however its path is written.
fn same(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// Set for a program that is started again by itself, after an update or a crash: nobody is there to be asked.
pub const GO: &str = "STYLED_GO";

/// Another copy of Styled, as far as it matters to the one that was just opened.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Other {
    /// Among the user's programs. A file that does not say its version is a broken one.
    Installed(Option<Version>),
    /// Installed as well, with the same version, but it is another build.
    Rebuilt(Version),
    /// Started from somewhere else, a downloaded file for example.
    Running(Option<Version>),
    /// Installed under the name this program had before.
    Before(Option<Version>),
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Choice {
    /// Put this program in the place of the other one.
    Install,
    Uninstall,
    Open,
}
fn choices(own: Version, other: Other) -> &'static [Choice] {
    match other {
        Other::Installed(v) if v.is_none_or(|v| v < own) => &[Choice::Install, Choice::Uninstall, Choice::Open],
        Other::Rebuilt(_) => &[Choice::Install, Choice::Uninstall, Choice::Open],
        Other::Installed(_) => &[Choice::Uninstall, Choice::Open],
        Other::Running(Some(v)) if v < own => &[Choice::Install, Choice::Open],
        Other::Running(_) => &[],
        Other::Before(_) => &[Choice::Install],
    }
}
/// Whether there is something else in the two files. If one cannot be read, nobody knows.
fn differs(a: &Path, b: &Path) -> bool {
    matches!((std::fs::read(a), std::fs::read(b)), (Ok(a), Ok(b)) if a != b)
}
fn version(file: &Path) -> Option<Version> {
    Version::parse(crate::update::says(file)?.strip_prefix(APP)?)
}

/// When this file was opened while another copy is installed: ask what to do with that one. `false` means that there is
/// nothing to ask, and that this one should simply start.
pub fn asked() -> bool {
    let me = exe();
    let other = if installed() {
        if same(&me, &file()) {
            return false;
        }
        match version(&file()) {
            Some(v) if v == Version::own() && differs(&me, &file()) => Other::Rebuilt(v),
            v => Other::Installed(v),
        }
    } else if before::file().is_some() {
        Other::Before(before::version())
    } else {
        match crate::win::process().and_then(util::process_path).map(PathBuf::from) {
            Some(p) if !same(&me, &p) => Other::Running(version(&p)),
            _ => return false,
        }
    };
    let own = Version::own();
    let list = choices(own, other);
    if list.is_empty() {
        return false;
    }
    let mut s = question(own, other, list);
    setup::run(move |t| {
        // It says first what is there; a second time only if something went wrong.
        let Some(c) = t.ask(std::mem::replace(&mut s, Stage::new(Mark::Rest, "", ""))).and_then(|n| list.get(n)) else { return };
        let done = match c {
            Choice::Install => installing(t, own),
            Choice::Uninstall => remove(t),
            Choice::Open => match other {
                Other::Installed(_) | Other::Rebuilt(_) => Command::new(file()).spawn().map(drop).map_err(wrong),
                Other::Running(_) | Other::Before(_) => {
                    call(Call::Show);
                    Ok(())
                }
            },
        };
        if let Err(e) = done {
            trouble(t, &e);
        }
    });
    true
}
/// What is there already, and what can be done about it.
fn question(own: Version, other: Other, list: &[Choice]) -> Stage {
    let own = own.to_string();
    let (head, v) = match other {
        Other::Installed(v) => (tr("Styled {} is installed"), v),
        Other::Rebuilt(v) => (tr("Styled {} is installed"), Some(v)),
        Other::Running(v) => (tr("Styled {} is running"), v),
        Other::Before(v) => (tr("Styled {} is installed"), v),
    };
    let head = if matches!(other, Other::Before(_)) { head.replace(APP, before::APP) } else { head.to_string() };
    let head = head.replace("{} ", &v.map_or(String::new(), |v| format!("{v} ")));
    let text = if list.contains(&Choice::Install) { "" } else { tr("It is up to date. Settings → About looks for newer versions.") };
    let mut s = Stage::new(Mark::Rest, head, text);
    for c in list {
        let (glyph, a, b) = match (c, other) {
            (Choice::Install, Other::Installed(_)) => (g::DOWNLOAD, tr("Update to {}"), tr("Your settings, notes and lists stay as they are")),
            (Choice::Install, Other::Rebuilt(_)) => (g::DOWNLOAD, tr("Install this build of {}"), tr("Your settings, notes and lists stay as they are")),
            (Choice::Install, Other::Running(_)) => (g::DOWNLOAD, tr("Install {}"), tr("It takes the place of the running one. Your settings, notes and lists stay as they are")),
            (Choice::Install, Other::Before(_)) => (g::DOWNLOAD, tr("Replace it with Styled {}"), tr("It is the same program under its new name. Your settings, notes and lists come along")),
            (Choice::Uninstall, _) => (g::DELETE, tr("Uninstall"), tr("Asks before it deletes your settings, notes and lists")),
            (Choice::Open, _) => (g::WINDOW, tr("Open Styled"), tr("Without changing anything")),
        };
        s = s.row(*c == Choice::Install, glyph, a.replace("{}", &own), b);
    }
    s.leave(tr("Cancel"))
}
fn trouble(t: &Talk, e: &Error) {
    t.ask(Stage::new(Mark::Failed, tr("That did not work"), e.message()).row(true, g::CLOSE, tr("Close"), ""));
}
/// Do something that nobody should see flash by: what is shown meanwhile stays for a moment at least.
fn meanwhile<R>(t: &Talk, head: String, sub: &str, f: impl FnOnce() -> R) -> R {
    let since = std::time::Instant::now();
    t.show(Stage::new(Mark::Busy, head, sub));
    let r = f();
    std::thread::sleep(Duration::from_millis(1200).saturating_sub(since.elapsed()));
    r
}
fn installing(t: &Talk, own: Version) -> Done {
    let name = format!("{APP} {own}");
    meanwhile(t, tr("Installing {}").replace("{}", &name), tr("Your settings, notes and lists stay as they are"), install)?;
    t.show(Stage::new(Mark::Done, tr("{} is ready").replace("{}", &name), ""));
    std::thread::sleep(Duration::from_millis(1700));
    Ok(())
}
/// Ask the running copy to leave, and wait until it has.
fn leave() {
    crate::explorer::close_all();
    if let Some(pid) = call(Call::Quit) {
        crate::guard::ended(pid, Duration::from_secs(10));
    }
}
/// The same, and wait until its file is free as well.
fn stop(file: &Path) -> Done {
    leave();
    for _ in 0..60 {
        if !file.exists() || std::fs::OpenOptions::new().write(true).open(file).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(wrong(tr("Styled is still running")))
}

/// Copy this program to the user's programs, with a shortcut and an entry in Installed apps.
pub fn install() -> Done {
    // Shortcuts are written by a COM object.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let (from, to) = (exe(), file());
    let other = !same(&from, &to);
    if other {
        stop(&to)?;
        std::fs::create_dir_all(home()).map_err(wrong)?;
        std::fs::copy(&from, &to).map_err(wrong)?;
        replace_before(&to);
    }
    let path = to.to_string_lossy();
    apps::write_link(&shortcut(), &path, "", tr("A shell for Windows 11"))?;
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    for (k, v) in [
        ("DisplayName", APP),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("Publisher", "Masum"),
        ("DisplayIcon", &path),
        ("InstallLocation", &home().to_string_lossy()),
        ("UninstallString", &format!("\"{path}\" --uninstall")),
    ] {
        util::reg_set_text(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    for (k, v) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] {
        util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    if other {
        // From now on Windows starts the installed copy, not the downloaded one.
        let before = started_before(&starts());
        if autostart() || before {
            start_with(&path)?;
        }
        Command::new(&to).spawn().map_err(wrong)?;
    }
    Ok(())
}

/// Take the place of the program under its old name: settings come along, and so does starting with Windows. Then its
/// program, shortcut and entries go. Its folder with settings stays.
fn replace_before(to: &Path) {
    let Some(old) = before::file() else { return };
    before::take_over(false);
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, before::APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    if !off && util::reg_text(HKEY_CURRENT_USER, RUN, before::APP).is_some() {
        let _ = start_with(&to.to_string_lossy());
    }
    for key in [RUN, APPROVED] {
        util::reg_delete(HKEY_CURRENT_USER, key, before::APP);
    }
    let _ = std::fs::remove_file(folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\Smooth.lnk"));
    util::reg_delete_tree(HKEY_CURRENT_USER, REMOVE_BEFORE);
    crate::update::clean_at(&old);
    // Its guard needs a moment longer to end.
    for _ in 0..80 {
        if std::fs::remove_file(&old).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if let Some(d) = old.parent() {
        let _ = std::fs::remove_dir(d);
    }
}

/// After an update: *Installed apps* in Windows should show the version that is there now.
pub fn refresh() {
    let to = file();
    if !same(&exe(), &to) || util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_none() {
        return;
    }
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    let _ = util::reg_set_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    let _ = util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, "EstimatedSize", size);
}

/// Undo all of it. Settings and lists are deleted only when the user says so.
pub fn uninstall() {
    setup::run(|t| {
        if let Err(e) = remove(t) {
            trouble(t, &e);
        }
    });
}
fn remove(t: &Talk) -> Done {
    let sure = Stage::new(Mark::Rest, tr("Remove Styled from this computer?"), "").row(true, g::DELETE, tr("Uninstall"), tr("The Windows taskbar comes back"));
    if t.ask(sure.leave(tr("Cancel"))).is_none() {
        return Ok(());
    }
    // A folder chosen by a variable may hold more than our files.
    let ours = std::env::var_os("STYLED_HOME").is_none() && util::data_dir().exists();
    let mut wipe = false;
    if ours {
        let keep = Stage::new(Mark::Rest, tr("Delete your settings, notes and lists too?"), "")
            .row(true, g::CHECK, tr("Keep"), tr("They are there again if Styled comes back"))
            .row(false, g::DELETE, tr("Delete all"), tr("This cannot be undone"));
        match t.ask(keep.leave(tr("Cancel"))) {
            Some(n) => wipe = n == 1,
            None => return Ok(()),
        }
    }
    let to = file();
    let own = same(&exe(), &to);
    meanwhile(t, tr("Uninstalling {}").replace("{}", APP), "", || -> Done {
        leave();
        std::thread::sleep(Duration::from_millis(500));
        styled_platform::wins::stir_all();
        taskbar::restore();
        let _ = claude_undo();
        if ours && !wipe {
            keep_in_mind(&starts(), autostart());
        }
        set_autostart(false)?;
        let _ = std::fs::remove_file(shortcut());
        crate::update::clean_at(&to);
        util::reg_delete_tree(HKEY_CURRENT_USER, REMOVE);
        if wipe {
            let _ = std::fs::remove_dir_all(util::data_dir());
        }
        if !own {
            // Its guard needs a moment longer to end.
            stop(&to)?;
            if to.exists() {
                std::fs::remove_file(&to).map_err(wrong)?;
            }
            let _ = std::fs::remove_dir(home());
        }
        Ok(())
    })?;
    t.ask(Stage::new(Mark::Gone, tr("Styled has been removed."), "").row(false, g::CLOSE, tr("Close"), ""));
    if own {
        // A running program cannot delete itself, so a command does it a moment later:
        // this one file, and its folder if nothing else is in it.
        let line = format!("/C ping -n 4 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"", to.display(), home().display());
        Command::new("cmd.exe").raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW.0).spawn().map_err(wrong)?;
    }
    Ok(())
}
pub fn failed(e: &Error) {
    if std::env::var_os("STYLED_TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), w!("Styled"), MB_OK | MB_ICONERROR);
    }
}

// Claude Code tells its status line command how much of the limits is used.

const FLAG: &str = "--claude-statusline";

fn claude_settings() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| folder("USERPROFILE", ".claude")).join("settings.json")
}
/// The status line the user had before, which keeps working.
fn earlier_line() -> PathBuf {
    util::data_dir().join("claude-line.txt")
}
fn read_settings() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let p = claude_settings();
    match std::fs::read_to_string(&p) {
        Ok(t) if t.trim().is_empty() => Ok(Default::default()),
        Ok(t) => match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
            Ok(serde_json::Value::Object(m)) => Ok(m),
            // Better not to touch a file we do not understand.
            _ => Err(format!("{}: {}", tr("This file cannot be read"), p.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write_settings(m: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(m)).map_err(|e| e.to_string())?;
    write_atomic(&claude_settings(), (text + "\n").as_bytes()).map_err(|e| e.to_string())
}
fn line_of(m: &serde_json::Map<String, serde_json::Value>) -> Option<&str> {
    m.get("statusLine")?.get("command")?.as_str()
}
/// Styled used to make itself that command. It asks Claude Code now, see `accounts`.
pub fn claude_line_is_ours() -> bool {
    read_settings().is_ok_and(|m| line_of(&m).is_some_and(|c| c.contains(FLAG)))
}
pub fn claude_undo() -> Result<(), String> {
    let mut m = read_settings()?;
    if !line_of(&m).is_some_and(|c| c.contains(FLAG)) {
        return Ok(());
    }
    match std::fs::read_to_string(earlier_line()) {
        Ok(c) => m["statusLine"]["command"] = c.into(),
        Err(_) => {
            m.shift_remove("statusLine");
        }
    }
    write_settings(m)
}
/// Windows would look in its own folder first and find the `bash` of its Linux subsystem there.
fn git_bash() -> Option<PathBuf> {
    let windows = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()).to_lowercase();
    let path = std::env::var_os("PATH")?;
    let told = std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH").map(PathBuf::from);
    let found = std::env::split_paths(&path).filter(|d| {
        let d = d.to_string_lossy().to_lowercase();
        !d.starts_with(&windows) && !d.contains("windowsapps")
    });
    told.into_iter().chain(found.map(|d| d.join("bash.exe"))).find(|p| p.is_file())
}

/// The status line itself: remember the limits, then print what the user's own line prints.
pub fn claude_line() {
    let mut json = String::new();
    let _ = std::io::stdin().read_to_string(&mut json);
    let plan = styled_core::usage::claude(&json, util::now());
    if plan.is_some() {
        let _ = write_atomic(&crate::jobs::claude_file(), json.as_bytes());
    }
    if let Ok(line) = std::fs::read_to_string(earlier_line()) {
        let bash = (std::env::var_os("MSYSTEM").is_some() || std::env::var_os("SHELL").is_some()).then(git_bash).flatten();
        let args = if bash.is_some() { &["-c"][..] } else { &["-NoProfile", "-Command"][..] };
        let mut c = Command::new(bash.unwrap_or("powershell.exe".into()));
        c.args(args).arg(line).stdin(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0);
        if let Ok(mut p) = c.spawn() {
            if let Some(mut i) = p.stdin.take() {
                let _ = i.write_all(json.as_bytes());
            }
            let _ = p.wait();
            return;
        }
    }
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let ai = styled_core::config::Config::load(&crate::app::file("config.toml")).ai;
    let left = if ai.count == styled_core::config::Count::Left { " left" } else { "" };
    let mut out = v.pointer("/model/display_name").and_then(|m| m.as_str()).unwrap_or("Claude").to_string();
    for w in plan.iter().flat_map(|p| &p.windows) {
        out += &format!(" · {} {:.0}%{left}", if w.length < 86400 { "5h" } else { "7d" }, ai.shown(w.used / 100.0) * 100.0);
    }
    println!("{out}");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_starts_again_with_windows_only_if_it_did_before() {
        let f = std::env::temp_dir().join(format!("styled-starts-{}.txt", std::process::id()));
        keep_in_mind(&f, true);
        assert!(started_before(&f) && !started_before(&f));
        keep_in_mind(&f, true);
        keep_in_mind(&f, false);
        assert!(!started_before(&f));
    }
    #[test]
    fn what_is_offered_beside_another_copy() {
        let (old, own, new) = (Version(0, 5, 0), Version(0, 6, 0), Version(0, 10, 0));
        let can = |other| choices(own, other).to_vec();
        use Choice::*;
        for v in [Some(old), None] {
            assert_eq!(can(Other::Installed(v)), [Install, Uninstall, Open]);
        }
        // Never back to an older one.
        for v in [own, new] {
            assert_eq!(can(Other::Installed(Some(v))), [Uninstall, Open]);
            assert_eq!(can(Other::Running(Some(v))), []);
        }
        assert_eq!(can(Other::Rebuilt(own)), [Install, Uninstall, Open]);
        assert_eq!(can(Other::Running(Some(old))), [Install, Open]);
        assert_eq!(can(Other::Running(None)), []);
        assert_eq!(can(Other::Before(Some(new))), [Install]);
    }
}