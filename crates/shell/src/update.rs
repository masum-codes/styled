//! Updating. The new version is fetched, checked and tried before anything is replaced. The old file
//! stays next to it, and that old program watches over the first seconds of the new one: if it does not
//! start, everything goes back to how it was.
use crate::jobs::{Link, Msg};
use crate::{guard, win};
use styled_core::i18n::tr;
use styled_core::release::{self, Memory, Release, LARGEST, REPO};
use styled_core::store;
use styled_platform::util::{sha256, thread};
use styled_platform::web;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, DETACHED_PROCESS};

/// What came of looking for a new version.
pub enum Answer {
    Newest(Release),
    /// There is no release, or none this program could use.
    Nothing,
    Silence,
}

/// What is remembered between two runs.
pub fn memory_file() -> PathBuf {
    crate::app::file("update.json")
}
fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
/// The files next to the program that updating needs: the one to come and the one before.
fn new(exe: &Path) -> PathBuf {
    exe.with_extension("new.exe")
}
fn old(exe: &Path) -> PathBuf {
    exe.with_extension("old.exe")
}
/// Once nobody needs them any more.
pub fn clean() {
    clean_at(&exe());
}
pub fn clean_at(exe: &Path) {
    for f in [new(exe), old(exe)].into_iter().chain(aside(exe)) {
        let _ = std::fs::remove_file(f);
    }
}
/// The one before, where a folder window still runs from it. Windows lets it be renamed, but not deleted, and its name is
/// needed again.
fn make_way(old: &Path) {
    if std::fs::remove_file(old).is_ok() || !old.exists() {
        return;
    }
    let free = (1..100).map(|n| old.with_extension("").with_extension(format!("old{n}.exe"))).find(|f| !f.exists());
    if let Some(f) = free {
        let _ = std::fs::rename(old, f);
    }
}
/// What `make_way` has put aside.
fn aside(exe: &Path) -> Vec<PathBuf> {
    let Some(name) = exe.file_stem().map(|n| format!("{}.old", n.to_string_lossy())) else { return vec![] };
    let ours = |f: &PathBuf| {
        let f = f.file_name().unwrap_or_default().to_string_lossy();
        f.strip_prefix(&name).and_then(|f| f.strip_suffix(".exe")).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    exe.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|e| e.path()).filter(ours).collect()
}

/// GitHub shows a private repository only to those who have signed in, and `gh` has, if it is there.
/// Styled itself never sees a password or a token.
fn gh(args: &[&str]) -> Option<Vec<u8>> {
    let out = Command::new("gh").arg("api").args(args).stdin(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).output().ok()?;
    out.status.success().then_some(out.stdout)
}

pub fn look(link: &Link) {
    let link = link.clone();
    thread("update", move || {
        link.send(Msg::Release(ask(web::get, |p| gh(&[p]).map(|b| String::from_utf8_lossy(&b).into_owned()))));
    });
}
/// GitHub answers only so many questions an hour from one address, and others there may have asked them. The same
/// answer lies beside the program of every release, as a file, and files are not counted.
fn ask(get: impl Fn(&str) -> windows::core::Result<String>, gh: impl Fn(&str) -> Option<String>) -> Answer {
    let path = format!("repos/{REPO}/releases/latest");
    let e = match get(&format!("https://api.github.com/{path}")) {
        Ok(t) => return release::read(&t).map_or(Answer::Nothing, Answer::Newest),
        Err(e) => e,
    };
    if let Some(r) = get(&format!("https://github.com/{REPO}/releases/latest/download/release.json")).ok().and_then(|t| release::read(&t)) {
        return Answer::Newest(r);
    }
    match web::missing(&e) {
        true => gh(&path).and_then(|t| release::read(&t)).map_or(Answer::Nothing, Answer::Newest),
        false => Answer::Silence,
    }
}

/// Fetch it and put it in place. When that has worked, this program only has to end.
pub fn fetch(link: &Link, r: Release, trial: bool) {
    let link = link.clone();
    thread("update", move || {
        let done = bytes(&link, &r).and_then(|b| replace(&exe(), &b, &r, trial));
        link.send(Msg::Updated(done));
    });
}
fn bytes(link: &Link, r: &Release) -> Result<Vec<u8>, String> {
    let mut told = 0;
    let part = |n: usize| {
        let p = (n as u64 * 100 / r.size.max(1)).min(100);
        if p >= told + 2 {
            told = p;
            link.send(Msg::Fetched(p as f32 / 100.0));
        }
    };
    let b = match web::fetch(&r.url, LARGEST as usize, part) {
        Err(e) if web::missing(&e) => {
            let path = r.api.strip_prefix("https://api.github.com/").unwrap_or(&r.api);
            gh(&["-H", "Accept: application/octet-stream", path]).ok_or(e.message())?
        }
        b => b.map_err(|e| e.message())?,
    };
    if b.len() as u64 != r.size || sha256(&b) != r.sum {
        return Err(tr("What arrived is not what was published").into());
    }
    Ok(b)
}

fn replace(exe: &Path, bytes: &[u8], r: &Release, trial: bool) -> Result<(), String> {
    let (new, old) = (new(exe), old(exe));
    let write = || {
        use std::io::Write;
        let mut f = std::fs::File::create(&new)?;
        f.write_all(bytes)?;
        f.sync_all()
    };
    // A folder that belongs to administrators, for example.
    write().map_err(|e| format!("{} {e}", tr("Styled cannot change its own file:")))?;
    if says(&new).as_deref() != Some(&format!("{} {}", styled_core::APP, r.version)) {
        let _ = std::fs::remove_file(&new);
        return Err(tr("The new version does not start on this computer").into());
    }
    make_way(&old);
    // Windows lets a program that is running be renamed, but not overwritten.
    let swapped = std::fs::rename(exe, &old).and_then(|_| std::fs::rename(&new, exe).inspect_err(|_| drop(std::fs::rename(&old, exe))));
    swapped.map_err(|e| format!("{} {e}", tr("Styled cannot change its own file:")))?;
    let mut c = Command::new(&old);
    c.args(["--handover", &std::process::id().to_string(), &r.version.to_string()]).args(trial.then_some("--try"));
    c.creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn().map(drop).map_err(|e| {
        let _ = std::fs::rename(exe, &new);
        let _ = std::fs::rename(&old, exe);
        e.to_string()
    })
}
/// What a program answers to `--version`, if it does so within a moment.
pub fn says(exe: &Path) -> Option<String> {
    let mut p = Command::new(exe).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().ok()?;
    // Whoever looks for viruses wants to see a new program first, and may take a while.
    let end = wait(&mut p, Duration::from_secs(20));
    if end.is_none() {
        let _ = p.kill();
    }
    let out = p.wait_with_output().ok()?;
    end.filter(|ok| *ok).map(|_| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
/// `Some(true)`: it has ended well. `None`: it is still running after that time.
fn wait(p: &mut Child, time: Duration) -> Option<bool> {
    let since = Instant::now();
    loop {
        if let Ok(Some(s)) = p.try_wait() {
            return Some(s.success());
        }
        if since.elapsed() > time {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The old program, started under its new name: wait for the running copy to end, start the new one,
/// and take its place again if it ends badly or never gets anywhere.
pub fn hand_over(pid: u32, version: &str, args: &[String]) {
    if !guard::ended(pid, Duration::from_secs(20)) {
        styled_platform::wins::end(pid);
    }
    let me = exe();
    // styled.old.exe → styled.exe
    let exe = me.with_extension("").with_extension("exe");
    if exe == me {
        return;
    }
    let start = || Command::new(&exe).args(args).env(crate::install::GO, "1").creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
    let ok = start().is_ok_and(|mut p| match wait(&mut p, Duration::from_secs(20)) {
        // Somebody may have closed it already.
        Some(ok) => ok,
        None if win::there() => true,
        None => {
            let _ = p.kill();
            false
        }
    });
    if ok {
        return;
    }
    // Its guard may still be busy with the taskbar, so the file can be renamed but not deleted.
    let _ = std::fs::remove_file(new(&exe));
    if std::fs::rename(&exe, new(&exe)).and_then(|_| std::fs::rename(&me, &exe)).is_ok() {
        let mut m: Memory = store::load(&memory_file());
        m.failed = version.into();
        let _ = store::save(&memory_file(), &m);
    }
    let _ = start();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_refusal_is_no_end() {
        use windows::core::{Error, HRESULT};
        let page = |v: &str| {
            format!(
                r#"{{"tag_name":"v{v}","html_url":"https://github.com/{REPO}/releases/tag/v{v}","assets":[{{"name":"styled.exe","size":9,"digest":"sha256:{}",
                "url":"https://api.github.com/repos/{REPO}/releases/assets/1","browser_download_url":"https://github.com/{REPO}/releases/download/v{v}/styled.exe"}}]}}"#,
                "ab".repeat(32)
            )
        };
        let no = |code: u32| Err::<String, _>(Error::from_hresult(HRESULT(0x8019_0000u32 as i32 | code as i32)));
        let run = |first: Result<String, u32>, file: Result<String, u32>, gh: Option<String>| {
            let get = |url: &str| if url.starts_with("https://api.") { &first } else { &file }.clone().or_else(no);
            match ask(get, |_| gh.clone()) {
                Answer::Newest(r) => r.version.to_string(),
                Answer::Nothing => "nothing".into(),
                Answer::Silence => "silence".into(),
            }
        };
        assert_eq!(run(Ok(page("9.0.1")), Err(404), None), "9.0.1");
        // Too many questions.
        assert_eq!(run(Err(403), Ok(page("9.0.2")), None), "9.0.2");
        assert_eq!(run(Err(429), Ok("<html>".into()), None), "silence");
        assert_eq!(run(Err(403), Err(404), Some(page("9.0.3"))), "silence");
        // A private one, and one without any release.
        assert_eq!(run(Err(404), Err(404), Some(page("9.0.3"))), "9.0.3");
        assert_eq!(run(Err(404), Err(404), None), "nothing");
    }    #[test]
    fn names_of_the_files() {
        let exe = Path::new(r"C:\Some.folder\styled.exe");
        assert_eq!(new(exe), Path::new(r"C:\Some.folder\styled.new.exe"));
        assert_eq!(old(exe).with_extension("").with_extension("exe"), exe);
    }
    /// A folder window of the version before may still be open.
    #[test]
    fn the_one_before_makes_way_while_it_runs() {
        let dir = std::env::temp_dir().join(format!("styled-way-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("styled.exe");
        for f in ["styled.exe", "styled.old.exe", "styled.oldest.exe", "other.old1.exe"] {
            std::fs::write(dir.join(f), f).unwrap();
        }
        std::fs::copy(std::env::current_exe().unwrap(), old(&exe)).unwrap();
        let mut p = Command::new(old(&exe)).args(["--exact", "update::tests::waits", "--ignored"]).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
        assert!(std::fs::remove_file(old(&exe)).is_err());
        make_way(&old(&exe));
        assert!(!old(&exe).exists() && dir.join("styled.old1.exe").exists());
        // A file nobody runs just goes.
        std::fs::write(old(&exe), "old").unwrap();
        make_way(&old(&exe));
        assert!(!old(&exe).exists() && !dir.join("styled.old2.exe").exists());
        drop(p.stdin.take());
        p.wait().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        clean_at(&exe);
        let mut left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["other.old1.exe", "styled.exe", "styled.oldest.exe"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// Not a test: the program that runs in the one above, until nobody holds its input any more.
    #[test]
    #[ignore]
    fn waits() {
        let _ = std::io::Read::read(&mut std::io::stdin(), &mut [0]);
    }
    /// Something that is not the program must leave the running one alone.
    #[test]
    fn a_wrong_file_changes_nothing() {
        let dir = std::env::temp_dir().join(format!("styled-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("styled.exe");
        std::fs::write(&exe, "the old one").unwrap();
        let r = Release { version: release::Version(9, 9, 9), notes: vec![], url: String::new(), api: String::new(), size: 0, sum: String::new(), page: String::new() };
        assert!(replace(&exe, b"not a program", &r, false).is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "the old one");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
